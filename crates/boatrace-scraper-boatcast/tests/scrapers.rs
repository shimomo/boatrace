//! スクレイパの出力が PHP 版と一致すること。
//!
//! 期待出力の `scrapers/expected/*.json` は、PHP 版のスクレイパに応答の並び（`responses`）を返して
//! `scrapers/generate.php` で書き出したもの。同じ応答を同じ順に返し、取りに来た URL の並び（`requests`）と、
//! PHP 版の形へ変換した出力（`expected`）を比べる（変換はテストにだけ置く）。

use std::collections::VecDeque;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use boatrace_http::{Client, Transport, TransportError};
use boatrace_scraper_boatcast::odds::{self, RaceOdds};
use boatrace_scraper_boatcast::time::{self, OriginalTimes};
use boatrace_scraper_boatcast::vote::{self, RaceVotes, Vote, VoteTotal};
use boatrace_scraper_boatcast::{Source, stadium};
use boatrace_types::{Odds, RangeOdds, Stadium};
use bytes::Bytes;
use jiff::civil::Date;
use serde_json::{Map, Value, json};

fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// 用意した応答を順に返し、取りに来た URL を覚えておく。
#[derive(Clone)]
struct Replay {
    responses: Arc<Mutex<VecDeque<http::Response<Bytes>>>>,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Replay {
    fn new(case: &Value) -> Self {
        let responses = case["responses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|response| {
                let body = match response["fixture"].as_str() {
                    Some(name) => std::fs::read(tests_dir().join("fixtures").join(name)).unwrap(),
                    None => Vec::new(),
                };
                let mut builder = http::Response::builder()
                    .status(u16::try_from(response["status"].as_u64().unwrap()).unwrap());
                for (name, value) in response["headers"].as_object().unwrap() {
                    builder = builder.header(name, value.as_str().unwrap());
                }
                builder.body(Bytes::from(body)).unwrap()
            })
            .collect();
        Self {
            responses: Arc::new(Mutex::new(responses)),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl Transport for Replay {
    fn send(
        &self,
        request: http::Request<Bytes>,
    ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send {
        self.requests
            .lock()
            .unwrap()
            .push(request.uri().to_string());
        let response = self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .expect("no more responses");
        async move { Ok(response) }
    }
}

/// `scraper` が `name` の期待出力を、ファイル名の順に返す。
fn cases(name: &str) -> Vec<(String, Value)> {
    let mut cases: Vec<(String, Value)> = std::fs::read_dir(tests_dir().join("scrapers/expected"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| {
            let case: Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            (path.file_name().unwrap().to_str().unwrap().to_owned(), case)
        })
        .filter(|(_, case)| case["scraper"] == name)
        .collect();
    cases.sort_by(|(a, _), (b, _)| a.cmp(b));
    cases
}

struct Arguments {
    client: Client<Replay>,
    replay: Replay,
    date: Date,
    stadium: Option<Stadium>,
    race_number: u8,
    on_sale_only: bool,
}

fn arguments(case: &Value) -> Arguments {
    let replay = Replay::new(case);
    Arguments {
        client: Client::builder()
            .interval(Duration::ZERO)
            .max_retries(0)
            .build_with(replay.clone()),
        replay,
        date: case["date"].as_str().unwrap().parse().unwrap(),
        stadium: case["stadium_number"]
            .as_u64()
            .map(|number| Stadium::from_number(u8::try_from(number).unwrap()).unwrap()),
        race_number: case["race_number"]
            .as_u64()
            .map_or(0, |number| u8::try_from(number).unwrap()),
        on_sale_only: case["on_sale_only"].as_bool().unwrap(),
    }
}

/// 取りに来た URL の並びと出力を、期待出力と比べる。
fn assert_matches(file: &str, case: &Value, arguments: &Arguments, actual: &Value) {
    let requests: Vec<String> = arguments.replay.requests.lock().unwrap().clone();
    assert_eq!(json!(requests), case["requests"], "{file}: requests");
    assert!(
        arguments.replay.responses.lock().unwrap().is_empty(),
        "{file}: responses left"
    );
    assert_eq!(*actual, case["expected"], "{file}");
}

/// 日付・場番号・レース番号は、PHP 版が引数を写しているだけなので、期待出力から写す。
fn with_arguments(case: &Value, values: Value) -> Value {
    let mut object = Map::new();
    for key in ["date", "stadium_number", "race_number"] {
        object.insert(key.to_owned(), case[key].clone());
    }
    let Value::Object(values) = values else {
        panic!("values must be an object");
    };
    object.extend(values);
    Value::Object(object)
}

/// 組番ごとの値を、PHP 版の入れ子の配列（`[1着][2着][3着] => 値`）の形にする。
fn by_combination<const N: usize>(entries: impl IntoIterator<Item = ([u8; N], Value)>) -> Value {
    let mut root = json!({});
    for (combination, value) in entries {
        let (last, path) = combination.split_last().unwrap();
        let node = path.iter().fold(&mut root, |node, entry_number| {
            node.as_object_mut()
                .unwrap()
                .entry(entry_number.to_string())
                .or_insert_with(|| json!({}))
        });
        node[last.to_string()] = value;
    }
    root
}

/// PHP 版の形（ファイルの番号 => 出どころ）にする。`last_modified` は ISO 8601（`+00:00`）。
fn sources_to_php(sources: &[Source; 3]) -> Value {
    Value::Object(
        sources
            .iter()
            .zip(1..)
            .map(|(source, number)| {
                (
                    number.to_string(),
                    json!({
                        "is_fixed": source.is_fixed(),
                        "etag": source.etag(),
                        "last_modified": source
                            .last_modified()
                            .map(|time| time.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()),
                        "reason": source.reason().map(boatrace_types::Absence::number),
                    }),
                )
            })
            .collect(),
    )
}

#[tokio::test]
async fn stadium_matches_php() {
    let cases = cases("stadium");
    assert_eq!(cases.len(), 2);

    for (file, case) in cases {
        let arguments = arguments(&case);
        let stadiums = stadium::fetch(&arguments.client, arguments.date)
            .await
            .unwrap();
        // PHP 版は空の一覧を `[]` と書き出す
        let actual = if stadiums.is_empty() {
            json!([])
        } else {
            Value::Object(
                stadiums
                    .iter()
                    .map(|stadium| (stadium.number().to_string(), json!(stadium.name())))
                    .collect(),
            )
        };
        assert_matches(&file, &case, &arguments, &actual);
    }
}

fn times_to_php(case: &Value, times: &OriginalTimes) -> Value {
    let racers: Map<String, Value> = times
        .racers
        .iter()
        .map(|racer| {
            let racer_json = json!({
                "entry_number": racer.entry_number,
                "name": racer.name,
                "lap_time": racer.lap_time,
                "half_lap_time": racer.half_lap_time,
                "turn_time": racer.turn_time,
                "straight_time": racer.straight_time,
            });
            (racer.entry_number.to_string(), racer_json)
        })
        .collect();
    with_arguments(case, json!({ "racers": racers }))
}

#[tokio::test]
async fn time_matches_php() {
    let cases = cases("time");
    assert_eq!(cases.len(), 6);

    for (file, case) in cases {
        let arguments = arguments(&case);
        let times = time::fetch(
            &arguments.client,
            arguments.date,
            arguments.stadium.unwrap(),
            arguments.race_number,
        )
        .await
        .unwrap();
        assert_matches(&file, &case, &arguments, &times_to_php(&case, &times));
    }
}

fn votes_to_php<const N: usize>(votes: &[Vote<N>]) -> Value {
    by_combination(
        votes
            .iter()
            .map(|vote| (vote.combination, json!(vote.votes))),
    )
}

fn total_to_php(total: &VoteTotal) -> Value {
    json!({ "total": total.total, "refunded": total.refunded, "effective": total.effective })
}

fn race_votes_to_php(case: &Value, votes: &RaceVotes) -> Value {
    let totals = &votes.totals;
    with_arguments(
        case,
        json!({
            "is_fixed": votes.is_fixed(),
            "sources": sources_to_php(&votes.sources),
            "trifecta": votes_to_php(&votes.trifecta),
            "trio": votes_to_php(&votes.trio),
            "exacta": votes_to_php(&votes.exacta),
            "quinella": votes_to_php(&votes.quinella),
            "quinella_place": votes_to_php(&votes.quinella_place),
            "win": votes_to_php(&votes.win),
            "place": votes_to_php(&votes.place),
            "totals": {
                "trifecta": total_to_php(&totals.trifecta),
                "trio": total_to_php(&totals.trio),
                "exacta": total_to_php(&totals.exacta),
                "quinella": total_to_php(&totals.quinella),
                "quinella_place": total_to_php(&totals.quinella_place),
                "win": total_to_php(&totals.win),
                "place": total_to_php(&totals.place),
            },
        }),
    )
}

#[tokio::test]
async fn vote_matches_php() {
    let cases = cases("vote");
    assert_eq!(cases.len(), 8);

    for (file, case) in cases {
        let arguments = arguments(&case);
        let (client, date, stadium, race_number) = (
            &arguments.client,
            arguments.date,
            arguments.stadium.unwrap(),
            arguments.race_number,
        );
        let votes = if arguments.on_sale_only {
            vote::fetch_on_sale(client, date, stadium, race_number).await
        } else {
            vote::fetch(client, date, stadium, race_number).await
        }
        .unwrap();
        assert_matches(&file, &case, &arguments, &race_votes_to_php(&case, &votes));
    }
}

fn odds_to_php<const N: usize>(odds: &[Odds<N>]) -> Value {
    by_combination(odds.iter().map(|odds| (odds.combination, json!(odds.odds))))
}

fn range_odds_to_php<const N: usize>(odds: &[RangeOdds<N>]) -> Value {
    by_combination(odds.iter().map(|odds| {
        let range = odds.odds;
        let limits = json!({
            "lower_limit": range.map(|range| range.lower_limit),
            "upper_limit": range.map(|range| range.upper_limit),
        });
        (odds.combination, limits)
    }))
}

fn race_odds_to_php(case: &Value, odds: &RaceOdds) -> Value {
    with_arguments(
        case,
        json!({
            "is_fixed": odds.is_fixed(),
            "sources": sources_to_php(&odds.sources),
            "trifecta": odds_to_php(&odds.trifecta),
            "trio": odds_to_php(&odds.trio),
            "exacta": odds_to_php(&odds.exacta),
            "quinella": odds_to_php(&odds.quinella),
            "quinella_place": range_odds_to_php(&odds.quinella_place),
            "win": odds_to_php(&odds.win),
            "place": range_odds_to_php(&odds.place),
        }),
    )
}

#[tokio::test]
async fn odds_matches_php() {
    let cases = cases("odds");
    assert_eq!(cases.len(), 7);

    for (file, case) in cases {
        let arguments = arguments(&case);
        let (client, date, stadium, race_number) = (
            &arguments.client,
            arguments.date,
            arguments.stadium.unwrap(),
            arguments.race_number,
        );
        let odds = if arguments.on_sale_only {
            odds::fetch_on_sale(client, date, stadium, race_number).await
        } else {
            odds::fetch(client, date, stadium, race_number).await
        }
        .unwrap();
        assert_matches(&file, &case, &arguments, &race_odds_to_php(&case, &odds));
    }
}

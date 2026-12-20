//! スクレイパの出力が PHP 版と一致すること。
//!
//! 期待出力の `scrapers/expected/*.json` は、PHP 版のスクレイパをフィクスチャにかけて
//! `scrapers/generate.php` で書き出したもの。Rust 版の出力は、ここで PHP 版の形へ変換してから比べる
//! （変換はテストにだけ置く）。フィクスチャに無いページは、`scrapers/rewrites.json` の書き換えを両方で同じに
//! かけて作る。

mod common;

use boatrace_scraper::odds::{self, Odds, RangeOdds};
use boatrace_scraper::preview::{self, Preview, PreviewRacer};
use boatrace_scraper::program::{self, Program, ProgramRacer};
use boatrace_scraper::result::{self, Payout, PayoutTarget, RaceResult, ResultRacer};
use boatrace_scraper::stadium;
use boatrace_types::{
    Grade, Part, Place, Prefecture, Rank, Stadium, Technique, Weather, WindDirection,
};
use serde_json::{Map, Value, json};

use common::{fixture, rewrite, rewrites, tests_dir};

/// 期待出力の `index` 番目のページ。書き換え（`rewrites`）があればかける。
fn page(case: &Value, index: usize) -> String {
    let name = case["fixtures"][index].as_str().unwrap();
    let html = fixture(name);
    match case["rewrites"].get(name) {
        Some(replacements) => rewrite(html, replacements),
        None => html,
    }
}

/// `rewrites.json` の書き換えごとに期待出力があり、同じ書き換えで作られていること（書き換えを変えたのに
/// `generate.php` で作り直していなければ、ここで分かる）。
#[test]
fn every_rewrite_has_its_expected_output() {
    let rewrites = rewrites();
    let rewrites = rewrites.as_object().unwrap();
    assert_eq!(rewrites.len(), 22);
    for (name, rewrite) in rewrites {
        let path = tests_dir().join(format!("scrapers/expected/{name}.json"));
        let case: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(case["rewrites"], rewrite["rewrites"], "{name}");
        let base = tests_dir().join(format!(
            "scrapers/expected/{}.json",
            rewrite["base"].as_str().unwrap()
        ));
        let base: Value = serde_json::from_str(&std::fs::read_to_string(&base).unwrap()).unwrap();
        for key in [
            "scraper",
            "date",
            "stadium_number",
            "race_number",
            "fixtures",
        ] {
            assert_eq!(case[key], base[key], "{name}: {key}");
        }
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
            let file = path.file_name().unwrap().to_str().unwrap().to_owned();
            (file, case)
        })
        .filter(|(_, case)| case["scraper"] == name)
        .collect();
    cases.sort_by(|(a, _), (b, _)| a.cmp(b));
    cases
}

/// PHP 版の形（場番号 => 場名）を、順も比べられるよう `[場番号, 場名]` の並びにしたもの（期待出力も同じ形で
/// 書き出してある）。
fn stadiums_to_php(stadiums: &[Stadium]) -> Value {
    stadiums
        .iter()
        .map(|stadium| json!([stadium.number(), stadium.name()]))
        .collect()
}

#[test]
fn stadium_matches_php() {
    let cases = cases("stadium");
    assert_eq!(cases.len(), 2);

    for (file, case) in cases {
        let actual = stadiums_to_php(&stadium::parse(&page(&case, 0)));
        assert_eq!(actual, case["expected"], "{file}");
    }
}

/// PHP 版の形にする。日付・場番号・レース番号は引数をそのまま返しているだけなので、期待出力から写す。
///
/// 風向の `_source` は、Rust 版はページの番号（`is-wind8` の `8`）、PHP 版はその番号の名前（`南南東`）。
fn preview_to_php(preview: &Preview, case: &Value) -> Value {
    json!({
        "date": case["date"],
        "stadium_number": case["stadium_number"],
        "race_number": case["race_number"],
        "wind_speed_source": preview.wind_speed_source,
        "wind_speed": preview.wind_speed,
        "wind_direction_number_source": preview.wind_direction.map(WindDirection::name),
        "wind_direction_number": preview
            .wind_direction_source
            .as_deref()
            .map(|source| source.parse::<i64>().unwrap()),
        "wave_height_source": preview.wave_height_source,
        "wave_height": preview.wave_height,
        "weather_number_source": preview.weather_source,
        "weather_number": preview.weather.map(Weather::number),
        "air_temperature_source": preview.air_temperature_source,
        "air_temperature": preview.air_temperature,
        "water_temperature_source": preview.water_temperature_source,
        "water_temperature": preview.water_temperature,
        "weather_as_of_source": preview.weather_as_of_source,
        "weather_as_of_race_number": preview.weather_as_of_race_number,
        // PHP 版は、見出しの `9:05現在` から `現在` を外した文字列（時は0で埋めない）
        "weather_as_of_time": preview.weather_as_of_time.map(|_| {
            preview
                .weather_as_of_source
                .as_deref()
                .and_then(|source| source.strip_suffix("現在"))
                .unwrap()
        }),
        "racers": preview
            .racers
            .iter()
            .map(|racer| (racer.entry_number.to_string(), preview_racer_to_php(racer)))
            .collect::<Map<_, _>>(),
    })
}

fn preview_racer_to_php(racer: &PreviewRacer) -> Value {
    json!({
        "entry_number": racer.entry_number,
        "course_number": racer.course_number,
        "start_timing_source": racer.start_timing_source,
        "start_timing": racer.start_timing,
        "weight_source": racer.weight_source,
        "weight": racer.weight,
        "weight_adjustment_source": racer.weight_adjustment_source,
        "weight_adjustment": racer.weight_adjustment,
        "exhibition_time_source": racer.exhibition_time_source,
        "exhibition_time": racer.exhibition_time,
        "tilt_adjustment_source": racer.tilt_adjustment_source,
        "tilt_adjustment": racer.tilt_adjustment,
        "propeller": racer.propeller,
        "parts": racer.parts.as_ref().map(|parts| {
            parts
                .iter()
                .map(|part| {
                    json!({
                        "number_source": part.part_source,
                        "number": part.part.map(Part::number),
                        "quantity": part.quantity,
                    })
                })
                .collect::<Vec<_>>()
        }),
    })
}

#[test]
fn preview_matches_php() {
    let cases = cases("preview");
    assert_eq!(cases.len(), 10);

    for (file, case) in cases {
        let preview = preview::parse(&page(&case, 0));
        assert_eq!(preview_to_php(&preview, &case), case["expected"], "{file}");
    }
}

/// PHP 版の形にする。日付・場番号・レース番号は引数をそのまま返しているだけなので、期待出力から写す。
///
/// 締切予定時刻は、PHP 版がレースの日付と合わせて返すので、期待出力の日付と合わせる。
fn program_to_php(program: &Program, case: &Value) -> Value {
    json!({
        "date": case["date"],
        "stadium_number": case["stadium_number"],
        "race_number": case["race_number"],
        "closed_at": program.closed_at.map(|time| {
            format!("{} {}", case["date"].as_str().unwrap(), time.strftime("%H:%M:%S"))
        }),
        "grade_number_source": program.grade_source,
        "grade_number": program.grade.map(Grade::number),
        "title": program.title,
        "subtitle": program.subtitle,
        "distance_source": program.distance_source,
        "distance": program.distance,
        "is_stabilizer_used_source": program.is_stabilizer_used_source,
        "is_stabilizer_used": program.is_stabilizer_used,
        "is_course_fixed_source": program.is_course_fixed_source,
        "is_course_fixed": program.is_course_fixed,
        "day_number_source": program.day_number_source,
        "day_number": program.day_number,
        "racers": program
            .racers
            .iter()
            .map(|racer| (racer.entry_number.to_string(), program_racer_to_php(racer)))
            .collect::<Map<_, _>>(),
    })
}

fn program_racer_to_php(racer: &ProgramRacer) -> Value {
    json!({
        "entry_number": racer.entry_number,
        "name": racer.name,
        "number": racer.number,
        "rank_number_source": racer.rank_source,
        "rank_number": racer.rank.map(Rank::number),
        "branch_number_source": racer.branch_source,
        "branch_number": racer.branch.map(Prefecture::number),
        "birthplace_number_source": racer.birthplace_source,
        "birthplace_number": racer.birthplace.map(Prefecture::number),
        "age_source": racer.age_source,
        "age": racer.age,
        "weight_source": racer.weight_source,
        "weight": racer.weight,
        "flying_count_source": racer.flying_count_source,
        "flying_count": racer.flying_count,
        "late_count_source": racer.late_count_source,
        "late_count": racer.late_count,
        "average_start_timing": racer.average_start_timing,
        "national_win_rate": racer.national_win_rate,
        "national_top_2_percent": racer.national_top_2_percent,
        "national_top_3_percent": racer.national_top_3_percent,
        "local_win_rate": racer.local_win_rate,
        "local_top_2_percent": racer.local_top_2_percent,
        "local_top_3_percent": racer.local_top_3_percent,
        "motor_number": racer.motor_number,
        "motor_top_2_percent": racer.motor_top_2_percent,
        "motor_top_3_percent": racer.motor_top_3_percent,
        "boat_number": racer.boat_number,
        "boat_top_2_percent": racer.boat_top_2_percent,
        "boat_top_3_percent": racer.boat_top_3_percent,
    })
}

#[test]
fn program_matches_php() {
    let cases = cases("program");
    assert_eq!(cases.len(), 15);

    for (file, case) in cases {
        let race_number = u8::try_from(case["race_number"].as_u64().unwrap()).unwrap();
        let program = program::parse(&page(&case, 0), race_number);
        assert_eq!(program_to_php(&program, &case), case["expected"], "{file}");
    }
}

/// 組番ごとの値を、PHP 版の入れ子の配列（`[1着][2着][3着] => オッズ`）の形にする。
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

/// 5ページを読み、PHP 版の形にまとめる。フィクスチャは PHP 版が取る順（3連単・3連複・2連単と2連複・拡連複・
/// 単勝と複勝）に並んでいる。日付・場番号・レース番号は、期待出力から写す。
fn all_odds_to_php(case: &Value) -> Value {
    let page = |index: usize| page(case, index);
    let pairs = odds::parse_exacta_and_quinella(&page(2));
    let singles = odds::parse_win_and_place(&page(4));
    json!({
        "date": case["date"],
        "stadium_number": case["stadium_number"],
        "race_number": case["race_number"],
        "trifecta": odds_to_php(&odds::parse_trifecta(&page(0))),
        "trio": odds_to_php(&odds::parse_trio(&page(1))),
        "exacta": odds_to_php(&pairs.exacta),
        "quinella": odds_to_php(&pairs.quinella),
        "quinella_place": range_odds_to_php(&odds::parse_quinella_place(&page(3))),
        "win": odds_to_php(&singles.win),
        "place": range_odds_to_php(&singles.place),
    })
}

#[test]
fn odds_matches_php() {
    let cases = cases("odds");
    assert_eq!(cases.len(), 4);

    for (file, case) in cases {
        assert_eq!(all_odds_to_php(&case), case["expected"], "{file}");
    }
}

/// PHP 版の形にする。日付・場番号・レース番号は引数をそのまま返しているだけなので、期待出力から写す。
///
/// 風向の `_source` は、Rust 版はページの番号、PHP 版はその番号の名前（→ `preview_to_php`）。
fn result_to_php(result: &RaceResult, case: &Value) -> Value {
    let payouts = &result.payouts;
    json!({
        "date": case["date"],
        "stadium_number": case["stadium_number"],
        "race_number": case["race_number"],
        "wind_speed_source": result.wind_speed_source,
        "wind_speed": result.wind_speed,
        "wind_direction_number_source": result.wind_direction.map(WindDirection::name),
        "wind_direction_number": result
            .wind_direction_source
            .as_deref()
            .map(|source| source.parse::<i64>().unwrap()),
        "wave_height_source": result.wave_height_source,
        "wave_height": result.wave_height,
        "weather_number_source": result.weather_source,
        "weather_number": result.weather.map(Weather::number),
        "air_temperature_source": result.air_temperature_source,
        "air_temperature": result.air_temperature,
        "water_temperature_source": result.water_temperature_source,
        "water_temperature": result.water_temperature,
        "technique_number_source": result.technique_source,
        "technique_number": result.technique.map(Technique::number),
        "remarks": result.remarks,
        "racers": result
            .racers
            .iter()
            .map(|racer| (racer.entry_number.to_string(), result_racer_to_php(racer)))
            .collect::<Map<_, _>>(),
        "payouts": {
            "trifecta": payouts_to_php(&payouts.trifecta),
            "trio": payouts_to_php(&payouts.trio),
            "exacta": payouts_to_php(&payouts.exacta),
            "quinella": payouts_to_php(&payouts.quinella),
            "quinella_place": payouts_to_php(&payouts.quinella_place),
            "win": payouts_to_php(&payouts.win),
            "place": payouts_to_php(&payouts.place),
        },
        "refunds": result.refunds,
    })
}

fn result_racer_to_php(racer: &ResultRacer) -> Value {
    json!({
        "entry_number": racer.entry_number,
        "course_number": racer.course_number,
        "start_timing_source": racer.start_timing_source,
        "start_timing": racer.start_timing,
        "place_number_source": racer.place_source,
        "place_number": racer.place.map(Place::number),
        "number_source": racer.number_source,
        "number": racer.number,
        "name": racer.name,
    })
}

/// PHP 版は、組番と文言を `combination` と `label` の2つに分けて持つ（どちらか一方だけが入る）。
fn payouts_to_php(payouts: &[Payout]) -> Value {
    payouts
        .iter()
        .map(|payout| {
            let (combination, label) = match &payout.target {
                PayoutTarget::Combination(combination) => (Some(combination), None),
                PayoutTarget::Label(label) => (None, Some(label)),
                target => panic!("unknown payout target: {target:?}"),
            };
            json!({ "combination": combination, "amount": payout.amount, "label": label })
        })
        .collect()
}

#[test]
fn result_matches_php() {
    let cases = cases("result");
    assert_eq!(cases.len(), 14);

    for (file, case) in cases {
        let result = result::parse(&page(&case, 0));
        assert_eq!(result_to_php(&result, &case), case["expected"], "{file}");
    }
}

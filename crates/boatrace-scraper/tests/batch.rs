//! 一括取得。ネットワークへは出ず、URL ごとにフィクスチャを返す。

use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use boatrace_http::{Client, Progress, Transport, TransportError};
use boatrace_scraper::{Error, batch, program};
use boatrace_types::Stadium;
use bytes::Bytes;
use jiff::civil::{Date, date};

const BASE: &str = "https://www.boatrace.jp/owpc/pc/race";
const DATE: Date = date(2026, 8, 1);
const INDEX: &str = "https://www.boatrace.jp/owpc/pc/race/index?hd=20260801";

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn racelist(stadium: u8, race_number: u8) -> String {
    format!("{BASE}/racelist?hd=20260801&jcd={stadium:02}&rno={race_number}")
}

/// URL ごとにフィクスチャを返し、取りに来た URL を覚えておく。知らない URL には、公式サイトと同じく 200 で空の
/// ページを返す。`failing` の URL には送れなかったことを、`statuses` の URL にはその状態を返す。
#[derive(Clone, Default)]
struct Site {
    pages: HashMap<String, String>,
    failing: Vec<String>,
    statuses: HashMap<String, u16>,
    requested: Arc<Mutex<Vec<String>>>,
}

impl Site {
    /// 開催一覧（福岡など14場。戸田は無い）と、福岡 1R の出走表を返すサイト。
    fn new() -> Self {
        let mut pages = HashMap::new();
        pages.insert(INDEX.to_owned(), fixture("stadium.html"));
        pages.insert(racelist(22, 1), fixture("program.html"));
        Self {
            pages,
            ..Self::default()
        }
    }

    fn requested(&self) -> Vec<String> {
        self.requested.lock().unwrap().clone()
    }

    fn client(&self) -> Client<Self> {
        Client::builder()
            .interval(Duration::ZERO)
            .max_retries(0)
            .build_with(self.clone())
    }
}

impl Transport for Site {
    fn send(
        &self,
        request: http::Request<Bytes>,
    ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send {
        let url = request.uri().to_string();
        self.requested.lock().unwrap().push(url.clone());
        let response = if self.failing.contains(&url) {
            Err(TransportError::new(
                "Recv failure: Connection reset by peer",
            ))
        } else {
            let body = self.pages.get(&url).cloned().unwrap_or_default();
            let status = self.statuses.get(&url).copied().unwrap_or(200);
            Ok(http::Response::builder()
                .status(status)
                .body(Bytes::from(body))
                .unwrap())
        };
        async move { response }
    }
}

/// 受け取った知らせを覚えておく。
#[derive(Default)]
struct Recorder(Mutex<Vec<String>>);

impl Progress for Recorder {
    fn start(&self, label: &str, total: usize) {
        self.0
            .lock()
            .unwrap()
            .push(format!("start {label} {total}"));
    }

    fn advance(&self) {
        self.0.lock().unwrap().push("advance".to_owned());
    }

    fn finish(&self, label: &str, total: usize) {
        self.0
            .lock()
            .unwrap()
            .push(format!("finish {label} {total}"));
    }
}

fn targets<T>(items: &[batch::Item<T>]) -> Vec<(Stadium, u8)> {
    items
        .iter()
        .map(|item| (item.stadium, item.race_number))
        .collect()
}

/// 開催していない場は取らない。同じ場・レースは1回だけ、書いた順に取る
#[tokio::test]
async fn fetches_the_given_races_of_the_stadiums_holding_races() {
    let site = Site::new();
    let items = batch::programs(
        &site.client(),
        DATE,
        &[Stadium::福岡, Stadium::戸田, Stadium::福岡],
        &[1, 2, 1],
        &(),
    )
    .await
    .unwrap();

    assert_eq!(targets(&items), [(Stadium::福岡, 1), (Stadium::福岡, 2)]);
    assert_eq!(
        site.requested(),
        [INDEX.to_owned(), racelist(22, 1), racelist(22, 2)]
    );
    assert_eq!(
        items[0].result.as_ref().unwrap(),
        &program::parse(&fixture("program.html"), 1)
    );
}

/// 場もレースも空なら、開催しているすべての場の 1〜12R
#[tokio::test]
async fn empty_targets_mean_every_race_of_every_stadium_holding_races() {
    let site = Site::new();
    let items = batch::programs(&site.client(), DATE, &[], &[], &())
        .await
        .unwrap();

    assert_eq!(items.len(), 14 * 12);
    assert_eq!(targets(&items[..13]).last(), Some(&(Stadium::多摩川, 1)));
    assert_eq!(
        targets(&items)[..2],
        [(Stadium::桐生, 1), (Stadium::桐生, 2)]
    );
    assert_eq!(site.requested().len(), 1 + 14 * 12);
}

/// 1レースが取れなくても止めず、そのレースだけをエラーにする
#[tokio::test]
async fn a_race_that_cannot_be_fetched_does_not_stop_the_others() {
    let mut site = Site::new();
    site.failing.push(racelist(22, 2));
    let items = batch::programs(&site.client(), DATE, &[Stadium::福岡], &[1, 2, 3], &())
        .await
        .unwrap();

    assert_eq!(
        targets(&items),
        [(Stadium::福岡, 1), (Stadium::福岡, 2), (Stadium::福岡, 3)]
    );
    assert!(items[0].result.is_ok());
    assert!(matches!(items[1].result, Err(Error::Http(_))));
    assert!(items[2].result.is_ok());
}

/// 2xx でない応答（ブロック・障害など）を返したレースは、データの無いレースとせずにエラーにする
#[tokio::test]
async fn a_race_responding_with_an_error_status_is_an_error() {
    let mut site = Site::new();
    site.statuses.insert(racelist(22, 2), 503);
    let items = batch::programs(&site.client(), DATE, &[Stadium::福岡], &[1, 2, 3], &())
        .await
        .unwrap();

    assert!(items[0].result.is_ok());
    assert!(matches!(items[1].result, Err(Error::Status(status)) if status == 503));
    assert!(items[2].result.is_ok());
}

/// 開催一覧が 2xx でない応答（ブロック・障害など）なら、開催なしとせずにエラーにする
#[tokio::test]
async fn fails_when_the_index_responds_with_an_error_status() {
    for status in [403, 503] {
        let mut site = Site::new();
        site.statuses.insert(INDEX.to_owned(), status);
        let fetched = batch::programs(&site.client(), DATE, &[], &[], &()).await;

        assert!(matches!(fetched, Err(Error::Status(code)) if code == status));
        assert_eq!(site.requested(), [INDEX.to_owned()]);
    }
}

/// 1〜12 でないレース番号は、取りに行かずにエラーにする
#[tokio::test]
async fn a_race_number_out_of_range_is_an_error_without_a_request() {
    let site = Site::new();
    let items = batch::programs(&site.client(), DATE, &[Stadium::福岡], &[13, 1], &())
        .await
        .unwrap();

    assert!(matches!(items[0].result, Err(Error::InvalidRaceNumber(13))));
    assert!(items[1].result.is_ok());
    assert_eq!(site.requested(), [INDEX.to_owned(), racelist(22, 1)]);
}

/// 開催している場を取れなければ、何も取らずにエラーにする
#[tokio::test]
async fn fails_when_the_stadiums_holding_races_cannot_be_fetched() {
    let mut site = Site::new();
    site.failing.push(INDEX.to_owned());
    let recorder = Recorder::default();
    let fetched = batch::programs(&site.client(), DATE, &[], &[], &recorder).await;

    assert!(matches!(fetched, Err(Error::Http(_))));
    assert_eq!(site.requested(), [INDEX.to_owned()]);
    assert_eq!(*recorder.0.lock().unwrap(), Vec::<String>::new());
}

#[tokio::test]
async fn reports_the_progress() {
    let site = Site::new();
    let recorder = Recorder::default();
    batch::results(
        &site.client(),
        DATE,
        &[Stadium::福岡, Stadium::桐生],
        &[1],
        &recorder,
    )
    .await
    .unwrap();

    assert_eq!(
        *recorder.0.lock().unwrap(),
        ["start 結果 2", "advance", "advance", "finish 結果 2"]
    );
}

#[tokio::test]
async fn each_kind_uses_its_own_label_and_pages() {
    let site = Site::new();
    let recorder = Recorder::default();
    let client = site.client();
    let targets = [Stadium::福岡];
    batch::previews(&client, DATE, &targets, &[1], &recorder)
        .await
        .unwrap();
    batch::odds(&client, DATE, &targets, &[1], &recorder)
        .await
        .unwrap();

    let labels: Vec<String> = recorder
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|event| event.starts_with("start"))
        .cloned()
        .collect();
    assert_eq!(labels, ["start 直前情報 1", "start オッズ 1"]);
    // 直前情報は1ページ、オッズは5ページ
    assert_eq!(site.requested().len(), (1 + 1) + (1 + 5));
}

/// 一括取得の future は `Send` で、`tokio::spawn` に渡せる
#[test]
fn batch_futures_can_be_spawned() {
    fn assert_send<F: Future + Send>(_: F) {}
    let client = Site::new().client();
    assert_send(batch::programs(&client, DATE, &[], &[], &()));
    assert_send(batch::previews(&client, DATE, &[], &[], &()));
    assert_send(batch::odds(&client, DATE, &[], &[], &()));
    assert_send(batch::results(&client, DATE, &[], &[], &()));
}

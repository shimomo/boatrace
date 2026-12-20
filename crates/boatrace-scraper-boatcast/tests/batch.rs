//! 一括取得。ネットワークへは出ない。

use std::future::Future;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use boatrace_http::{Client, Progress, Transport, TransportError};
use boatrace_scraper_boatcast::{Error, batch};
use boatrace_types::Stadium;
use bytes::Bytes;
use jiff::civil::{Date, date};

const DATE: Date = date(2026, 8, 1);
const HOLDING: &str = "https://race.boatcast.jp/api_txt/getHoldingList2_20260801.json";

fn oriten(stadium: u8, race_number: u8) -> String {
    format!(
        "https://race.boatcast.jp/txt/{stadium:02}/bc_oriten_20260801_{stadium:02}_{race_number:02}.txt"
    )
}

/// 開催一覧（福岡など14場。戸田は無い）を返し、それ以外のファイルには 403 を返す。`failing` の URL には
/// 送れなかったことを、`statuses` の URL にはその状態を返す。
#[derive(Clone, Default)]
struct Site {
    failing: Vec<String>,
    statuses: std::collections::HashMap<String, u16>,
    requested: Arc<Mutex<Vec<String>>>,
}

impl Site {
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
        } else if let Some(&status) = self.statuses.get(&url) {
            Ok(http::Response::builder()
                .status(status)
                .body(Bytes::new())
                .unwrap())
        } else if url == HOLDING {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/holding.json");
            Ok(http::Response::builder()
                .status(200)
                .body(Bytes::from(std::fs::read(path).unwrap()))
                .unwrap())
        } else {
            Ok(http::Response::builder()
                .status(403)
                .body(Bytes::new())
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

/// 開催していない場は取らない。同じ場・レースは1回だけ、書いた順に取る
#[tokio::test]
async fn fetches_the_given_races_of_the_stadiums_holding_races() {
    let site = Site::default();
    let recorder = Recorder::default();
    let items = batch::times(
        &site.client(),
        DATE,
        &[Stadium::福岡, Stadium::戸田, Stadium::福岡],
        &[2, 1, 2],
        &recorder,
    )
    .await
    .unwrap();

    let targets: Vec<(Stadium, u8)> = items
        .iter()
        .map(|item| (item.stadium, item.race_number))
        .collect();
    assert_eq!(targets, [(Stadium::福岡, 2), (Stadium::福岡, 1)]);
    assert_eq!(
        site.requested(),
        [HOLDING.to_owned(), oriten(22, 2), oriten(22, 1)]
    );
    assert_eq!(
        *recorder.0.lock().unwrap(),
        [
            "start オリジナル展示データ 2",
            "advance",
            "advance",
            "finish オリジナル展示データ 2"
        ]
    );
}

#[tokio::test]
async fn empty_targets_mean_every_race_of_every_stadium_holding_races() {
    let site = Site::default();
    let items = batch::times(&site.client(), DATE, &[], &[], &())
        .await
        .unwrap();
    assert_eq!(items.len(), 14 * 12);
    assert_eq!((items[0].stadium, items[0].race_number), (Stadium::桐生, 1));
}

/// 1レースが取れなくても止めず、そのレースだけをエラーにする
#[tokio::test]
async fn a_race_that_cannot_be_fetched_does_not_stop_the_others() {
    let site = Site {
        failing: vec![oriten(22, 1)],
        ..Site::default()
    };
    let items = batch::times(&site.client(), DATE, &[Stadium::福岡], &[1, 2], &())
        .await
        .unwrap();
    assert!(matches!(items[0].result, Err(Error::Http(_))));
    assert!(items[1].result.is_ok());
}

#[tokio::test]
async fn fails_when_the_holding_list_cannot_be_fetched() {
    let site = Site {
        failing: vec![HOLDING.to_owned()],
        ..Site::default()
    };
    assert!(matches!(
        batch::times(&site.client(), DATE, &[], &[], &()).await,
        Err(Error::Http(_))
    ));
}

/// 票数とオッズは、確定が無ければ発売中も取る。`_on_sale` は発売中だけを取る
#[tokio::test]
async fn votes_and_odds_fetch_three_files_per_race() {
    let site = Site::default();
    let recorder = Recorder::default();
    let client = site.client();
    let targets = [Stadium::福岡];
    batch::votes(&client, DATE, &targets, &[1], &recorder)
        .await
        .unwrap();
    batch::votes_on_sale(&client, DATE, &targets, &[1], &recorder)
        .await
        .unwrap();
    batch::odds(&client, DATE, &targets, &[1], &recorder)
        .await
        .unwrap();
    batch::odds_on_sale(&client, DATE, &targets, &[1], &recorder)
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
    assert_eq!(
        labels,
        [
            "start 発売票数 1",
            "start 発売票数 1",
            "start オッズ 1",
            "start オッズ 1"
        ]
    );
    // 確定も発売中も 403 なので、確定から取ると6回、発売中だけなら3回（それぞれ開催一覧に1回）
    assert_eq!(
        site.requested().len(),
        (1 + 6) + (1 + 3) + (1 + 6) + (1 + 3)
    );
}

#[test]
fn batch_futures_can_be_spawned() {
    fn assert_send<F: Future + Send>(_: F) {}
    let client = Site::default().client();
    assert_send(batch::times(&client, DATE, &[], &[], &()));
    assert_send(batch::votes(&client, DATE, &[], &[], &()));
    assert_send(batch::votes_on_sale(&client, DATE, &[], &[], &()));
    assert_send(batch::odds(&client, DATE, &[], &[], &()));
    assert_send(batch::odds_on_sale(&client, DATE, &[], &[], &()));
}

/// 開催一覧が 403・404 以外で 200 でない応答（障害など）なら、開催なしとせずにエラーにする
#[tokio::test]
async fn fails_when_the_holding_list_responds_with_an_error_status() {
    let mut site = Site::default();
    site.statuses.insert(HOLDING.to_owned(), 503);
    let fetched = batch::times(&site.client(), DATE, &[], &[], &()).await;

    assert!(matches!(fetched, Err(Error::Status(status)) if status == 503));
    assert_eq!(site.requested(), [HOLDING.to_owned()]);
}

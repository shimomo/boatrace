//! ページの取得。URL を組んで取り、`parse` に渡すこと。ネットワークへは出ず、URL ごとにフィクスチャを返す。

use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use boatrace_http::{Client, Transport, TransportError};
use boatrace_scraper::{Error, odds, preview, program, result, stadium};
use boatrace_types::Stadium;
use bytes::Bytes;
use jiff::civil::{Date, date};

const BASE: &str = "https://www.boatrace.jp/owpc/pc/race";
const DATE: Date = date(2026, 8, 1);

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

/// URL ごとにフィクスチャを返し、取りに来た URL を覚えておく。知らない URL には、公式サイトと同じく 200 で空の
/// ページを返す。`status` があれば、どの URL にもその状態を返す。
#[derive(Clone, Default)]
struct Site {
    pages: HashMap<String, String>,
    status: Option<u16>,
    requested: Arc<Mutex<Vec<String>>>,
}

impl Site {
    fn new(pages: &[(&str, &str)]) -> Self {
        Self {
            pages: pages
                .iter()
                .map(|(url, name)| ((*url).to_owned(), fixture(name)))
                .collect(),
            ..Self::default()
        }
    }

    fn requested(&self) -> Vec<String> {
        self.requested.lock().unwrap().clone()
    }

    /// 間隔をあけないクライアント。
    fn client(&self) -> Client<Self> {
        Client::builder()
            .interval(Duration::ZERO)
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
        let body = self.pages.get(&url).cloned().unwrap_or_default();
        let status = self.status.unwrap_or(200);
        async move {
            Ok(http::Response::builder()
                .status(status)
                .body(Bytes::from(body))
                .unwrap())
        }
    }
}

#[tokio::test]
async fn stadium_fetches_the_index_of_the_day() {
    let site = Site::new(&[(&format!("{BASE}/index?hd=20260801"), "stadium.html")]);
    let stadiums = stadium::fetch(&site.client(), DATE).await.unwrap();
    assert_eq!(stadiums, stadium::parse(&fixture("stadium.html")));
    assert_eq!(site.requested().len(), 1);
}

#[tokio::test]
async fn program_fetches_the_race_list() {
    let url = format!("{BASE}/racelist?hd=20260801&jcd=22&rno=1");
    let site = Site::new(&[(&url, "program.html")]);
    let program = program::fetch(&site.client(), DATE, Stadium::福岡, 1)
        .await
        .unwrap();
    assert_eq!(program, program::parse(&fixture("program.html"), 1));
    assert_eq!(site.requested(), [url]);
}

#[tokio::test]
async fn preview_fetches_the_before_info() {
    let url = format!("{BASE}/beforeinfo?hd=20260801&jcd=22&rno=1");
    let site = Site::new(&[(&url, "preview.html")]);
    let preview = preview::fetch(&site.client(), DATE, Stadium::福岡, 1)
        .await
        .unwrap();
    assert_eq!(preview, preview::parse(&fixture("preview.html")));
    assert_eq!(site.requested(), [url]);
}

#[tokio::test]
async fn result_fetches_the_race_result() {
    let url = format!("{BASE}/raceresult?hd=20260801&jcd=22&rno=1");
    let site = Site::new(&[(&url, "result.html")]);
    let result = result::fetch(&site.client(), DATE, Stadium::福岡, 1)
        .await
        .unwrap();
    assert_eq!(result, result::parse(&fixture("result.html")));
    assert_eq!(site.requested(), [url]);
}

/// オッズは5ページを、PHP 版と同じ順に取る
#[tokio::test]
async fn odds_fetches_the_five_pages_in_order() {
    let pages = ["odds3t", "odds3f", "odds2tf", "oddsk", "oddstf"];
    let urls: Vec<String> = pages
        .iter()
        .map(|page| format!("{BASE}/{page}?hd=20260801&jcd=22&rno=1"))
        .collect();
    let fixtures: Vec<String> = pages.iter().map(|page| format!("{page}.html")).collect();
    let site = Site::new(
        &urls
            .iter()
            .zip(&fixtures)
            .map(|(url, name)| (url.as_str(), name.as_str()))
            .collect::<Vec<_>>(),
    );

    let odds = odds::fetch(&site.client(), DATE, Stadium::福岡, 1)
        .await
        .unwrap();
    assert_eq!(site.requested(), urls);
    assert_eq!(odds.trifecta, odds::parse_trifecta(&fixture("odds3t.html")));
    assert_eq!(odds.trio, odds::parse_trio(&fixture("odds3f.html")));
    let pairs = odds::parse_exacta_and_quinella(&fixture("odds2tf.html"));
    assert_eq!((odds.exacta, odds.quinella), (pairs.exacta, pairs.quinella));
    assert_eq!(
        odds.quinella_place,
        odds::parse_quinella_place(&fixture("oddsk.html"))
    );
    let singles = odds::parse_win_and_place(&fixture("oddstf.html"));
    assert_eq!((odds.win, odds.place), (singles.win, singles.place));
}

/// 場番号は2桁にそろえる
#[tokio::test]
async fn the_stadium_number_is_padded_to_two_digits() {
    let site = Site::default();
    program::fetch(&site.client(), date(2026, 8, 7), Stadium::戸田, 12)
        .await
        .unwrap();
    assert_eq!(
        site.requested(),
        [format!("{BASE}/racelist?hd=20260807&jcd=02&rno=12")]
    );
}

/// データの無いページ（200 で中身が空）は、値を `None` で埋めて返す
#[tokio::test]
async fn a_page_without_data_is_read_with_none() {
    let site = Site::default();
    let preview = preview::fetch(&site.client(), DATE, Stadium::福岡, 1)
        .await
        .unwrap();
    assert_eq!(preview, preview::parse(""));
    assert!(preview.racers.iter().all(|racer| racer.weight.is_none()));
}

/// 2xx でない応答（ブロック・障害など）は、データの無いページとして読まずにエラーにする。公式サイトはデータが
/// 無いときも 200 を返すので、2xx でなければページを取れていない（PHP 版は状態を見ずに読む）
#[tokio::test]
async fn a_response_other_than_success_is_an_error() {
    for status in [403, 404, 429, 500, 503] {
        let site = Site {
            status: Some(status),
            ..Site::default()
        };
        let client = Client::builder()
            .interval(Duration::ZERO)
            .max_retries(0)
            .build_with(site.clone());
        let is_status = |error: Error| matches!(error, Error::Status(code) if code == status);
        assert!(is_status(stadium::fetch(&client, DATE).await.unwrap_err()));
        assert!(is_status(
            program::fetch(&client, DATE, Stadium::福岡, 1)
                .await
                .unwrap_err()
        ));
        assert!(is_status(
            preview::fetch(&client, DATE, Stadium::福岡, 1)
                .await
                .unwrap_err()
        ));
        assert!(is_status(
            result::fetch(&client, DATE, Stadium::福岡, 1)
                .await
                .unwrap_err()
        ));
        // オッズは最初のページで止まる
        assert!(is_status(
            odds::fetch(&client, DATE, Stadium::福岡, 1)
                .await
                .unwrap_err()
        ));
        assert_eq!(site.requested().len(), 5);
    }
}

#[tokio::test]
async fn a_race_number_out_of_range_fails_without_a_request() {
    let site = Site::default();
    let client = site.client();
    for race_number in [0, 13] {
        assert!(matches!(
            program::fetch(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(number)) if number == race_number
        ));
        assert!(matches!(
            preview::fetch(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(_))
        ));
        assert!(matches!(
            odds::fetch(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(_))
        ));
        assert!(matches!(
            result::fetch(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(_))
        ));
    }
    assert_eq!(site.requested(), Vec::<String>::new());
}

/// HTML の木（`scraper::Html`）は `Send` ではない。取得の future が `Send` で、`tokio::spawn` に渡せること
#[test]
fn fetch_futures_can_be_spawned() {
    fn assert_send<F: Future + Send>(_: F) {}
    let client = Site::default().client();
    assert_send(stadium::fetch(&client, DATE));
    assert_send(program::fetch(&client, DATE, Stadium::福岡, 1));
    assert_send(preview::fetch(&client, DATE, Stadium::福岡, 1));
    assert_send(odds::fetch(&client, DATE, Stadium::福岡, 1));
    assert_send(result::fetch(&client, DATE, Stadium::福岡, 1));
}

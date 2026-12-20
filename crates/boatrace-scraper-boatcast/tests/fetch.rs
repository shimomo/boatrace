//! 取得の入口。ネットワークへは出ない。

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use boatrace_http::{Client, Transport, TransportError};
use boatrace_scraper_boatcast::{Error, odds, stadium, time, vote};
use boatrace_types::Stadium;
use bytes::Bytes;
use jiff::civil::{Date, date};

const DATE: Date = date(2026, 8, 1);

/// どの URL にも 403 を返し、取りに来た URL を覚えておく。
#[derive(Clone, Default)]
struct Forbidden {
    requested: Arc<Mutex<Vec<String>>>,
}

impl Transport for Forbidden {
    fn send(
        &self,
        request: http::Request<Bytes>,
    ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send {
        self.requested
            .lock()
            .unwrap()
            .push(request.uri().to_string());
        async {
            Ok(http::Response::builder()
                .status(403)
                .body(Bytes::new())
                .unwrap())
        }
    }
}

fn client(transport: &Forbidden) -> Client<Forbidden> {
    Client::builder()
        .interval(Duration::ZERO)
        .build_with(transport.clone())
}

#[tokio::test]
async fn a_race_number_out_of_range_fails_without_a_request() {
    let transport = Forbidden::default();
    let client = client(&transport);
    for race_number in [0, 13] {
        assert!(matches!(
            time::fetch(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(number)) if number == race_number
        ));
        assert!(matches!(
            vote::fetch(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(_))
        ));
        assert!(matches!(
            vote::fetch_on_sale(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(_))
        ));
        assert!(matches!(
            odds::fetch(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(_))
        ));
        assert!(matches!(
            odds::fetch_on_sale(&client, DATE, Stadium::福岡, race_number).await,
            Err(Error::InvalidRaceNumber(_))
        ));
    }
    assert_eq!(*transport.requested.lock().unwrap(), Vec::<String>::new());
}

/// 場番号とレース番号は2桁にそろえる（`_22_1.txt` は 403 になる）
#[tokio::test]
async fn numbers_in_file_names_are_padded_to_two_digits() {
    let transport = Forbidden::default();
    time::fetch(&client(&transport), date(2026, 8, 5), Stadium::桐生, 1)
        .await
        .unwrap();
    assert_eq!(
        *transport.requested.lock().unwrap(),
        ["https://race.boatcast.jp/txt/01/bc_oriten_20260805_01_01.txt"]
    );
}

/// どの URL にも `0` の状態を返し、取りに来た URL を覚えておく。
#[derive(Clone)]
struct Responding(u16, Arc<Mutex<Vec<String>>>);

impl Transport for Responding {
    fn send(
        &self,
        request: http::Request<Bytes>,
    ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send {
        self.1.lock().unwrap().push(request.uri().to_string());
        let status = self.0;
        async move {
            Ok(http::Response::builder()
                .status(status)
                .body(Bytes::from_static(b"data=\n1\n"))
                .unwrap())
        }
    }
}

fn responding(status: u16) -> (Client<Responding>, Arc<Mutex<Vec<String>>>) {
    let requested = Arc::default();
    let client = Client::builder()
        .interval(Duration::ZERO)
        .max_retries(0)
        .build_with(Responding(status, Arc::clone(&requested)));
    (client, requested)
}

/// 404 も 403 と同じく、ファイルが無いとして読む
#[tokio::test]
async fn not_found_is_read_as_no_file() {
    let (client, requested) = responding(404);
    assert_eq!(stadium::fetch(&client, DATE).await.unwrap(), []);
    let times = time::fetch(&client, DATE, Stadium::福岡, 1).await.unwrap();
    assert_eq!(times, time::parse(""));
    let votes = vote::fetch(&client, DATE, Stadium::福岡, 1).await.unwrap();
    assert!(
        votes
            .sources
            .iter()
            .all(|source| source.reason() == Some(boatrace_types::Absence::未公開))
    );
    let odds = odds::fetch_on_sale(&client, DATE, Stadium::福岡, 1)
        .await
        .unwrap();
    assert!(odds.sources.iter().all(|source| source.reason().is_some()));
    // 開催一覧・オリジナル展示・票数（確定と発売中を3つずつ）・発売中のオッズ（3つ）
    assert_eq!(requested.lock().unwrap().len(), 1 + 1 + 6 + 3);
}

/// 403・404 以外で 200 でない応答（障害など）は、ファイルが無いとせずにエラーにする（PHP 版は無いとして読む）
#[tokio::test]
async fn a_response_other_than_ok_or_missing_is_an_error() {
    for status in [429, 500, 503] {
        let (client, requested) = responding(status);
        let is_status = |error: Error| matches!(error, Error::Status(code) if code == status);
        assert!(is_status(stadium::fetch(&client, DATE).await.unwrap_err()));
        assert!(is_status(
            time::fetch(&client, DATE, Stadium::福岡, 1)
                .await
                .unwrap_err()
        ));
        // 確定のファイルで止まり、発売中を取りに行かない
        assert!(is_status(
            vote::fetch(&client, DATE, Stadium::福岡, 1)
                .await
                .unwrap_err()
        ));
        assert!(is_status(
            odds::fetch_on_sale(&client, DATE, Stadium::福岡, 1)
                .await
                .unwrap_err()
        ));
        assert_eq!(requested.lock().unwrap().len(), 4);
    }
}

/// 取得の future は `Send` で、`tokio::spawn` に渡せる
#[test]
fn fetch_futures_can_be_spawned() {
    fn assert_send<F: Future + Send>(_: F) {}
    let client = client(&Forbidden::default());
    assert_send(stadium::fetch(&client, DATE));
    assert_send(time::fetch(&client, DATE, Stadium::福岡, 1));
    assert_send(vote::fetch(&client, DATE, Stadium::福岡, 1));
    assert_send(vote::fetch_on_sale(&client, DATE, Stadium::福岡, 1));
    assert_send(odds::fetch(&client, DATE, Stadium::福岡, 1));
    assert_send(odds::fetch_on_sale(&client, DATE, Stadium::福岡, 1));
}

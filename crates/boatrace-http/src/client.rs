//! 取得の入口。ヘッダを付け、間隔をあけ、失敗すれば取り直し、観測の口へ渡す。

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderName, Method, Uri};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::Offset;

use crate::server_timing::{self, ServerTiming};
use crate::throttler::Throttler;
use crate::transport::{ReqwestTransport, Transport, TransportError};
use crate::{browser, retry};

/// 公式サイトとボートキャストを取得するクライアント。
///
/// 複製（`clone`）しても間隔をあける仕組み（Throttler）は共有される。**1つのプロセスでは1つのクライアントを
/// 使い回すこと**（作り直すと間隔が共有されない）。複数のタスクから同時に `get` しても、リクエストは1つずつ、
/// 前のリクエストが（取り直しも含めて）終わってから、間隔をあけて送られる。一括取得が速くならないのはこのためで、
/// 並行に投げて迂回してはいけない。
pub struct Client<T = ReqwestTransport> {
    inner: Arc<Inner<T>>,
}

struct Inner<T> {
    transport: T,
    throttler: Throttler,
    max_retries: u32,
    observer: Option<Box<dyn Observer>>,
    date: Option<Date>,
}

impl<T> Clone for Client<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl Client {
    /// 既定の設定で作る（間隔は平均1秒、取り直しは3回まで、観測しない）。
    ///
    /// # Errors
    ///
    /// reqwest のクライアントを作れなければエラーを返す。
    pub fn new() -> Result<Self, Error> {
        ClientBuilder::new().build()
    }

    /// 設定を変えて作る（間隔・取り直しの回数・観測の口など）。
    pub fn builder() -> ClientBuilder {
        ClientBuilder::new()
    }
}

impl<T: Transport> Client<T> {
    /// `url` を GET する。応答が来れば、状態が何であれ（404 や取り直した後の 503 でも）`Ok` を返す。データの無い
    /// ページの扱いはサイトごとに違うので、スクレイパの側で見る。
    ///
    /// 間隔をあけてから送り、取り直しと観測の口の呼び出しまで終えてから、次のリクエストに順番を渡す。複数のタスクから
    /// 同時に呼んでも、送っている最中のリクエストが重なることは無い。
    ///
    /// # Errors
    ///
    /// `url` が http か https の絶対 URL でないか、取り直しても送れなかったときにエラーを返す。
    pub async fn get(&self, url: &str) -> Result<http::Response<Bytes>, Error> {
        let inner = &*self.inner;
        // 送れない URL で待たないよう、間隔をあける前に確かめる
        let url = parse_url(url)?;
        // 順番は、取り直しと観測の口の呼び出しが終わるまで持つ
        let _turn = inner.throttler.turn().await;

        let headers = browser::headers(inner.date.unwrap_or_else(today));
        let mut retry_count = 0;
        let response = loop {
            let mut request = http::Request::new(Bytes::new());
            *request.method_mut() = Method::GET;
            *request.uri_mut() = url.clone();
            *request.headers_mut() = headers.clone();

            let result = inner.transport.send(request).await;
            let retryable = match &result {
                Ok(response) => retry::is_retryable(response.status()),
                Err(error) => error.is_retryable(),
            };
            if !retryable || retry_count >= inner.max_retries {
                break result.map_err(Error::Transport)?;
            }
            let headers = result.as_ref().ok().map(http::Response::headers);
            // `Retry-After` が上限を超えたら取り直さない（順番を持ったまま長く待つと、ほかのリクエストが止まる）
            let Some(delay) = retry::delay(retry_count, headers, Timestamp::now()) else {
                break result.map_err(Error::Transport)?;
            };
            tokio::time::sleep(delay).await;
            retry_count += 1;
        };

        if let Some(observer) = &inner.observer {
            let server_timing = server_timing::parse(
                response
                    .headers()
                    .get_all(SERVER_TIMING)
                    .iter()
                    .filter_map(|value| value.to_str().ok()),
            );
            observer.observe(&Observation {
                method: &Method::GET,
                url: &url,
                response: &response,
                server_timing: &server_timing,
            });
        }
        Ok(response)
    }
}

/// http か https の絶対 URL として読む。
fn parse_url(url: &str) -> Result<Uri, Error> {
    let invalid = || Error::InvalidUrl(url.to_owned());
    let uri: Uri = url.parse().map_err(|_| invalid())?;
    let scheme_ok = uri.scheme_str().is_some_and(|scheme| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    });
    if !scheme_ok || uri.host().is_none_or(str::is_empty) {
        return Err(invalid());
    }
    Ok(uri)
}

/// 今日の日付（UTC）。
fn today() -> Date {
    Offset::UTC.to_datetime(Timestamp::now()).date()
}

/// `Server-Timing` ヘッダ（http の crate に定数が無い）。
const SERVER_TIMING: HeaderName = HeaderName::from_static("server-timing");

/// [`Client`] の設定。
#[derive(Default)]
#[must_use]
pub struct ClientBuilder {
    interval: Option<Duration>,
    jitter: Option<bool>,
    max_retries: Option<u32>,
    observer: Option<Box<dyn Observer>>,
    date: Option<Date>,
}

impl ClientBuilder {
    /// 既定の設定から始める（[`Client::builder`] と同じ）。
    pub fn new() -> Self {
        Self::default()
    }

    /// リクエストの間隔の平均（既定は1秒）。0.5〜1.5 倍のゆらぎが付くので、下限ではない。
    pub fn interval(mut self, interval: Duration) -> Self {
        self.interval = Some(interval);
        self
    }

    /// 間隔にゆらぎを付けるか（既定は付ける）。
    pub fn jitter(mut self, jitter: bool) -> Self {
        self.jitter = Some(jitter);
        self
    }

    /// 取り直す回数の上限（既定は3回）。0 なら取り直さない。
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }

    /// 応答ごとに呼ぶ観測の口（既定は無し）。
    pub fn observer(mut self, observer: impl Observer + 'static) -> Self {
        self.observer = Some(Box::new(observer));
        self
    }

    /// User-Agent で名乗る Chrome のメジャーを決める日付。既定はリクエストを送る日（UTC）。テスト用。
    pub fn date(mut self, date: Date) -> Self {
        self.date = Some(date);
        self
    }

    /// reqwest で送るクライアントを作る。
    ///
    /// # Errors
    ///
    /// reqwest のクライアントを作れなければエラーを返す。
    pub fn build(self) -> Result<Client, Error> {
        Ok(self.build_with(ReqwestTransport::new().map_err(Error::Transport)?))
    }

    /// `transport` で送るクライアントを作る。テストでフィクスチャを返す実装を差すのに使う。
    pub fn build_with<T: Transport>(self, transport: T) -> Client<T> {
        Client {
            inner: Arc::new(Inner {
                transport,
                throttler: Throttler::new(
                    self.interval.unwrap_or(Duration::from_secs(1)),
                    self.jitter.unwrap_or(true),
                ),
                max_retries: self.max_retries.unwrap_or(3),
                observer: self.observer,
                date: self.date,
            }),
        }
    }
}

/// 応答を観測する口。
///
/// 取り直した後の最後の応答ごとに1回呼ばれる。公式サイトが待たせたかどうかは `Server-Timing` の `edge` の
/// `dur` に出る（→ [`crate::server_timing`]）。**閾値も通知先もライブラリは持たない**ので、何ミリ秒から異常と
/// するかは実装の側で決める。⚠️ `observe` は panic しないこと（収集が止まる）。
pub trait Observer: Send + Sync {
    /// 1回の取得の結果を受け取る。
    fn observe(&self, observation: &Observation<'_>);
}

impl<F: Fn(&Observation<'_>) + Send + Sync> Observer for F {
    fn observe(&self, observation: &Observation<'_>) {
        self(observation);
    }
}

/// 観測の口へ渡す、1回の取得の結果。
#[derive(Debug)]
#[non_exhaustive]
pub struct Observation<'a> {
    /// リクエストの方法（いまは `GET` だけ）
    pub method: &'a Method,
    /// リクエストの URL
    pub url: &'a Uri,
    /// 応答。HTTP のバージョンも入る（公式サイトが HTTP/1.1 に落ちていないかを見られる）
    pub response: &'a http::Response<Bytes>,
    /// `Server-Timing` を解析したもの。ヘッダが無ければ空（今のボートキャストなど）
    pub server_timing: &'a [ServerTiming],
}

/// 取得の失敗。
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// http か https の絶対 URL でない（渡した URL）
    InvalidUrl(String),
    /// 送れなかった（取り直しても送れなかったときと、reqwest のクライアントを作れなかったとき）
    Transport(TransportError),
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidUrl(url) => {
                write!(formatter, "not an absolute http or https url: {url}")
            }
            Self::Transport(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidUrl(_) => None,
            // 文言は Display で出しているので、原因は1つ先から渡す（同じ文言が2回出ないように）
            Self::Transport(error) => error.source(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::future::Future;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use bytes::Bytes;
    use http::{Method, StatusCode, Version};
    use jiff::civil::date;
    use tokio::time::Instant;

    use super::{Client, Error, Observation};
    use crate::server_timing::ServerTiming;
    use crate::transport::{Transport, TransportError};

    const URL: &str = "https://www.boatrace.jp/owpc/pc/race/index";

    /// 送った結果
    type Sent = Result<http::Response<Bytes>, TransportError>;

    /// 受け取ったリクエストと、受け取った時刻
    type Received = (http::Request<Bytes>, Instant);

    /// 用意した応答を順に返し、受け取ったリクエストを覚えておく。
    #[derive(Clone, Default)]
    struct MockTransport {
        responses: Arc<Mutex<VecDeque<Sent>>>,
        requests: Arc<Mutex<Vec<Received>>>,
    }

    impl MockTransport {
        fn new(responses: impl IntoIterator<Item = Sent>) -> Self {
            Self {
                responses: Arc::new(Mutex::new(responses.into_iter().collect())),
                ..Self::default()
            }
        }

        fn requests(&self) -> Vec<Received> {
            std::mem::take(&mut *self.requests.lock().unwrap())
        }
    }

    impl Transport for MockTransport {
        fn send(
            &self,
            request: http::Request<Bytes>,
        ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send {
            self.requests
                .lock()
                .unwrap()
                .push((request, Instant::now()));
            let response = self
                .responses
                .lock()
                .unwrap()
                .pop_front()
                .expect("no more responses");
            async move { response }
        }
    }

    fn response(status: u16, body: &'static str) -> Sent {
        Ok(http::Response::builder()
            .status(status)
            .body(Bytes::from_static(body.as_bytes()))
            .unwrap())
    }

    fn reset() -> Sent {
        Err(TransportError::new(
            "Recv failure: Connection reset by peer",
        ))
    }

    /// 間隔のゆらぎを付けないクライアント。時刻はテストの中で止めてあるので、待っても時間はかからない。
    fn client(transport: &MockTransport) -> Client<MockTransport> {
        Client::builder()
            .jitter(false)
            .date(date(2027, 8, 7))
            .build_with(transport.clone())
    }

    #[tokio::test(start_paused = true)]
    async fn gets_the_url_with_the_browser_headers() {
        let transport = MockTransport::new([response(200, "<html></html>")]);
        let response = client(&transport).get(URL).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.body(), "<html></html>");

        let requests = transport.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0].0;
        assert_eq!(request.method(), Method::GET);
        assert_eq!(request.uri(), URL);
        assert!(
            request.headers()["user-agent"]
                .to_str()
                .unwrap()
                .contains("Chrome/166.0.0.0")
        );
        assert_eq!(
            request.headers()["accept-language"],
            "ja,en-US;q=0.9,en;q=0.8"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn returns_a_response_of_any_status_that_is_not_retried() {
        let transport = MockTransport::new([response(404, "not found")]);
        let response = client(&transport).get(URL).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(transport.requests().len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn waits_between_requests_across_clones() {
        let transport = MockTransport::new([response(200, ""), response(200, "")]);
        let client = client(&transport);
        client.get(URL).await.unwrap();
        client.clone().get(URL).await.unwrap();

        let requests = transport.requests();
        assert_eq!(requests[1].1 - requests[0].1, Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn an_invalid_url_fails_without_waiting() {
        let transport = MockTransport::new([response(200, "")]);
        let client = client(&transport);
        client.get(URL).await.unwrap();
        let start = Instant::now();
        assert!(matches!(
            client.get("not a url").await,
            Err(Error::InvalidUrl(_))
        ));
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn retries_a_reset_connection_and_a_retryable_status_with_backoff() {
        let transport = MockTransport::new([reset(), response(503, ""), response(200, "ok")]);
        let response = client(&transport).get(URL).await.unwrap();
        assert_eq!(response.body(), "ok");

        let requests = transport.requests();
        assert_eq!(requests.len(), 3);
        let first = requests[1].1 - requests[0].1;
        let second = requests[2].1 - requests[1].1;
        assert!(
            (Duration::from_millis(900)..=Duration::from_millis(1100)).contains(&first),
            "{first:?}"
        );
        assert!(
            (Duration::from_millis(1800)..=Duration::from_millis(2200)).contains(&second),
            "{second:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn waits_as_long_as_retry_after_says() {
        let transport = MockTransport::new([
            Ok(http::Response::builder()
                .status(429)
                .header("retry-after", "7")
                .body(Bytes::new())
                .unwrap()),
            response(200, ""),
        ]);
        client(&transport).get(URL).await.unwrap();

        let requests = transport.requests();
        assert_eq!(requests[1].1 - requests[0].1, Duration::from_secs(7));
    }

    /// 取り直しても状態が変わらなければ、最後の応答を返す
    #[tokio::test(start_paused = true)]
    async fn returns_the_last_response_after_three_retries() {
        let transport = MockTransport::new((0..4).map(|_| response(503, "busy")));
        let response = client(&transport).get(URL).await.unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(transport.requests().len(), 4);
    }

    #[tokio::test(start_paused = true)]
    async fn fails_when_the_connection_keeps_being_reset() {
        let transport = MockTransport::new((0..4).map(|_| reset()));
        assert!(matches!(
            client(&transport).get(URL).await,
            Err(Error::Transport(_))
        ));
        assert_eq!(transport.requests().len(), 4);
    }

    #[tokio::test(start_paused = true)]
    async fn does_not_retry_when_told_not_to() {
        let transport = MockTransport::new([reset()]);
        let client = Client::builder()
            .max_retries(0)
            .build_with(transport.clone());
        assert!(matches!(client.get(URL).await, Err(Error::Transport(_))));
        assert_eq!(transport.requests().len(), 1);
    }

    /// 観測の口には、取り直した後の最後の応答だけが、解析した `Server-Timing` と一緒に渡る
    #[tokio::test(start_paused = true)]
    async fn the_observer_sees_the_final_response_with_its_server_timing() {
        let transport = MockTransport::new([
            response(503, ""),
            Ok(http::Response::builder()
                .status(200)
                .version(Version::HTTP_2)
                .header("server-timing", "cdn-cache; desc=MISS")
                .header("server-timing", "edge; dur=8012")
                .body(Bytes::new())
                .unwrap()),
        ]);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let observer = {
            let seen = Arc::clone(&seen);
            move |observation: &Observation<'_>| {
                seen.lock().unwrap().push((
                    observation.method.clone(),
                    observation.url.to_string(),
                    observation.response.status(),
                    observation.response.version(),
                    observation.server_timing.to_vec(),
                ));
            }
        };
        let client = Client::builder()
            .jitter(false)
            .observer(observer)
            .build_with(transport.clone());
        client.get(URL).await.unwrap();

        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let (method, url, status, version, server_timing) = &seen[0];
        assert_eq!((method, url.as_str()), (&Method::GET, URL));
        assert_eq!((*status, *version), (StatusCode::OK, Version::HTTP_2));
        assert_eq!(
            server_timing
                .iter()
                .map(|timing| (timing.name.as_str(), timing.duration))
                .collect::<Vec<_>>(),
            [("cdn-cache", None), ("edge", Some(8012.0))]
        );
        let _: &[ServerTiming] = server_timing;
    }

    /// ボートキャストのように `Server-Timing` が無い応答でも、空のまま観測の口へ渡す
    #[tokio::test(start_paused = true)]
    async fn the_observer_sees_a_response_without_server_timing() {
        let transport = MockTransport::new([response(403, "")]);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let observer = {
            let seen = Arc::clone(&seen);
            move |observation: &Observation<'_>| {
                seen.lock().unwrap().push(observation.server_timing.len());
            }
        };
        let client = Client::builder()
            .observer(observer)
            .build_with(transport.clone());
        client.get(URL).await.unwrap();
        assert_eq!(*seen.lock().unwrap(), [0]);
    }

    /// 送るのに時間がかかる相手。送り始めと送り終わりの時刻を覚えておく。
    #[derive(Clone, Default)]
    struct Slow {
        statuses: Arc<Mutex<VecDeque<u16>>>,
        spans: Arc<Mutex<Vec<(Instant, Instant)>>>,
    }

    impl Transport for Slow {
        fn send(&self, _request: http::Request<Bytes>) -> impl Future<Output = Sent> + Send {
            let statuses = Arc::clone(&self.statuses);
            let spans = Arc::clone(&self.spans);
            async move {
                let start = Instant::now();
                tokio::time::sleep(Duration::from_secs(8)).await;
                spans.lock().unwrap().push((start, Instant::now()));
                let status = statuses.lock().unwrap().pop_front().unwrap_or(200);
                response(status, "")
            }
        }
    }

    /// 同時に呼んでも、前のリクエストが終わる（取り直しも含めて）までは次を送らない
    #[tokio::test(start_paused = true)]
    async fn concurrent_gets_do_not_overlap_even_while_retrying() {
        let transport = Slow::default();
        transport
            .statuses
            .lock()
            .unwrap()
            .extend([503, 200, 200, 200]);
        let client = Client::builder()
            .jitter(false)
            .build_with(transport.clone());
        let tasks: Vec<_> = (0..3)
            .map(|_| {
                let client = client.clone();
                tokio::spawn(async move { client.get(URL).await.unwrap().status() })
            })
            .collect();
        for task in tasks {
            assert_eq!(task.await.unwrap(), StatusCode::OK);
        }

        let mut spans = transport.spans.lock().unwrap().clone();
        spans.sort();
        assert_eq!(spans.len(), 4);
        for pair in spans.windows(2) {
            assert!(pair[0].1 <= pair[1].0, "overlapping requests: {pair:?}");
        }
    }

    /// `Retry-After` が上限を超えたら取り直さず、その応答を返す（ほかのリクエストを長く止めないため）
    #[tokio::test(start_paused = true)]
    async fn does_not_retry_when_retry_after_is_too_long() {
        let transport = MockTransport::new([Ok(http::Response::builder()
            .status(429)
            .header("retry-after", "86400")
            .body(Bytes::new())
            .unwrap())]);
        let start = Instant::now();
        let response = client(&transport).get(URL).await.unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(transport.requests().len(), 1);
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    /// http か https の絶対 URL でなければ、送らずに（待たずに）エラーにする
    #[tokio::test(start_paused = true)]
    async fn a_url_that_cannot_be_sent_fails_without_waiting() {
        let transport = MockTransport::new([response(200, "")]);
        let client = client(&transport);
        client.get(URL).await.unwrap();
        let start = Instant::now();
        for url in [
            "/owpc/pc/race/index",
            "ftp://www.boatrace.jp/",
            "www.boatrace.jp",
        ] {
            assert!(
                matches!(client.get(url).await, Err(Error::InvalidUrl(_))),
                "{url}"
            );
        }
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert_eq!(transport.requests().len(), 1);
    }

    /// 取り直しても変わらない失敗は、取り直さない
    #[tokio::test(start_paused = true)]
    async fn does_not_retry_a_permanent_failure() {
        let transport = MockTransport::new([Err(TransportError::permanent("builder error"))]);
        assert!(matches!(
            client(&transport).get(URL).await,
            Err(Error::Transport(_))
        ));
        assert_eq!(transport.requests().len(), 1);
    }

    /// エラーの原因をたどっても、同じ文言が2回出ない
    #[tokio::test(start_paused = true)]
    async fn the_error_chain_does_not_repeat_itself() {
        let transport = MockTransport::new([Err(TransportError::permanent("builder error"))]);
        let error = client(&transport).get(URL).await.unwrap_err();
        let mut messages = vec![error.to_string()];
        let mut source = std::error::Error::source(&error);
        while let Some(error) = source {
            messages.push(error.to_string());
            source = error.source();
        }
        assert_eq!(messages, ["failed to send the request", "builder error"]);
    }
}

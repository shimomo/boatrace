//! リクエストを送る部分。トレイトにして、テストではフィクスチャを返す実装に差し替える（PHP 版の
//! `MockHttpClient` に当たる）。

use std::fmt;
use std::future::Future;
use std::time::Duration;

use bytes::Bytes;

/// リクエストを1回送り、応答を受け取る。取り直し・間隔・ヘッダは [`crate::Client`] が受け持つので、ここでは
/// 渡されたリクエストをそのまま送るだけにする。
pub trait Transport: Send + Sync + 'static {
    /// リクエストを送る。応答が来れば、状態が何であれ `Ok` を返す。
    fn send(
        &self,
        request: http::Request<Bytes>,
    ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send;
}

/// リクエストを送れなかった。取り直せば送れるかもしれない失敗（接続できない・切られた・時間切れなど）と、取り直しても
/// 変わらない失敗（リクエストを組めないなど）を分けて持つ。
#[derive(Debug)]
pub struct TransportError {
    error: Box<dyn std::error::Error + Send + Sync>,
    retryable: bool,
}

impl TransportError {
    /// 取り直せば送れるかもしれない失敗。[`crate::Client`] は取り直す。
    pub fn new(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        Self {
            error: error.into(),
            retryable: true,
        }
    }

    /// 取り直しても変わらない失敗。[`crate::Client`] は取り直さない。
    pub fn permanent(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        Self {
            error: error.into(),
            retryable: false,
        }
    }

    /// 取り直せば送れるかもしれない失敗か。
    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        self.retryable
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("failed to send the request")
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&*self.error)
    }
}

/// reqwest で送る。既定の実装。
///
/// ⚠️ 公式サイトは HTTP/2 で取らないと、全リクエストが8秒ほど待たされる。HTTP/2 は TLS の ALPN で決まるので、
/// rustls（ALPN を持つ）で組む。待ち時間の上限は、何も届かない時間が15秒、全体で30秒。
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    client: reqwest::Client,
}

/// 何も届かないまま待つ時間の上限。
const IDLE_TIMEOUT: Duration = Duration::from_secs(15);
/// 1回のリクエストにかける時間の上限。
const TOTAL_TIMEOUT: Duration = Duration::from_secs(30);

impl ReqwestTransport {
    /// # Errors
    ///
    /// TLS の初期化に失敗したときなど、reqwest のクライアントを作れなければエラーを返す。
    pub fn new() -> Result<Self, TransportError> {
        let client = reqwest::Client::builder()
            .connect_timeout(IDLE_TIMEOUT)
            .read_timeout(IDLE_TIMEOUT)
            .timeout(TOTAL_TIMEOUT)
            .build()
            .map_err(TransportError::new)?;
        Ok(Self { client })
    }
}

impl Transport for ReqwestTransport {
    fn send(
        &self,
        request: http::Request<Bytes>,
    ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send {
        let client = self.client.clone();
        async move {
            let request = reqwest::Request::try_from(request).map_err(TransportError::permanent)?;
            let response = client.execute(request).await.map_err(|error| {
                // リクエストを組めなかった失敗は、取り直しても変わらない
                if error.is_builder() {
                    TransportError::permanent(error)
                } else {
                    TransportError::new(error)
                }
            })?;
            let mut builder = http::Response::builder()
                .status(response.status())
                .version(response.version());
            if let Some(headers) = builder.headers_mut() {
                *headers = response.headers().clone();
            }
            let body = response.bytes().await.map_err(TransportError::new)?;
            builder.body(body).map_err(TransportError::permanent)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use bytes::Bytes;

    use super::{ReqwestTransport, Transport};

    /// TLS の ALPN で h2 を申し出ていること。公式サイトは HTTP/1.1 のリクエストを8秒待たせるが、TLS の構成を変えて
    /// ALPN が無くなると、黙って HTTP/1.1 に落ちる。手元（ループバック）に TCP の口を開き、届いた ClientHello を見る
    #[tokio::test]
    async fn offers_http2_by_alpn() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut acceptor = rustls::server::Acceptor::default();
            loop {
                assert_ne!(
                    acceptor.read_tls(&mut stream).unwrap(),
                    0,
                    "closed before the ClientHello"
                );
                if let Some(accepted) = acceptor.accept().map_err(|(error, _)| error).unwrap() {
                    let alpn: Vec<String> = accepted
                        .client_hello()
                        .alpn()
                        .map(|protocols| {
                            protocols
                                .map(|protocol| String::from_utf8_lossy(protocol).into_owned())
                                .collect()
                        })
                        .unwrap_or_default();
                    return alpn;
                }
            }
        });

        let request = http::Request::builder()
            .uri(format!("https://127.0.0.1:{port}/"))
            .body(Bytes::new())
            .unwrap();
        // 証明書を返さないので、送れずに終わる
        let sent = ReqwestTransport::new().unwrap().send(request).await;
        assert!(sent.is_err());

        let alpn = server.join().unwrap();
        assert!(alpn.iter().any(|protocol| protocol == "h2"), "{alpn:?}");
    }
}

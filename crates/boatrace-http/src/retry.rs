//! 失敗したリクエストの取り直し。PHP 版の `Browser` が使う Symfony の `RetryableHttpClient` と
//! `GenericRetryStrategy`（既定の表）に当たる。
//!
//! 数日ぶんの連続アクセスでは、接続が切られることがあり、取り直せば 200 になる。取り直すのは、送れなかったとき
//! （取り直しても変わらない失敗は除く）と、状態が 423・425・429・500・502・503・504・507・510 のとき。待つ時間は
//! `Retry-After` があればそれに従い、無ければ 1・2・4 秒（±10% のゆらぎ）と倍にしていく。待ち時間は Throttler とは
//! 別に積む。`Retry-After` が上限（60秒）を超えていれば取り直さない。取り直しの間も順番を持ったままなので、長く
//! 待つとほかのリクエストがすべて止まるため（PHP 版は上限を持たない）。
//!
//! `Retry-After` は秒数と、`Sun, 06 Nov 1994 08:49:37 GMT` の形の日時を読む。PHP 版が読む古い2つの日時の形
//! （RFC 850 と asctime）は読まず、無いときと同じに扱う。

use std::time::Duration;

use http::header::RETRY_AFTER;
use http::{HeaderMap, StatusCode};
use jiff::Timestamp;
use jiff::fmt::rfc2822::DateTimeParser;

/// 状態で取り直すか。
pub(crate) fn is_retryable(status: StatusCode) -> bool {
    matches!(
        status.as_u16(),
        423 | 425 | 429 | 500 | 502 | 503 | 504 | 507 | 510
    )
}

/// `Retry-After` に従って待つ時間の上限。これより長く待てと言われたら、取り直さない。
pub(crate) const MAX_RETRY_AFTER: Duration = Duration::from_secs(60);

/// `retry_count` 回目（0 から数える）の取り直しの前に待つ時間。`Retry-After` が上限を超えていれば `None`（取り直さない）。
pub(crate) fn delay(
    retry_count: u32,
    headers: Option<&HeaderMap>,
    now: Timestamp,
) -> Option<Duration> {
    match headers.and_then(|headers| retry_after(headers, now)) {
        Some(delay) => (delay <= MAX_RETRY_AFTER).then_some(delay),
        None => Some(backoff(retry_count)),
    }
}

/// `Retry-After` が言う待ち時間。無いか読めなければ `None`。日時が過ぎていれば 0。
fn retry_after(headers: &HeaderMap, now: Timestamp) -> Option<Duration> {
    let value = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    if let Ok(seconds) = value.parse::<f64>() {
        // PHP 版と同じく、ミリ秒に切り捨てる
        let milliseconds = seconds * 1000.0;
        return (milliseconds.is_finite() && milliseconds >= 0.0)
            .then(|| Duration::from_millis(milliseconds as u64));
    }
    let date = DateTimeParser::new().parse_timestamp(value).ok()?;
    let seconds = date.as_second().saturating_sub(now.as_second()).max(0);
    Some(Duration::from_secs(seconds.unsigned_abs()))
}

/// `retry_count` 回目の取り直しの前に待つ時間。1秒から倍にしていき、±10% のゆらぎを付ける（ミリ秒単位）。
fn backoff(retry_count: u32) -> Duration {
    let base = 1000_u64.saturating_mul(2_u64.saturating_pow(retry_count));
    let randomness = base / 10;
    Duration::from_millis(base - randomness + fastrand::u64(0..=randomness * 2))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use http::{HeaderMap, HeaderValue, StatusCode};
    use jiff::Timestamp;

    use super::{backoff, delay, is_retryable, retry_after};

    fn retry_after_header(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("retry-after", HeaderValue::from_str(value).unwrap());
        headers
    }

    fn now() -> Timestamp {
        "2015-10-21T07:27:30Z".parse().unwrap()
    }

    #[test]
    fn retries_the_statuses_of_the_php_version() {
        for status in [423, 425, 429, 500, 502, 503, 504, 507, 510] {
            assert!(
                is_retryable(StatusCode::from_u16(status).unwrap()),
                "{status}"
            );
        }
        for status in [200, 301, 403, 404, 501, 505, 508] {
            assert!(
                !is_retryable(StatusCode::from_u16(status).unwrap()),
                "{status}"
            );
        }
    }

    #[test]
    fn backoff_doubles_from_one_second_with_ten_percent_jitter() {
        for (retry_count, base) in [(0, 1000), (1, 2000), (2, 4000)] {
            let delays: Vec<Duration> = (0..1000).map(|_| backoff(retry_count)).collect();
            let (low, high) = (base * 9 / 10, base * 11 / 10);
            assert!(delays.iter().all(|delay| {
                (Duration::from_millis(low)..=Duration::from_millis(high)).contains(delay)
            }));
            assert!(
                delays
                    .iter()
                    .any(|delay| *delay < Duration::from_millis(base * 19 / 20))
            );
            assert!(
                delays
                    .iter()
                    .any(|delay| *delay > Duration::from_millis(base * 21 / 20))
            );
        }
    }

    #[test]
    fn retry_after_reads_seconds() {
        let read = |value| retry_after(&retry_after_header(value), now());
        assert_eq!(read("120"), Some(Duration::from_secs(120)));
        assert_eq!(read("1.5"), Some(Duration::from_millis(1500)));
        assert_eq!(read("0"), Some(Duration::ZERO));
        assert_eq!(read("-1"), None);
        assert_eq!(read("soon"), None);
    }

    #[test]
    fn retry_after_reads_a_date() {
        let read = |value| retry_after(&retry_after_header(value), now());
        assert_eq!(
            read("Wed, 21 Oct 2015 07:28:00 GMT"),
            Some(Duration::from_secs(30))
        );
        assert_eq!(read("Wed, 21 Oct 2015 07:00:00 GMT"), Some(Duration::ZERO));
    }

    #[test]
    fn retry_after_is_none_without_the_header() {
        assert_eq!(retry_after(&HeaderMap::new(), now()), None);
    }

    #[test]
    fn delay_prefers_retry_after_to_backoff() {
        assert_eq!(
            delay(2, Some(&retry_after_header("3")), now()),
            Some(Duration::from_secs(3))
        );
        let fallback = delay(0, Some(&retry_after_header("soon")), now()).unwrap();
        assert!((Duration::from_millis(900)..=Duration::from_millis(1100)).contains(&fallback));
        let without_response = delay(1, None, now()).unwrap();
        assert!(
            (Duration::from_millis(1800)..=Duration::from_millis(2200)).contains(&without_response)
        );
    }

    /// `Retry-After` が上限（60秒）を超えたら取り直さない
    #[test]
    fn delay_gives_up_when_retry_after_is_over_the_limit() {
        assert_eq!(
            delay(0, Some(&retry_after_header("60")), now()),
            Some(Duration::from_secs(60))
        );
        assert_eq!(delay(0, Some(&retry_after_header("61")), now()), None);
        assert_eq!(delay(0, Some(&retry_after_header("1e300")), now()), None);
        assert_eq!(
            delay(
                0,
                Some(&retry_after_header("Thu, 22 Oct 2015 07:27:30 GMT")),
                now()
            ),
            None
        );
    }
}

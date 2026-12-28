//! ブラウザらしいリクエストヘッダ。PHP 版の `Browser` に当たる。
//!
//! 公式サイトは Akamai の背後にあり、ブラウザらしくないリクエストを拒まずに8〜10秒待たせてから 200 で返す。判定に
//! 効くのは「`Sec-CH-UA` 群と `Sec-Fetch` 群のどちらか」「User-Agent の Chrome のメジャー」「`Accept-Language` が
//! あること」。1つ足りないだけで全リクエストが +9 秒になり、多く名乗るぶんにはコストが無いので、使っていないように
//! 見えるヘッダも消さないこと。ボートキャストにも同じヘッダを送る。

use http::{HeaderMap, HeaderName, HeaderValue};
use jiff::civil::Date;

/// Chrome のメジャーを外挿する起点（この日に安定版になるメジャー）。
const ANCHOR_MAJOR: u32 = 160;
const ANCHOR_DATE: Date = jiff::civil::date(2027, 1, 5);
/// Chrome のメジャーが上がる間隔（日）。153（2026-09-08）から、4週間ごとが2週間ごとになった。年末は間が空くが、
/// 多めに名乗る側へずれるだけなので、数えない。
const RELEASE_INTERVAL_DAYS: i64 = 14;
/// 外挿したメジャーより、いくつ先を名乗るか。
const LEAD_MAJORS: u32 = 2;

/// `today` の日付で名乗る Chrome のメジャー。リリース暦から外挿し、ネットワークへは取りに行かない。
///
/// 遅延しない下限のメジャーは Chrome のリリースに追って上がるので、固定せずに日付から決める。正確さは狙わず、
/// 少し先を名乗る。
pub(crate) fn chrome_major_version(today: Date) -> u32 {
    let elapsed_days = i64::from((today - ANCHOR_DATE).get_days()).max(0);
    let releases = u32::try_from(elapsed_days / RELEASE_INTERVAL_DAYS).unwrap_or(u32::MAX);
    ANCHOR_MAJOR
        .saturating_add(releases)
        .saturating_add(LEAD_MAJORS)
}

/// `today` の日付で送るリクエストヘッダ。
pub(crate) fn headers(today: Date) -> HeaderMap {
    let major = chrome_major_version(today);
    let versioned = [
        (
            "user-agent",
            format!(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                 (KHTML, like Gecko) Chrome/{major}.0.0.0 Safari/537.36"
            ),
        ),
        (
            "sec-ch-ua",
            format!(r#""Google Chrome";v="{major}", "Chromium";v="{major}", "Not)A;Brand";v="24""#),
        ),
    ];

    let mut headers = HeaderMap::new();
    for (name, value) in versioned {
        let value = HeaderValue::try_from(value)
            .unwrap_or_else(|error| panic!("invalid {name} header: {error}"));
        headers.insert(HeaderName::from_static(name), value);
    }
    for (name, value) in DEFAULT_HEADERS {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    headers
}

/// 日付で変わらないヘッダ。PHP 版の `DEFAULT_SERVER_PARAMETERS` と同じ順。
const DEFAULT_HEADERS: [(&str, &str); 12] = [
    (
        "accept",
        "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,\
         image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7",
    ),
    // `Accept` と違って必須。無いと遅延する
    ("accept-language", "ja,en-US;q=0.9,en;q=0.8"),
    ("cache-control", "max-age=0"),
    // HTTP/2 では送られない（hyper が外す）。HTTP/1.1 で話すことになったときのため
    ("connection", "keep-alive"),
    ("upgrade-insecure-requests", "1"),
    ("sec-ch-ua-platform", "\"Windows\""),
    ("sec-ch-ua-mobile", "?0"),
    ("sec-fetch-site", "none"),
    ("sec-fetch-mode", "navigate"),
    ("sec-fetch-user", "?1"),
    ("sec-fetch-dest", "document"),
    ("priority", "u=0, i"),
];

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::{chrome_major_version, headers};

    // 起点と間隔は PHP 版の `BrowserDispatcher` と違う（あちらは 151・2026-07-28・28日）

    #[test]
    fn chrome_major_version_steps_up_every_14_days() {
        assert_eq!(chrome_major_version(date(2027, 1, 5)), 162);
        assert_eq!(chrome_major_version(date(2027, 1, 18)), 162);
        assert_eq!(chrome_major_version(date(2027, 1, 19)), 163);
        assert_eq!(chrome_major_version(date(2027, 8, 7)), 177);
    }

    /// Chrome のリリース日程（2026-12-29 に見たもの）の安定版より、2つ先を名乗る
    #[test]
    fn chrome_major_version_leads_the_scheduled_stable() {
        for (stable_date, stable_major) in [
            (date(2027, 1, 5), 160),
            (date(2027, 1, 19), 161),
            (date(2027, 3, 30), 166),
            (date(2027, 6, 8), 171),
            (date(2027, 8, 17), 176),
        ] {
            assert_eq!(chrome_major_version(stable_date), stable_major + 2);
        }
    }

    #[test]
    fn chrome_major_version_does_not_go_below_the_anchor() {
        assert_eq!(chrome_major_version(date(2020, 1, 1)), 162);
        assert_eq!(chrome_major_version(date(2027, 1, 4)), 162);
    }

    #[test]
    fn headers_name_the_chrome_of_the_day() {
        let headers = headers(date(2027, 1, 19));
        assert_eq!(
            headers["user-agent"],
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/163.0.0.0 Safari/537.36"
        );
        assert_eq!(
            headers["sec-ch-ua"],
            r#""Google Chrome";v="163", "Chromium";v="163", "Not)A;Brand";v="24""#
        );
    }

    /// PHP 版の `DEFAULT_SERVER_PARAMETERS` と同じヘッダを、同じ順に送る
    #[test]
    fn headers_are_those_of_the_php_version_in_order() {
        let headers = headers(date(2026, 12, 19));
        let names: Vec<&str> = headers.keys().map(http::HeaderName::as_str).collect();
        assert_eq!(
            names,
            [
                "user-agent",
                "sec-ch-ua",
                "accept",
                "accept-language",
                "cache-control",
                "connection",
                "upgrade-insecure-requests",
                "sec-ch-ua-platform",
                "sec-ch-ua-mobile",
                "sec-fetch-site",
                "sec-fetch-mode",
                "sec-fetch-user",
                "sec-fetch-dest",
                "priority",
            ]
        );
        assert_eq!(
            headers["accept"],
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,\
             image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7"
        );
        assert_eq!(headers["accept-language"], "ja,en-US;q=0.9,en;q=0.8");
        assert_eq!(headers["cache-control"], "max-age=0");
        assert_eq!(headers["connection"], "keep-alive");
        assert_eq!(headers["upgrade-insecure-requests"], "1");
        assert_eq!(headers["sec-ch-ua-platform"], r#""Windows""#);
        assert_eq!(headers["sec-ch-ua-mobile"], "?0");
        assert_eq!(headers["sec-fetch-site"], "none");
        assert_eq!(headers["sec-fetch-mode"], "navigate");
        assert_eq!(headers["sec-fetch-user"], "?1");
        assert_eq!(headers["sec-fetch-dest"], "document");
        assert_eq!(headers["priority"], "u=0, i");
    }
}

//! ボートキャストのファイル（票数・オッズ）の取り方。PHP 版の `BoatcastFileScraper` に当たる。
//!
//! 票数とオッズは、1レースにつき3つのファイル（1：3連複・拡連複・単勝・複勝、2：2連単・2連複、3：3連単）に分かれ、
//! それぞれ確定（`kakutei`）と発売中（票数は `api`、オッズは `smt`）がある。確定から取り、読めなければ発売中を取る。
//! URL の組み立て・確定から発売中への切り替え・読めなかった理由の判定は、票数とオッズで同じでなければ意味が
//! ずれるので、ここから出さないこと。

use boatrace_http::{Client, Transport};
use boatrace_types::{Absence, Stadium};
use http::header::{ETAG, LAST_MODIFIED};
use http::{HeaderMap, StatusCode};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::fmt::rfc2822::DateTimeParser;

use crate::{Error, tsv};

pub(crate) const BASE_URL: &str = "https://race.boatcast.jp";

/// ファイルの1行目の番兵。
const SENTINEL: &str = "data=";

/// ファイルの行とセル。
pub(crate) type Rows = Vec<Vec<String>>;

/// ファイルから値を採れたか、採れなかった理由。どちらの場合も、[`Source::is_fixed`]・[`Source::etag`]・
/// [`Source::last_modified`]・[`Source::reason`] で同じように取り出せる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// 本文を読めた
    #[non_exhaustive]
    Read {
        /// 確定のファイルを読んだか（発売中のファイルなら `false`）
        is_fixed: bool,
        /// 応答の `ETag`
        etag: Option<String>,
        /// 応答の `Last-Modified`（ファイルが書かれた時刻）
        last_modified: Option<Timestamp>,
    },
    /// 本文を読めなかった。取り直せば埋まるもの（未公開・発売前）と、埋まらないもの（中止）を見分けられる
    Absent(Absence),
}

impl Source {
    /// 確定のファイルを読んだか。
    #[must_use]
    pub const fn is_fixed(&self) -> bool {
        matches!(self, Self::Read { is_fixed: true, .. })
    }

    /// 応答の `ETag`。読めなかったときと、ヘッダが無かったときは `None`。
    #[must_use]
    pub fn etag(&self) -> Option<&str> {
        match self {
            Self::Read { etag, .. } => etag.as_deref(),
            Self::Absent(_) => None,
        }
    }

    /// 応答の `Last-Modified`（ファイルが書かれた時刻）。読めなかったときと、ヘッダが無いか読めなかったときは `None`。
    #[must_use]
    pub const fn last_modified(&self) -> Option<Timestamp> {
        match self {
            Self::Read { last_modified, .. } => *last_modified,
            Self::Absent(_) => None,
        }
    }

    /// 読めなかった理由。読めたなら `None`（理由が無い＝値がある）。
    #[must_use]
    pub const fn reason(&self) -> Option<Absence> {
        match self {
            Self::Read { .. } => None,
            Self::Absent(absence) => Some(*absence),
        }
    }
}

/// 票数とオッズのどちらのファイルか。
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Vote,
    Odds,
}

impl Kind {
    const fn file_name(self) -> &'static str {
        match self {
            Self::Vote => "hyousu",
            Self::Odds => "od",
        }
    }

    /// 発売中のファイルの接頭辞。⚠️ オッズだけ `api` ではなく `smt`（`bc_api_od1_...` は無く 403 になる）
    const fn on_sale_prefix(self) -> &'static str {
        match self {
            Self::Vote => "api",
            Self::Odds => "smt",
        }
    }
}

/// レース番号が 1〜12 でなければエラー。
pub(crate) fn validate(race_number: u8) -> Result<(), Error> {
    if (1..=12).contains(&race_number) {
        Ok(())
    } else {
        Err(Error::InvalidRaceNumber(race_number))
    }
}

/// レースの `number` 番目（1〜3）のファイルを取る。`on_sale_only` なら確定を取らず、発売中だけを取る。
pub(crate) async fn request<T: Transport>(
    client: &Client<T>,
    kind: Kind,
    number: u8,
    (date, stadium, race_number): (Date, Stadium, u8),
    on_sale_only: bool,
) -> Result<(Rows, Source), Error> {
    let url = |prefix: &str| {
        format!(
            "{BASE_URL}/txt/{jo:02}/bc_{prefix}_{file}{number}_{date}_{jo:02}_{race_number:02}.txt",
            jo = stadium.number(),
            file = kind.file_name(),
            date = date.strftime("%Y%m%d"),
        )
    };

    if !on_sale_only
        && let (rows, Ok((etag, last_modified))) = fetch(client, &url("kakutei")).await?
    {
        let source = Source::Read {
            is_fixed: true,
            etag,
            last_modified,
        };
        return Ok((rows, source));
    }

    let (rows, read) = fetch(client, &url(kind.on_sale_prefix())).await?;
    let source = match read {
        Ok((etag, last_modified)) => Source::Read {
            is_fixed: false,
            etag,
            last_modified,
        },
        Err(absence) => Source::Absent(absence),
    };
    Ok((rows, source))
}

/// ファイルを1つ取る。読めれば行と `ETag`・`Last-Modified`、読めなければ空の行と理由を返す。
async fn fetch<T: Transport>(
    client: &Client<T>,
    url: &str,
) -> Result<(Rows, Result<(Option<String>, Option<Timestamp>), Absence>), Error> {
    let response = client.get(url).await?;
    if !exists(response.status())? {
        return Ok((Rows::new(), Err(Absence::未公開)));
    }
    let body = String::from_utf8_lossy(response.body());
    Ok(match read(&body) {
        Ok(rows) => (rows, Ok(metadata(response.headers()))),
        Err(absence) => (Rows::new(), Err(absence)),
    })
}

/// 応答の状態から、ファイルがあるかを決める。200 ならある。403 なら無い（S3 は無いファイルを 403 で返す）。404 も
/// 無いとする。それ以外（障害など）は、無いとせずにエラーにする（PHP 版は 200 でなければ無いとする）。
pub(crate) fn exists(status: StatusCode) -> Result<bool, Error> {
    match status {
        StatusCode::OK => Ok(true),
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => Ok(false),
        status => Err(Error::Status(status)),
    }
}

/// レースの3つのファイルを、1・2・3 の順に取る。レース番号は、取り始める前に確かめる。
pub(crate) async fn request_all<T: Transport>(
    client: &Client<T>,
    kind: Kind,
    race: (Date, Stadium, u8),
    on_sale_only: bool,
) -> Result<[(Rows, Source); 3], Error> {
    validate(race.2)?;
    let first = request(client, kind, 1, race, on_sale_only).await?;
    let second = request(client, kind, 2, race, on_sale_only).await?;
    let third = request(client, kind, 3, race, on_sale_only).await?;
    Ok([first, second, third])
}

/// `row` 行目（0 から数える）の `column` 列目のセル。
pub(crate) fn cell(rows: &Rows, row: usize, column: usize) -> Option<&str> {
    rows.get(row)?.get(column).map(String::as_str)
}

/// 応答（200）の本文を行とセルにする。1行目に番兵が無ければ `想定外`、2行目のステータスが発売中・確定でなければ、
/// その理由（`発売前`・`中止`・`想定外`）。
fn read(body: &str) -> Result<Rows, Absence> {
    let rows = tsv::parse(body);
    if rows.first().and_then(|row| row.first()) != Some(&SENTINEL) {
        return Err(Absence::想定外);
    }
    if let Some(absence) = Absence::from_status(rows.get(1).and_then(|row| row.first()).copied()) {
        return Err(absence);
    }
    Ok(rows
        .iter()
        .map(|row| row.iter().map(|&cell| cell.to_owned()).collect())
        .collect())
}

/// 応答の `ETag` と `Last-Modified`。空や読めないものは `None`。
fn metadata(headers: &HeaderMap) -> (Option<String>, Option<Timestamp>) {
    let header = |name| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .filter(|value| !value.is_empty())
    };
    let etag = header(ETAG).map(str::to_owned);
    let last_modified =
        header(LAST_MODIFIED).and_then(|value| DateTimeParser::new().parse_timestamp(value).ok());
    (etag, last_modified)
}

#[cfg(test)]
mod tests {
    use boatrace_types::Absence;
    use http::{HeaderMap, HeaderValue, StatusCode};
    use jiff::Timestamp;

    use super::{exists, metadata, read};
    use crate::Error;

    #[test]
    fn reads_the_rows_of_a_file_on_sale_or_fixed() {
        assert_eq!(
            read("data=\r\n1\r\n3.8\t3.3\r\n"),
            Ok(vec![
                vec!["data=".to_owned()],
                vec!["1".to_owned()],
                vec!["3.8".to_owned(), "3.3".to_owned()]
            ])
        );
    }

    /// 無いファイルは 403 になる。404 も無いとする。それ以外はエラー
    #[test]
    fn the_status_tells_whether_the_file_exists() {
        assert!(exists(StatusCode::OK).unwrap());
        assert!(!exists(StatusCode::FORBIDDEN).unwrap());
        assert!(!exists(StatusCode::NOT_FOUND).unwrap());
        for status in [
            StatusCode::NO_CONTENT,
            StatusCode::TOO_MANY_REQUESTS,
            StatusCode::SERVICE_UNAVAILABLE,
        ] {
            assert!(matches!(exists(status), Err(Error::Status(code)) if code == status));
        }
    }

    #[test]
    fn a_body_without_the_sentinel_is_unexpected() {
        assert_eq!(
            read("<html><body>Forbidden</body></html>"),
            Err(Absence::想定外)
        );
        assert_eq!(read(""), Err(Absence::想定外));
    }

    #[test]
    fn the_status_line_tells_why_there_are_no_values() {
        assert_eq!(read("data=\n0\n"), Err(Absence::発売前));
        assert_eq!(read("data=\n2\t3\n"), Err(Absence::発売前));
        assert_eq!(read("data=\n\n1\n"), Err(Absence::発売前));
        assert_eq!(read("data=\n3\n"), Err(Absence::中止));
        assert_eq!(read("data=\n9\n"), Err(Absence::想定外));
        assert_eq!(read("data=\n"), Err(Absence::想定外));
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| {
                (
                    http::HeaderName::from_static(name),
                    HeaderValue::from_str(value).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn metadata_reads_the_etag_and_the_last_modified_time() {
        assert_eq!(
            metadata(&headers(&[
                ("etag", r#""hyousu1""#),
                ("last-modified", "Sat, 01 Aug 2026 03:19:05 GMT"),
            ])),
            (
                Some(r#""hyousu1""#.to_owned()),
                Some("2026-08-01T03:19:05Z".parse::<Timestamp>().unwrap())
            )
        );
    }

    #[test]
    fn metadata_is_none_when_missing_empty_or_unreadable() {
        assert_eq!(metadata(&HeaderMap::new()), (None, None));
        assert_eq!(
            metadata(&headers(&[("etag", ""), ("last-modified", "yesterday")])),
            (None, None)
        );
    }
}

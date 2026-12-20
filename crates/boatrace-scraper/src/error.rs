//! 取得の失敗。

use std::fmt;

use boatrace_http::http::StatusCode;

/// 取得の失敗。
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// レース番号が 1〜12 でない
    InvalidRaceNumber(u8),
    /// ページを取れなかった（取り直しても送れなかったときなど）
    Http(boatrace_http::Error),
    /// サイトが 2xx でない状態を返した（ブロック・障害など）。公式サイトはデータが無いときも 200 を返すので、
    /// データが無いのではなく、ページを取れていない
    Status(StatusCode),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRaceNumber(race_number) => {
                write!(
                    formatter,
                    "race number must be between 1 and 12, {race_number} given"
                )
            }
            Self::Http(error) => error.fmt(formatter),
            Self::Status(status) => write!(formatter, "the site responded with {status}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidRaceNumber(_) | Self::Status(_) => None,
            // 文言は Display で出しているので、原因は1つ先から渡す（同じ文言が2回出ないように）
            Self::Http(error) => error.source(),
        }
    }
}

impl From<boatrace_http::Error> for Error {
    fn from(error: boatrace_http::Error) -> Self {
        Self::Http(error)
    }
}

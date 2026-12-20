//! 取得の失敗。

use std::fmt;

use boatrace_http::http::StatusCode;

/// 取得の失敗。
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// レース番号が 1〜12 でない
    InvalidRaceNumber(u8),
    /// ファイルを取れなかった（取り直しても送れなかったときなど）
    Http(boatrace_http::Error),
    /// サイトが 200・403・404 でない状態を返した（障害など）。ファイルが無いときは 403（か 404）なので、
    /// ファイルが無いのではなく、取れていない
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

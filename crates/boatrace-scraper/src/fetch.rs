//! ページの取得。URL を組み、[`boatrace_http::Client`] で取る。

use boatrace_http::{Client, Transport};
use boatrace_types::Stadium;
use jiff::civil::Date;

use crate::Error;

pub(crate) const BASE_URL: &str = "https://www.boatrace.jp";

/// その日の開催場の一覧のページの URL。
pub(crate) fn index_url(date: Date) -> String {
    format!(
        "{BASE_URL}/owpc/pc/race/index?hd={}",
        date.strftime("%Y%m%d")
    )
}

/// レースのページ（`page` は `racelist`・`beforeinfo` など）の URL。レース番号が 1〜12 でなければエラー。
pub(crate) fn race_url(
    page: &str,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<String, Error> {
    if !(1..=12).contains(&race_number) {
        return Err(Error::InvalidRaceNumber(race_number));
    }
    Ok(format!(
        "{BASE_URL}/owpc/pc/race/{page}?hd={}&jcd={:02}&rno={race_number}",
        date.strftime("%Y%m%d"),
        stadium.number()
    ))
}

/// ページを取り、本文を文字列にする。
///
/// 公式サイトはデータが無いときも 200 で中身の空のページを返すので、2xx でなければ（ブロック・障害など）エラーにする。
/// PHP 版は状態を見ずに読むので、ブロックされたページも値の無いページになる。
pub(crate) async fn get<T: Transport>(client: &Client<T>, url: &str) -> Result<String, Error> {
    let response = client.get(url).await?;
    if !response.status().is_success() {
        return Err(Error::Status(response.status()));
    }
    Ok(String::from_utf8_lossy(response.body()).into_owned())
}

//! 競艇（ボートレース）の公式サイト（boatrace.jp）のスクレイパ。
//!
//! ページごとにモジュールがあり、それぞれ次の2つを持つ。
//!
//! - `fetch`：日付・場・レースからページを取得して読む（async）。取得は [`boatrace_http::Client`] で行うので、
//!   ヘッダ・間隔・取り直しはそちらが受け持つ。データの無いページ（公式サイトは 200 で中身が空）は値を `None` で
//!   埋めて返し、2xx でない応答（ブロック・障害など）は [`Error::Status`] にする
//! - `parse`：ページの HTML を受け取って読む（同期）。保存したページを読み直すときにも使える。
//!   [`program::parse`] はレース番号も受け取る（締切予定時刻の表から、そのレースの列を選ぶため）。オッズは5ページに
//!   分かれているので、[`odds`] にはページごとの `parse_*`（[`odds::parse_trifecta`] など）がある
//!
//! その日の開催場 × レースをまとめて取るには [`batch`] を使う。

pub mod batch;
pub mod odds;
pub mod preview;
pub mod program;
pub mod result;
pub mod stadium;

pub use error::Error;

mod cell;
mod error;
mod fetch;
mod filter;
mod html;
mod pattern;
mod racer;
mod text;
mod weather;
mod xpath;

#[cfg(test)]
mod test_support;

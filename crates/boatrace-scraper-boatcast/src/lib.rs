//! 競艇（ボートレース）のボートキャスト（race.boatcast.jp）のスクレイパ。
//!
//! ボートキャストは SPA で HTML には何も無いので、裏の静的ファイル（TSV と JSON）を直接取る。データの無いファイルは
//! 404 ではなく 403 になる（404 も無いとして読む）。それ以外で 200 でない応答（障害など）は [`Error::Status`] にする。
//! モジュールごとに `fetch`（取得して読む、async）を持つ。取得は
//! [`boatrace_http::Client`] で行うので、ヘッダ・間隔・取り直しはそちらが受け持つ。
//!
//! - [`stadium`]：開催一覧
//! - [`time`]：オリジナル展示
//! - [`vote`]：発売票数
//! - [`odds`]：オッズ
//!
//! 票数とオッズは、ファイルごとに値を採れたか・採れなかった理由（[`Source`]）も返す。その日の開催場 × レースを
//! まとめて取るには [`batch`] を使う。

pub mod batch;
pub mod odds;
pub mod stadium;
pub mod time;
pub mod vote;

pub use error::Error;
pub use file::Source;

mod combination;
mod error;
mod file;
mod tsv;

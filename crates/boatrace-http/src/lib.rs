//! 競艇（ボートレース）のサイトを取得する HTTP の層。公式サイト（boatrace.jp）とボートキャスト
//! （race.boatcast.jp）の両方のスクレイパが使う。
//!
//! [`Client::get`] が、ブラウザらしいヘッダを付け、間隔をあけ（平均1秒）、失敗すれば取り直し、応答を観測の口
//! （[`Observer`]）へ渡す。テストでは、送る部分（[`Transport`]）をフィクスチャを返す実装に差し替える。

mod browser;
mod client;
mod progress;
mod retry;
pub mod server_timing;
mod throttler;
mod transport;

/// [`Transport`] を書くときや応答を読むときに使う型の crate。版をそろえずに済むよう、ここから使える。
pub use bytes;
/// [`Transport`] を書くときや応答を読むときに使う型の crate。版をそろえずに済むよう、ここから使える。
pub use http;

pub use client::{Client, ClientBuilder, Error, Observation, Observer};
pub use progress::Progress;
pub use transport::{ReqwestTransport, Transport, TransportError};

//! 競艇（ボートレース）のデータ取得ライブラリ。各 crate を feature で選んで、まとめて使えるようにする。
//!
//! | モジュール | crate | feature |
//! |---|---|---|
//! | [`scraper`] | boatrace-scraper（公式サイト boatrace.jp） | `scraper`（既定） |
//! | [`boatcast`] | boatrace-scraper-boatcast（ボートキャスト race.boatcast.jp） | `boatcast`（既定） |
//! | [`types`] | boatrace-types（enum と型） | いつも |
//! | [`http`] | boatrace-http（取得の層） | いつも |
//! | [`text`] | boatrace-text（文字列の変換） | いつも |
//!
//! 片方のサイトだけを使うなら、`default-features = false` にして feature を選ぶ。
//!
//! ```no_run
//! # #[cfg(feature = "scraper")]
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! use boatrace::Client;
//! use boatrace::scraper::program;
//! use boatrace::types::Stadium;
//!
//! // 1つのプロセスでは、1つのクライアントを使い回す（間隔をあける仕組みを共有するため）
//! let client = Client::new()?;
//! let date = "2026-08-01".parse()?;
//! let program = program::fetch(&client, date, Stadium::福岡, 1).await?;
//! println!("{:?}", program.racers[0].name);
//! # Ok(())
//! # }
//! ```

pub use boatrace_http as http;
#[cfg(feature = "scraper")]
pub use boatrace_scraper as scraper;
#[cfg(feature = "boatcast")]
pub use boatrace_scraper_boatcast as boatcast;
pub use boatrace_text as text;
pub use boatrace_types as types;

pub use boatrace_http::Client;

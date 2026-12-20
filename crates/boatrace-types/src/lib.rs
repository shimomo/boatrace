//! 競艇（ボートレース）のデータで使う enum と型。
//!
//! どの enum も、番号（[`Stadium::number`] など）と名前（[`Stadium::name`] など）を持ち、どちらからでも
//! 引ける。番号は値ごとに決まっていて、保存に使える（場は公式サイトの場コードと同じ）。

#[macro_use]
mod macros;

mod absence;
mod grade;
mod odds;
mod part;
mod place;
mod prefecture;
mod rank;
mod stadium;
mod technique;
mod weather;
mod wind_direction;

pub use absence::Absence;
pub use grade::Grade;
pub use odds::{Odds, OddsRange, RangeOdds};
pub use part::Part;
pub use place::Place;
pub use prefecture::Prefecture;
pub use rank::Rank;
pub use stadium::Stadium;
pub use technique::Technique;
pub use weather::Weather;
pub use wind_direction::WindDirection;

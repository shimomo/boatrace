//! 競艇（ボートレース）のサイトの文字列を、PHP の関数と同じ規則で変換する。公式サイトとボートキャストの両方の
//! スクレイパが使う。
//!
//! - [`to_kana`]・[`trim`]：PHP の `mb_convert_kana($value, 'KVas')`・`mb_trim()`
//! - [`to_int`]・[`to_float`]：PHP の `(int)`・`(float)`（先頭の数だけを読み、読めなければ 0）
//! - [`to_int_or_null`]・[`to_float_or_null`]：単位を外した残りが PHP の `is_numeric()` で数のときだけ、
//!   `(int)`・`(float)` と同じく読む（数でなければ `None`）
//! - [`is_numeric`]：PHP の `is_numeric()`
//!
//! どれも、PHP にかけて作った期待値と突き合わせて、同じ結果になることを確かめてある（`tests/` の `generate.php`）。
//! Rust の標準の読み方（`str::parse` など）とは結果が違う入力がある。

mod convert;
mod kana;

pub use convert::{is_numeric, to_float, to_float_or_null, to_int, to_int_or_null};
pub use kana::{to_kana, trim};

//! スクレイパに書いた正規表現。

use regex::Regex;

/// 正規表現を作る。書き間違えていれば panic する（スクレイパに書いた式しか渡らないので、フィクスチャのテストで見つかる）。
pub(crate) fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|error| panic!("invalid pattern {pattern:?}: {error}"))
}

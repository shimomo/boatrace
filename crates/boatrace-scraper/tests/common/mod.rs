//! テストで使う、フィクスチャと書き換えたページの読み込み。
//!
//! フィクスチャに無いページ（セクションのずれ・値の無いセルなど）は、`scrapers/rewrites.json` の書き換えを
//! フィクスチャにかけて作る。PHP 版の期待出力（`scrapers/generate.php`）も、同じ書き換えで作っている。

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use regex::{NoExpand, Regex};
use serde_json::Value;

pub fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// `tests/fixtures/` のフィクスチャを読む。
pub fn fixture(name: &str) -> String {
    std::fs::read_to_string(tests_dir().join("fixtures").join(name)).unwrap()
}

/// `scrapers/rewrites.json`（書き換えの名前 => `base`・`rewrites` など）。
pub fn rewrites() -> Value {
    let path = tests_dir().join("scrapers/rewrites.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 書き換え（`from` か `pattern` と、`to`・`count` の並び）を順にかける。`from`（文字列）か `pattern`（正規表現）が
/// `count` 回出てこなければ panic する。
pub fn rewrite(mut html: String, replacements: &Value) -> String {
    for replacement in replacements.as_array().unwrap() {
        let to = replacement["to"].as_str().unwrap();
        let count = replacement["count"].as_u64().unwrap();
        let found = if let Some(pattern) = replacement["pattern"].as_str() {
            let pattern = Regex::new(pattern).unwrap();
            let found = pattern.find_iter(&html).count();
            html = pattern.replace_all(&html, NoExpand(to)).into_owned();
            found
        } else {
            let from = replacement["from"].as_str().unwrap();
            let found = html.matches(from).count();
            html = html.replace(from, to);
            found
        };
        assert_eq!(found as u64, count, "{replacement}");
    }
    html
}

/// `rewrites.json` の `name` の書き換えを、フィクスチャ `fixture` にかけたページ。
pub fn rewritten(name: &str, fixture_name: &str) -> String {
    let rewrites = rewrites();
    let replacements = &rewrites[name]["rewrites"][fixture_name];
    assert!(
        replacements.is_array(),
        "{name} does not rewrite {fixture_name}"
    );
    rewrite(fixture(fixture_name), replacements)
}

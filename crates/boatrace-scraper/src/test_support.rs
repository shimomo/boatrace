//! テストで使う、フィクスチャと期待値の読み込み。
//!
//! crates.io のパッケージには `tests/`（フィクスチャと PHP 版の期待出力）を入れていない。フィクスチャを読むテストは
//! なるべく `tests/` に置き、ここを使うのは非公開のモジュールを確かめるテストだけにする。

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use serde_json::Value;

fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// `tests/` が無ければ（crates.io のパッケージでは）`true` を返す。フィクスチャを読むテストは、`true` なら何もせずに
/// 終える。リポジトリには `tests/` があるので、ファイルが欠けていれば読むところで panic する（黙って通らない）。
pub(crate) fn without_test_files() -> bool {
    let missing = !tests_dir().is_dir();
    if missing {
        eprintln!("skipped: tests/ is not in the package");
    }
    missing
}

/// `tests/` の下の gzip した JSON（`xpath/expected.json.gz` など）を読む。
pub(crate) fn read_gzipped_json(path: &str) -> Value {
    let mut json = String::new();
    GzDecoder::new(std::fs::File::open(tests_dir().join(path)).unwrap())
        .read_to_string(&mut json)
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

/// `tests/fixtures/` のファイル名をすべて返す。
pub(crate) fn fixture_names() -> BTreeSet<String> {
    std::fs::read_dir(tests_dir().join("fixtures"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".html"))
        .collect()
}

/// `tests/fixtures/` のフィクスチャを読む。
pub(crate) fn fixture(name: &str) -> String {
    std::fs::read_to_string(tests_dir().join("fixtures").join(name)).unwrap()
}

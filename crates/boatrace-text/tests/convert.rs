//! 数の読み方が PHP 版の `Converter` と一致すること。
//!
//! `convert/expected.json.gz` は、PHP 版の `Converter` で作った期待値（作り方は `convert/generate.php`）。
//! 入力は境界のケースと、公式サイトのフィクスチャの末端要素の文字列。

use std::io::Read;
use std::path::Path;

use boatrace_text::{to_float, to_float_or_null, to_int, to_int_or_null};
use flate2::read::GzDecoder;
use serde_json::Value;

fn expected() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/convert/expected.json.gz");
    let mut json = String::new();
    GzDecoder::new(std::fs::File::open(path).unwrap())
        .read_to_string(&mut json)
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

/// 期待値の小数は IEEE 754 のビット列（16進）。`null` なら `None`。
fn float_from_bits(value: &Value) -> Option<u64> {
    value
        .as_str()
        .map(|bits| u64::from_str_radix(bits, 16).unwrap())
}

#[test]
fn matches_php_converter() {
    let expected = expected();
    let units: Vec<&str> = expected["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|unit| unit.as_str().unwrap())
        .collect();
    let cases = expected["cases"].as_array().unwrap();
    assert!(cases.len() > 850);

    let mut mismatches = Vec::new();
    for case in cases {
        let input = case["input"].as_str().unwrap();
        let expected = (case["int"].as_i64(), float_from_bits(&case["float"]));
        let actual = (Some(to_int(input)), Some(to_float(input).to_bits()));
        if actual != expected {
            mismatches.push(format!("{input:?}: expected {expected:?}, got {actual:?}"));
        }
        for (unit, or_null) in units.iter().zip(case["or_null"].as_array().unwrap()) {
            let expected = (or_null[0].as_i64(), float_from_bits(&or_null[1]));
            let actual = (
                to_int_or_null(input, unit),
                to_float_or_null(input, unit).map(f64::to_bits),
            );
            if actual != expected {
                mismatches.push(format!(
                    "{input:?} in {unit:?}: expected {expected:?}, got {actual:?}"
                ));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

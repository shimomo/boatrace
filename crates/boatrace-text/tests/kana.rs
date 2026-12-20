//! `to_kana`・`trim` が PHP の `mb_convert_kana($value, 'KVas')`・`mb_trim()` と一致すること。
//!
//! `kana/expected.json.gz` は、PHP の関数で作った期待値（作り方は `kana/generate.php`）。

use std::io::Read;
use std::path::Path;

use boatrace_text::{to_kana, trim};
use flate2::read::GzDecoder;
use serde_json::Value;

fn expected() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kana/expected.json.gz");
    let mut json = String::new();
    GzDecoder::new(std::fs::File::open(path).unwrap())
        .read_to_string(&mut json)
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

fn every_char() -> impl Iterator<Item = char> {
    (0..=0x10FFFF).filter_map(char::from_u32)
}

fn char_of(hex: &str) -> char {
    char::from_u32(u32::from_str_radix(hex, 16).unwrap()).unwrap()
}

#[test]
fn to_kana_matches_php_on_every_char() {
    let expected = expected();
    let single = expected["kana"]["single"].as_object().unwrap();

    let mismatches: Vec<String> = every_char()
        .filter_map(|c| {
            let expected = single
                .get(&format!("{:04X}", u32::from(c)))
                .map_or_else(|| c.to_string(), |v| v.as_str().unwrap().to_owned());
            let actual = to_kana(&c.to_string());
            (actual != expected).then(|| {
                format!(
                    "U+{:04X}: expected {expected:?}, got {actual:?}",
                    u32::from(c)
                )
            })
        })
        .collect();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn to_kana_matches_php_on_half_width_katakana_followed_by_a_sound_mark() {
    let expected = expected();
    let pairs = expected["kana"]["pairs"].as_object().unwrap();
    assert_eq!(pairs.len(), 126);

    for (pair, expected) in pairs {
        let input: String = pair.split(' ').map(char_of).collect();
        assert_eq!(to_kana(&input), expected.as_str().unwrap(), "{pair}");
    }
}

/// `trim` は、PHP の `mb_trim()` が削る文字を削る
#[test]
fn trim_matches_php_on_every_char() {
    let expected = expected();
    let trimmed: Vec<char> = expected["trim"]
        .as_array()
        .unwrap()
        .iter()
        .map(Value::as_str)
        .map(|hex| char_of(hex.unwrap()))
        .collect();

    let actual: Vec<char> = every_char()
        .filter(|c| trim(&c.to_string()).is_empty())
        .collect();
    assert_eq!(actual, trimmed);
}

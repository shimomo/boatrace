//! enum の番号・名前・短い名前が PHP 版と一致すること。
//!
//! 期待値の `enums/expected.json` は、PHP 版の `toArray()` を `enums/generate.php` で書き出したもの。

use boatrace_types::{
    Absence, Grade, Part, Place, Prefecture, Rank, Stadium, Technique, Weather, WindDirection,
};
use serde_json::{Value, json};

fn expected(enum_name: &str) -> Value {
    let expected: Value = serde_json::from_str(include_str!("enums/expected.json")).unwrap();
    expected[enum_name].clone()
}

/// PHP 版の `toArray()` と同じ形にする。
macro_rules! to_array {
    ($enum:ident) => {
        Value::from_iter($enum::ALL.iter().map(|case| {
            json!({ "number": case.number(), "name": case.name() })
        }))
    };
    ($enum:ident, short_name) => {
        Value::from_iter($enum::ALL.iter().map(|case| {
            json!({ "number": case.number(), "name": case.name(), "short_name": case.short_name() })
        }))
    };
}

#[test]
fn absence_matches_php() {
    assert_eq!(to_array!(Absence), expected("Absence"));
}

#[test]
fn grade_matches_php() {
    assert_eq!(to_array!(Grade), expected("Grade"));
}

#[test]
fn part_matches_php() {
    assert_eq!(to_array!(Part, short_name), expected("Part"));
}

#[test]
fn place_matches_php() {
    assert_eq!(to_array!(Place, short_name), expected("Place"));
}

#[test]
fn prefecture_matches_php() {
    assert_eq!(to_array!(Prefecture, short_name), expected("Prefecture"));
}

#[test]
fn rank_matches_php() {
    assert_eq!(to_array!(Rank, short_name), expected("Rank"));
}

#[test]
fn stadium_matches_php() {
    assert_eq!(to_array!(Stadium), expected("Stadium"));
}

#[test]
fn technique_matches_php() {
    assert_eq!(to_array!(Technique), expected("Technique"));
}

#[test]
fn weather_matches_php() {
    assert_eq!(to_array!(Weather, short_name), expected("Weather"));
}

#[test]
fn wind_direction_matches_php() {
    assert_eq!(to_array!(WindDirection), expected("WindDirection"));
}

/// 番号と名前（あれば短い名前も）から、どの値も引けること。
macro_rules! assert_found_by_number_and_name {
    ($enum:ident) => {
        for &case in $enum::ALL {
            assert_eq!($enum::from_number(case.number()), Some(case));
            assert_eq!($enum::from_name(case.name()), Some(case));
        }
    };
    ($enum:ident, short_name) => {
        assert_found_by_number_and_name!($enum);
        for &case in $enum::ALL {
            assert_eq!($enum::from_short_name(case.short_name()), Some(case));
        }
    };
}

#[test]
fn every_case_is_found_by_its_number_and_names() {
    assert_found_by_number_and_name!(Absence);
    assert_found_by_number_and_name!(Grade);
    assert_found_by_number_and_name!(Part, short_name);
    assert_found_by_number_and_name!(Place, short_name);
    assert_found_by_number_and_name!(Prefecture, short_name);
    assert_found_by_number_and_name!(Rank, short_name);
    assert_found_by_number_and_name!(Stadium);
    assert_found_by_number_and_name!(Technique);
    assert_found_by_number_and_name!(Weather, short_name);
    assert_found_by_number_and_name!(WindDirection);
}

#[test]
fn unknown_numbers_and_names_find_nothing() {
    assert_eq!(Stadium::from_number(0), None);
    assert_eq!(Stadium::from_number(25), None);
    assert_eq!(WindDirection::from_number(18), None);
    assert_eq!(Place::from_number(17), None);
    assert_eq!(Stadium::from_name("競艇場"), None);
    assert_eq!(Stadium::from_name(""), None);
    assert_eq!(Part::from_short_name("プロペラ"), None);
    // 名前と短い名前は取り違えない
    assert_eq!(Rank::from_name("A1"), None);
    assert_eq!(Rank::from_short_name("A1級"), None);
}

#[test]
fn absence_from_status_is_none_while_on_sale() {
    assert_eq!(Absence::from_status(Some(Absence::ON_SALE_STATUS)), None);
    assert_eq!(Absence::ON_SALE_STATUS, "1");
}

#[test]
fn absence_from_status_before_sale() {
    assert_eq!(Absence::from_status(Some("0")), Some(Absence::発売前));
    assert_eq!(Absence::from_status(Some("2")), Some(Absence::発売前));
    assert_eq!(Absence::from_status(Some("")), Some(Absence::発売前));
}

#[test]
fn absence_from_status_cancelled() {
    assert_eq!(Absence::from_status(Some("3")), Some(Absence::中止));
}

#[test]
fn absence_from_status_unexpected_for_unknown_status() {
    assert_eq!(Absence::from_status(Some("9")), Some(Absence::想定外));
    assert_eq!(Absence::from_status(None), Some(Absence::想定外));
}

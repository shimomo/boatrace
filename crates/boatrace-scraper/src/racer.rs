//! 選手の欄の読み方。PHP 版の `RacerParser` に当たり、出走表・直前情報・結果で使う。

use std::sync::LazyLock;

use boatrace_text::{to_float, to_int, trim};
use regex::Regex;

use crate::pattern::regex;

/// 姓と名。間には全角スペースが入る（Filter で半角になる）
static NAME: LazyLock<Regex> =
    LazyLock::new(|| regex(r"([\p{L}\p{M}\p{N}]+)\s+([\p{L}\p{M}\p{N}]+)"));

static START_TIMING: LazyLock<Regex> = LazyLock::new(|| regex(r"(L|F\.\d{2}|0?\.\d{2})"));

/// 公式が姓と名の間を空けずに書く選手名（PHP 版と同じ表）
const NAMES_WITHOUT_SPACE: [(&str, &str); 5] = [
    ("小神野紀代子", "小神野 紀代子"),
    ("堀之内紀代子", "堀之内 紀代子"),
    ("大久保信一郎", "大久保 信一郎"),
    ("マイケル田代", "マイケル 田代"),
    ("安河内鈴之介", "安河内 鈴之介"),
];

/// 艇番のセルを読む。空なら `None`。
///
/// PHP 版の `RacerParser` は、数でない艇番でも `None` にせず `(int)` で読む（`PreviewScraper` などが、
/// `None` かどうかで行の扱いを変えるため）。
pub(crate) fn parse_entry_number(value: Option<&str>) -> Option<i64> {
    value.filter(|value| !value.is_empty()).map(to_int)
}

/// 艇番 1〜6 の欄。それ以外の艇番なら `None`。
pub(crate) fn slot<T>(rows: &mut [Option<T>; 6], entry_number: i64) -> Option<&mut Option<T>> {
    let index = usize::try_from(entry_number).ok()?.checked_sub(1)?;
    rows.get_mut(index)
}

/// 登録番号のセルを読む。PHP 版と同じく `(int)` で読むので、数でなければ 0 になる。
pub(crate) fn parse_number(value: Option<&str>) -> (Option<String>, Option<i64>) {
    match value.filter(|value| !value.is_empty()) {
        Some(value) => (Some(value.to_owned()), Some(to_int(value))),
        None => (None, None),
    }
}

/// 選手名のセルを読む。姓と名の間は半角スペース1つにする。間の空白が無い名前は、知っている名前だけ分ける。
pub(crate) fn parse_name(value: Option<&str>) -> Option<String> {
    let value = value.filter(|value| !value.is_empty())?;
    if let Some(captures) = NAME.captures(value) {
        return Some(format!("{} {}", &captures[1], &captures[2]));
    }
    let name = NAMES_WITHOUT_SPACE
        .iter()
        .find(|(written, _)| *written == value)
        .map_or(value, |(_, name)| name);
    Some(name.to_owned())
}

/// スタートタイミング（直前情報ではスタート展示のもの）を読む。`.12` は 0.12、`F.02` は -0.02、`L` は `None`。
pub(crate) fn parse_start_timing(value: Option<&str>) -> (Option<String>, Option<f64>) {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return (None, None);
    };
    if !START_TIMING.is_match(value) {
        return (Some(value.to_owned()), None);
    }

    let source = trim(value.split(' ').next().unwrap_or_default()).to_owned();
    let timing = match value.as_bytes()[0] {
        b'L' => None,
        b'F' => Some(to_float(&format!("-0{}", value.trim_start_matches('F')))),
        _ => Some(to_float(&format!("0{value}"))),
    };
    (Some(source), timing)
}

#[cfg(test)]
mod tests {
    use super::{parse_name, parse_number, parse_start_timing};

    /// PHP 版の `RacerParser` は、登録番号を `toIntOrNull` ではなく `(int)` で読む
    #[test]
    fn number_is_read_like_a_php_cast() {
        assert_eq!(
            parse_number(Some("4036")),
            (Some("4036".to_owned()), Some(4036))
        );
        assert_eq!(parse_number(Some("-")), (Some("-".to_owned()), Some(0)));
        assert_eq!(parse_number(Some("")), (None, None));
        assert_eq!(parse_number(None), (None, None));
    }

    #[test]
    fn name_puts_one_space_between_the_family_and_given_names() {
        assert_eq!(parse_name(Some("金田   諭")).as_deref(), Some("金田 諭"));
        assert_eq!(parse_name(Some(" 金田 諭 ")).as_deref(), Some("金田 諭"));
    }

    #[test]
    fn name_keeps_the_first_two_words() {
        assert_eq!(parse_name(Some("A B C")).as_deref(), Some("A B"));
    }

    #[test]
    fn name_splits_a_known_name_written_without_a_space() {
        assert_eq!(
            parse_name(Some("小神野紀代子")).as_deref(),
            Some("小神野 紀代子")
        );
        assert_eq!(
            parse_name(Some("マイケル田代")).as_deref(),
            Some("マイケル 田代")
        );
    }

    #[test]
    fn name_keeps_an_unknown_name_written_without_a_space() {
        assert_eq!(parse_name(Some("山田太郎")).as_deref(), Some("山田太郎"));
    }

    #[test]
    fn name_is_none_when_empty() {
        assert_eq!(parse_name(Some("")), None);
        assert_eq!(parse_name(None), None);
    }

    #[test]
    fn start_timing_is_read_in_seconds() {
        assert_eq!(
            parse_start_timing(Some(".15")),
            (Some(".15".to_owned()), Some(0.15))
        );
        assert_eq!(
            parse_start_timing(Some("0.15")),
            (Some("0.15".to_owned()), Some(0.15))
        );
    }

    #[test]
    fn start_timing_of_a_flying_start_is_negative() {
        assert_eq!(
            parse_start_timing(Some("F.02")),
            (Some("F.02".to_owned()), Some(-0.02))
        );
    }

    #[test]
    fn start_timing_of_a_late_start_has_no_value() {
        assert_eq!(parse_start_timing(Some("L")), (Some("L".to_owned()), None));
    }

    #[test]
    fn start_timing_keeps_an_unknown_wording_without_a_value() {
        assert_eq!(
            parse_start_timing(Some("欠場")),
            (Some("欠場".to_owned()), None)
        );
    }

    #[test]
    fn start_timing_source_is_the_first_word() {
        assert_eq!(
            parse_start_timing(Some(".15 x")),
            (Some(".15".to_owned()), Some(0.15))
        );
    }

    #[test]
    fn start_timing_is_none_when_empty() {
        assert_eq!(parse_start_timing(None), (None, None));
        assert_eq!(parse_start_timing(Some("")), (None, None));
    }
}

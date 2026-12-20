//! 文字列を数にする。PHP 版の `Converter` の `toInt` / `toFloat` / `toIntOrNull` / `toFloatOrNull` に当たる。
//!
//! `to_int` / `to_float` は PHP の `(int)` / `(float)` と同じく、先頭の空白を飛ばし、そこから数として読める
//! 最も長い部分（符号・整数部・小数部・指数部）だけを読む。`3m` は 3 になり、数として読めなければ 0 になる。
//! `to_int_or_null` / `to_float_or_null` は、単位を外した残りが PHP の `is_numeric()` で数のときだけ読み、
//! そうでなければ `None` を返す。ページのセルはこちらで読む（値の無いセルは `-` や単位だけで書かれるので）。
//! `is_numeric` は PHP の `is_numeric()` そのもの。

/// PHP が数の前後で飛ばす空白。
const WHITESPACE: [char; 6] = [' ', '\t', '\n', '\r', '\x0B', '\x0C'];

/// 文字列の先頭にある数を、PHP の `(int)` と同じく整数にする。
///
/// 小数は 0 の方向へ切り捨て、`i64` に収まらない数は上限か下限に張り付ける。ただし無限大になる数は 0 にする。
#[must_use]
pub fn to_int(value: &str) -> i64 {
    match leading_number(value) {
        None => 0,
        Some(Number {
            text,
            is_integer: true,
        }) => text
            .parse()
            .unwrap_or_else(|_| float_to_int(parse_float(text))),
        Some(Number { text, .. }) => float_to_int(parse_float(text)),
    }
}

/// 文字列の先頭にある数を、PHP の `(float)` と同じく浮動小数点数にする。
#[must_use]
pub fn to_float(value: &str) -> f64 {
    leading_number(value).map_or(0.0, |number| parse_float(number.text))
}

/// 末尾の単位を外した残りが数なら、`to_int` と同じく整数にする。数でなければ `None`。
///
/// 単位が無いなら `unit` は空文字列にする。
#[must_use]
pub fn to_int_or_null(value: &str, unit: &str) -> Option<i64> {
    numeric(value, unit).map(to_int)
}

/// 末尾の単位を外した残りが数なら、`to_float` と同じく浮動小数点数にする。数でなければ `None`。
///
/// 単位が無いなら `unit` は空文字列にする。
#[must_use]
pub fn to_float_or_null(value: &str, unit: &str) -> Option<f64> {
    numeric(value, unit).map(to_float)
}

/// PHP の `is_numeric()`（文字列を渡したとき）。数の前後の空白は許すが、それ以外の文字が1つでもあれば数ではない。
#[must_use]
pub fn is_numeric(value: &str) -> bool {
    numeric(value, "").is_some()
}

/// 末尾の単位を1回だけ外し、残りが PHP の `is_numeric()` で数なら、その残りを返す。
/// `is_numeric()` は数の前後の空白を許すが、それ以外の文字が1つでもあれば数ではない。
fn numeric<'a>(value: &'a str, unit: &str) -> Option<&'a str> {
    let value = value.strip_suffix(unit).unwrap_or(value);
    let number = value.trim_matches(WHITESPACE);
    leading_number(number)
        .is_some_and(|leading| leading.text.len() == number.len())
        .then_some(value)
}

struct Number<'a> {
    text: &'a str,
    /// 小数部も指数部も無い
    is_integer: bool,
}

/// 先頭の空白を除いて、数として読める最も長い部分。
fn leading_number(value: &str) -> Option<Number<'_>> {
    let value = value.trim_start_matches(WHITESPACE);
    let bytes = value.as_bytes();
    let digits_from = |start: usize| {
        bytes.get(start..).map_or(0, |rest| {
            rest.iter().take_while(|b| b.is_ascii_digit()).count()
        })
    };

    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let integer_digits = digits_from(sign);
    let mut end = sign + integer_digits;

    if bytes.get(end) == Some(&b'.') {
        let fraction_digits = digits_from(end + 1);
        if integer_digits + fraction_digits > 0 {
            end += 1 + fraction_digits;
        }
    }
    if end == sign {
        return None;
    }
    let mut is_integer = end == sign + integer_digits;

    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let exponent_sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent_digits = digits_from(end + 1 + exponent_sign);
        if exponent_digits > 0 {
            end += 1 + exponent_sign + exponent_digits;
            is_integer = false;
        }
    }

    Some(Number {
        text: &value[..end],
        is_integer,
    })
}

fn parse_float(number: &str) -> f64 {
    number
        .parse()
        .unwrap_or_else(|error| panic!("{number:?} should be a float: {error}"))
}

/// `as` は収まらない数を上限か下限に張り付けるが、無限大も張り付けるので、そこだけ PHP に合わせて 0 にする。
fn float_to_int(number: f64) -> i64 {
    if number.is_finite() { number as i64 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::{is_numeric, to_float, to_float_or_null, to_int, to_int_or_null};

    #[test]
    fn reads_the_leading_number() {
        assert_eq!(to_int("3m"), 3);
        assert_eq!(to_int("11R時点"), 11);
        assert_eq!(to_float("52.0kg"), 52.0);
        assert_eq!(to_float("-0.5"), -0.5);
        assert_eq!(to_float("0.12"), 0.12);
    }

    #[test]
    fn returns_zero_without_a_leading_number() {
        assert_eq!(to_int("-"), 0);
        assert_eq!(to_int(""), 0);
        assert_eq!(to_float("L"), 0.0);
        assert_eq!(to_float("0x1A"), 0.0);
    }

    #[test]
    fn skips_leading_whitespace() {
        assert_eq!(to_int(" \t\n\r\x0B\x0C12"), 12);
        assert_eq!(to_float("\n1.5"), 1.5);
    }

    #[test]
    fn to_int_truncates_a_fraction_and_reads_an_exponent() {
        assert_eq!(to_int("1.9"), 1);
        assert_eq!(to_int("-1.9"), -1);
        assert_eq!(to_int("1e3"), 1000);
    }

    #[test]
    fn to_int_saturates_out_of_range_numbers_but_returns_zero_for_infinity() {
        assert_eq!(to_int("99999999999999999999"), i64::MAX);
        assert_eq!(to_int("-1e19"), i64::MIN);
        assert_eq!(to_int("1e309"), 0);
    }

    #[test]
    fn or_null_reads_a_number_after_removing_the_unit() {
        assert_eq!(to_int_or_null("1800m", "m"), Some(1800));
        assert_eq!(to_int_or_null("26歳", "歳"), Some(26));
        assert_eq!(to_int_or_null("12", ""), Some(12));
        assert_eq!(to_float_or_null("52.2kg", "kg"), Some(52.2));
        assert_eq!(to_float_or_null("18.0℃", "℃"), Some(18.0));
        assert_eq!(to_float_or_null("-0.5", ""), Some(-0.5));
    }

    #[test]
    fn or_null_keeps_a_printed_zero() {
        assert_eq!(to_int_or_null("0cm", "cm"), Some(0));
        assert_eq!(to_float_or_null("0.0kg", "kg"), Some(0.0));
    }

    #[test]
    fn or_null_returns_none_unless_the_rest_is_a_number() {
        assert_eq!(to_int_or_null("-", ""), None);
        assert_eq!(to_int_or_null("m", "m"), None);
        assert_eq!(to_int_or_null("-m", "m"), None);
        assert_eq!(to_float_or_null("-", "kg"), None);
        assert_eq!(to_float_or_null("", ""), None);
        // 単位が違えば外れない
        assert_eq!(to_int_or_null("3cm", "m"), None);
        assert_eq!(to_float_or_null("52.0kg", ""), None);
    }

    #[test]
    fn or_null_removes_the_unit_only_once() {
        assert_eq!(to_int_or_null("3mm", "m"), None);
        assert_eq!(to_float_or_null("52.0kgkg", "kg"), None);
    }

    #[test]
    fn or_null_allows_whitespace_around_the_number_but_nothing_else() {
        assert_eq!(to_int_or_null(" 12\t", ""), Some(12));
        assert_eq!(to_float_or_null("52.0 kg", "kg"), Some(52.0));
        assert_eq!(to_int_or_null("1 2", ""), None);
        assert_eq!(to_int_or_null("1\0", ""), None);
        assert_eq!(to_int_or_null("\u{A0}1", ""), None);
    }

    #[test]
    fn is_numeric_is_the_whole_string_being_one_number() {
        assert!(is_numeric("12"));
        assert!(is_numeric(" -1.5e3 "));
        assert!(!is_numeric("3m"));
        assert!(!is_numeric("-"));
        assert!(!is_numeric(""));
    }

    #[test]
    fn or_null_casts_a_number_like_the_plain_conversion() {
        assert_eq!(to_int_or_null("1.9", ""), Some(1));
        assert_eq!(to_int_or_null("1e3", ""), Some(1000));
        assert_eq!(to_int_or_null("1e309", ""), Some(0));
        assert_eq!(to_float_or_null("1e309", ""), Some(f64::INFINITY));
    }
}

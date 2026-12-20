//! `Server-Timing` ヘッダの解析。
//!
//! 公式サイトは Akamai の背後にあり、ブラウザらしくないリクエストを8〜10秒待たせてから 200 で返す。待たされたかは
//! `edge` の `dur` に出る（`origin` はオリジンの処理時間で、待たされても数十ミリ秒のまま）。閾値はライブラリでは
//! 持たず、読めた値をそのまま観測の口（[`crate::Observer`]）へ渡す。

/// `Server-Timing` の指標1つ（`edge; dur=157`）。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ServerTiming {
    /// 指標の名前（`edge`・`origin`・`cdn-cache`）
    pub name: String,
    /// `dur`（ミリ秒）。無いか、数として読めなければ `None`
    pub duration: Option<f64>,
    /// `desc`（`cdn-cache` の `MISS` / `HIT` など）。無いか空なら `None`
    pub description: Option<String>,
}

/// `Server-Timing` ヘッダを解析する。ヘッダは1行にまとまらず指標ごとに分かれて返ることがあるので、
/// すべての行を受け取る。同じ名前の指標が2回あれば、後の値で前の値を置き換える（位置は前のまま）。
#[must_use]
pub fn parse<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<ServerTiming> {
    let mut timings: Vec<ServerTiming> = Vec::new();
    for metric in lines.into_iter().flat_map(|line| split(line, ',')) {
        let Some(timing) = parse_metric(&metric) else {
            continue;
        };
        match timings.iter_mut().find(|known| known.name == timing.name) {
            Some(known) => *known = timing,
            None => timings.push(timing),
        }
    }
    timings
}

/// 指標1つ（`edge; dur=157`）。名前が無ければ `None`。
fn parse_metric(metric: &str) -> Option<ServerTiming> {
    let mut parts = split(metric, ';').into_iter();
    let name = php_trim(&parts.next().unwrap_or_default()).to_owned();
    if name.is_empty() {
        return None;
    }

    let (mut duration, mut description) = (None, None);
    for part in parts {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let value = unquote(value);
        match php_trim(key).to_ascii_lowercase().as_str() {
            "dur" => duration = Some(value),
            "desc" => description = Some(value),
            _ => {}
        }
    }

    Some(ServerTiming {
        name,
        duration: duration.as_deref().and_then(parse_number),
        description: description.filter(|description| !description.is_empty()),
    })
}

/// `delimiter` で分ける。引用符の中（`\` でエスケープされた文字も含む）では分けない。
fn split(value: &str, delimiter: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut buffer = String::new();
    let (mut quoted, mut escaped) = (false, false);
    for character in value.chars() {
        if escaped {
            escaped = false;
        } else if quoted && character == '\\' {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if !quoted && character == delimiter {
            parts.push(std::mem::take(&mut buffer));
            continue;
        }
        buffer.push(character);
    }
    parts.push(buffer);
    parts
}

/// 両端の空白を削り、引用符で囲まれていれば外して `\x` を `x` に戻す。
fn unquote(value: &str) -> String {
    let value = php_trim(value);
    match value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    {
        Some(quoted) => {
            let mut unescaped = String::with_capacity(quoted.len());
            let mut characters = quoted.chars();
            while let Some(character) = characters.next() {
                match character {
                    '\\' => unescaped.extend(characters.next()),
                    _ => unescaped.push(character),
                }
            }
            unescaped
        }
        None => value.to_owned(),
    }
}

/// PHP の `trim()` と同じく、両端の ` `・`\t`・`\n`・`\r`・`\0`・`\x0B` を削る。
fn php_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// PHP の `is_numeric()` で数なら、`(float)` と同じく読む。
fn parse_number(value: &str) -> Option<f64> {
    let number = value.trim_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(index) => (&unsigned[..index], Some(&unsigned[index + 1..])),
        None => (unsigned, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mantissa_ok = (digits(integer) || integer.is_empty())
        && (fraction.is_empty() || digits(fraction))
        && !(integer.is_empty() && fraction.is_empty());
    let exponent_ok = exponent
        .is_none_or(|exponent| digits(exponent.strip_prefix(['+', '-']).unwrap_or(exponent)));
    (mantissa_ok && exponent_ok)
        .then(|| number.parse().ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::{ServerTiming, parse};

    fn timing(name: &str, duration: Option<f64>, description: Option<&str>) -> ServerTiming {
        ServerTiming {
            name: name.to_owned(),
            duration,
            description: description.map(str::to_owned),
        }
    }

    // ここから下の期待値は、PHP 版の `TimingDataProvider` と同じ

    #[test]
    fn nothing_is_read_from_no_lines() {
        assert_eq!(parse([""]), []);
        assert_eq!(parse([]), []);
    }

    #[test]
    fn reads_the_duration_and_the_description() {
        assert_eq!(
            parse(["edge; dur=157"]),
            [timing("edge", Some(157.0), None)]
        );
        assert_eq!(
            parse(["cdn-cache; desc=MISS"]),
            [timing("cdn-cache", None, Some("MISS"))]
        );
        assert_eq!(
            parse(["app;dur=23.5;desc=controller"]),
            [timing("app", Some(23.5), Some("controller"))]
        );
    }

    #[test]
    fn reads_every_line() {
        assert_eq!(
            parse([
                "cdn-cache; desc=MISS",
                "edge; dur=157",
                "origin; dur=185",
                r#"ak_p; desc="1786110627228_389047462_898320635_34162_18110_37_402_15";dur=1"#,
            ]),
            [
                timing("cdn-cache", None, Some("MISS")),
                timing("edge", Some(157.0), None),
                timing("origin", Some(185.0), None),
                timing(
                    "ak_p",
                    Some(1.0),
                    Some("1786110627228_389047462_898320635_34162_18110_37_402_15")
                ),
            ]
        );
    }

    #[test]
    fn reads_metrics_separated_by_commas() {
        assert_eq!(
            parse(["cdn-cache; desc=HIT, edge; dur=12, origin; dur=0"]),
            [
                timing("cdn-cache", None, Some("HIT")),
                timing("edge", Some(12.0), None),
                timing("origin", Some(0.0), None),
            ]
        );
    }

    #[test]
    fn a_quoted_description_may_hold_commas_semicolons_and_escaped_quotes() {
        assert_eq!(
            parse([r#"miss; desc="a, b; c", edge; dur=1"#]),
            [
                timing("miss", None, Some("a, b; c")),
                timing("edge", Some(1.0), None),
            ]
        );
        assert_eq!(
            parse([r#"cache; desc="say \"hi\"""#]),
            [timing("cache", None, Some(r#"say "hi""#))]
        );
    }

    #[test]
    fn whitespace_around_names_and_parameters_is_ignored() {
        assert_eq!(
            parse(["  edge ;  dur = 42  "]),
            [timing("edge", Some(42.0), None)]
        );
    }

    /// 読めない `dur` は、指標ごと捨てずに `None` で残す
    #[test]
    fn an_unreadable_duration_keeps_the_metric() {
        for line in ["edge; dur=", "edge; dur=fast", "edge; dur", "edge"] {
            assert_eq!(parse([line]), [timing("edge", None, None)], "{line}");
        }
    }

    #[test]
    fn metrics_without_a_name_are_skipped() {
        assert_eq!(parse([";;;"]), []);
        assert_eq!(parse([",,"]), []);
        assert_eq!(
            parse(["", "edge; dur=1"]),
            [timing("edge", Some(1.0), None)]
        );
    }

    // ここから下の期待値は、PHP 版の `Timing::parse()` にかけて確かめたもの

    #[test]
    fn reads_the_duration_like_php_is_numeric() {
        for (line, duration) in [
            ("edge; dur=1.", Some(1.0)),
            ("edge; dur=.5", Some(0.5)),
            ("edge; dur=+1e2", Some(100.0)),
            (r#"edge; dur="157""#, Some(157.0)),
            ("edge; DUR=5", Some(5.0)),
            ("edge; dur=1e", None),
            ("edge; dur=0x1A", None),
            ("edge; dur=inf", None),
            ("edge; dur=1; dur=2", Some(2.0)),
        ] {
            assert_eq!(parse([line]), [timing("edge", duration, None)], "{line}");
        }
    }

    #[test]
    fn an_empty_description_is_none() {
        assert_eq!(parse([r#"edge; desc="""#]), [timing("edge", None, None)]);
        assert_eq!(parse(["edge; desc="]), [timing("edge", None, None)]);
    }

    #[test]
    fn the_name_is_everything_before_the_first_semicolon() {
        assert_eq!(parse(["a=b; dur=1"]), [timing("a=b", Some(1.0), None)]);
    }

    #[test]
    fn a_later_metric_of_the_same_name_wins() {
        assert_eq!(
            parse(["edge; dur=1", "edge; dur=2"]),
            [timing("edge", Some(2.0), None)]
        );
    }
}

//! XPath で選んだ要素から、文字列や属性を取り出す。PHP 版の `FilterDispatcher` に当たり、関数の名前も
//! そちらに揃えてある（`byXPath` → [`by_xpath`]）。
//!
//! XPath はスクレイパに書いた式だけを渡す前提で、[`XPath::parse`] が受け付けない式を渡すと panic する。
//! 式を足したときの書き間違いで、フィクスチャのテストで見つかる。

use boatrace_text::{to_kana, trim};
use regex::Regex;
use scraper::{ElementRef, Html};

use crate::text::normalize_whitespace;
use crate::xpath::XPath;

fn select<'a>(html: &'a Html, xpath: &str) -> Vec<ElementRef<'a>> {
    XPath::parse(xpath)
        .unwrap_or_else(|error| panic!("{error}"))
        .select(html)
}

/// DomCrawler の `text()` と同じく、要素の textContent の ASCII の空白をまとめる。
fn normalized_text(element: ElementRef<'_>) -> String {
    normalize_whitespace(&element.text().collect::<String>())
}

/// PHP 版と同じ順に、空白をまとめ、全角を半角に（半角カナは全角に）して、両端を削る。
fn text(element: ElementRef<'_>) -> String {
    trim(&to_kana(&normalized_text(element))).to_owned()
}

/// 最初に選ばれた要素の文字列。要素が無ければ `None`（文字列が空なら `Some("")`）。
pub(crate) fn by_xpath(html: &Html, xpath: &str) -> Option<String> {
    select(html, xpath).first().map(|&element| text(element))
}

/// 選ばれたすべての要素の文字列。
pub(crate) fn by_xpath_as_list(html: &Html, xpath: &str) -> Vec<String> {
    select(html, xpath).into_iter().map(text).collect()
}

/// 最初に選ばれた要素の属性の値。手を加えずに返す。要素か属性が無ければ `None`。
pub(crate) fn by_xpath_as_attribute<'a>(
    html: &'a Html,
    xpath: &str,
    attribute: &str,
) -> Option<&'a str> {
    select(html, xpath).first()?.value().attr(attribute)
}

/// 最初に選ばれた要素の属性の値に `pattern` をかけ、1つ目のグループを返す。
/// 要素か属性が無いか、当たらなければ `None`。
pub(crate) fn by_xpath_as_pattern<'a>(
    html: &'a Html,
    xpath: &str,
    attribute: &str,
    pattern: &Regex,
) -> Option<&'a str> {
    let value = by_xpath_as_attribute(html, xpath, attribute)?;
    Some(pattern.captures(value)?.get(1)?.as_str())
}

#[cfg(test)]
mod tests {
    use regex::Regex;

    use super::{by_xpath, by_xpath_as_attribute, by_xpath_as_list, by_xpath_as_pattern};
    use crate::html::parse;
    use crate::test_support::{fixture, fixture_names, read_gzipped_json, without_test_files};

    #[test]
    fn by_xpath_returns_the_text_of_the_first_element() {
        let html = parse("<body><p>ｷｮｳﾃｲ <b>Ａ１</b></p><p>second</p></body>");
        assert_eq!(
            by_xpath(&html, "descendant-or-self::body/p").as_deref(),
            Some("キョウテイ A1")
        );
    }

    #[test]
    fn by_xpath_normalizes_ascii_whitespace_before_converting_full_width_spaces() {
        // PHP 版と同じ順（空白をまとめる → 全角を半角にする → 両端を削る）なので、
        // 全角スペースの連続は1つにまとまらない
        let html = parse("<body><p>\n\u{3000}a \n b\u{3000}\u{3000}c\u{3000}\n</p></body>");
        assert_eq!(
            by_xpath(&html, "descendant-or-self::body/p").as_deref(),
            Some("a b  c")
        );
    }

    #[test]
    fn by_xpath_returns_an_empty_string_for_an_element_without_text() {
        let html = parse("<body><p> </p></body>");
        assert_eq!(
            by_xpath(&html, "descendant-or-self::body/p").as_deref(),
            Some("")
        );
    }

    #[test]
    fn by_xpath_returns_none_without_elements() {
        let html = parse("<body><p>a</p></body>");
        assert_eq!(by_xpath(&html, "descendant-or-self::body/div"), None);
    }

    #[test]
    fn by_xpath_as_list_returns_the_text_of_every_element() {
        let html = parse("<body><ul><li> ｶﾞ </li><li></li><li>b</li></ul></body>");
        assert_eq!(
            by_xpath_as_list(&html, "descendant-or-self::body/ul/li"),
            ["ガ", "", "b"]
        );
        assert!(by_xpath_as_list(&html, "descendant-or-self::body/ol/li").is_empty());
    }

    #[test]
    fn by_xpath_as_attribute_returns_the_raw_value_of_the_first_element() {
        let html = parse(r#"<body><p class=" is-wind3 ｶ "></p><p class="second"></p></body>"#);
        assert_eq!(
            by_xpath_as_attribute(&html, "descendant-or-self::body/p", "class"),
            Some(" is-wind3 ｶ ")
        );
    }

    #[test]
    fn by_xpath_as_attribute_returns_none_without_the_element_or_the_attribute() {
        let html = parse(r#"<body><p></p><p class="second"></p></body>"#);
        assert_eq!(
            by_xpath_as_attribute(&html, "descendant-or-self::body/div", "class"),
            None
        );
        // 2つ目の要素に属性があっても、見るのは最初の要素だけ
        assert_eq!(
            by_xpath_as_attribute(&html, "descendant-or-self::body/p", "class"),
            None
        );
    }

    #[test]
    fn by_xpath_as_pattern_returns_the_first_capture_group() {
        let html = parse(r#"<body><p class="weather1_bodyUnitImage is-wind13"></p></body>"#);
        let pattern = Regex::new(r"is-wind(\d+)").unwrap();
        assert_eq!(
            by_xpath_as_pattern(&html, "descendant-or-self::body/p", "class", &pattern),
            Some("13")
        );
    }

    #[test]
    fn by_xpath_as_pattern_returns_none_when_nothing_matches() {
        let html = parse(r#"<body><p class="is-wind"></p></body>"#);
        let pattern = Regex::new(r"is-wind(\d+)").unwrap();
        assert_eq!(
            by_xpath_as_pattern(&html, "descendant-or-self::body/p", "class", &pattern),
            None
        );
        assert_eq!(
            by_xpath_as_pattern(&html, "descendant-or-self::body/p", "id", &pattern),
            None
        );
        assert_eq!(
            by_xpath_as_pattern(&html, "descendant-or-self::body/div", "class", &pattern),
            None
        );
    }

    #[test]
    #[should_panic(expected = "unsupported XPath: //p[@class]")]
    fn panics_on_an_unsupported_xpath() {
        let html = parse("<body><p></p></body>");
        by_xpath(&html, "//p[@class]");
    }

    /// PHP 版の `hash('fnv1a64', ...)` と同じハッシュ。
    fn fnv1a64(value: &str) -> String {
        let hash = value.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        format!("{hash:016x}")
    }

    /// `tests/filter/expected.json.gz` の `fixtures` は、PHP 版の Filter をフィクスチャにかけて作った期待値
    /// （作り方は `tests/filter/generate.php`）。body とその下のすべての要素について、
    /// `byXPath` の結果のハッシュと、属性ごとの `byXPathAsAttribute` の結果を持つ。
    #[test]
    fn matches_php_on_every_element_of_the_fixtures() {
        if without_test_files() {
            return;
        }
        let expected = read_gzipped_json("filter/expected.json.gz");
        let expected = expected["fixtures"].as_object().unwrap();
        assert_eq!(
            fixture_names(),
            expected.keys().cloned().collect(),
            "every fixture needs expectations"
        );

        let mut mismatches = Vec::new();
        let mut checked = 0;

        for (name, elements) in expected {
            let html = parse(&fixture(name));

            for element in elements.as_array().unwrap() {
                let xpath = element[0].as_str().unwrap();
                let text = by_xpath(&html, xpath).unwrap_or_default();
                if fnv1a64(&text) != element[1].as_str().unwrap() {
                    mismatches.push(format!("{name}: {xpath}: text differs, got {text:?}"));
                }

                for (attribute, value) in element[2].as_object().unwrap() {
                    let actual = by_xpath_as_attribute(&html, xpath, attribute);
                    if actual != value.as_str() {
                        mismatches.push(format!(
                            "{name}: {xpath}/@{attribute}: expected {value}, got {actual:?}"
                        ));
                    }
                }
                checked += 1;
            }
        }

        assert!(
            mismatches.is_empty(),
            "{} mismatches:\n{}",
            mismatches.len(),
            mismatches
                .iter()
                .take(50)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
        assert_eq!(checked, 20_284);
    }
}

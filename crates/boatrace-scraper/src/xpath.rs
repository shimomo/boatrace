//! 要素名と位置だけのパスを、html5ever の木（[`scraper::Html`]）の上で評価する。
//!
//! PHP 版は DomCrawler の `filterXPath` に XPath 1.0 の式を渡しているが、スクレイパが使うのは
//! 要素名と位置だけのパスに限られる。XPath エンジンは持たず、その範囲だけをここで評価する。
//! 受け付ける構文は次のとおりで、それ以外は [`XPath::parse`] がエラーにする。
//!
//! - 先頭の段は `descendant-or-self::名前` か `descendant-or-self::名前[位置]`
//! - 続く段は `/名前`・`/名前[位置]`・`//名前`・`//名前[位置]`
//!
//! 意味は、DomCrawler がルートの Crawler（文脈は html 要素）から `filterXPath` をかけたときと同じ。

use std::collections::HashSet;
use std::fmt;
use std::num::NonZeroUsize;

use scraper::{ElementRef, Html};

const FIRST_AXIS: &str = "descendant-or-self::";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct XPath {
    first: Step,
    rest: Vec<(Separator, Step)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Step {
    name: String,
    position: Option<NonZeroUsize>,
}

/// 段の区切り。`//名前` は `/descendant-or-self::node()/child::名前` の略記なので、位置は親ごとに数える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Separator {
    Child,
    Descendant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParseError {
    xpath: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unsupported XPath: {}", self.xpath)
    }
}

impl std::error::Error for ParseError {}

impl XPath {
    pub(crate) fn parse(xpath: &str) -> Result<Self, ParseError> {
        let error = || ParseError {
            xpath: xpath.to_owned(),
        };

        let input = xpath.strip_prefix(FIRST_AXIS).ok_or_else(error)?;
        let (first, mut input) = Step::parse(input).ok_or_else(error)?;

        let mut rest = Vec::new();
        while !input.is_empty() {
            let (separator, after) = if let Some(after) = input.strip_prefix("//") {
                (Separator::Descendant, after)
            } else if let Some(after) = input.strip_prefix('/') {
                (Separator::Child, after)
            } else {
                return Err(error());
            };
            let (step, after) = Step::parse(after).ok_or_else(error)?;
            rest.push((separator, step));
            input = after;
        }

        Ok(Self { first, rest })
    }

    /// 選ばれた要素を文書順に、重複なく返す。
    pub(crate) fn select<'a>(&self, html: &'a Html) -> Vec<ElementRef<'a>> {
        let root = html.root_element();

        let along_axis = root
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|element| self.first.matches(*element));
        let mut current: Vec<ElementRef<'a>> = match self.first.position {
            Some(position) => along_axis.skip(position.get() - 1).take(1).collect(),
            None => along_axis.collect(),
        };
        // 文脈どうしが入れ子になっていなければ、文脈ごとの結果をつなぐだけで文書順になり、重複もしない
        let mut disjoint = current.len() <= 1;

        for (separator, step) in &self.rest {
            let selected = current
                .iter()
                .flat_map(|context| step.select(*separator, *context));
            if disjoint {
                current = selected.collect();
                disjoint = *separator == Separator::Child;
            } else {
                let ids: HashSet<_> = selected.map(|element| element.id()).collect();
                current = root
                    .descendants()
                    .filter(|node| ids.contains(&node.id()))
                    .filter_map(ElementRef::wrap)
                    .collect();
            }
            disjoint |= current.len() <= 1;
        }

        current
    }
}

impl Step {
    /// `名前` か `名前[位置]` を読み、残りを返す。
    fn parse(input: &str) -> Option<(Self, &str)> {
        let end = input
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or(input.len());
        let (name, rest) = input.split_at(end);
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }

        let Some(inner) = rest.strip_prefix('[') else {
            return Some((
                Self {
                    name: name.to_owned(),
                    position: None,
                },
                rest,
            ));
        };
        let (digits, rest) = inner.split_once(']')?;
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let position = digits.parse().ok()?;

        Some((
            Self {
                name: name.to_owned(),
                position: Some(position),
            },
            rest,
        ))
    }

    fn matches(&self, element: ElementRef<'_>) -> bool {
        element.value().name() == self.name
    }

    /// 1つの文脈から選んだ要素を、文書順に返す。
    fn select<'a>(&self, separator: Separator, context: ElementRef<'a>) -> Vec<ElementRef<'a>> {
        match separator {
            Separator::Child => {
                let matching = context
                    .child_elements()
                    .filter(|element| self.matches(*element));
                match self.position {
                    Some(position) => matching.skip(position.get() - 1).take(1).collect(),
                    None => matching.collect(),
                }
            }
            // 子孫のうち、親から数えた位置が合うもの。親は文脈の descendant-or-self に必ず入っている
            Separator::Descendant => context
                .descendants()
                .skip(1)
                .filter_map(ElementRef::wrap)
                .filter(|element| self.matches(*element) && self.is_at_position(*element))
                .collect(),
        }
    }

    fn is_at_position(&self, element: ElementRef<'_>) -> bool {
        let Some(position) = self.position else {
            return true;
        };
        let preceding = element
            .prev_siblings()
            .filter_map(ElementRef::wrap)
            .filter(|sibling| self.matches(*sibling))
            .count();
        preceding + 1 == position.get()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    use ego_tree::NodeId;
    use scraper::{ElementRef, Html};

    use super::XPath;
    use crate::test_support::{fixture, fixture_names, read_gzipped_json, without_test_files};

    fn texts(html: &str, xpath: &str) -> Vec<String> {
        let html = crate::html::parse(html);
        XPath::parse(xpath)
            .unwrap()
            .select(&html)
            .iter()
            .map(|element| element.text().collect())
            .collect()
    }

    #[test]
    fn child_step_selects_by_name_and_position() {
        let html = "<body><div><p>a</p><p>b</p></div></body>";

        assert_eq!(texts(html, "descendant-or-self::body/div/p[2]"), ["b"]);
    }

    #[test]
    fn child_step_without_position_selects_every_match() {
        let html = "<body><div><p>a</p><p>b</p></div></body>";

        assert_eq!(texts(html, "descendant-or-self::body/div/p"), ["a", "b"]);
    }

    #[test]
    fn position_counts_only_siblings_with_the_same_name() {
        let html = "<body><div><span>x</span><p>a</p><p>b</p></div></body>";

        assert_eq!(texts(html, "descendant-or-self::body/div/p[1]"), ["a"]);
    }

    #[test]
    fn position_is_counted_per_parent_when_there_are_several_contexts() {
        let html = "<body><div><p>a</p><p>b</p></div><div><p>c</p></div></body>";

        assert_eq!(texts(html, "descendant-or-self::body/div/p[1]"), ["a", "c"]);
    }

    #[test]
    fn descendant_step_counts_position_per_parent() {
        let html = "<body><div><p>a</p><p>b</p></div><section><p>c</p></section></body>";

        assert_eq!(texts(html, "descendant-or-self::body//p[1]"), ["a", "c"]);
    }

    #[test]
    fn descendant_step_does_not_select_the_context_itself() {
        let html = "<body><div><div>a</div></div></body>";

        assert_eq!(texts(html, "descendant-or-self::body/div//div"), ["a"]);
    }

    #[test]
    fn first_step_counts_position_along_the_axis_in_document_order() {
        let html = "<body><div><p>a</p></div><div><p>b</p><p>c</p></div></body>";

        assert_eq!(texts(html, "descendant-or-self::p[2]"), ["b"]);
    }

    #[test]
    fn first_step_includes_the_html_element_itself() {
        let html = "<html><body>a</body></html>";

        assert_eq!(texts(html, "descendant-or-self::html"), ["a"]);
    }

    #[test]
    fn results_are_in_document_order_without_duplicates() {
        let html = "<body><div><div><p>a</p></div><p>b</p></div></body>";

        assert_eq!(texts(html, "descendant-or-self::div//p"), ["a", "b"]);
    }

    #[test]
    fn child_step_after_nested_contexts_keeps_document_order() {
        let html = "<body><div><div><p>a</p></div><p>b</p></div></body>";

        assert_eq!(texts(html, "descendant-or-self::body//div/p"), ["a", "b"]);
    }

    #[test]
    fn missing_elements_select_nothing() {
        let html = "<body><div><p>a</p></div></body>";

        assert!(texts(html, "descendant-or-self::body/table").is_empty());
        assert!(texts(html, "descendant-or-self::body/div/p[2]").is_empty());
    }

    #[test]
    fn name_test_matches_foreign_elements_by_local_name() {
        let html = "<body><svg><g></g></svg><math><mi>x</mi></math></body>";

        assert_eq!(texts(html, "descendant-or-self::body/svg"), [""]);
        assert_eq!(texts(html, "descendant-or-self::math"), ["x"]);
    }

    #[test]
    fn rejects_syntax_outside_the_subset() {
        for xpath in [
            "",
            "/html/body",
            "//p",
            "body/p",
            "descendant::body",
            "descendant-or-self::",
            "descendant-or-self::body/",
            "descendant-or-self::body//",
            "descendant-or-self::body///p",
            "descendant-or-self::body/*",
            "descendant-or-self::body/p[0]",
            "descendant-or-self::body/p[]",
            "descendant-or-self::body/p[1",
            "descendant-or-self::body/p[1][2]",
            "descendant-or-self::body/p[@id]",
            "descendant-or-self::body/p[last()]",
            "descendant-or-self::body/text()",
            "descendant-or-self::body/../p",
            "descendant-or-self::body/p | descendant-or-self::body/div",
            "descendant-or-self::body /p",
        ] {
            assert!(XPath::parse(xpath).is_err(), "{xpath:?} should be rejected");
        }
    }

    /// html 要素から数えた位置のパス（`body[1]/div[2]`）を、木のすべての要素に付ける。
    fn locations(html: &Html) -> HashMap<NodeId, String> {
        fn walk(element: ElementRef<'_>, location: &str, out: &mut HashMap<NodeId, String>) {
            let mut positions = HashMap::<&str, usize>::new();
            for child in element.child_elements() {
                let name = child.value().name();
                let position = positions.entry(name).or_default();
                *position += 1;
                let child_location = if location.is_empty() {
                    format!("{name}[{position}]")
                } else {
                    format!("{location}/{name}[{position}]")
                };
                walk(child, &child_location, out);
                out.insert(child.id(), child_location);
            }
        }

        let mut out = HashMap::new();
        walk(html.root_element(), "", &mut out);
        out
    }

    /// `tests/xpath/expected.json.gz` は、PHP 版の DomCrawler で作った期待値
    /// （作り方は `tests/xpath/generate.php`）。
    #[test]
    fn selects_the_same_elements_as_php_on_the_fixtures() {
        if without_test_files() {
            return;
        }
        let expected = read_gzipped_json("xpath/expected.json.gz");
        let expected = expected.as_object().unwrap();
        assert_eq!(
            fixture_names(),
            expected.keys().cloned().collect(),
            "every fixture needs expectations"
        );

        let mut mismatches = Vec::new();
        let mut checked = 0;

        for (name, expected) in expected {
            let html = crate::html::parse(&fixture(name));
            let locations = locations(&html);
            let elements: HashMap<&str, ElementRef<'_>> = locations
                .iter()
                .map(|(id, location)| {
                    (
                        location.as_str(),
                        ElementRef::wrap(html.tree.get(*id).unwrap()).unwrap(),
                    )
                })
                .collect();

            let texts = expected["texts"].as_object().unwrap();
            let leaves: BTreeSet<&str> = elements
                .iter()
                .filter(|(location, element)| {
                    location.starts_with("body[1]/") && element.child_elements().next().is_none()
                })
                .map(|(location, _)| *location)
                .collect();
            if leaves != texts.keys().map(String::as_str).collect() {
                mismatches.push(format!("{name}: the leaf elements under body differ"));
            }
            for (location, text) in texts {
                let actual = elements
                    .get(location.as_str())
                    .map(|element| element.text().collect::<String>());
                if actual.as_deref() != text.as_str() {
                    mismatches.push(format!(
                        "{name}: {location}: expected {text:?}, got {actual:?}"
                    ));
                }
                checked += 1;
            }

            for case in expected["cases"].as_array().unwrap() {
                let xpath = case["xpath"].as_str().unwrap();
                let expected: Vec<&str> = case["elements"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                let actual: Vec<&str> = match XPath::parse(xpath) {
                    Ok(parsed) => parsed
                        .select(&html)
                        .iter()
                        .map(|element| locations[&element.id()].as_str())
                        .collect(),
                    Err(error) => {
                        mismatches.push(format!("{name}: {error}"));
                        continue;
                    }
                };
                if actual != expected {
                    mismatches.push(format!(
                        "{name}: {xpath}: expected {expected:?}, got {actual:?}"
                    ));
                }
                checked += 1;
            }
        }

        assert!(checked > 0);
        assert!(
            mismatches.is_empty(),
            "{} of {checked} differ:\n{}",
            mismatches.len(),
            mismatches
                .iter()
                .take(20)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

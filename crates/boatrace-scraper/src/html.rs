use html5ever::driver::{self, ParseOpts};
use html5ever::tendril::TendrilSink;
use html5ever::tree_builder::TreeBuilderOpts;
use scraper::{Html, HtmlTreeSink};

/// PHP 版（DomCrawler）と同じ木になるように、scripting を無効にして解析する。
///
/// [`Html::parse_document`] は scripting を有効にするので、`<noscript>` の中身が文字列になる。
/// PHP 版は中身を要素として組み立てるので、そのままでは要素の位置がずれる。
pub(crate) fn parse(source: &str) -> Html {
    let opts = ParseOpts {
        tree_builder: TreeBuilderOpts {
            scripting_enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };

    driver::parse_document(HtmlTreeSink::new(Html::new_document()), opts).one(source)
}

#[cfg(test)]
mod tests {
    use scraper::ElementRef;

    use super::parse;

    #[test]
    fn noscript_content_is_parsed_as_elements() {
        let html = parse("<body><noscript><iframe></iframe></noscript></body>");

        let noscript = html
            .root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .find(|element| element.value().name() == "noscript")
            .unwrap();

        assert_eq!(
            noscript
                .child_elements()
                .map(|element| element.value().name())
                .collect::<Vec<_>>(),
            ["iframe"]
        );
    }
}

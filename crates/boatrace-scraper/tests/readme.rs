//! README の「取得結果の例」が、フィクスチャを読んだ今の出力と合っていること。
//!
//! 出力が変わったら `UPDATE_README=1 cargo test -p boatrace-scraper --test readme` で書き直す。
//! 詰め方（`compact`）は boatrace-scraper-boatcast の `tests/readme.rs` と同じにしてある。片方を変えたら、
//! もう片方も同じに変えること。

mod common;

use std::future::Future;
use std::path::Path;
use std::time::Duration;

use boatrace_http::{Client, Transport, TransportError};
use boatrace_scraper::{odds, preview, program, result, stadium};
use boatrace_types::Stadium;
use bytes::Bytes;
use common::fixture;

/// 1行に収める幅（全角は2桁と数える）。
const WIDTH: usize = 110;

/// 1行の要素の並びを残す数。
const KEEP_LINES: usize = 6;

/// `{:#?}` の表示の1行か、括弧で囲まれたまとまり。
enum Node {
    Line(String),
    Block {
        open: String,
        children: Vec<Node>,
        close: String,
    },
}

fn parse(lines: &[&str], index: &mut usize) -> Vec<Node> {
    let mut nodes = Vec::new();
    while *index < lines.len() {
        let text = lines[*index].trim();
        if text.starts_with(['}', ']', ')']) {
            return nodes;
        }
        *index += 1;
        if text.ends_with(['{', '[', '(']) {
            let children = parse(lines, index);
            let close = lines[*index].trim().to_owned();
            *index += 1;
            nodes.push(Node::Block {
                open: text.to_owned(),
                children,
                close,
            });
        } else {
            nodes.push(Node::Line(text.to_owned()));
        }
    }
    nodes
}

fn width(text: &str) -> usize {
    text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

fn render(node: &Node, depth: usize) -> Vec<String> {
    let indent = "    ".repeat(depth);
    let Node::Block {
        open,
        children,
        close,
    } = node
    else {
        let Node::Line(text) = node else {
            unreachable!()
        };
        return vec![format!("{indent}{text}")];
    };
    let rendered: Vec<Vec<String>> = children
        .iter()
        .map(|child| render(child, depth + 1))
        .collect();
    if rendered.iter().all(|lines| lines.len() == 1) {
        let items: Vec<&str> = rendered
            .iter()
            .map(|lines| lines[0].trim().trim_end_matches(','))
            .collect();
        let line = if open.ends_with('{') {
            format!("{indent}{open} {} {close}", items.join(", "))
        } else {
            format!("{indent}{open}{}{close}", items.join(", "))
        };
        if width(&line) <= WIDTH {
            return vec![line];
        }
    }
    let mut lines = vec![format!("{indent}{open}")];
    let keep = if !open.ends_with('[') {
        rendered.len()
    } else if rendered.iter().all(|lines| lines.len() == 1) {
        KEEP_LINES
    } else {
        1
    };
    for child in rendered.iter().take(keep) {
        lines.extend(child.iter().cloned());
    }
    if rendered.len() > keep {
        let rest = rendered.len() - keep;
        let note = if keep == 1 {
            "同じ形なので省略"
        } else {
            "省略"
        };
        lines.push(format!("{indent}    // 残りの {rest} 件は{note}"));
    }
    lines.push(format!("{indent}{close}"));
    lines
}

/// `{:#?}` の表示を README 向けに詰める。中身が1行ずつのまとまり（`Some(…)`・`[…]`・`Name { … }`）は、
/// 幅に収まれば1行にまとめる。まとめられない並びは、1行の要素なら先頭の6件、複数行の要素なら先頭の1件だけを残す。
fn compact(debug: &str) -> String {
    let lines: Vec<&str> = debug.lines().collect();
    let mut index = 0;
    parse(&lines, &mut index)
        .iter()
        .flat_map(|node| render(node, 0))
        .collect::<Vec<_>>()
        .join("\n")
}

/// README の `<!-- output: name -->` と `<!-- /output -->` の間のコードブロックを、`outputs` と比べる。
/// `UPDATE_README` があれば、比べずに書き直す。
fn check_readme(outputs: &[(&str, String)]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    let mut readme = std::fs::read_to_string(&path).unwrap();
    let update = std::env::var_os("UPDATE_README").is_some();
    for (name, output) in outputs {
        let start_marker = format!("<!-- output: {name} -->\n");
        let start = readme
            .find(&start_marker)
            .unwrap_or_else(|| panic!("README に {start_marker:?} が無い"))
            + start_marker.len();
        let end = start
            + readme[start..]
                .find("<!-- /output -->")
                .expect("README に <!-- /output --> が無い");
        let block = format!("```text\n{output}\n```\n");
        if update {
            readme.replace_range(start..end, &block);
        } else {
            assert_eq!(
                readme[start..end],
                block,
                "README の {name} の出力が古い。UPDATE_README=1 cargo test -p boatrace-scraper --test readme で書き直す"
            );
        }
    }
    if update {
        std::fs::write(&path, readme).unwrap();
    }
}

/// オッズの5ページを、URL のページ名でフィクスチャから返す。
#[derive(Clone)]
struct Fixtures;

impl Transport for Fixtures {
    fn send(
        &self,
        request: http::Request<Bytes>,
    ) -> impl Future<Output = Result<http::Response<Bytes>, TransportError>> + Send {
        let page = request.uri().path().rsplit('/').next().unwrap().to_owned();
        let body = fixture(&format!("{page}.html"));
        async move { Ok(http::Response::new(Bytes::from(body))) }
    }
}

#[tokio::test]
async fn readme_outputs_match_the_fixtures() {
    let client = Client::builder()
        .interval(Duration::ZERO)
        .build_with(Fixtures);
    let date = "2026-08-01".parse().unwrap();
    let odds = odds::fetch(&client, date, Stadium::福岡, 1).await.unwrap();
    check_readme(&[
        (
            "stadium",
            compact(&format!("{:#?}", stadium::parse(&fixture("stadium.html")))),
        ),
        (
            "program",
            compact(&format!(
                "{:#?}",
                program::parse(&fixture("program.html"), 1)
            )),
        ),
        (
            "preview",
            compact(&format!("{:#?}", preview::parse(&fixture("preview.html")))),
        ),
        ("odds", compact(&format!("{odds:#?}"))),
        (
            "result",
            compact(&format!("{:#?}", result::parse(&fixture("result.html")))),
        ),
    ]);
}

#[test]
fn compact_joins_short_blocks_and_cuts_long_lists() {
    let long = "x".repeat(100);
    let debug = format!(
        "{:#?}",
        (Some(1), vec![[1, 2]; 20], vec![(long.clone(), 0); 3])
    );
    let mut expected = vec!["(", "    Some(1),", "    ["];
    expected.extend(["        [1, 2],"; 6]);
    expected.extend([
        "        // 残りの 14 件は省略",
        "    ],",
        "    [",
        "        (",
    ]);
    let long_line = format!("            \"{long}\",");
    expected.extend([
        long_line.as_str(),
        "            0,",
        "        ),",
        "        // 残りの 2 件は同じ形なので省略",
        "    ],",
        ")",
    ]);
    assert_eq!(compact(&debug), expected.join("\n"));
}

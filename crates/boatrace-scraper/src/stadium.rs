//! 開催場の一覧（`/owpc/pc/race/index?hd=日付`）。

use std::sync::LazyLock;

use boatrace_http::{Client, Transport};
use boatrace_types::Stadium;
use jiff::civil::Date;
use scraper::{ElementRef, Selector};

use crate::Error;
use crate::fetch::{get, index_url};

/// 一覧の表。ページで最初のものだけを読む。
static TABLE: LazyLock<Selector> = LazyLock::new(|| selector(".table1"));
/// 場名の画像を置いたセル。
static NAME_CELL: LazyLock<Selector> =
    LazyLock::new(|| selector("table tbody td.is-arrow1.is-fBold.is-fs15"));
static LINK: LazyLock<Selector> = LazyLock::new(|| selector("a"));
static IMAGE: LazyLock<Selector> = LazyLock::new(|| selector("img"));

fn selector(css: &str) -> Selector {
    Selector::parse(css).unwrap_or_else(|error| panic!("invalid selector {css:?}: {error}"))
}

/// その日の開催場の一覧のページを取得して読む。
///
/// # Errors
///
/// ページを取れなければエラーを返す。
pub async fn fetch<T: Transport>(client: &Client<T>, date: Date) -> Result<Vec<Stadium>, Error> {
    let html = get(client, &index_url(date)).await?;
    Ok(parse(&html))
}

/// 開催場の一覧のページから、開催している場をページに並ぶ順に返す。同じ場は最初の1回だけ返す。
///
/// 場名は、セルのリンクの中にある画像の `alt` から `>` を除いたもの。知らない場名のセルは飛ばす。
/// リンクの中に画像が無いセルも飛ばす。
#[must_use]
pub fn parse(html: &str) -> Vec<Stadium> {
    let html = crate::html::parse(html);
    let mut stadiums = Vec::new();

    let Some(table) = html.select(&TABLE).next() else {
        return stadiums;
    };

    for cell in table.select(&NAME_CELL) {
        let stadium = image_alt(cell).and_then(|name| Stadium::from_name(&name.replace('>', "")));
        if let Some(stadium) = stadium
            && !stadiums.contains(&stadium)
        {
            stadiums.push(stadium);
        }
    }
    stadiums
}

/// セルのリンクの中で、最初の画像の `alt`。
fn image_alt(cell: ElementRef<'_>) -> Option<&str> {
    cell.select(&LINK)
        .flat_map(|link| link.select(&IMAGE))
        .next()?
        .value()
        .attr("alt")
}

#[cfg(test)]
mod tests {
    use boatrace_types::Stadium;

    use super::parse;

    fn page(cells: &[String]) -> String {
        format!(
            r#"<!DOCTYPE html><body><div class="table1"><table><tbody>{}</tbody></table></div></body>"#,
            cells
                .iter()
                .map(|cell| format!("<tr>{cell}</tr>"))
                .collect::<String>()
        )
    }

    fn cell(alt: &str) -> String {
        format!(
            r#"<td class="is-arrow1 is-fBold is-fs15"><a href="/"><img src="/a.png" alt="{alt}"></a></td>"#
        )
    }

    #[test]
    fn returns_stadiums_in_page_order() {
        let html = page(&[cell("福岡"), cell("桐生"), cell("大村")]);
        assert_eq!(parse(&html), [Stadium::福岡, Stadium::桐生, Stadium::大村]);
    }

    #[test]
    fn keeps_each_stadium_once_at_its_first_position() {
        let html = page(&[cell("福岡"), cell("桐生"), cell("福岡")]);
        assert_eq!(parse(&html), [Stadium::福岡, Stadium::桐生]);
    }

    #[test]
    fn removes_greater_than_signs_from_the_name() {
        let html = page(&[cell("&gt;福岡&gt;")]);
        assert_eq!(parse(&html), [Stadium::福岡]);
    }

    #[test]
    fn skips_cells_without_a_known_name() {
        let html = page(&[
            cell("新スタジアム"),
            cell(""),
            cell("&gt;"),
            // 空白は削らない（PHP 版と同じ）
            cell(" 津"),
            r#"<td class="is-arrow1 is-fBold is-fs15"><a href="/"><img src="/a.png"></a></td>"#
                .to_owned(),
            cell("唐津"),
        ]);
        assert_eq!(parse(&html), [Stadium::唐津]);
    }

    /// PHP 版はここで例外を投げ、一覧全体が取れなくなる。
    #[test]
    fn skips_cells_without_a_linked_image() {
        let html = page(&[
            r#"<td class="is-arrow1 is-fBold is-fs15">桐生</td>"#.to_owned(),
            r#"<td class="is-arrow1 is-fBold is-fs15"><img src="/a.png" alt="戸田"></td>"#
                .to_owned(),
            cell("福岡"),
        ]);
        assert_eq!(parse(&html), [Stadium::福岡]);
    }

    #[test]
    fn reads_the_first_image_under_a_link() {
        let html = page(&[
            r#"<td class="is-arrow1 is-fBold is-fs15"><a href="/">桐生</a><a href="/"><img alt="戸田"><img alt="福岡"></a></td>"#
                .to_owned(),
        ]);
        assert_eq!(parse(&html), [Stadium::戸田]);
    }

    #[test]
    fn reads_only_cells_with_all_three_classes() {
        let html = page(&[
            r#"<td class="is-arrow1 is-fBold"><a href="/"><img alt="桐生"></a></td>"#.to_owned(),
            r#"<td class="is-fs15 x is-fBold  is-arrow1"><a href="/"><img alt="福岡"></a></td>"#
                .to_owned(),
        ]);
        assert_eq!(parse(&html), [Stadium::福岡]);
    }

    #[test]
    fn reads_only_the_first_table() {
        let first = page(&[cell("福岡")]);
        let second = page(&[cell("桐生")]);
        assert_eq!(parse(&format!("{first}{second}")), [Stadium::福岡]);
    }

    #[test]
    fn returns_nothing_without_the_table() {
        assert_eq!(parse("<!DOCTYPE html><body><p>no races</p></body>"), []);
    }
}

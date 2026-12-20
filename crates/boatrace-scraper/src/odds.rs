//! オッズ（`/owpc/pc/race/odds3t?hd=日付&jcd=場&rno=レース` など5ページ）。
//!
//! ページごとに読む関数がある。どれも組番とオッズの対を、組番の辞書順に並べて返す（3連単なら `1-2-3`, `1-2-4`, …,
//! `6-5-4`）。組番は艇番の並びで、3連単・2連単は着順の順、3連複・2連複・拡連複は小さい順。データの無いページでも、
//! すべての組番をオッズ `None` で返す。
//!
//! オッズは、セルの文字列（ほかのページと同じく全角を半角にしたもの）が数のときだけ読み、それ以外（欠場艇の組の
//! 空欄など）は `None` にする。

use boatrace_http::{Client, Transport};
use boatrace_text::{to_float_or_null, trim};
use boatrace_types::Stadium;
pub use boatrace_types::{Odds, OddsRange, RangeOdds};
use jiff::civil::Date;
use scraper::Html;

use crate::Error;
use crate::fetch::{get, race_url};
use crate::filter::by_xpath;

/// 2連単・2連複のページのオッズ。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ExactaAndQuinella {
    /// 2連単（30組）
    pub exacta: Vec<Odds<2>>,
    /// 2連複（15組）
    pub quinella: Vec<Odds<2>>,
}

/// 単勝・複勝のページのオッズ。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct WinAndPlace {
    /// 単勝（6艇）
    pub win: Vec<Odds<1>>,
    /// 複勝（6艇）
    pub place: Vec<RangeOdds<1>>,
}

/// オッズのページ。PHP 版が取る順。
const PAGES: [&str; 5] = ["odds3t", "odds3f", "odds2tf", "oddsk", "oddstf"];

/// 1レースのすべての賭式のオッズ。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RaceOdds {
    /// 3連単（120組）
    pub trifecta: Vec<Odds<3>>,
    /// 3連複（20組）
    pub trio: Vec<Odds<3>>,
    /// 2連単（30組）
    pub exacta: Vec<Odds<2>>,
    /// 2連複（15組）
    pub quinella: Vec<Odds<2>>,
    /// 拡連複（15組）
    pub quinella_place: Vec<RangeOdds<2>>,
    /// 単勝（6艇）
    pub win: Vec<Odds<1>>,
    /// 複勝（6艇）
    pub place: Vec<RangeOdds<1>>,
}

/// レースのオッズの5ページ（`odds3t`・`odds3f`・`odds2tf`・`oddsk`・`oddstf`）を、この順に取得して読む。
/// 5回取得するので、間隔のぶん（平均で4秒）時間がかかる。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ページを1つでも取れなければエラーを返す。レース番号は、待つ前に確かめる。
pub async fn fetch<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<RaceOdds, Error> {
    // 取り始める前に、レース番号を確かめる
    let [trifecta, trio, pairs, quinella_place, singles] =
        PAGES.map(|page| race_url(page, date, stadium, race_number));
    let trifecta = parse_trifecta(&get(client, &trifecta?).await?);
    let trio = parse_trio(&get(client, &trio?).await?);
    let pairs = parse_exacta_and_quinella(&get(client, &pairs?).await?);
    let quinella_place = parse_quinella_place(&get(client, &quinella_place?).await?);
    let singles = parse_win_and_place(&get(client, &singles?).await?);
    Ok(RaceOdds {
        trifecta,
        trio,
        exacta: pairs.exacta,
        quinella: pairs.quinella,
        quinella_place,
        win: singles.win,
        place: singles.place,
    })
}

/// 3連単のページ（`odds3t`）から、120組のオッズを読む。
#[must_use]
pub fn parse_trifecta(html: &str) -> Vec<Odds<3>> {
    let page = Page::new(html);
    let mut odds = Vec::with_capacity(120);
    for first in ENTRY_NUMBERS {
        for (second_index, second) in entry_numbers_except([first]).enumerate() {
            for (third_index, third) in entry_numbers_except([first, second]).enumerate() {
                // 2着ごとのまとまりの最初の行だけ、2着のセルが1つ多い
                let column = if third_index == 0 {
                    3 * first
                } else {
                    2 * first
                };
                let cell = page.cell(7, second_index * 4 + third_index + 1, column);
                odds.push(page.odds([first, second, third], &cell));
            }
        }
    }
    odds
}

/// 3連複のページ（`odds3f`）から、20組のオッズを読む。
#[must_use]
pub fn parse_trio(html: &str) -> Vec<Odds<3>> {
    let page = Page::new(html);
    ascending_triples()
        .map(|[first, second, third]| {
            // 2番目の艇ごとのまとまりの最初の行だけ、2番目の艇のセルが1つ多い
            let column = if third == second + 1 {
                3 * first
            } else {
                2 * first
            };
            let cell = page.cell(7, ascending_pair_row(second, third), column);
            page.odds([first, second, third], &cell)
        })
        .collect()
}

/// 2連単・2連複のページ（`odds2tf`）から、オッズを読む。
#[must_use]
pub fn parse_exacta_and_quinella(html: &str) -> ExactaAndQuinella {
    let page = Page::new(html);
    let exacta = ENTRY_NUMBERS
        .flat_map(|first| {
            entry_numbers_except([first])
                .enumerate()
                .map(move |(second_index, second)| (first, second_index, second))
        })
        .map(|(first, second_index, second)| {
            page.odds([first, second], &page.cell(7, second_index + 1, 2 * first))
        })
        .collect();
    let quinella = ascending_pairs()
        .map(|[first, second]| {
            let cell = page.cell(9, usize::from(second) - 1, 2 * first);
            page.odds([first, second], &cell)
        })
        .collect();
    ExactaAndQuinella { exacta, quinella }
}

/// 拡連複のページ（`oddsk`）から、15組のオッズを読む。
#[must_use]
pub fn parse_quinella_place(html: &str) -> Vec<RangeOdds<2>> {
    let page = Page::new(html);
    ascending_pairs()
        .map(|[first, second]| {
            let cell = page.cell(7, usize::from(second) - 1, 2 * first);
            page.range_odds([first, second], &cell)
        })
        .collect()
}

/// 単勝・複勝のページ（`oddstf`）から、オッズを読む。
#[must_use]
pub fn parse_win_and_place(html: &str) -> WinAndPlace {
    let page = Page::new(html);
    let win = ENTRY_NUMBERS
        .map(|entry_number| page.odds([entry_number], &page.single_cell(1, entry_number)))
        .collect();
    let place = ENTRY_NUMBERS
        .map(|entry_number| page.range_odds([entry_number], &page.single_cell(2, entry_number)))
        .collect();
    WinAndPlace { win, place }
}

const BASE_XPATH: &str = "descendant-or-self::body/main/div/div/div";

const ENTRY_NUMBERS: std::ops::RangeInclusive<u8> = 1..=6;

/// オッズのページ。
struct Page {
    html: Html,
    /// 場・開催によってセクションが1つずれる
    level: usize,
}

impl Page {
    fn new(html: &str) -> Self {
        let html = crate::html::parse(html);
        let level =
            usize::from(by_xpath(&html, &format!("{BASE_XPATH}/div[2]/div[3]/ul/li")).is_some());
        Self { html, level }
    }

    /// 組番ごとの表のセル。`section` はずれていないページでのセクションの位置。
    fn cell(&self, section: usize, row: usize, column: u8) -> String {
        format!(
            "{BASE_XPATH}/div[2]/div[{}]/table/tbody/tr[{row}]/td[{column}]",
            self.level + section
        )
    }

    /// 単勝（`block` が 1）・複勝（2）の表のセル。
    fn single_cell(&self, block: usize, entry_number: u8) -> String {
        format!(
            "{BASE_XPATH}/div[2]/div[{}]/div[{block}]/div[2]/table/tbody[{entry_number}]/tr/td[3]",
            self.level + 6
        )
    }

    fn odds<const N: usize>(&self, combination: [u8; N], cell: &str) -> Odds<N> {
        Odds::new(
            combination,
            parse_odds(by_xpath(&self.html, cell).as_deref()),
        )
    }

    fn range_odds<const N: usize>(&self, combination: [u8; N], cell: &str) -> RangeOdds<N> {
        RangeOdds::new(
            combination,
            parse_range(by_xpath(&self.html, cell).as_deref()),
        )
    }
}

/// `excluded` 以外の艇番を小さい順に。
fn entry_numbers_except<const N: usize>(excluded: [u8; N]) -> impl Iterator<Item = u8> {
    ENTRY_NUMBERS.filter(move |entry_number| !excluded.contains(entry_number))
}

/// 小さい順の2艇の組を、辞書順に。
fn ascending_pairs() -> impl Iterator<Item = [u8; 2]> {
    ENTRY_NUMBERS.flat_map(|first| (first + 1..=6).map(move |second| [first, second]))
}

/// 小さい順の3艇の組を、辞書順に。
fn ascending_triples() -> impl Iterator<Item = [u8; 3]> {
    ascending_pairs()
        .flat_map(|[first, second]| (second + 1..=6).map(move |third| [first, second, third]))
}

/// 3連複の表で、2番目と3番目の艇の組（`second` は 2 以上）が載る行。行は2艇の組の辞書順に並ぶ。
fn ascending_pair_row(second: u8, third: u8) -> usize {
    ascending_pairs()
        .filter(|&[first, _]| first >= 2)
        .position(|pair| pair == [second, third])
        .map_or(0, |index| index + 1)
}

/// オッズのセルの文字列を読む。PHP 版の `OddsFilter::byXPath` に当たる。
fn parse_odds(value: Option<&str>) -> Option<f64> {
    to_float_or_null(value?, "")
}

/// 幅のあるオッズのセルの文字列（`1.7-2.4`）を読む。PHP 版の `OddsFilter::byXPathAsRange` に当たる。
fn parse_range(value: Option<&str>) -> Option<OddsRange> {
    let mut limits = value?.split('-');
    let (Some(lower_limit), Some(upper_limit), None) =
        (limits.next(), limits.next(), limits.next())
    else {
        return None;
    };
    Some(OddsRange::new(
        to_float_or_null(trim(lower_limit), "")?,
        to_float_or_null(trim(upper_limit), "")?,
    ))
}

#[cfg(test)]
mod tests {
    use super::{OddsRange, parse_odds, parse_range};

    fn range(lower_limit: f64, upper_limit: f64) -> OddsRange {
        OddsRange::new(lower_limit, upper_limit)
    }

    #[test]
    fn odds_are_read_only_from_a_number() {
        assert_eq!(parse_odds(Some("1.1")), Some(1.1));
        assert_eq!(parse_odds(Some("355.5")), Some(355.5));
        assert_eq!(parse_odds(Some("0.0")), Some(0.0));
        assert_eq!(parse_odds(Some("")), None);
        assert_eq!(parse_odds(Some("欠場")), None);
        assert_eq!(parse_odds(None), None);
    }

    #[test]
    fn range_is_read_from_two_numbers_around_a_hyphen() {
        assert_eq!(parse_range(Some("1.7-2.4")), Some(range(1.7, 2.4)));
        assert_eq!(parse_range(Some("1.0 - 1.0")), Some(range(1.0, 1.0)));
    }

    #[test]
    fn range_is_none_unless_both_limits_are_numbers() {
        assert_eq!(parse_range(Some("1.7-")), None);
        assert_eq!(parse_range(Some("-2.4")), None);
        assert_eq!(parse_range(Some("1.7")), None);
        assert_eq!(parse_range(Some("1.7-2.4-3.1")), None);
        assert_eq!(parse_range(Some(" ")), None);
        assert_eq!(parse_range(None), None);
    }
}

//! オッズ（`/txt/場/bc_kakutei_od{1,2,3}_日付_場_レース.txt` など）。
//!
//! 3つのファイル（1：3連複・拡連複・単勝・複勝、2：2連単・2連複、3：3連単）を、それぞれ確定から取り、無ければ
//! 発売中（⚠️ 票数と違い `smt`）を取る。並びは票数と同じだが、合計の行が無いぶん行の位置がずれる。
//!
//! - オッズは最低でも 1.0 倍なので、1.0 未満は `None` にする。発売直後でまだ1票も無い間は、すべての組番が `0.0`
//!   と書かれているため（空欄ではない）。票数の 0 とは扱いが逆になる
//! - 返還艇を含んで成立しない組番は空のセルで、`None` になる
//! - 拡連複と複勝は「下限・区切り（`～`）・上限」の3つのセルで1組。返還艇を含む組は3つとも空になって区切りごと
//!   消えるので、文字ではなく位置で読む

use boatrace_http::{Client, Transport};
use boatrace_text::to_float_or_null;
use boatrace_types::{Odds, OddsRange, RangeOdds, Stadium};
use jiff::civil::Date;

use crate::Error;
use crate::combination::{ascending2, ascending3, permutations2, permutations3, singles};
use crate::file::{Kind, Rows, Source, cell, request_all};

/// 1レースのすべての賭式のオッズ。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RaceOdds {
    /// ファイルごとの出どころ。`sources[0]` が1つ目のファイル（3連複・拡連複・単勝・複勝）、`[1]` が2つ目（2連単・
    /// 2連複）、`[2]` が3つ目（3連単）
    pub sources: [Source; 3],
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

impl RaceOdds {
    /// 3つのファイルがすべて確定か。まだ1票も無いかは「確定でなく、オッズがすべて `None`」で見る。
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.sources.iter().all(Source::is_fixed)
    }
}

/// レースのオッズを取得して読む。ファイルごとに確定から取り、無ければ発売中を取る（ファイル1つにつき1〜2回）。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ファイルを取れなければエラーを返す。レース番号は、待つ前に確かめる。
pub async fn fetch<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<RaceOdds, Error> {
    Ok(read(
        request_all(client, Kind::Odds, (date, stadium, race_number), false).await?,
    ))
}

/// レースのオッズを、確定を取らずに発売中だけを取得して読む（ファイル1つにつき1回）。締切前に取り直すとき向け。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ファイルを取れなければエラーを返す。レース番号は、待つ前に確かめる。
pub async fn fetch_on_sale<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<RaceOdds, Error> {
    Ok(read(
        request_all(client, Kind::Odds, (date, stadium, race_number), true).await?,
    ))
}

/// 3つのファイルの行から読む。各艇の行（3連単・2連単）は、行の頭に1着の艇の選手名の列がある。
///
/// | ファイル | 行（0 から） | 中身 |
/// |---|---|---|
/// | 1 | 2 | 3連複 |
/// | 1 | 3 | 拡連複（下限・区切り・上限） |
/// | 1 | 4 | 単勝 |
/// | 1 | 5・6 | 複勝の下限（7行目と重なるので読まない）・選手名 |
/// | 1 | 7 | 複勝（下限・区切り・上限） |
/// | 2 | 2〜7 | 1着の艇ごとの2連単 |
/// | 2 | 8 | 2連複 |
/// | 3 | 2〜7 | 1着の艇ごとの3連単 |
fn read(files: [(Rows, Source); 3]) -> RaceOdds {
    let [
        (other, other_source),
        (two_way, two_way_source),
        (three_way, three_way_source),
    ] = files;
    let odds = |rows: &Rows, row: usize, column: usize| {
        cell(rows, row, column)
            .and_then(|odds| to_float_or_null(odds, ""))
            .filter(|odds| *odds >= 1.0)
    };
    // 1行に、同じ1着の組番が並ぶ（3連単は20組、2連単は5組）
    let by_first = |rows: &Rows, index: usize, first: u8, per_row: usize| {
        odds(rows, usize::from(first) + 1, index % per_row + 1)
    };
    // 下限・区切り・上限の3つのセルで1組。どちらかが読めなければ `None`
    let range = |row: usize, index: usize| {
        Some(OddsRange::new(
            odds(&other, row, index * 3)?,
            odds(&other, row, index * 3 + 2)?,
        ))
    };

    RaceOdds {
        sources: [other_source, two_way_source, three_way_source],
        trifecta: permutations3()
            .enumerate()
            .map(|(index, combination)| {
                Odds::new(combination, by_first(&three_way, index, combination[0], 20))
            })
            .collect(),
        trio: ascending3()
            .enumerate()
            .map(|(index, combination)| Odds::new(combination, odds(&other, 2, index)))
            .collect(),
        exacta: permutations2()
            .enumerate()
            .map(|(index, combination)| {
                Odds::new(combination, by_first(&two_way, index, combination[0], 5))
            })
            .collect(),
        quinella: ascending2()
            .enumerate()
            .map(|(index, combination)| Odds::new(combination, odds(&two_way, 8, index)))
            .collect(),
        quinella_place: ascending2()
            .enumerate()
            .map(|(index, combination)| RangeOdds::new(combination, range(3, index)))
            .collect(),
        win: singles()
            .enumerate()
            .map(|(index, combination)| Odds::new(combination, odds(&other, 4, index)))
            .collect(),
        place: singles()
            .enumerate()
            .map(|(index, combination)| RangeOdds::new(combination, range(7, index)))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use boatrace_types::{Absence, OddsRange};

    use super::read;
    use crate::file::{Rows, Source};

    fn rows(text: &str) -> Rows {
        text.lines()
            .map(|line| line.split('\t').map(str::to_owned).collect())
            .collect()
    }

    fn odds(od1: &str) -> super::RaceOdds {
        let absent = || (Rows::new(), Source::Absent(Absence::未公開));
        read([
            (rows(od1), Source::Absent(Absence::未公開)),
            absent(),
            absent(),
        ])
    }

    /// 発売直後でまだ1票も無い間は `0.0` と書かれるので、1.0 倍未満は `None`
    #[test]
    fn odds_below_one_are_none() {
        let odds = odds("data=\n1\n\n\n1.0\t0.0\t0.9\t1.1\n");
        let win: Vec<Option<f64>> = odds.win.iter().map(|odds| odds.odds).collect();
        assert_eq!(win, [Some(1.0), None, None, Some(1.1), None, None]);
    }

    /// ⚠️ 下限と上限のどちらかしか読めない組は、両方 `None` にする。PHP 版は読めた方だけを残す（実際のファイルでは、
    /// 両方そろうか、返還で両方空になるかで、片方だけのことは無い）
    #[test]
    fn a_range_with_only_one_readable_limit_is_none() {
        let odds = odds("data=\n1\n\n1.2\t～\t0.5\t1.3\t～\t1.6\n\n\n\n0.5\t～\t1.5\n");
        assert_eq!(odds.quinella_place[0].odds, None);
        assert_eq!(odds.quinella_place[1].odds, Some(OddsRange::new(1.3, 1.6)));
        assert_eq!(odds.place[0].odds, None);
    }
}

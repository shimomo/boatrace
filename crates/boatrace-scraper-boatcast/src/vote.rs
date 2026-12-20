//! 発売票数（`/txt/場/bc_kakutei_hyousu{1,2,3}_日付_場_レース.txt` など）。
//!
//! 3つのファイル（1：3連複・拡連複・単勝・複勝、2：2連単・2連複、3：3連単）を、それぞれ確定から取り、無ければ
//! 発売中（`api`）を取る。票数は数として読めなければ `None`。0票は正常な値なので 0 のまま返す。

use boatrace_http::{Client, Transport};
use boatrace_text::to_int_or_null;
use boatrace_types::Stadium;
use jiff::civil::Date;

use crate::Error;
use crate::combination::{ascending2, ascending3, permutations2, permutations3, singles};
use crate::file::{Kind, Rows, Source, cell, request_all};

/// 1レースの発売票数。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RaceVotes {
    /// ファイルごとの出どころ。`sources[0]` が1つ目のファイル（3連複・拡連複・単勝・複勝）、`[1]` が2つ目（2連単・
    /// 2連複）、`[2]` が3つ目（3連単）
    pub sources: [Source; 3],
    /// 3連単（120組）
    pub trifecta: Vec<Vote<3>>,
    /// 3連複（20組）
    pub trio: Vec<Vote<3>>,
    /// 2連単（30組）
    pub exacta: Vec<Vote<2>>,
    /// 2連複（15組）
    pub quinella: Vec<Vote<2>>,
    /// 拡連複（15組）
    pub quinella_place: Vec<Vote<2>>,
    /// 単勝（6艇）
    pub win: Vec<Vote<1>>,
    /// 複勝（6艇）
    pub place: Vec<Vote<1>>,
    /// 賭式ごとの合計
    pub totals: VoteTotals,
}

impl RaceVotes {
    /// 3つのファイルがすべて確定か。発売中でまだ票が無ければ、票数は `Some(0)` になる（`None` になるのは、ファイルを
    /// 読めなかったか、セルが数でなかったとき）。
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.sources.iter().all(Source::is_fixed)
    }
}

/// 組番1つぶんの票数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Vote<const N: usize> {
    /// 組番（艇番の並び）。3連単・2連単は着順の順、3連複・2連複・拡連複は小さい順
    pub combination: [u8; N],
    /// 票数。数として読めなければ `None`
    pub votes: Option<i64>,
}

/// 賭式ごとの票数の合計。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct VoteTotals {
    /// 3連単
    pub trifecta: VoteTotal,
    /// 3連複
    pub trio: VoteTotal,
    /// 2連単
    pub exacta: VoteTotal,
    /// 2連複
    pub quinella: VoteTotal,
    /// 拡連複
    pub quinella_place: VoteTotal,
    /// 単勝
    pub win: VoteTotal,
    /// 複勝
    pub place: VoteTotal,
}

/// 票数の合計。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct VoteTotal {
    /// 発売票数
    pub total: Option<i64>,
    /// 返還票数
    pub refunded: Option<i64>,
    /// 有効票数
    pub effective: Option<i64>,
}

/// レースの発売票数を取得して読む。ファイルごとに確定から取り、無ければ発売中を取る（ファイル1つにつき1〜2回）。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ファイルを取れなければエラーを返す。レース番号は、待つ前に確かめる。
pub async fn fetch<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<RaceVotes, Error> {
    Ok(read(
        request_all(client, Kind::Vote, (date, stadium, race_number), false).await?,
    ))
}

/// レースの発売票数を、確定を取らずに発売中だけを取得して読む（ファイル1つにつき1回）。締切前に取り直すとき向け。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ファイルを取れなければエラーを返す。レース番号は、待つ前に確かめる。
pub async fn fetch_on_sale<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<RaceVotes, Error> {
    Ok(read(
        request_all(client, Kind::Vote, (date, stadium, race_number), true).await?,
    ))
}

/// 3つのファイルの行から読む。各艇の行（3連単・2連単）は、行の頭に1着の艇の選手名の列がある。
///
/// | ファイル | 行（0 から） | 中身 |
/// |---|---|---|
/// | 1 | 2・3 | 3連複・その合計 |
/// | 1 | 4・5 | 拡連複・その合計 |
/// | 1 | 6・7 | 単勝・その合計 |
/// | 1 | 8・9 | 複勝・その合計 |
/// | 2 | 2〜7・8 | 1着の艇ごとの2連単・その合計 |
/// | 2 | 9・10 | 2連複・その合計 |
/// | 3 | 2〜7・8 | 1着の艇ごとの3連単・その合計 |
fn read(files: [(Rows, Source); 3]) -> RaceVotes {
    let [
        (other, other_source),
        (two_way, two_way_source),
        (three_way, three_way_source),
    ] = files;
    let votes = |rows: &Rows, row: usize, column: usize| {
        cell(rows, row, column).and_then(|votes| to_int_or_null(votes, ""))
    };
    // 1行に、同じ1着の組番が並ぶ（3連単は20組、2連単は5組）
    let by_first = |rows: &Rows, index: usize, first: u8, per_row: usize| {
        votes(rows, usize::from(first) + 1, index % per_row + 1)
    };
    let total = |rows: &Rows, row: usize| VoteTotal {
        total: votes(rows, row, 0),
        refunded: votes(rows, row, 1),
        effective: votes(rows, row, 2),
    };

    RaceVotes {
        sources: [other_source, two_way_source, three_way_source],
        trifecta: collect(permutations3(), |index, [first, ..]| {
            by_first(&three_way, index, first, 20)
        }),
        trio: collect(ascending3(), |index, _| votes(&other, 2, index)),
        exacta: collect(permutations2(), |index, [first, _]| {
            by_first(&two_way, index, first, 5)
        }),
        quinella: collect(ascending2(), |index, _| votes(&two_way, 9, index)),
        quinella_place: collect(ascending2(), |index, _| votes(&other, 4, index)),
        win: collect(singles(), |index, _| votes(&other, 6, index)),
        place: collect(singles(), |index, _| votes(&other, 8, index)),
        totals: VoteTotals {
            trifecta: total(&three_way, 8),
            trio: total(&other, 3),
            exacta: total(&two_way, 8),
            quinella: total(&two_way, 10),
            quinella_place: total(&other, 5),
            win: total(&other, 7),
            place: total(&other, 9),
        },
    }
}

/// 組番を順に並べ、`index` 番目（0 から）の票数を `votes` で読む。
fn collect<const N: usize>(
    combinations: impl Iterator<Item = [u8; N]>,
    votes: impl Fn(usize, [u8; N]) -> Option<i64>,
) -> Vec<Vote<N>> {
    combinations
        .enumerate()
        .map(|(index, combination)| Vote {
            combination,
            votes: votes(index, combination),
        })
        .collect()
}

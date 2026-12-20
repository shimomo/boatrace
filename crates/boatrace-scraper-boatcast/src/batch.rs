//! 一括取得。
//!
//! その日に開催している場（[`crate::stadium::fetch`] で開催一覧を取る）と、指定した場の重なり × 指定したレースを、
//! 場ごとにレースの順に1つずつ取る。場を空にすると24場すべて、レースを空にすると 1〜12R すべてが対象になる（同じ場・
//! レースを2回書いても1回だけ取る）。間隔は [`Client`] があけるので、並行には取らない。対象の決め方と進み具合の
//! 知らせ方は、boatrace-scraper の `batch` と同じにしてある。
//!
//! 1レースが取れなくても止めず、レースごとに結果（[`Item::result`]）を返す。止めるのは、開催一覧を取れなかったとき
//! （対象を決められない）だけ。進み具合は [`Progress`] に知らせる。

use std::future::Future;

use boatrace_http::{Client, Progress, Transport};
use boatrace_types::Stadium;
use jiff::civil::Date;

use crate::odds::RaceOdds;
use crate::time::OriginalTimes;
use crate::vote::RaceVotes;
use crate::{Error, odds, stadium, time, vote};

/// 一括取得の1レースぶん。
#[derive(Debug)]
#[non_exhaustive]
pub struct Item<T> {
    /// 場
    pub stadium: Stadium,
    /// レース番号（指定したまま。1〜12 でなければ `result` が `Err`）
    pub race_number: u8,
    /// 取れた値か、取れなかった理由
    pub result: Result<T, Error>,
}

/// オリジナル展示を一括で取る。
///
/// # Errors
///
/// その日の開催一覧を取れなければエラーを返す。1レースが取れないときは、そのレースの [`Item::result`] がエラーになる。
pub async fn times<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadiums: &[Stadium],
    race_numbers: &[u8],
    progress: &impl Progress,
) -> Result<Vec<Item<OriginalTimes>>, Error> {
    run(
        client,
        date,
        (stadiums, race_numbers),
        "オリジナル展示データ",
        progress,
        |stadium, race_number| time::fetch(client, date, stadium, race_number),
    )
    .await
}

/// 発売票数を一括で取る（1レースにつきファイル3つ。確定が無ければ発売中も取る）。
///
/// # Errors
///
/// その日の開催一覧を取れなければエラーを返す。1レースが取れないときは、そのレースの [`Item::result`] がエラーになる。
pub async fn votes<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadiums: &[Stadium],
    race_numbers: &[u8],
    progress: &impl Progress,
) -> Result<Vec<Item<RaceVotes>>, Error> {
    run(
        client,
        date,
        (stadiums, race_numbers),
        "発売票数",
        progress,
        |stadium, race_number| vote::fetch(client, date, stadium, race_number),
    )
    .await
}

/// 発売票数を、確定を取らずに発売中だけ一括で取る（1レースにつきファイル3つ）。
///
/// # Errors
///
/// その日の開催一覧を取れなければエラーを返す。1レースが取れないときは、そのレースの [`Item::result`] がエラーになる。
pub async fn votes_on_sale<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadiums: &[Stadium],
    race_numbers: &[u8],
    progress: &impl Progress,
) -> Result<Vec<Item<RaceVotes>>, Error> {
    run(
        client,
        date,
        (stadiums, race_numbers),
        "発売票数",
        progress,
        |stadium, race_number| vote::fetch_on_sale(client, date, stadium, race_number),
    )
    .await
}

/// オッズを一括で取る（1レースにつきファイル3つ。確定が無ければ発売中も取る）。
///
/// # Errors
///
/// その日の開催一覧を取れなければエラーを返す。1レースが取れないときは、そのレースの [`Item::result`] がエラーになる。
pub async fn odds<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadiums: &[Stadium],
    race_numbers: &[u8],
    progress: &impl Progress,
) -> Result<Vec<Item<RaceOdds>>, Error> {
    run(
        client,
        date,
        (stadiums, race_numbers),
        "オッズ",
        progress,
        |stadium, race_number| odds::fetch(client, date, stadium, race_number),
    )
    .await
}

/// オッズを、確定を取らずに発売中だけ一括で取る（1レースにつきファイル3つ）。
///
/// # Errors
///
/// その日の開催一覧を取れなければエラーを返す。1レースが取れないときは、そのレースの [`Item::result`] がエラーになる。
pub async fn odds_on_sale<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadiums: &[Stadium],
    race_numbers: &[u8],
    progress: &impl Progress,
) -> Result<Vec<Item<RaceOdds>>, Error> {
    run(
        client,
        date,
        (stadiums, race_numbers),
        "オッズ",
        progress,
        |stadium, race_number| odds::fetch_on_sale(client, date, stadium, race_number),
    )
    .await
}

/// 1〜12R すべて（レースを指定しないとき）。
const ALL_RACE_NUMBERS: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

/// 開催している場を取り、対象のレースを1つずつ `fetch` で取る。PHP 版の `IteratesBatchTargets` に当たる。
async fn run<T, V, F, Fut>(
    client: &Client<T>,
    date: Date,
    (stadiums, race_numbers): (&[Stadium], &[u8]),
    label: &str,
    progress: &impl Progress,
    fetch: F,
) -> Result<Vec<Item<V>>, Error>
where
    T: Transport,
    F: Fn(Stadium, u8) -> Fut,
    Fut: Future<Output = Result<V, Error>>,
{
    let holding = stadium::fetch(client, date).await?;
    let targets = targets(stadiums, race_numbers, &holding);

    progress.start(label, targets.len());
    let mut items = Vec::with_capacity(targets.len());
    for &(stadium, race_number) in &targets {
        items.push(Item {
            stadium,
            race_number,
            result: fetch(stadium, race_number).await,
        });
        progress.advance();
    }
    progress.finish(label, targets.len());
    Ok(items)
}

/// 取るレース。指定した場（空ならすべて）のうち開催している場 × 指定したレース（空ならすべて）を、場ごとにレースの
/// 順に。同じ場・レースは、最初に書いた位置で1回だけ。
fn targets(stadiums: &[Stadium], race_numbers: &[u8], holding: &[Stadium]) -> Vec<(Stadium, u8)> {
    let stadiums = unique(if stadiums.is_empty() {
        Stadium::ALL
    } else {
        stadiums
    });
    let race_numbers = unique(if race_numbers.is_empty() {
        &ALL_RACE_NUMBERS
    } else {
        race_numbers
    });
    stadiums
        .into_iter()
        .filter(|stadium| holding.contains(stadium))
        .flat_map(|stadium| {
            race_numbers
                .iter()
                .map(move |&race_number| (stadium, race_number))
        })
        .collect()
}

/// 重なりを除く。残すのは最初に出てきた位置。
fn unique<T: Copy + PartialEq>(values: &[T]) -> Vec<T> {
    let mut unique = Vec::with_capacity(values.len());
    for &value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }
    unique
}

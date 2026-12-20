//! オリジナル展示（`/txt/場/bc_oriten_日付_場_レース.txt`）。
//!
//! 計測する項目は場ごとに違い、項目の数と名前がファイル自身に書かれている。列の位置ではなく項目の名前で読み、
//! `一周`・`半周ラップ`・`まわり足`・`直線` の4つに振り分ける（桐生だけ半周ラップ、住之江は直線を持たない）。
//! 無い項目は `None`。江戸川はオリジナル展示が無いので、いつも値の無い形で返る。

use boatrace_http::{Client, Transport};
use boatrace_types::Stadium;
use jiff::civil::Date;

use boatrace_text::{is_numeric, to_float_or_null, to_int, to_kana};

use crate::file::{BASE_URL, exists, validate};
use crate::{Error, tsv};

/// オリジナル展示。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct OriginalTimes {
    /// 艇番の順（`racers[0]` が1号艇）
    pub racers: [RacerTimes; 6],
}

/// オリジナル展示の1艇ぶん。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RacerTimes {
    /// 艇番（1〜6）
    pub entry_number: u8,
    /// 選手名（姓と名の間の空白は1つにまとめる）
    pub name: Option<String>,
    /// 一周（秒）
    pub lap_time: Option<f64>,
    /// 半周ラップ（秒）
    pub half_lap_time: Option<f64>,
    /// まわり足（秒）
    pub turn_time: Option<f64>,
    /// 直線（秒）
    pub straight_time: Option<f64>,
}

/// レースのオリジナル展示を取得して読む。ファイルが無ければ（403・404）、値の無い形で返す。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ファイルを取れなければ（200・403・404 でない状態のときも）エラーを返す。レース
/// 番号は、待つ前に確かめる。
pub async fn fetch<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<OriginalTimes, Error> {
    validate(race_number)?;
    let url = format!(
        "{BASE_URL}/txt/{jo:02}/bc_oriten_{date}_{jo:02}_{race_number:02}.txt",
        jo = stadium.number(),
        date = date.strftime("%Y%m%d"),
    );
    let response = client.get(&url).await?;
    if !exists(response.status())? {
        return Ok(parse(""));
    }
    Ok(parse(&String::from_utf8_lossy(response.body())))
}

/// ファイルの1行目の番兵。
const SENTINEL: &str = "data=";
/// 2行目のステータスのうち、計測したことを表すもの。
const MEASURED_STATUS: &str = "1";

/// 計測する項目。
#[derive(Clone, Copy)]
enum Item {
    Lap,
    HalfLap,
    Turn,
    Straight,
}

/// 項目の名前（空白を除いたもの）と項目。
const ITEMS: [(&str, Item); 4] = [
    ("一周", Item::Lap),
    ("半周ラップ", Item::HalfLap),
    ("まわり足", Item::Turn),
    ("直線", Item::Straight),
];

/// オリジナル展示のファイルを読む。番兵が無いか、ステータスが計測済み（`1`）でなければ、値の無い形で返す。
#[must_use]
pub fn parse(text: &str) -> OriginalTimes {
    let rows = tsv::parse(text);
    let first = |row: usize| rows.get(row).and_then(|row| row.first()).copied();
    let measured = first(0) == Some(SENTINEL) && first(1) == Some(MEASURED_STATUS);
    let rows = if measured { rows } else { Vec::new() };
    let cell = |row: usize, column: usize| rows.get(row).and_then(|row| row.get(column)).copied();

    // 2行目の2列目が項目の数、3行目が項目の名前。名前は列の位置（選手の行では2列目より後ろ）と組にする
    let count = usize::try_from(to_int(cell(1, 1).unwrap_or_default())).unwrap_or(0);
    let items: Vec<(usize, Item)> = rows
        .get(2)
        .into_iter()
        .flatten()
        .take(count)
        .enumerate()
        .filter_map(|(index, label)| Some((index + 2, item(label)?)))
        .collect();

    let racers = std::array::from_fn(|index| {
        let row = rows.get(index + 3).map(Vec::as_slice).unwrap_or_default();
        let mut racer = RacerTimes {
            entry_number: u8::try_from(index + 1).unwrap_or_else(|_| unreachable!()),
            name: row.get(1).and_then(|name| parse_name(name)),
            lap_time: None,
            half_lap_time: None,
            turn_time: None,
            straight_time: None,
        };
        for &(column, item) in &items {
            let time = row.get(column).and_then(|time| to_float_or_null(time, ""));
            *match item {
                Item::Lap => &mut racer.lap_time,
                Item::HalfLap => &mut racer.half_lap_time,
                Item::Turn => &mut racer.turn_time,
                Item::Straight => &mut racer.straight_time,
            } = time;
        }
        racer
    });
    OriginalTimes { racers }
}

/// 項目の名前を、全角を半角にし空白を除いて読む。知らない名前なら `None`。
fn item(label: &str) -> Option<Item> {
    let label = to_kana(label);
    if is_numeric(&label) {
        return None;
    }
    let label: String = label.chars().filter(|&c| !is_space(c)).collect();
    ITEMS
        .iter()
        .find(|(name, _)| *name == label)
        .map(|&(_, item)| item)
}

/// 選手名を、全角を半角にし、空白の並びを1つにまとめて読む（両端は削らない）。空か数だけなら `None`。
///
/// PHP 版の `Normalizer` に当たる。`Normalizer` は数として読める文字列を数にして返すので、名前にならない。
fn parse_name(name: &str) -> Option<String> {
    let name = to_kana(name);
    if is_numeric(&name) {
        return None;
    }
    let mut normalized = String::with_capacity(name.len());
    let mut in_space = false;
    for c in name.chars() {
        if is_space(c) {
            if !in_space {
                normalized.push(' ');
            }
            in_space = true;
        } else {
            normalized.push(c);
            in_space = false;
        }
    }
    (!normalized.is_empty()).then_some(normalized)
}

/// PHP の正規表現の `\s`（`u` 修飾子付き）に当たる空白。Unicode の空白に U+180E を加えたもの。
fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{180E}'
}

#[cfg(test)]
mod tests {
    use super::parse;

    /// ステータスが計測済み（`1`）でなければ、選手の行があっても読まない（PHP 版も同じに読む）
    #[test]
    fn rows_are_not_read_unless_measured() {
        let text = "data=\n2\t1\n一周\n1\t山田　太郎\t36.00\n";
        assert_eq!(parse(text), parse(""));
    }

    /// 項目の名前は空白を除いて読み、知らない項目は読まない。項目の数より後ろの名前も読まない
    #[test]
    fn item_names_are_read_without_spaces_up_to_the_count() {
        let text = "data=\n1\t2\n直　線\t謎\t一周\n1\t山田　　太郎\t7.50\t1.00\t36.00\n";
        let racer = &parse(text).racers[0];
        assert_eq!(
            [
                racer.lap_time,
                racer.half_lap_time,
                racer.turn_time,
                racer.straight_time
            ],
            [None, None, None, Some(7.50)]
        );
        assert_eq!(racer.name.as_deref(), Some("山田 太郎"));
    }

    /// 数として読めない時間と、数だけの名前は `None`（PHP 版の Normalizer は数を数にして返すので、名前にならない）
    #[test]
    fn values_that_cannot_be_read_are_none() {
        let text = "data=\n1\t1\n一周\n1\t1234\t-\n";
        let racer = &parse(text).racers[0];
        assert_eq!(racer.lap_time, None);
        assert_eq!(racer.name, None);
    }
}

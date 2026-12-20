//! 結果（`/owpc/pc/race/raceresult?hd=日付&jcd=場&rno=レース`）。
//!
//! 値ごとに、ページに書かれていた文字列（`*_source`）と、そこから読んだ値を持つ。文字列が空なら両方 `None`。
//! 着順と進入の表は、着順の表の1行目の着順が [`Place`] として読めるときだけ読む。レース確定からしばらくは払戻の表
//! だけが先に出てセクションがずれるので、払戻の表を着順の表として読まないため。

use boatrace_http::{Client, Transport};
use boatrace_text::{to_int, to_int_or_null};
use boatrace_types::{Place, Stadium, Technique, Weather, WindDirection};
use jiff::civil::Date;
use scraper::Html;

use crate::Error;
use crate::fetch::{get, race_url};
use crate::filter::by_xpath;
use crate::racer::{parse_entry_number, parse_name, parse_number, parse_start_timing, slot};
use crate::text::non_empty;

/// 結果。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RaceResult {
    /// ページに書かれていた風速（`3m`）
    pub wind_speed_source: Option<String>,
    /// 風速（m）
    pub wind_speed: Option<i64>,
    /// 風向の画像のクラス（`is-wind8`）に書かれた番号（`8`）
    pub wind_direction_source: Option<String>,
    /// 風向。番号が [`WindDirection`] に無ければ `None`（番号は `wind_direction_source` に残る）
    pub wind_direction: Option<WindDirection>,
    /// ページに書かれていた波高（`3cm`）
    pub wave_height_source: Option<String>,
    /// 波高（cm）
    pub wave_height: Option<i64>,
    /// ページに書かれていた天候（`晴`）
    pub weather_source: Option<String>,
    /// 天候。知らない天候なら `None`（文言は `weather_source` に残る）
    pub weather: Option<Weather>,
    /// ページに書かれていた気温（`33.0℃`）
    pub air_temperature_source: Option<String>,
    /// 気温（℃）
    pub air_temperature: Option<f64>,
    /// ページに書かれていた水温（`29.0℃`）
    pub water_temperature_source: Option<String>,
    /// 水温（℃）
    pub water_temperature: Option<f64>,
    /// ページに書かれていた決まり手（`逃げ`）
    pub technique_source: Option<String>,
    /// 決まり手。知らない決まり手なら `None`（文言は `technique_source` に残る）
    pub technique: Option<Technique>,
    /// 備考（`【返還艇あり】`）
    pub remarks: Option<String>,
    /// 艇番の順（`racers[0]` が1号艇）
    pub racers: [ResultRacer; 6],
    /// 払戻
    pub payouts: Payouts,
    /// 返還艇の艇番（書かれた順）。返還が無ければ空
    pub refunds: Vec<u8>,
}

/// 結果の1艇ぶん。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ResultRacer {
    /// 艇番（1〜6）
    pub entry_number: u8,
    /// 進入コース。スタート情報の表に艇番が出なければ `None`
    pub course_number: Option<u8>,
    /// スタートタイミングの最初の語（`.12`・`F.02`・`L`）
    pub start_timing_source: Option<String>,
    /// スタートタイミング（秒）。フライングは負の数、出遅れ（`L`）と知らない文言は `None`
    pub start_timing: Option<f64>,
    /// ページに書かれていた着順（`1`）
    pub place_source: Option<String>,
    /// 着順。失格・フライング・欠場なども入る。知らない書き方なら `None`（書き方は `place_source` に残る）
    pub place: Option<Place>,
    /// ページに書かれていた登録番号（`4036`）
    pub number_source: Option<String>,
    /// 登録番号
    pub number: Option<i64>,
    /// 選手名。姓と名の間は半角スペース1つ
    pub name: Option<String>,
}

/// 賭式ごとの払戻。払戻の表が無いページでは、どれも空。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Payouts {
    /// 3連単
    pub trifecta: Vec<Payout>,
    /// 3連複
    pub trio: Vec<Payout>,
    /// 2連単
    pub exacta: Vec<Payout>,
    /// 2連複
    pub quinella: Vec<Payout>,
    /// 拡連複
    pub quinella_place: Vec<Payout>,
    /// 単勝
    pub win: Vec<Payout>,
    /// 複勝
    pub place: Vec<Payout>,
}

/// 払戻1行。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Payout {
    /// 払い戻した組番、または組番の代わりに書かれた文言
    pub target: PayoutTarget,
    /// 払戻金（円）。読めなければ `None`。⚠️ スクレイパの故障とは限らない。的中の目に1票も入っていないと、
    /// 組番だけが書かれて金額が空になる（拡連複・複勝・同着など、的中の目が複数ある賭式で起きる）
    pub amount: Option<i64>,
}

/// 払い戻した組番、または組番の代わりに書かれた文言。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PayoutTarget {
    /// 組番。ページの書き方のまま（`1-2-3`・`1=2=3`・`1`）
    Combination(String),
    /// 組番が確定しなかった賭式に書かれた文言（的中票の無い `特払`、返還で成立しなかった `不成立` など）。
    /// 文言は列挙しない
    Label(String),
}

/// レースの結果のページ（`/owpc/pc/race/raceresult`）を取得して読む。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ページを取れなければエラーを返す。レース番号は、待つ前に確かめる。
pub async fn fetch<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<RaceResult, Error> {
    let html = get(client, &race_url("raceresult", date, stadium, race_number)?).await?;
    Ok(parse(&html))
}

/// 結果のページから値を読む。データの無いページでも、値を `None` で埋めて6艇ぶん返す。
#[must_use]
pub fn parse(html: &str) -> RaceResult {
    let html = crate::html::parse(html);
    let text = |xpath: String| by_xpath(&html, &xpath);

    // 場・開催によってセクションが1つずれる
    let level = usize::from(text(format!("{BASE_XPATH}/div[2]/div[3]/ul/li")).is_some());
    let racers = format!("{BASE_XPATH}/div[2]/div[{}]", level + 5);
    let details = format!("{BASE_XPATH}/div[2]/div[{}]", level + 6);

    let weather =
        crate::weather::read(&html, &format!("{details}/div[2]/div[1]/div[1]/div/div[1]"));
    let (technique_source, technique) = parse_technique(
        text(format!(
            "{details}/div[2]/div[1]/div[2]/div[2]/table/tbody/tr/td"
        ))
        .as_deref(),
    );
    let remarks = non_empty(text(format!("{details}/div[2]/div[2]/table/tbody/tr/td")));

    RaceResult {
        wind_speed_source: weather.wind_speed_source,
        wind_speed: weather.wind_speed,
        wind_direction_source: weather.wind_direction_source,
        wind_direction: weather.wind_direction,
        wave_height_source: weather.wave_height_source,
        wave_height: weather.wave_height,
        weather_source: weather.weather_source,
        weather: weather.weather,
        air_temperature_source: weather.air_temperature_source,
        air_temperature: weather.air_temperature,
        water_temperature_source: weather.water_temperature_source,
        water_temperature: weather.water_temperature,
        technique_source,
        technique,
        remarks,
        racers: parse_racers(&html, &racers),
        payouts: parse_payouts(&html, level),
        refunds: parse_refunds(&html, &details),
    }
}

const BASE_XPATH: &str = "descendant-or-self::body/main/div/div/div";

/// スタート情報の表の1行。
#[derive(Default)]
struct StartRow {
    course_number: Option<u8>,
    start_timing_source: Option<String>,
    start_timing: Option<f64>,
}

/// 着順の表の1行。
#[derive(Default)]
struct PlaceRow {
    place_source: Option<String>,
    place: Option<Place>,
    number_source: Option<String>,
    number: Option<i64>,
    name: Option<String>,
}

/// 着順の表（着順の順）と、スタート情報の表（コース順）を艇番で突き合わせる。着順の表が無ければ、どちらも読まない。
///
/// どちらの表も、行に書かれた艇番で艇を決める。艇番が空なら行の位置を艇番とし、スタート情報ではコースを `None`
/// にする。1〜6 以外の艇番の行は読まない。同じ艇番の行が2つあれば、先の行だけを使う。
fn parse_racers(html: &Html, section: &str) -> [ResultRacer; 6] {
    let text = |xpath: String| by_xpath(html, &xpath);
    let mut starts: [Option<StartRow>; 6] = Default::default();
    let mut places: [Option<PlaceRow>; 6] = Default::default();

    let first_place = text(format!("{section}/div[1]/div/table/tbody[1]/tr/td[1]"));
    if first_place
        .as_deref()
        .and_then(Place::from_short_name)
        .is_some()
    {
        for position in 1..=6_u8 {
            let row = format!("{section}/div[2]/div/table/tbody/tr[{position}]/td/div");
            let (entry_number, course_number) =
                match parse_entry_number(text(format!("{row}/span[1]")).as_deref()) {
                    Some(entry_number) => (entry_number, Some(position)),
                    None => (i64::from(position), None),
                };
            if let Some(slot) = slot(&mut starts, entry_number) {
                let (start_timing_source, start_timing) =
                    parse_start_timing(text(format!("{row}/span[3]/span")).as_deref());
                slot.get_or_insert(StartRow {
                    course_number,
                    start_timing_source,
                    start_timing,
                });
            }
        }

        for position in 1..=6_u8 {
            let row = format!("{section}/div[1]/div/table/tbody[{position}]/tr");
            let entry_number = parse_entry_number(text(format!("{row}/td[2]")).as_deref())
                .unwrap_or(i64::from(position));
            if let Some(slot) = slot(&mut places, entry_number) {
                let (place_source, place) = parse_place(text(format!("{row}/td[1]")).as_deref());
                let (number_source, number) =
                    parse_number(text(format!("{row}/td[3]/span[1]")).as_deref());
                slot.get_or_insert(PlaceRow {
                    place_source,
                    place,
                    number_source,
                    number,
                    name: parse_name(text(format!("{row}/td[3]/span[2]")).as_deref()),
                });
            }
        }
    }

    std::array::from_fn(|index| {
        let start = starts[index].take().unwrap_or_default();
        let place = places[index].take().unwrap_or_default();
        ResultRacer {
            entry_number: u8::try_from(index + 1).unwrap_or_else(|_| unreachable!()),
            course_number: start.course_number,
            start_timing_source: start.start_timing_source,
            start_timing: start.start_timing,
            place_source: place.place_source,
            place: place.place,
            number_source: place.number_source,
            number: place.number,
            name: place.name,
        }
    })
}

/// 賭式ごとの払戻の表の形。
struct PayoutTable {
    /// 払戻の表での位置
    tbody: usize,
    /// 行の数。1行目だけ、賭式の名前のセルが1つ多い
    rows: usize,
    /// 組番のセルの中の `span` の数（`1`・`-`・`2`・`-`・`3` なら5）
    spans: usize,
}

const TRIFECTA: PayoutTable = PayoutTable {
    tbody: 1,
    rows: 2,
    spans: 5,
};
const TRIO: PayoutTable = PayoutTable {
    tbody: 2,
    rows: 2,
    spans: 5,
};
const EXACTA: PayoutTable = PayoutTable {
    tbody: 3,
    rows: 3,
    spans: 3,
};
const QUINELLA: PayoutTable = PayoutTable {
    tbody: 4,
    rows: 3,
    spans: 3,
};
const QUINELLA_PLACE: PayoutTable = PayoutTable {
    tbody: 5,
    rows: 5,
    spans: 3,
};
const WIN: PayoutTable = PayoutTable {
    tbody: 6,
    rows: 2,
    spans: 1,
};
const PLACE: PayoutTable = PayoutTable {
    tbody: 7,
    rows: 3,
    spans: 1,
};

fn parse_payouts(html: &Html, level: usize) -> Payouts {
    let table = |table: &PayoutTable| parse_payout_table(html, level + 6, table);
    Payouts {
        trifecta: table(&TRIFECTA),
        trio: table(&TRIO),
        exacta: table(&EXACTA),
        quinella: table(&QUINELLA),
        quinella_place: table(&QUINELLA_PLACE),
        win: table(&WIN),
        place: table(&PLACE),
    }
}

/// 組番のセルの `span` をつないで組番にする。`span` が無ければ、セルの文言（`特払`・`不成立`）を読む。組番も文言も
/// 無い行（空欄）は読まない。
fn parse_payout_table(html: &Html, section: usize, table: &PayoutTable) -> Vec<Payout> {
    let tbody = format!(
        "div[2]/div[{section}]/div[1]/div/table/tbody[{}]",
        table.tbody
    );

    (1..=table.rows)
        .filter_map(|row| {
            // 1行目だけ、賭式の名前のセルが前にある
            let (combination_column, amount_column) = if row == 1 { (2, 3) } else { (1, 2) };
            let cell = format!("{BASE_XPATH}/{tbody}/tr[{row}]/td[{combination_column}]");
            let combination: String = (1..=table.spans)
                .filter_map(|span| by_xpath(html, &format!("{cell}/div/div/span[{span}]")))
                .collect();
            let target = if combination.is_empty() {
                PayoutTarget::Label(non_empty(by_xpath(html, &cell))?)
            } else {
                PayoutTarget::Combination(combination)
            };
            let amount = by_xpath(
                html,
                &format!("{BASE_XPATH}/{tbody}/tr[{row}]/td[{amount_column}]/span"),
            );
            Some(Payout {
                target,
                amount: parse_amount(amount.as_deref()),
            })
        })
        .collect()
}

/// 返還艇の表（2行×3列）に書かれた艇番を、書かれた順に読む。1〜6 以外は読まない。
fn parse_refunds(html: &Html, details: &str) -> Vec<u8> {
    let table = format!("{details}/div[2]/div[1]/div[2]/div[1]/table/tbody/tr/td/div");
    (1..=2)
        .flat_map(|row| (1..=3).map(move |column| (row, column)))
        .filter_map(|(row, column)| {
            let source = by_xpath(html, &format!("{table}/div[{row}]/span[{column}]"));
            u8::try_from(to_int(source.as_deref().unwrap_or_default()))
                .ok()
                .filter(|entry_number| (1..=6).contains(entry_number))
        })
        .collect()
}

/// 着順のセルを読む。
fn parse_place(value: Option<&str>) -> (Option<String>, Option<Place>) {
    match value.filter(|value| !value.is_empty()) {
        Some(value) => (Some(value.to_owned()), Place::from_short_name(value)),
        None => (None, None),
    }
}

/// 決まり手のセルを読む。
fn parse_technique(value: Option<&str>) -> (Option<String>, Option<Technique>) {
    match value.filter(|value| !value.is_empty()) {
        Some(value) => (Some(value.to_owned()), Technique::from_name(value)),
        None => (None, None),
    }
}

/// 払戻金のセル（`¥65,790`）を読む。`¥` と `,` を除いた残りが数でないか、負の数なら `None`。
fn parse_amount(value: Option<&str>) -> Option<i64> {
    let digits = value?.replace(['¥', ','], "");
    to_int_or_null(&digits, "").filter(|amount| *amount >= 0)
}

#[cfg(test)]
mod tests {
    use boatrace_types::{Place, Technique};

    use super::{parse_amount, parse_place, parse_technique};

    #[test]
    fn place_is_read_by_its_short_name() {
        assert_eq!(
            parse_place(Some("1")),
            (Some("1".to_owned()), Some(Place::一着))
        );
        assert_eq!(
            parse_place(Some("F")),
            (Some("F".to_owned()), Some(Place::フライング))
        );
        assert_eq!(parse_place(Some("x")), (Some("x".to_owned()), None));
        assert_eq!(parse_place(Some("")), (None, None));
        assert_eq!(parse_place(None), (None, None));
    }

    #[test]
    fn technique_is_read_by_name() {
        assert_eq!(
            parse_technique(Some("まくり差し")),
            (Some("まくり差し".to_owned()), Some(Technique::まくり差し))
        );
        assert_eq!(parse_technique(Some("x")), (Some("x".to_owned()), None));
        assert_eq!(parse_technique(Some("")), (None, None));
    }

    #[test]
    fn amount_is_read_without_the_yen_sign_and_commas() {
        assert_eq!(parse_amount(Some("¥690")), Some(690));
        assert_eq!(parse_amount(Some("¥65,790")), Some(65790));
        assert_eq!(parse_amount(Some("690")), Some(690));
    }

    #[test]
    fn amount_is_none_unless_it_is_a_number_of_zero_or_more() {
        assert_eq!(parse_amount(Some("¥0")), Some(0));
        assert_eq!(parse_amount(Some("¥-100")), None);
        assert_eq!(parse_amount(Some("¥")), None);
        assert_eq!(parse_amount(Some("")), None);
        assert_eq!(parse_amount(None), None);
    }
}

//! 直前情報（`/owpc/pc/race/beforeinfo?hd=日付&jcd=場&rno=レース`）。
//!
//! 値ごとに、ページに書かれていた文字列（`*_source`）と、そこから読んだ値を持つ。文字列が空なら両方 `None`。
//! 数のセルは、単位（`m`・`cm`・`℃`・`kg`）を外した残りが数のときだけ読む。`-` や単位だけのセルは、
//! 文字列だけを持ち、値は `None` になる。公式が「値なし」の意味で `0.0kg` や `0.00` と書くセルは、
//! 見分けられないので 0 になる。
//!
//! 未公開のページでも表とセルはあり、中身だけが空になる。そのときは値がすべて `None` で、`parts` だけが
//! 空の `Vec` になる（未公開かどうかは「気象も展示タイムも全部 `None`」で見分ける）。

use std::sync::LazyLock;

use boatrace_http::{Client, Transport};
use boatrace_text::{to_int, trim};
use boatrace_types::{Part, Stadium, Weather, WindDirection};
use jiff::civil::{Date, Time};
use regex::Regex;
use scraper::Html;

use crate::Error;
use crate::cell::parse_float;
use crate::fetch::{get, race_url};
use crate::filter::{by_xpath, by_xpath_as_list};
use crate::pattern::regex;
use crate::racer::{parse_entry_number, parse_start_timing, slot};
use crate::text::non_empty;

const BASE_XPATH: &str = "descendant-or-self::body/main/div/div/div";

static PART: LazyLock<Regex> = LazyLock::new(|| regex(r"^(.+?)×(\d+)$"));
static WEATHER_AS_OF_RACE: LazyLock<Regex> = LazyLock::new(|| regex(r"^(\d{1,2})R時点$"));
static WEATHER_AS_OF_TIME: LazyLock<Regex> = LazyLock::new(|| regex(r"^(\d{1,2}):(\d{2})現在$"));

const WEATHER_AS_OF_CAPTION: &str = "水面気象情報";

/// 直前情報。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Preview {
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
    /// 水面気象の計測の時点。見出しから `水面気象情報` を除いたもの（`11R時点`・`18:08現在`）
    pub weather_as_of_source: Option<String>,
    /// `11R時点` のレース番号。1つ前のレースが走った時点の値で、2R 以降のページで出る
    pub weather_as_of_race_number: Option<i64>,
    /// `18:08現在` の時刻。⚠️ 1R のページは一日じゅう更新されるので、後から取るとその日の最後の計測値になる
    pub weather_as_of_time: Option<Time>,
    /// 艇番の順（`racers[0]` が1号艇）
    pub racers: [PreviewRacer; 6],
}

/// 直前情報の1艇ぶん。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PreviewRacer {
    /// 艇番（1〜6）
    pub entry_number: u8,
    /// スタート展示の進入コース。スタート展示の表に艇番が出なければ `None`
    pub course_number: Option<u8>,
    /// スタート展示のタイミングの最初の語（`.12`・`F.02`・`L`）
    pub start_timing_source: Option<String>,
    /// スタート展示のタイミング（秒）。フライングは負の数、出遅れ（`L`）と知らない文言は `None`
    pub start_timing: Option<f64>,
    /// ページに書かれていた体重（`52.0kg`）
    pub weight_source: Option<String>,
    /// 体重（kg）
    pub weight: Option<f64>,
    /// ページに書かれていた調整重量（`0.0`）
    pub weight_adjustment_source: Option<String>,
    /// 調整重量（kg）
    pub weight_adjustment: Option<f64>,
    /// ページに書かれていた展示タイム（`6.94`）
    pub exhibition_time_source: Option<String>,
    /// 展示タイム（秒）
    pub exhibition_time: Option<f64>,
    /// ページに書かれていたチルト（`-0.5`）
    pub tilt_adjustment_source: Option<String>,
    /// チルト
    pub tilt_adjustment: Option<f64>,
    /// プロペラ欄の文言。交換したときだけ `新` が入る
    pub propeller: Option<String>,
    /// 交換した部品。交換が無ければ空の `Vec`。`None` は部品交換のセルが取れなかったときだけで、
    /// 直前情報のページとして読めていない疑いがある
    pub parts: Option<Vec<PartExchange>>,
}

/// 交換した部品1つ。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PartExchange {
    /// ページに書かれた部品の略号（`ピストン`・`キャブ`）
    pub part_source: String,
    /// 部品。知らない略号なら `None`
    pub part: Option<Part>,
    /// 個数（`ピストン×2` の 2）。個数を印字しない部品は `None` で、1個という意味ではない
    pub quantity: Option<i64>,
}

/// レースの直前情報のページ（`/owpc/pc/race/beforeinfo`）を取得して読む。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ページを取れなければエラーを返す。レース番号は、待つ前に確かめる。
pub async fn fetch<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<Preview, Error> {
    let html = get(client, &race_url("beforeinfo", date, stadium, race_number)?).await?;
    Ok(parse(&html))
}

/// 直前情報のページから値を読む。データの無いページでも、値を `None` で埋めて6艇ぶん返す。
#[must_use]
pub fn parse(html: &str) -> Preview {
    let html = crate::html::parse(html);

    // 場・開催によってセクションが1つずれる
    let level =
        usize::from(by_xpath(&html, &format!("{BASE_XPATH}/div[2]/div[3]/ul/li")).is_some());
    let section = format!("{BASE_XPATH}/div[2]/div[{}]", level + 5);
    let text = |xpath: String| by_xpath(&html, &xpath);

    let weather = crate::weather::read(&html, &format!("{section}/div[2]/div[2]/div[1]"));
    let (weather_as_of_source, weather_as_of_race_number, weather_as_of_time) =
        parse_weather_as_of(text(format!("{section}/div[2]/div[2]/p")).as_deref());

    Preview {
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
        weather_as_of_source,
        weather_as_of_race_number,
        weather_as_of_time,
        racers: parse_racers(&html, &section),
    }
}

/// スタート展示の表の1行。
#[derive(Default)]
struct StartRow {
    course_number: Option<u8>,
    start_timing_source: Option<String>,
    start_timing: Option<f64>,
}

/// 艇ごとの表の1艇ぶん。
#[derive(Default)]
struct BoatRow {
    weight: (Option<String>, Option<f64>),
    weight_adjustment: (Option<String>, Option<f64>),
    exhibition_time: (Option<String>, Option<f64>),
    tilt_adjustment: (Option<String>, Option<f64>),
    propeller: Option<String>,
    parts: Option<Vec<PartExchange>>,
}

/// スタート展示の表（コース順）と、艇ごとの表を艇番で突き合わせる。
///
/// どちらの表も、行に書かれた艇番で艇を決める。艇番が空なら行の位置を艇番とし、スタート展示ではコースを
/// `None` にする。1〜6 以外の艇番の行は読まない。同じ艇番の行が2つあれば、先の行だけを使う。
fn parse_racers(html: &Html, section: &str) -> [PreviewRacer; 6] {
    let text = |xpath: String| by_xpath(html, &xpath);

    let mut starts: [Option<StartRow>; 6] = Default::default();
    for position in 1..=6_u8 {
        let row = format!("{section}/div[2]/div[1]/table/tbody/tr[{position}]/td/div");
        let (start_timing_source, start_timing) =
            parse_start_timing(text(format!("{row}/span[3]")).as_deref());
        let (entry_number, course_number) =
            match parse_entry_number(text(format!("{row}/span[1]")).as_deref()) {
                Some(entry_number) => (entry_number, Some(position)),
                None => (i64::from(position), None),
            };
        if let Some(slot) = slot(&mut starts, entry_number) {
            slot.get_or_insert(StartRow {
                course_number,
                start_timing_source,
                start_timing,
            });
        }
    }

    let mut boats: [Option<BoatRow>; 6] = Default::default();
    for position in 1..=6_u8 {
        let row = format!("{section}/div[1]/div[1]/table/tbody[{position}]");
        let parts = format!("{row}/tr[1]/td[8]");
        let parts = text(parts.clone()).map(|_| by_xpath_as_list(html, &format!("{parts}/ul/li")));
        let entry_number = parse_entry_number(text(format!("{row}/tr[1]/td[1]")).as_deref())
            .unwrap_or(i64::from(position));
        if let Some(slot) = slot(&mut boats, entry_number) {
            slot.get_or_insert(BoatRow {
                weight: parse_float(text(format!("{row}/tr[1]/td[4]")), "kg"),
                weight_adjustment: parse_float(text(format!("{row}/tr[3]/td[1]")), ""),
                exhibition_time: parse_float(text(format!("{row}/tr[1]/td[5]")), ""),
                tilt_adjustment: parse_float(text(format!("{row}/tr[1]/td[6]")), ""),
                propeller: non_empty(text(format!("{row}/tr[1]/td[7]"))),
                parts: parse_parts(parts.as_deref()),
            });
        }
    }

    std::array::from_fn(|index| {
        let start = starts[index].take().unwrap_or_default();
        let boat = boats[index].take().unwrap_or_default();
        PreviewRacer {
            entry_number: u8::try_from(index + 1).unwrap_or_else(|_| unreachable!()),
            course_number: start.course_number,
            start_timing_source: start.start_timing_source,
            start_timing: start.start_timing,
            weight_source: boat.weight.0,
            weight: boat.weight.1,
            weight_adjustment_source: boat.weight_adjustment.0,
            weight_adjustment: boat.weight_adjustment.1,
            exhibition_time_source: boat.exhibition_time.0,
            exhibition_time: boat.exhibition_time.1,
            tilt_adjustment_source: boat.tilt_adjustment.0,
            tilt_adjustment: boat.tilt_adjustment.1,
            propeller: boat.propeller,
            parts: boat.parts,
        }
    })
}

/// 水面気象の見出し（`水面気象情報　11R時点`）から、計測の時点を読む。
fn parse_weather_as_of(value: Option<&str>) -> (Option<String>, Option<i64>, Option<Time>) {
    let source =
        value.map(|value| trim(value.strip_prefix(WEATHER_AS_OF_CAPTION).unwrap_or(value)));
    let Some(source) = source.filter(|source| !source.is_empty()) else {
        return (None, None, None);
    };

    let race_number = WEATHER_AS_OF_RACE
        .captures(source)
        .map(|captures| to_int(&captures[1]));
    let time = WEATHER_AS_OF_TIME.captures(source).and_then(|captures| {
        Time::new(captures[1].parse().ok()?, captures[2].parse().ok()?, 0, 0).ok()
    });
    (Some(source.to_owned()), race_number, time)
}

/// 部品交換のセルの項目（`ピストン×2`・`キャブ`）を読む。セルが取れなければ `None`。
fn parse_parts(values: Option<&[String]>) -> Option<Vec<PartExchange>> {
    let parts = values?
        .iter()
        .map(|value| trim(value))
        .filter(|value| !value.is_empty())
        .map(|value| {
            let (short_name, quantity) = match PART.captures(value) {
                Some(captures) => (
                    captures.get(1).map_or(value, |name| name.as_str()),
                    Some(to_int(&captures[2])),
                ),
                None => (value, None),
            };
            PartExchange {
                part_source: short_name.to_owned(),
                part: Part::from_short_name(short_name),
                quantity,
            }
        })
        .collect();
    Some(parts)
}

#[cfg(test)]
mod tests {
    use boatrace_types::Part;
    use jiff::civil::Time;

    use super::{PartExchange, parse_parts, parse_weather_as_of};

    fn part(source: &str, part: Option<Part>, quantity: Option<i64>) -> PartExchange {
        PartExchange {
            part_source: source.to_owned(),
            part,
            quantity,
        }
    }

    #[test]
    fn parts_read_a_printed_quantity() {
        assert_eq!(
            parse_parts(Some(&["リング×1".to_owned(), "ピストン×2".to_owned()])),
            Some(vec![
                part("リング", Some(Part::ピストンリング), Some(1)),
                part("ピストン", Some(Part::ピストン), Some(2)),
            ])
        );
    }

    #[test]
    fn parts_keep_the_quantity_none_when_not_printed() {
        assert_eq!(
            parse_parts(Some(&["キャブ".to_owned()])),
            Some(vec![part("キャブ", Some(Part::キャブレター), None)])
        );
    }

    #[test]
    fn parts_keep_an_unknown_name_and_skip_blank_items() {
        assert_eq!(
            parse_parts(Some(&[
                "プロペラ×3".to_owned(),
                String::new(),
                "\u{3000}".to_owned()
            ])),
            Some(vec![part("プロペラ", None, Some(3))])
        );
    }

    #[test]
    fn parts_distinguish_no_exchange_from_a_missing_cell() {
        assert_eq!(parse_parts(Some(&[])), Some(vec![]));
        assert_eq!(parse_parts(None), None);
    }

    #[test]
    fn weather_as_of_reads_the_race_the_reading_was_taken_at() {
        assert_eq!(
            parse_weather_as_of(Some("水面気象情報\u{3000}11R時点")),
            (Some("11R時点".to_owned()), Some(11), None)
        );
        assert_eq!(
            parse_weather_as_of(Some("水面気象情報3R時点")),
            (Some("3R時点".to_owned()), Some(3), None)
        );
    }

    #[test]
    fn weather_as_of_reads_the_clock_time_of_a_live_reading() {
        assert_eq!(
            parse_weather_as_of(Some("水面気象情報 18:04現在")),
            (
                Some("18:04現在".to_owned()),
                None,
                Some(Time::constant(18, 4, 0, 0))
            )
        );
        assert_eq!(
            parse_weather_as_of(Some("水面気象情報 9:05現在")),
            (
                Some("9:05現在".to_owned()),
                None,
                Some(Time::constant(9, 5, 0, 0))
            )
        );
    }

    #[test]
    fn weather_as_of_keeps_an_unknown_wording_without_values() {
        assert_eq!(
            parse_weather_as_of(Some("水面気象情報\u{3000}計測中")),
            (Some("計測中".to_owned()), None, None)
        );
        // 時刻として読めない時刻も、文言として残す
        assert_eq!(
            parse_weather_as_of(Some("水面気象情報 25:00現在")),
            (Some("25:00現在".to_owned()), None, None)
        );
    }

    #[test]
    fn weather_as_of_is_none_when_the_heading_is_empty() {
        assert_eq!(parse_weather_as_of(None), (None, None, None));
        assert_eq!(parse_weather_as_of(Some("")), (None, None, None));
        assert_eq!(
            parse_weather_as_of(Some("水面気象情報\u{3000}\u{A0}")),
            (None, None, None)
        );
    }
}

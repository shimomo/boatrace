//! 出走表（`/owpc/pc/race/racelist?hd=日付&jcd=場&rno=レース`）。
//!
//! 値ごとに、ページに書かれていた文字列（`*_source`）と、そこから読んだ値を持つ（`*_source` の無い項目は
//! 値だけ）。1つのセルに複数の値が並ぶもの（`F0 L0 0.16`）は、空白や `/` で分けた語を文字列として持つ。セルが
//! 空なら、そのセルの値はすべて `None`。数は、単位（`m`・`歳`・`kg`）を外した残りが数のときだけ読む。
//! `-` のセル（平均 ST の無い選手、欠場艇や順延の日の体重）は `None` になる。公式が「値なし」の意味で `0.00` と
//! 書くセル（当地の出走が無い選手の当地勝率、新しいモーターの2連率など）は、見分けられないので 0 になる。

use std::sync::LazyLock;

use boatrace_http::{Client, Transport};
use boatrace_text::{to_float_or_null, to_int, to_int_or_null, to_kana, trim};
use boatrace_types::{Grade, Prefecture, Rank, Stadium};
use jiff::civil::{Date, Time};
use regex::Regex;
use scraper::Html;

use crate::Error;
use crate::fetch::{get, race_url};
use crate::filter::{by_xpath, by_xpath_as_pattern};
use crate::pattern::regex;
use crate::racer::{parse_entry_number, parse_name, slot};
use crate::text::non_empty;

const BASE_XPATH: &str = "descendant-or-self::body/main/div/div/div";

static GRADE: LazyLock<Regex> = LazyLock::new(|| regex(r"is-([a-zA-Z0-9]+)"));
static CLOSE_TIME: LazyLock<Regex> = LazyLock::new(|| regex(r"^(\d{1,2}):(\d{2})$"));
static STABILIZER: LazyLock<Regex> = LazyLock::new(|| regex(r"\S*安定板\S*"));
static COURSE_FIXED: LazyLock<Regex> = LazyLock::new(|| regex(r"\S*進入固定\S*"));
static DIGITS: LazyLock<Regex> = LazyLock::new(|| regex(r"\p{Nd}+"));

/// 開催の日のタブの数の上限
const MAX_DAYS: usize = 14;

/// 出走表。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Program {
    /// 締切予定時刻。日付はレースの日
    pub closed_at: Option<Time>,
    /// 見出しのクラス（`is-ippan`）に書かれたグレード（`ippan`）
    pub grade_source: Option<String>,
    /// グレード。知らない書き方なら `None`（書き方は `grade_source` に残る）
    pub grade: Option<Grade>,
    /// 開催の名前
    pub title: Option<String>,
    /// レースの名前（`予選`）。見出しの最初の語
    pub subtitle: Option<String>,
    /// 見出しの最後の語。語が1つしか無ければ `None`
    pub distance_source: Option<String>,
    /// 距離（m）
    pub distance: Option<i64>,
    /// 安定板のラベル（`安定板使用`）
    pub is_stabilizer_used_source: Option<String>,
    /// 安定板を使うか。ラベルの欄があって空なら `false`、欄が無い（データの無いページ）なら `None`
    pub is_stabilizer_used: Option<bool>,
    /// 進入固定のラベル（`進入固定`）
    pub is_course_fixed_source: Option<String>,
    /// 進入固定か。`true` / `false` / `None` の分け方は `is_stabilizer_used` と同じ
    pub is_course_fixed: Option<bool>,
    /// 開催の日のタブのうち、このページの日のもの（`4日目`・`初日`・`最終日`）
    pub day_number_source: Option<String>,
    /// 開催の何日目か。`最終日` は、前の日のタブのうち数の書かれた最後のものに 1 を足す
    pub day_number: Option<i64>,
    /// 艇番の順（`racers[0]` が1号艇）
    pub racers: [ProgramRacer; 6],
}

/// 出走表の1艇ぶん。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ProgramRacer {
    /// 艇番（1〜6）
    pub entry_number: u8,
    /// 選手名。姓と名の間は半角スペース1つ
    pub name: Option<String>,
    /// 登録番号
    pub number: Option<i64>,
    /// ページに書かれていた級別（`A1`）
    pub rank_source: Option<String>,
    /// 級別。知らない書き方なら `None`（書き方は `rank_source` に残る）
    pub rank: Option<Rank>,
    /// ページに書かれていた支部（`埼玉`）
    pub branch_source: Option<String>,
    /// 支部
    pub branch: Option<Prefecture>,
    /// ページに書かれていた出身地（`埼玉`）
    pub birthplace_source: Option<String>,
    /// 出身地
    pub birthplace: Option<Prefecture>,
    /// ページに書かれていた年齢（`47歳`）
    pub age_source: Option<String>,
    /// 年齢
    pub age: Option<i64>,
    /// ページに書かれていた体重（`52.0kg`）
    pub weight_source: Option<String>,
    /// 体重（kg）
    pub weight: Option<f64>,
    /// ページに書かれていたフライング数（`F0`）
    pub flying_count_source: Option<String>,
    /// フライング数
    pub flying_count: Option<i64>,
    /// ページに書かれていた出遅れ数（`L0`）
    pub late_count_source: Option<String>,
    /// 出遅れ数
    pub late_count: Option<i64>,
    /// 平均スタートタイミング（秒）
    pub average_start_timing: Option<f64>,
    /// 全国勝率
    pub national_win_rate: Option<f64>,
    /// 全国2連率（%）
    pub national_top_2_percent: Option<f64>,
    /// 全国3連率（%）
    pub national_top_3_percent: Option<f64>,
    /// 当地勝率
    pub local_win_rate: Option<f64>,
    /// 当地2連率（%）
    pub local_top_2_percent: Option<f64>,
    /// 当地3連率（%）
    pub local_top_3_percent: Option<f64>,
    /// モーター番号
    pub motor_number: Option<i64>,
    /// モーター2連率（%）
    pub motor_top_2_percent: Option<f64>,
    /// モーター3連率（%）
    pub motor_top_3_percent: Option<f64>,
    /// ボート番号
    pub boat_number: Option<i64>,
    /// ボート2連率（%）
    pub boat_top_2_percent: Option<f64>,
    /// ボート3連率（%）
    pub boat_top_3_percent: Option<f64>,
}

/// レースの出走表のページ（`/owpc/pc/race/racelist`）を取得して読む。
///
/// # Errors
///
/// レース番号が 1〜12 でないか、ページを取れなければエラーを返す。レース番号は、待つ前に確かめる。
pub async fn fetch<T: Transport>(
    client: &Client<T>,
    date: Date,
    stadium: Stadium,
    race_number: u8,
) -> Result<Program, Error> {
    let html = get(client, &race_url("racelist", date, stadium, race_number)?).await?;
    Ok(parse(&html, race_number))
}

/// 出走表のページから値を読む。`race_number` は締切予定時刻の列を選ぶのに使う。
///
/// データの無いページでも、値を `None` で埋めて6艇ぶん返す。
#[must_use]
pub fn parse(html: &str, race_number: u8) -> Program {
    let html = crate::html::parse(html);
    let text = |xpath: String| by_xpath(&html, &xpath);

    // 場・開催によってセクションが1つずれる
    let level = usize::from(text(format!("{BASE_XPATH}/div[2]/div[3]/ul/li")).is_some());
    let heading = format!("{BASE_XPATH}/div[2]/div[{}]", level + 3);

    let closed_at = parse_close_time(
        text(format!(
            "{BASE_XPATH}/div[2]/div[2]/table/tbody/tr[1]/td[{}]",
            usize::from(race_number) + 1
        ))
        .as_deref(),
    );
    let (grade_source, grade) = parse_grade(by_xpath_as_pattern(
        &html,
        &format!("{BASE_XPATH}/div[1]/div/div[2]"),
        "class",
        &GRADE,
    ));
    let title = non_empty(text(format!("{BASE_XPATH}/div[1]/div/div[2]/h2")));
    let (subtitle, distance_source, distance) =
        parse_subtitle_and_distance(text(format!("{heading}/h3")).as_deref());
    let labels = text(format!("{heading}/div"));
    let (is_stabilizer_used_source, is_stabilizer_used) =
        parse_label(labels.as_deref(), &STABILIZER);
    let (is_course_fixed_source, is_course_fixed) = parse_label(labels.as_deref(), &COURSE_FIXED);
    let (day_number_source, day_number) = parse_day_number(&html);

    Program {
        closed_at,
        grade_source,
        grade,
        title,
        subtitle,
        distance_source,
        distance,
        is_stabilizer_used_source,
        is_stabilizer_used,
        is_course_fixed_source,
        is_course_fixed,
        day_number_source,
        day_number,
        racers: parse_racers(&html, &format!("{BASE_XPATH}/div[2]/div[{}]", level + 5)),
    }
}

/// 開催の日のタブのうち、リンクになっていない最初のものを、このページの日として読む。
fn parse_day_number(html: &Html) -> (Option<String>, Option<i64>) {
    let tab = |index: usize, path: &str| {
        by_xpath(
            html,
            &format!("{BASE_XPATH}/div[2]/div[1]/ul/li[{index}]/{path}"),
        )
    };

    for index in 1..=MAX_DAYS {
        let Some(source) = tab(index, "span/span") else {
            continue;
        };
        let day_number = match source.as_str() {
            "初日" => Some(1),
            // 前の日のタブ（リンク）を近い方から見て、数の書かれた最初のものの次の日
            "最終日" => (1..index)
                .rev()
                .find_map(|previous| day_number_in(&tab(previous, "a/span")?))
                .and_then(|previous| previous.checked_add(1)),
            _ => day_number_in(&source),
        };
        return (Some(source), day_number);
    }
    (None, None)
}

/// タブの文言（`4日目`）に書かれた数。PHP 版の `Converter::toDayNumber` に当たる。
fn day_number_in(value: &str) -> Option<i64> {
    DIGITS
        .find(value)
        .map(|digits| to_int(&to_kana(trim(digits.as_str()))))
}

fn parse_close_time(value: Option<&str>) -> Option<Time> {
    let captures = CLOSE_TIME.captures(value?)?;
    Time::new(captures[1].parse().ok()?, captures[2].parse().ok()?, 0, 0).ok()
}

/// 見出しのクラスに書かれたグレード（`ippan`・`G1a`）を読む。大文字と小文字は区別しない。
fn parse_grade(value: Option<&str>) -> (Option<String>, Option<Grade>) {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return (None, None);
    };
    let grade = match value.to_uppercase().as_str() {
        "SGA" | "SGB" => Some(Grade::SG),
        "G1A" => Some(Grade::PG1),
        "G1B" => Some(Grade::G1),
        "G2A" | "G2B" => Some(Grade::G2),
        "G3A" | "G3B" => Some(Grade::G3),
        "IPPAN" => Some(Grade::OPEN),
        _ => None,
    };
    (Some(value.to_owned()), grade)
}

/// 見出し（`予選 1800m`）の最初の語をレースの名前、最後の語を距離として読む。
fn parse_subtitle_and_distance(
    value: Option<&str>,
) -> (Option<String>, Option<String>, Option<i64>) {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return (None, None, None);
    };
    let (subtitle, distance) = first_and_last(&split(value, ' '));
    (
        subtitle.map(str::to_owned),
        distance.map(str::to_owned),
        distance.and_then(|distance| to_int_or_null(distance, "m")),
    )
}

/// 見出しのラベルの欄から、`label` に当たるラベルを探す。欄が無ければ `None`、欄があってラベルが無ければ `false`。
fn parse_label(value: Option<&str>, label: &Regex) -> (Option<String>, Option<bool>) {
    let Some(value) = value else {
        return (None, None);
    };
    let source = label.find(value).map(|found| found.as_str().to_owned());
    let found = source.is_some();
    (source, Some(found))
}

/// 艇ごとの表の1艇ぶんのセル。
#[derive(Default)]
struct RacerCells {
    name: Option<String>,
    number_and_rank: Option<String>,
    profile: Option<String>,
    start_record: Option<String>,
    national: Option<String>,
    local: Option<String>,
    motor: Option<String>,
    boat: Option<String>,
}

/// 艇ごとの表を読む。行に書かれた艇番で艇を決め、艇番が空なら行の位置を艇番とする。1〜6 以外の艇番の行は
/// 読まない。同じ艇番の行が2つあれば、先の行だけを使う。
fn parse_racers(html: &Html, table: &str) -> [ProgramRacer; 6] {
    let text = |xpath: String| by_xpath(html, &xpath);

    let mut rows: [Option<RacerCells>; 6] = Default::default();
    for position in 1..=6_u8 {
        let row = format!("{table}/table/tbody[{position}]/tr[1]");
        let entry_number = parse_entry_number(text(format!("{row}/td[1]")).as_deref())
            .unwrap_or(i64::from(position));
        if let Some(slot) = slot(&mut rows, entry_number) {
            slot.get_or_insert_with(|| RacerCells {
                name: text(format!("{row}/td[3]/div[2]/a")),
                number_and_rank: text(format!("{row}/td[3]/div[1]")),
                profile: text(format!("{row}/td[3]/div[3]")),
                start_record: text(format!("{row}/td[4]")),
                national: text(format!("{row}/td[5]")),
                local: text(format!("{row}/td[6]")),
                motor: text(format!("{row}/td[7]")),
                boat: text(format!("{row}/td[8]")),
            });
        }
    }

    std::array::from_fn(|index| {
        let entry_number = u8::try_from(index + 1).unwrap_or_else(|_| unreachable!());
        racer(entry_number, &rows[index].take().unwrap_or_default())
    })
}

fn racer(entry_number: u8, cells: &RacerCells) -> ProgramRacer {
    let (number, rank_source, rank) = parse_number_and_rank(cells.number_and_rank.as_deref());
    let profile = parse_profile(cells.profile.as_deref());
    let start_record = parse_start_record(cells.start_record.as_deref());
    let [
        national_win_rate,
        national_top_2_percent,
        national_top_3_percent,
    ] = parse_rates(cells.national.as_deref());
    let [local_win_rate, local_top_2_percent, local_top_3_percent] =
        parse_rates(cells.local.as_deref());
    let (motor_number, motor_top_2_percent, motor_top_3_percent) =
        parse_machine(cells.motor.as_deref());
    let (boat_number, boat_top_2_percent, boat_top_3_percent) =
        parse_machine(cells.boat.as_deref());

    ProgramRacer {
        entry_number,
        name: parse_name(cells.name.as_deref()),
        number,
        rank_source,
        rank,
        branch_source: profile.branch_source,
        branch: profile.branch,
        birthplace_source: profile.birthplace_source,
        birthplace: profile.birthplace,
        age_source: profile.age_source,
        age: profile.age,
        weight_source: profile.weight_source,
        weight: profile.weight,
        flying_count_source: start_record.flying_count_source,
        flying_count: start_record.flying_count,
        late_count_source: start_record.late_count_source,
        late_count: start_record.late_count,
        average_start_timing: start_record.average_start_timing,
        national_win_rate,
        national_top_2_percent,
        national_top_3_percent,
        local_win_rate,
        local_top_2_percent,
        local_top_3_percent,
        motor_number,
        motor_top_2_percent,
        motor_top_3_percent,
        boat_number,
        boat_top_2_percent,
        boat_top_3_percent,
    }
}

/// 登録番号と級別のセル（`4036 / A1`）。
fn parse_number_and_rank(value: Option<&str>) -> (Option<i64>, Option<String>, Option<Rank>) {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return (None, None, None);
    };
    let (number, rank) = first_and_last(&split(value, '/'));
    (
        number.and_then(|number| to_int_or_null(number, "")),
        rank.map(str::to_owned),
        rank.and_then(Rank::from_short_name),
    )
}

/// 支部・出身地・年齢・体重のセル（`埼玉/埼玉 47歳/52.0kg`）。
#[derive(Debug, Default, PartialEq)]
struct Profile {
    branch_source: Option<String>,
    branch: Option<Prefecture>,
    birthplace_source: Option<String>,
    birthplace: Option<Prefecture>,
    age_source: Option<String>,
    age: Option<i64>,
    weight_source: Option<String>,
    weight: Option<f64>,
}

/// 空白の前（支部/出身地）と後（年齢/体重）がそろわなければ、すべて `None` にする。
fn parse_profile(value: Option<&str>) -> Profile {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return Profile::default();
    };
    let (Some(prefectures), Some(age_and_weight)) = first_and_last(&split(value, ' ')) else {
        return Profile::default();
    };
    if prefectures.is_empty() || age_and_weight.is_empty() {
        return Profile::default();
    }

    let (branch, birthplace) = first_and_last(&split(prefectures, '/'));
    let (age, weight) = first_and_last(&split(age_and_weight, '/'));
    Profile {
        branch_source: branch.map(str::to_owned),
        branch: branch.and_then(Prefecture::from_short_name),
        birthplace_source: birthplace.map(str::to_owned),
        birthplace: birthplace.and_then(Prefecture::from_short_name),
        age_source: age.map(str::to_owned),
        age: age.and_then(|age| to_int_or_null(age, "歳")),
        weight_source: weight.map(str::to_owned),
        weight: weight.and_then(|weight| to_float_or_null(weight, "kg")),
    }
}

/// フライング数・出遅れ数・平均スタートタイミングのセル（`F0 L0 0.16`）。
#[derive(Debug, Default, PartialEq)]
struct StartRecord {
    flying_count_source: Option<String>,
    flying_count: Option<i64>,
    late_count_source: Option<String>,
    late_count: Option<i64>,
    average_start_timing: Option<f64>,
}

/// 数は、先頭の `F`・`L` を外して読む。
fn parse_start_record(value: Option<&str>) -> StartRecord {
    let words = words(value);
    let mut words = words.iter().copied();
    let (flying_count, late_count, average_start_timing) =
        (words.next(), words.next(), words.next());
    StartRecord {
        flying_count_source: flying_count.map(str::to_owned),
        flying_count: flying_count
            .and_then(|count| to_int_or_null(count.trim_start_matches('F'), "")),
        late_count_source: late_count.map(str::to_owned),
        late_count: late_count.and_then(|count| to_int_or_null(count.trim_start_matches('L'), "")),
        average_start_timing: average_start_timing.and_then(|timing| to_float_or_null(timing, "")),
    }
}

/// 勝率・2連率・3連率のセル（`6.46 44.03 70.15`）。
fn parse_rates(value: Option<&str>) -> [Option<f64>; 3] {
    let words = words(value);
    let mut words = words.iter();
    std::array::from_fn(|_| words.next().and_then(|rate| to_float_or_null(rate, "")))
}

/// モーター・ボートの番号・2連率・3連率のセル（`73 28.70 48.15`）。
fn parse_machine(value: Option<&str>) -> (Option<i64>, Option<f64>, Option<f64>) {
    let words = words(value);
    let mut words = words.iter();
    (
        words.next().and_then(|number| to_int_or_null(number, "")),
        words.next().and_then(|rate| to_float_or_null(rate, "")),
        words.next().and_then(|rate| to_float_or_null(rate, "")),
    )
}

/// セルを空白で分けた語。セルが無いか空なら、語は無い。
fn words(value: Option<&str>) -> Vec<&str> {
    value
        .filter(|value| !value.is_empty())
        .map_or_else(Vec::new, |value| split(value, ' '))
}

/// `delimiter` で分け、それぞれの両端の空白を削る。PHP 版の `splitAndTrim`（`explode` と `mb_trim`）に当たる。
fn split(value: &str, delimiter: char) -> Vec<&str> {
    value.split(delimiter).map(trim).collect()
}

/// 最初の要素と、残りの最後の要素（PHP 版の `array_shift` と `array_pop`）。要素が1つなら、2つ目は `None`。
fn first_and_last<'a>(values: &[&'a str]) -> (Option<&'a str>, Option<&'a str>) {
    match values {
        [] => (None, None),
        [first] => (Some(first), None),
        [first, .., last] => (Some(first), Some(last)),
    }
}

#[cfg(test)]
mod tests {
    use boatrace_types::{Grade, Prefecture, Rank};
    use jiff::civil::Time;

    use super::{
        COURSE_FIXED, Profile, STABILIZER, StartRecord, parse_close_time, parse_grade, parse_label,
        parse_machine, parse_number_and_rank, parse_profile, parse_rates, parse_start_record,
        parse_subtitle_and_distance,
    };

    #[test]
    fn close_time_is_read_as_a_clock_time() {
        assert_eq!(
            parse_close_time(Some("12:17")),
            Some(Time::constant(12, 17, 0, 0))
        );
        assert_eq!(
            parse_close_time(Some("9:05")),
            Some(Time::constant(9, 5, 0, 0))
        );
    }

    #[test]
    fn close_time_is_none_unless_it_is_a_clock_time() {
        assert_eq!(parse_close_time(Some("締切予定時刻")), None);
        assert_eq!(parse_close_time(Some("")), None);
        assert_eq!(parse_close_time(Some("25:00")), None);
        assert_eq!(parse_close_time(None), None);
    }

    #[test]
    fn grade_is_read_from_the_class_regardless_of_case() {
        assert_eq!(
            parse_grade(Some("ippan")),
            (Some("ippan".to_owned()), Some(Grade::OPEN))
        );
        assert_eq!(parse_grade(Some("SGa")).1, Some(Grade::SG));
        assert_eq!(parse_grade(Some("SGB")).1, Some(Grade::SG));
        assert_eq!(parse_grade(Some("G2A")).1, Some(Grade::G2));
        assert_eq!(parse_grade(Some("g3b")).1, Some(Grade::G3));
    }

    /// `G1` は2種類あり、`a` がプレミアム G1
    #[test]
    fn grade_tells_a_premium_g1_from_a_g1() {
        assert_eq!(parse_grade(Some("g1a")).1, Some(Grade::PG1));
        assert_eq!(parse_grade(Some("G1B")).1, Some(Grade::G1));
    }

    #[test]
    fn grade_keeps_an_unknown_class_without_a_value() {
        assert_eq!(
            parse_grade(Some("unknown")),
            (Some("unknown".to_owned()), None)
        );
        assert_eq!(parse_grade(Some("")), (None, None));
        assert_eq!(parse_grade(None), (None, None));
    }

    #[test]
    fn subtitle_and_distance_are_the_first_and_last_words() {
        let owned = |value: &str| Some(value.to_owned());
        assert_eq!(
            parse_subtitle_and_distance(Some("一般      1800m")),
            (owned("一般"), owned("1800m"), Some(1800))
        );
        assert_eq!(
            parse_subtitle_and_distance(Some("予選 特選 1800m")),
            (owned("予選"), owned("1800m"), Some(1800))
        );
        assert_eq!(
            parse_subtitle_and_distance(Some("一般")),
            (owned("一般"), None, None)
        );
        assert_eq!(
            parse_subtitle_and_distance(Some("一般 -")),
            (owned("一般"), owned("-"), None)
        );
        assert_eq!(parse_subtitle_and_distance(Some("")), (None, None, None));
    }

    #[test]
    fn labels_are_found_among_the_others() {
        let labels = Some("進入固定 安定板使用");
        assert_eq!(
            parse_label(labels, &STABILIZER),
            (Some("安定板使用".to_owned()), Some(true))
        );
        assert_eq!(
            parse_label(labels, &COURSE_FIXED),
            (Some("進入固定".to_owned()), Some(true))
        );
    }

    #[test]
    fn labels_tell_an_empty_cell_from_a_missing_one() {
        assert_eq!(parse_label(Some(""), &STABILIZER), (None, Some(false)));
        assert_eq!(parse_label(None, &STABILIZER), (None, None));
    }

    #[test]
    fn number_and_rank_are_split_by_a_slash() {
        assert_eq!(
            parse_number_and_rank(Some("4036 / A1")),
            (Some(4036), Some("A1".to_owned()), Some(Rank::A1級))
        );
        assert_eq!(
            parse_number_and_rank(Some("4036 / X9")),
            (Some(4036), Some("X9".to_owned()), None)
        );
        assert_eq!(
            parse_number_and_rank(Some("4036")),
            (Some(4036), None, None)
        );
        assert_eq!(
            parse_number_and_rank(Some("- / A1")),
            (None, Some("A1".to_owned()), Some(Rank::A1級))
        );
        assert_eq!(parse_number_and_rank(Some("")), (None, None, None));
    }

    #[test]
    fn profile_is_read_with_its_units() {
        assert_eq!(
            parse_profile(Some("静岡/長崎 29歳/54.4kg")),
            Profile {
                branch_source: Some("静岡".to_owned()),
                branch: Some(Prefecture::静岡県),
                birthplace_source: Some("長崎".to_owned()),
                birthplace: Some(Prefecture::長崎県),
                age_source: Some("29歳".to_owned()),
                age: Some(29),
                weight_source: Some("54.4kg".to_owned()),
                weight: Some(54.4),
            }
        );
    }

    /// 欠場艇や順延の日は、体重に `-` が書かれる
    #[test]
    fn profile_keeps_a_weight_without_a_number_without_a_value() {
        let profile = parse_profile(Some("大阪/長崎 57歳/-"));
        assert_eq!(profile.age, Some(57));
        assert_eq!(profile.weight_source.as_deref(), Some("-"));
        assert_eq!(profile.weight, None);
    }

    #[test]
    fn profile_reads_the_first_and_last_halves() {
        let profile = parse_profile(Some("埼玉 47歳"));
        assert_eq!(profile.branch, Some(Prefecture::埼玉県));
        assert_eq!(profile.birthplace_source, None);
        assert_eq!(profile.age, Some(47));
        assert_eq!(profile.weight_source, None);

        let profile = parse_profile(Some("埼玉/埼玉 47歳/52.0kg extra"));
        assert_eq!(profile.birthplace, Some(Prefecture::埼玉県));
        assert_eq!(profile.age_source.as_deref(), Some("extra"));
        assert_eq!(profile.age, None);
    }

    #[test]
    fn profile_is_empty_without_both_halves() {
        assert_eq!(parse_profile(Some("埼玉/埼玉")), Profile::default());
        assert_eq!(parse_profile(Some(" 47歳/52.0kg")), Profile::default());
        assert_eq!(parse_profile(Some("埼玉/埼玉 ")), Profile::default());
        assert_eq!(parse_profile(Some("")), Profile::default());
        assert_eq!(parse_profile(None), Profile::default());
    }

    #[test]
    fn start_record_reads_the_counts_after_their_letters() {
        assert_eq!(
            parse_start_record(Some("F1 L0 0.16")),
            StartRecord {
                flying_count_source: Some("F1".to_owned()),
                flying_count: Some(1),
                late_count_source: Some("L0".to_owned()),
                late_count: Some(0),
                average_start_timing: Some(0.16),
            }
        );
        let record = parse_start_record(Some("FF1 LL2 .15"));
        assert_eq!(
            (
                record.flying_count,
                record.late_count,
                record.average_start_timing
            ),
            (Some(1), Some(2), Some(0.15))
        );
    }

    /// 平均 ST の無い選手は `-` が書かれる
    #[test]
    fn start_record_has_no_average_timing_for_a_dash() {
        let record = parse_start_record(Some("F0 L0 -"));
        assert_eq!(record.flying_count, Some(0));
        assert_eq!(record.average_start_timing, None);
    }

    #[test]
    fn start_record_leaves_missing_words_none() {
        let record = parse_start_record(Some("F2"));
        assert_eq!(record.flying_count, Some(2));
        assert_eq!(record.late_count_source, None);
        assert_eq!(record.average_start_timing, None);
        assert_eq!(parse_start_record(Some("")), StartRecord::default());
    }

    #[test]
    fn rates_are_read_in_order() {
        assert_eq!(
            parse_rates(Some("6.46 44.03 70.15")),
            [Some(6.46), Some(44.03), Some(70.15)]
        );
        assert_eq!(
            parse_rates(Some("0.00 0.00 0.00")),
            [Some(0.0), Some(0.0), Some(0.0)]
        );
        assert_eq!(parse_rates(Some("- - -")), [None, None, None]);
        assert_eq!(parse_rates(Some("6.46")), [Some(6.46), None, None]);
        assert_eq!(parse_rates(None), [None, None, None]);
    }

    #[test]
    fn machine_reads_its_number_and_rates() {
        assert_eq!(
            parse_machine(Some("73 28.70 48.15")),
            (Some(73), Some(28.7), Some(48.15))
        );
        assert_eq!(
            parse_machine(Some("- 28.70 48.15")),
            (None, Some(28.7), Some(48.15))
        );
        assert_eq!(parse_machine(Some("")), (None, None, None));
    }
}

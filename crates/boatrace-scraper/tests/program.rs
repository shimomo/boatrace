//! 出走表の、フィクスチャと書き換えたページの読み方。PHP 版と一致することは `scrapers.rs` で確かめている。

mod common;

use boatrace_scraper::program::parse;
use common::{fixture, rewritten};
use jiff::civil::Time;

#[test]
fn closed_at_is_taken_from_the_column_of_the_race() {
    let html = fixture("program.html");
    assert_eq!(
        parse(&html, 1).closed_at,
        Some(Time::constant(12, 17, 0, 0))
    );
    assert_eq!(
        parse(&html, 12).closed_at,
        Some(Time::constant(18, 5, 0, 0))
    );
    // 1列目は見出し
    assert_eq!(parse(&html, 0).closed_at, None);
    assert_eq!(parse(&html, 13).closed_at, None);
}

#[test]
fn day_number_of_the_first_day_is_one() {
    let program = parse(&rewritten("program-first-day", "program.html"), 1);
    assert_eq!(program.day_number_source.as_deref(), Some("初日"));
    assert_eq!(program.day_number, Some(1));
}

/// 最終日より前の日のタブに数が無ければ、何日目か分からない
#[test]
fn day_number_of_the_last_day_is_none_without_an_earlier_numbered_tab() {
    let program = parse(
        &rewritten(
            "program-last-day-without-numbered-tab",
            "program-course-fixed-stabilizer.html",
        ),
        1,
    );
    assert_eq!(program.day_number_source.as_deref(), Some("最終日"));
    assert_eq!(program.day_number, None);
}

#[test]
fn a_boat_listed_twice_keeps_its_first_row() {
    let program = parse(&rewritten("program-boat-listed-twice", "program.html"), 1);
    assert_eq!(program.racers[0].number, Some(4036));
    assert_eq!(program.racers[1].entry_number, 2);
    assert_eq!(program.racers[1].number, None);
    assert_eq!(program.racers[1].name, None);
}

#[test]
fn a_row_with_an_unknown_boat_is_skipped() {
    let program = parse(&rewritten("program-unknown-boat", "program.html"), 1);
    assert_eq!(program.racers[2].number, None);
}

#[test]
fn a_row_without_a_boat_is_read_as_the_boat_of_its_position() {
    let program = parse(&rewritten("program-row-without-boat", "program.html"), 1);
    assert_eq!(program.racers[3].number, Some(4988));
}

/// 値の無いセルは `-` で書かれる
#[test]
fn cells_without_a_number_keep_their_text_but_have_no_value() {
    let racers = parse(
        &rewritten("program-cells-without-number", "program.html"),
        1,
    )
    .racers;
    assert_eq!(racers[0].age, Some(57));
    assert_eq!(
        (racers[0].weight_source.as_deref(), racers[0].weight),
        (Some("-"), None)
    );
    assert_eq!(racers[0].average_start_timing, None);
    assert_eq!(racers[1].average_start_timing, None);
    assert_eq!(racers[2].average_start_timing, Some(0.18));
}

/// 実際のページの `-`。新人の平均 ST（2026-10-31 唐津 1R の6号艇）と、欠場艇の体重（2026-08-17 尼崎 4R の1号艇）
#[test]
fn dashes_on_real_pages_keep_their_text_but_have_no_value() {
    let new_racer = &parse(&fixture("program-new-racer.html"), 1).racers[5];
    assert_eq!(new_racer.name.as_deref(), Some("田中 きら"));
    assert_eq!(new_racer.average_start_timing, None);
    let absent = &parse(&fixture("program-absent-racer.html"), 4).racers[0];
    assert_eq!(
        (absent.weight_source.as_deref(), absent.weight),
        (Some("-"), None)
    );
}

/// 中止の日のタブは「中止」と書かれ、何日目かは読めない（2026-09-22 津。前の日は「順延」）
#[test]
fn the_day_of_cancelled_races_has_no_day_number() {
    let program = parse(&fixture("program-cancelled.html"), 9);
    assert_eq!(
        (program.day_number_source.as_deref(), program.day_number),
        (Some("中止"), None)
    );
    assert_eq!(program.racers[0].name.as_deref(), Some("杉山 貴博"));
}

#[test]
fn reads_a_page_whose_sections_are_shifted_by_one() {
    let program = parse(&fixture("program-course-fixed-stabilizer.html"), 1);
    assert_eq!(program.is_course_fixed, Some(true));
    assert_eq!(program.racers[0].number, Some(5285));
    let shifted = rewritten("program-shifted", "program-course-fixed-stabilizer.html");
    assert_eq!(parse(&shifted, 1), program);
}

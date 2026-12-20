//! 直前情報の、フィクスチャと書き換えたページの読み方。PHP 版と一致することは `scrapers.rs` で確かめている。

mod common;

use boatrace_scraper::preview::parse;
use common::{fixture, rewritten};
use jiff::civil::Time;

#[test]
fn a_boat_listed_twice_in_the_start_display_keeps_its_first_row() {
    let preview = parse(&rewritten(
        "preview-start-boat-listed-twice",
        "preview.html",
    ));
    assert_eq!(preview.racers[0].course_number, Some(1));
    assert_eq!(
        preview.racers[0].start_timing_source.as_deref(),
        Some(".12")
    );
    // 2号艇はスタート展示に出てこないので、コースもスタートタイミングも無い
    assert_eq!(preview.racers[1].course_number, None);
    assert_eq!(preview.racers[1].start_timing_source, None);
    assert_eq!(preview.racers[1].weight_source.as_deref(), Some("52.0kg"));
}

#[test]
fn a_start_display_row_with_an_unknown_boat_is_skipped() {
    let preview = parse(&rewritten("preview-start-unknown-boat", "preview.html"));
    assert_eq!(preview.racers[2].course_number, None);
    assert_eq!(preview.racers[2].start_timing_source, None);
}

#[test]
fn a_start_display_row_without_a_boat_is_read_as_the_boat_of_its_course() {
    let preview = parse(&rewritten("preview-start-without-boat", "preview.html"));
    assert_eq!(preview.racers[3].course_number, None);
    assert_eq!(
        preview.racers[3].start_timing_source.as_deref(),
        Some(".22")
    );
}

/// 値の無いセルは `-` や単位だけで書かれる
#[test]
fn cells_without_a_number_keep_their_text_but_have_no_value() {
    let preview = parse(&rewritten("preview-cells-without-number", "preview.html"));
    assert_eq!(
        (
            preview.air_temperature_source.as_deref(),
            preview.air_temperature
        ),
        (Some("℃"), None)
    );
    assert_eq!(
        (preview.wind_speed_source.as_deref(), preview.wind_speed),
        (Some("m"), None)
    );
    assert_eq!(
        (preview.wave_height_source.as_deref(), preview.wave_height),
        (Some("cm"), None)
    );
    assert_eq!(preview.water_temperature, None);

    let racers = &preview.racers;
    assert_eq!(
        (racers[2].weight_source.as_deref(), racers[2].weight),
        (Some("-"), None)
    );
    assert_eq!(racers[3].exhibition_time, None);
    assert_eq!(racers[5].tilt_adjustment, None);
    assert!(racers.iter().all(|racer| racer.weight_adjustment.is_none()));
    // 書き換えていないセルは読める
    assert_eq!(racers[0].weight, Some(52.0));
    assert_eq!(racers[0].exhibition_time, Some(6.94));
    assert_eq!(racers[0].tilt_adjustment, Some(-0.5));
}

#[test]
fn weather_as_of_reads_a_single_digit_hour() {
    let preview = parse(&rewritten(
        "preview-as-of-single-digit-hour",
        "preview.html",
    ));
    assert_eq!(preview.weather_as_of_source.as_deref(), Some("9:05現在"));
    assert_eq!(preview.weather_as_of_time, Some(Time::constant(9, 5, 0, 0)));
}

#[test]
fn reads_a_page_whose_sections_are_shifted_by_one() {
    let preview = parse(&fixture("preview-exchange.html"));
    assert_eq!(preview.wind_speed_source.as_deref(), Some("4m"));
    assert_eq!(
        parse(&rewritten("preview-shifted", "preview-exchange.html")),
        preview
    );
}

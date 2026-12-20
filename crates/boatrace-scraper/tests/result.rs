//! 結果の、フィクスチャと書き換えたページの読み方。PHP 版と一致することは `scrapers.rs` で確かめている。

mod common;

use boatrace_scraper::result::{PayoutTarget, parse};
use boatrace_types::Place;
use common::{fixture, rewritten};

#[test]
fn payouts_keep_a_label_written_in_place_of_a_combination() {
    let result = parse(&fixture("result-special-payout.html"));
    assert_eq!(
        result.payouts.win[0].target,
        PayoutTarget::Label("特払".to_owned())
    );
    assert_eq!(result.payouts.win[0].amount, Some(70));
    assert_eq!(
        result.payouts.trifecta[0].target,
        PayoutTarget::Combination("6-1-2".to_owned())
    );
}

#[test]
fn payouts_skip_empty_rows() {
    let result = parse(&fixture("result.html"));
    assert_eq!(result.payouts.trifecta.len(), 1);
    assert_eq!(result.payouts.quinella_place.len(), 3);
    assert_eq!(result.payouts.place.len(), 2);
}

#[test]
fn a_page_without_data_has_no_payouts_and_no_racers() {
    let result = parse(&fixture("program.html"));
    assert!(result.payouts.trifecta.is_empty());
    assert!(result.payouts.place.is_empty());
    assert!(result.refunds.is_empty());
    assert!(result.racers.iter().all(|racer| racer.place.is_none()));
    assert_eq!(result.racers[5].entry_number, 6);
}

/// 中止のレースの結果のページは「レース中止」とだけ書かれ、着順も払戻も無い（2026-09-22 津 9R）
#[test]
fn a_cancelled_race_has_no_places_and_no_payouts() {
    let result = parse(&fixture("result-cancelled.html"));
    assert!(
        result
            .racers
            .iter()
            .all(|racer| racer.place.is_none() && racer.number.is_none())
    );
    assert!(result.payouts.trifecta.is_empty());
    assert!(result.refunds.is_empty());
    assert_eq!(result.technique, None);
}

#[test]
fn refunds_are_the_boats_written_in_the_refund_table() {
    assert_eq!(
        parse(&fixture("result-void-payout.html")).refunds,
        [1, 4, 5, 6]
    );
}

/// レース確定からしばらくは、着順の表が無く払戻の表だけが出る
#[test]
fn racers_are_not_read_unless_the_first_place_is_a_place() {
    let original = parse(&fixture("result.html"));
    let result = parse(&rewritten("result-first-place-not-a-place", "result.html"));
    assert!(
        result
            .racers
            .iter()
            .all(|racer| racer.place_source.is_none()
                && racer.course_number.is_none()
                && racer.number.is_none())
    );
    assert_eq!(result.payouts, original.payouts);
}

#[test]
fn a_start_row_without_a_boat_is_read_as_the_boat_of_its_course() {
    let result = parse(&rewritten("result-start-without-boat", "result.html"));
    assert_eq!(result.racers[3].course_number, None);
    assert_eq!(result.racers[3].start_timing_source.as_deref(), Some(".13"));
}

#[test]
fn a_boat_listed_twice_keeps_its_first_row_in_each_table() {
    let result = parse(&rewritten("result-boat-listed-twice", "result.html"));
    assert_eq!(result.racers[0].course_number, Some(1));
    assert_eq!(result.racers[0].number, Some(4036));
    assert_eq!(result.racers[1].course_number, None);
    assert_eq!(result.racers[1].place, None);
    assert_eq!(result.racers[1].number, None);
}

#[test]
fn a_place_row_without_a_boat_is_read_as_the_boat_of_its_position() {
    let result = parse(&rewritten("result-place-row-without-boat", "result.html"));
    assert_eq!(result.racers[2].place, Some(Place::三着));
    assert_eq!(result.racers[2].number, Some(3867));
}

/// 同着のときに使う払戻の行も読む
#[test]
fn every_payout_row_is_read_when_filled() {
    let payouts = parse(&rewritten("result-every-payout-row-filled", "result.html")).payouts;
    let counts = [
        &payouts.trifecta,
        &payouts.trio,
        &payouts.exacta,
        &payouts.quinella,
        &payouts.quinella_place,
        &payouts.win,
        &payouts.place,
    ]
    .map(Vec::len);
    // 2連単・2連複は、このページでは2行しかない
    assert_eq!(counts, [2, 2, 2, 2, 5, 2, 3]);
    assert_eq!(
        payouts.quinella_place[4].target,
        PayoutTarget::Combination("9".to_owned())
    );
    assert_eq!(payouts.quinella_place[4].amount, Some(100));
}

#[test]
fn a_negative_payout_amount_is_not_read() {
    let payouts = parse(&rewritten("result-negative-payout", "result.html")).payouts;
    assert_eq!(
        payouts.trifecta[0].target,
        PayoutTarget::Combination("1-2-3".to_owned())
    );
    assert_eq!(payouts.trifecta[0].amount, None);
}

#[test]
fn reads_a_page_whose_sections_are_shifted_by_one() {
    let result = parse(&fixture("result-void-payout.html"));
    assert_eq!(result.refunds, [1, 4, 5, 6]);
    assert_eq!(result.racers[0].place, Some(Place::フライング));
    assert_eq!(
        parse(&rewritten("result-shifted", "result-void-payout.html")),
        result
    );
}

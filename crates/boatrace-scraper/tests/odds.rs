//! オッズの、フィクスチャと書き換えたページの読み方。PHP 版と一致することは `scrapers.rs` で確かめている。

mod common;

use boatrace_scraper::odds::{
    OddsRange, parse_exacta_and_quinella, parse_quinella_place, parse_trifecta, parse_trio,
    parse_win_and_place,
};
use common::{fixture, rewritten};

fn range(lower_limit: f64, upper_limit: f64) -> OddsRange {
    OddsRange::new(lower_limit, upper_limit)
}

/// セルは、ほかのページと同じく全角を半角にしてから読む
#[test]
fn cells_in_full_width_characters_are_read() {
    let html = fixture("oddstf.html");
    let rewritten = rewritten("odds-full-width", "oddstf.html");
    assert_ne!(rewritten, html);
    assert_eq!(parse_win_and_place(&rewritten), parse_win_and_place(&html));
}

/// データの無いページでは、すべての組番がそろい、オッズはすべて `None` になる
#[test]
fn a_page_without_data_has_every_combination_in_order_without_odds() {
    let html = fixture("stadium.html");

    let trifecta = parse_trifecta(&html);
    assert_eq!(trifecta.len(), 120);
    assert_eq!(trifecta[0].combination, [1, 2, 3]);
    assert_eq!(trifecta[1].combination, [1, 2, 4]);
    assert_eq!(trifecta[4].combination, [1, 3, 2]);
    assert_eq!(trifecta[119].combination, [6, 5, 4]);
    assert!(trifecta.is_sorted_by_key(|odds| odds.combination));
    assert!(trifecta.iter().all(|odds| odds.odds.is_none()));

    let trio = parse_trio(&html);
    assert_eq!(trio.len(), 20);
    assert_eq!(trio[0].combination, [1, 2, 3]);
    assert_eq!(trio[19].combination, [4, 5, 6]);
    assert!(trio.is_sorted_by_key(|odds| odds.combination));
    assert!(trio.iter().all(|odds| odds.odds.is_none()));

    let pairs = parse_exacta_and_quinella(&html);
    assert_eq!(pairs.exacta.len(), 30);
    assert_eq!(pairs.exacta[5].combination, [2, 1]);
    assert!(pairs.exacta.is_sorted_by_key(|odds| odds.combination));
    assert_eq!(pairs.quinella.len(), 15);
    assert_eq!(pairs.quinella[14].combination, [5, 6]);
    assert!(pairs.quinella.is_sorted_by_key(|odds| odds.combination));
    assert!(
        pairs
            .exacta
            .iter()
            .chain(&pairs.quinella)
            .all(|odds| odds.odds.is_none())
    );

    let quinella_place = parse_quinella_place(&html);
    assert_eq!(quinella_place.len(), 15);
    assert!(quinella_place.is_sorted_by_key(|odds| odds.combination));
    assert!(quinella_place.iter().all(|odds| odds.odds.is_none()));

    let singles = parse_win_and_place(&html);
    let win: Vec<[u8; 1]> = singles.win.iter().map(|odds| odds.combination).collect();
    let place: Vec<[u8; 1]> = singles.place.iter().map(|odds| odds.combination).collect();
    assert_eq!(win, [[1], [2], [3], [4], [5], [6]]);
    assert_eq!(place, win);
    assert!(singles.win.iter().all(|odds| odds.odds.is_none()));
    assert!(singles.place.iter().all(|odds| odds.odds.is_none()));
}

#[test]
fn reads_pages_whose_sections_are_shifted_by_one() {
    let shifted = |name| rewritten("odds-shifted", name);

    let odds = parse_trifecta(&fixture("odds3t.html"));
    assert_eq!(odds[0].odds, Some(6.9));
    assert_eq!(parse_trifecta(&shifted("odds3t.html")), odds);

    let odds = parse_trio(&fixture("odds3f.html"));
    assert_eq!(odds[0].odds, Some(3.8));
    assert_eq!(parse_trio(&shifted("odds3f.html")), odds);

    let odds = parse_exacta_and_quinella(&fixture("odds2tf.html"));
    assert_eq!(odds.exacta[0].odds, Some(2.3));
    assert_eq!(odds.quinella[0].odds, Some(1.7));
    assert_eq!(parse_exacta_and_quinella(&shifted("odds2tf.html")), odds);

    let odds = parse_quinella_place(&fixture("oddsk.html"));
    assert_eq!(odds[0].odds, Some(range(1.7, 2.4)));
    assert_eq!(parse_quinella_place(&shifted("oddsk.html")), odds);

    let odds = parse_win_and_place(&fixture("oddstf.html"));
    assert_eq!(odds.win[0].odds, Some(1.1));
    assert_eq!(odds.place[0].odds, Some(range(1.0, 1.0)));
    assert_eq!(parse_win_and_place(&shifted("oddstf.html")), odds);
}

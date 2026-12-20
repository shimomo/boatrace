//! オリジナル展示の、フィクスチャの読み方。PHP 版と一致することは `scrapers.rs` で確かめている。

use std::path::Path;

use boatrace_scraper_boatcast::time::{OriginalTimes, parse};

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn times(times: &OriginalTimes) -> Vec<[Option<f64>; 4]> {
    times
        .racers
        .iter()
        .map(|racer| {
            [
                racer.lap_time,
                racer.half_lap_time,
                racer.turn_time,
                racer.straight_time,
            ]
        })
        .collect()
}

#[test]
fn reads_the_items_by_their_names() {
    // 芦屋は一周・まわり足・直線
    let ashiya = parse(&fixture("oriten-ashiya.txt"));
    assert_eq!(
        times(&ashiya)[0],
        [Some(36.88), None, Some(7.73), Some(7.78)]
    );
    // 桐生は一周の代わりに半周ラップ
    let kiryu = parse(&fixture("oriten-kiryu.txt"));
    assert_eq!(
        times(&kiryu)[0],
        [None, Some(18.50), Some(4.30), Some(7.43)]
    );
}

#[test]
fn puts_one_space_between_the_family_and_given_names() {
    let ashiya = parse(&fixture("oriten-ashiya.txt"));
    assert_eq!(ashiya.racers[0].name.as_deref(), Some("井上 恵一"));
    assert_eq!(ashiya.racers[5].entry_number, 6);
}

#[test]
fn a_race_not_measured_has_no_values() {
    let unmeasured = parse(&fixture("oriten-unmeasured.txt"));
    assert_eq!(unmeasured, parse(""));
    assert!(unmeasured.racers.iter().all(|racer| racer.name.is_none()));
    assert_eq!(times(&unmeasured), vec![[None; 4]; 6]);
    assert_eq!(
        unmeasured
            .racers
            .iter()
            .map(|racer| racer.entry_number)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6]
    );
}

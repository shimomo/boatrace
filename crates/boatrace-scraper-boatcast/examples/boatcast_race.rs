//! 1レースのオリジナル展示・発売票数・オッズを実際のボートキャストから取得し、いくつかの値を表示する。テストは
//! ネットワークへ出ないので、実際のファイルで URL と読み方が合っているかはこれで確かめる。取得は7回から（票数と
//! オッズは、確定のファイルが無ければ発売中も取るので、多いと13回）。日付だけを渡すと、その日の開催一覧を表示する。
//!
//! ```sh
//! cargo run -p boatrace-scraper-boatcast --example boatcast_race -- 2026-12-19
//! cargo run -p boatrace-scraper-boatcast --example boatcast_race -- 2026-12-19 戸田 1
//! ```

use boatrace_http::Client;
use boatrace_scraper_boatcast::{odds, stadium, time, vote};
use boatrace_types::Stadium;
use jiff::civil::Date;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: race <date> [<stadium> <race number>]";
    let date: Date = args.next().ok_or(usage)?.parse()?;
    let client = Client::new()?;
    let Some(stadium) = args.next() else {
        let stadiums: Vec<&str> = stadium::fetch(&client, date)
            .await?
            .iter()
            .map(|stadium| stadium.name())
            .collect();
        println!("stadiums: {stadiums:?}");
        return Ok(());
    };
    let stadium = Stadium::from_name(&stadium).ok_or("unknown stadium")?;
    let race_number: u8 = args.next().ok_or(usage)?.parse()?;

    let times = time::fetch(&client, date, stadium, race_number).await?;
    for racer in &times.racers {
        println!(
            "time: {} {:?} lap {:?} half {:?} turn {:?} straight {:?}",
            racer.entry_number,
            racer.name,
            racer.lap_time,
            racer.half_lap_time,
            racer.turn_time,
            racer.straight_time
        );
    }

    let votes = vote::fetch(&client, date, stadium, race_number).await?;
    let win: Vec<Option<i64>> = votes.win.iter().map(|vote| vote.votes).collect();
    println!(
        "votes: fixed {} win {win:?} trifecta total {:?}",
        votes.is_fixed(),
        votes.totals.trifecta.total
    );
    println!("votes sources: {:?}", votes.sources);

    let odds = odds::fetch(&client, date, stadium, race_number).await?;
    let win: Vec<Option<f64>> = odds.win.iter().map(|odds| odds.odds).collect();
    println!(
        "odds: fixed {} win {win:?} trifecta 1-2-3 {:?}",
        odds.is_fixed(),
        odds.trifecta[0].odds
    );
    Ok(())
}

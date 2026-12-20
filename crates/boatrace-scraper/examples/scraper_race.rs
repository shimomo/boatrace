//! 1レースの出走表・直前情報・オッズ・結果を実際のサイトから取得し、いくつかの値を表示する。テストはネットワークへ
//! 出ないので、実際のサイトで URL と読み方が合っているかはこれで確かめる。取得は8回（オッズが5ページ）。
//! 日付だけを渡すと、その日の開催場の一覧を表示する（取得は1回）。
//!
//! ```sh
//! cargo run -p boatrace-scraper --example scraper_race -- 2026-12-19
//! cargo run -p boatrace-scraper --example scraper_race -- 2026-12-19 福岡 1
//! ```

use boatrace_http::Client;
use boatrace_scraper::{odds, preview, program, result, stadium};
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

    let program = program::fetch(&client, date, stadium, race_number).await?;
    println!(
        "program: {:?} {:?} {:?} closed at {:?}",
        program.title, program.subtitle, program.day_number_source, program.closed_at
    );
    for racer in &program.racers {
        println!(
            "  {} {:?} {:?} {:?}",
            racer.entry_number, racer.name, racer.rank, racer.average_start_timing
        );
    }

    let preview = preview::fetch(&client, date, stadium, race_number).await?;
    println!(
        "preview: {:?} {:?} wind {:?} {:?}",
        preview.weather, preview.weather_as_of_source, preview.wind_speed, preview.wind_direction
    );

    let odds = odds::fetch(&client, date, stadium, race_number).await?;
    let win: Vec<Option<f64>> = odds.win.iter().map(|odds| odds.odds).collect();
    println!(
        "odds: win {win:?}, trifecta 1-2-3 {:?}",
        odds.trifecta[0].odds
    );

    let result = result::fetch(&client, date, stadium, race_number).await?;
    let places: Vec<_> = result.racers.iter().map(|racer| racer.place).collect();
    println!("result: {places:?} {:?}", result.payouts.trifecta);
    Ok(())
}

//! README の「使い方」の例。README を書き換えたら、こちらも同じにすること（こちらはビルドで確かめられる）。

use boatrace::Client;
use boatrace::boatcast::odds as boatcast_odds;
use boatrace::scraper::{batch, program};
use boatrace::types::Stadium;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1つのプロセスでは、1つのクライアントを使い回す（リクエストの間隔をあける仕組みを共有するため）
    let client = Client::new()?;
    let date = "2026-08-01".parse()?;

    // 公式サイト：福岡 1R の出走表
    let program = program::fetch(&client, date, Stadium::福岡, 1).await?;
    for racer in &program.racers {
        println!("{} {:?} {:?}", racer.entry_number, racer.name, racer.rank);
    }

    // ボートキャスト：同じレースのオッズ（確定が無ければ発売中）
    let odds = boatcast_odds::fetch(&client, date, Stadium::福岡, 1).await?;
    let win: Vec<Option<f64>> = odds.win.iter().map(|odds| odds.odds).collect();
    println!("単勝 {win:?}");

    // その日に開催している場の、すべてのレースの結果（1レースずつ、間隔をあけて取る）
    for item in batch::results(&client, date, &[], &[], &()).await? {
        match item.result {
            Ok(result) => println!(
                "{:?} {}R {:?}",
                item.stadium, item.race_number, result.technique
            ),
            Err(error) => eprintln!(
                "{:?} {}R を取れなかった: {error}",
                item.stadium, item.race_number
            ),
        }
    }
    Ok(())
}

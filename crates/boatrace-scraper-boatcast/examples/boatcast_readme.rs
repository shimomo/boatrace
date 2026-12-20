//! README の「使い方」の例。README を書き換えたら、こちらも同じにすること（こちらはビルドで確かめられる）。

use boatrace_http::Client;
use boatrace_scraper_boatcast::odds;
use boatrace_types::Stadium;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new()?;
    let date = "2026-08-01".parse()?;
    let odds = odds::fetch(&client, date, Stadium::福岡, 1).await?;
    println!("確定 {} {:?}", odds.is_fixed(), odds.sources);
    Ok(())
}

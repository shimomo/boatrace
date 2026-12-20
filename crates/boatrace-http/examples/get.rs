//! URL を1つ取得し、状態・HTTP のバージョン・かかった時間・`Server-Timing` を表示する。実際のサイトで、HTTP/2 で
//! 取れているか、待たされていないか（`edge` の `dur`）を確かめるのに使う。テストはネットワークへ出ないので、
//! 実際のサイトはこれで確かめる。
//!
//! ```sh
//! cargo run -p boatrace-http --example get -- https://www.boatrace.jp/owpc/pc/race/index
//! ```

use std::time::Instant;

use boatrace_http::{Client, Observation};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::args().nth(1).ok_or("usage: get <url>")?;
    let client = Client::builder()
        .observer(|observation: &Observation<'_>| {
            for timing in observation.server_timing {
                println!(
                    "server-timing: {} dur={:?} desc={:?}",
                    timing.name, timing.duration, timing.description
                );
            }
        })
        .build()?;

    let start = Instant::now();
    let response = client.get(&url).await?;
    println!(
        "{:?} {} {} bytes in {:?}",
        response.version(),
        response.status(),
        response.body().len(),
        start.elapsed()
    );
    Ok(())
}

# 🚤 boatrace

[![rust](https://img.shields.io/crates/msrv/boatrace?label=rust)](https://crates.io/crates/boatrace)
[![crates.io](https://img.shields.io/crates/v/boatrace)](https://crates.io/crates/boatrace)
[![docs.rs](https://img.shields.io/docsrs/boatrace)](https://docs.rs/boatrace)
[![license](https://img.shields.io/crates/l/boatrace)](https://crates.io/crates/boatrace)

競艇（ボートレース）のデータ取得ライブラリです。

ボートレースの公式サイト（boatrace.jp）とボートキャスト（race.boatcast.jp）から、開催場・出走表・直前情報・オッズ・結果・オリジナル展示・発売票数を取得します。各 crate を feature で選んで、まとめて使えるようにした crate です。

## 💾 導入

```toml
[dependencies]
boatrace = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

| モジュール | 中身 | feature |
|---|---|---|
| `boatrace::scraper` | 公式サイト（[boatrace-scraper](https://crates.io/crates/boatrace-scraper)） | `scraper`（既定） |
| `boatrace::boatcast` | ボートキャスト（[boatrace-scraper-boatcast](https://crates.io/crates/boatrace-scraper-boatcast)） | `boatcast`（既定） |
| `boatrace::types` | enum と型（[boatrace-types](https://crates.io/crates/boatrace-types)） | いつも |
| `boatrace::http` | 取得の層（[boatrace-http](https://crates.io/crates/boatrace-http)） | いつも |
| `boatrace::text` | 文字列の変換（[boatrace-text](https://crates.io/crates/boatrace-text)） | いつも |

片方のサイトだけを使うなら、既定の feature を外して選びます。

```toml
boatrace = { version = "0.1", default-features = false, features = ["scraper"] }
```

## ⚡ 使い方

```rust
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
```

## ⚠️ 注意

- リクエストの間隔は平均1秒です。1つのプロセスでは1つの `Client` を使い回してください
- **取得するサイトの構造が変わると**、正しく取れなくなることがあります
- 利用するときは、取得するサイトの利用規約を守ってください

サイトごとの注意は [boatrace-scraper](https://crates.io/crates/boatrace-scraper) と [boatrace-scraper-boatcast](https://crates.io/crates/boatrace-scraper-boatcast) の README を、全体は [リポジトリの README](https://github.com/shimomo/boatrace) を見てください。

## 📄 ライセンス

[MIT license](LICENSE) の下で公開されています。

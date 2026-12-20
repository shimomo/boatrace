# 🚤 Boatrace

[![test](https://github.com/shimomo/boatrace/actions/workflows/test.yml/badge.svg)](https://github.com/shimomo/boatrace/actions/workflows/test.yml)

競艇（ボートレース）のデータ取得ライブラリです（Rust）。

ボートレースの公式サイト（boatrace.jp）とボートキャスト（race.boatcast.jp）から、開催場・出走表・直前情報・オッズ・結果・オリジナル展示・発売票数を取得します。

---

## 📦 crate

| crate | 説明 |
|---|---|
| [`boatrace`](crates/boatrace) | 下の crate を feature で選んでまとめて使う（既定で公式サイトとボートキャストの両方） |
| [`boatrace-scraper`](crates/boatrace-scraper) | 公式サイトの開催場・出走表・直前情報・オッズ・結果 |
| [`boatrace-scraper-boatcast`](crates/boatrace-scraper-boatcast) | ボートキャストの開催一覧・オリジナル展示・発売票数・オッズ |
| [`boatrace-http`](crates/boatrace-http) | 取得の層（ブラウザらしいヘッダ・間隔・取り直し・観測の口） |
| [`boatrace-types`](crates/boatrace-types) | enum と型（場・級別・着順・決まり手・オッズなど） |
| [`boatrace-text`](crates/boatrace-text) | サイトの文字列の変換（全角・半角、数の読み方） |

ふつうは `boatrace` だけを入れれば足ります。

---

## 💾 導入

```toml
[dependencies]
boatrace = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Rust 1.88 以上が要ります。

---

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

取得はどれも async で、[tokio](https://tokio.rs) の上で動きます。保存したページを読み直すときは、各モジュールの `parse`（HTML を受け取る同期関数）を使います。

---

## ⚠️ 注意

- **取得するサイトの構造が変わると**、正しく取れなくなることがあります
- **リクエストの間隔は平均1秒**（0.5〜1.5 倍のゆらぎ付き）です。`Client` を複製しても間隔は共有されるので、1つのプロセスでは1つの `Client` を使い回してください。複数のタスクから同時に呼んでも、前のリクエストが終わってから1つずつ送られるので、並行に投げても速くはなりません
- 公式サイトは、ブラウザらしくないリクエストを8〜10秒待たせて返します。`Client` はブラウザと同じヘッダを付けて HTTP/2 で送るので、待たされません。`Observer` を渡すと、応答ごとに `Server-Timing`（待たされたかどうか）を受け取れます
- データの無いページ（まだ公開されていない、開催していないなど）は、エラーではなく、値が `None` の形で返ります。ブロックや障害（公式サイトは 2xx 以外、ボートキャストは 200・403・404 以外）は、データが無いとはせずにエラー（`Error::Status`）になります
- 利用するときは、取得するサイトの利用規約を守ってください

---

## 🛠️ 開発

```bash
cargo test --workspace                                                  # テスト（ネットワークへは出ない）
cargo clippy --workspace --all-targets
cargo fmt --all
CARGO_TARGET_DIR=target/msrv cargo +1.88 test --workspace --all-targets  # MSRV で通るか
```

実際のサイトでは、各 crate の example で確かめます。

```bash
cargo run -p boatrace-scraper --example scraper_race -- 2026-08-01 福岡 1
cargo run -p boatrace-scraper-boatcast --example boatcast_race -- 2026-08-01 福岡 1
```

リリースは [release-plz](https://release-plz.dev) が行います。`main` に入ったコミットから、版の上げ方と各 crate の `CHANGELOG.md` を書いたリリースの PR を作り、それをマージすると crates.io へ公開します。

---

## 📄 ライセンス

Boatrace は [MIT license](LICENSE) の下で公開されています。

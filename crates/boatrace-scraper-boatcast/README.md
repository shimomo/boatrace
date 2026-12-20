# 🚤 boatrace-scraper-boatcast

[![rust](https://img.shields.io/crates/msrv/boatrace-scraper-boatcast?label=rust)](https://crates.io/crates/boatrace-scraper-boatcast)
[![crates.io](https://img.shields.io/crates/v/boatrace-scraper-boatcast)](https://crates.io/crates/boatrace-scraper-boatcast)
[![docs.rs](https://img.shields.io/docsrs/boatrace-scraper-boatcast)](https://docs.rs/boatrace-scraper-boatcast)
[![license](https://img.shields.io/crates/l/boatrace-scraper-boatcast)](https://crates.io/crates/boatrace-scraper-boatcast)

競艇（ボートレース）のボートキャスト（race.boatcast.jp）から、開催一覧・オリジナル展示・発売票数・オッズを取得します。

[`boatrace`](https://crates.io/crates/boatrace) からまとめて使うこともできます（`boatrace::boatcast`）。

## 💾 導入

```toml
[dependencies]
boatrace-http = "0.1"
boatrace-scraper-boatcast = "0.1"
boatrace-types = "0.1"
jiff = "1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## ⚡ 使い方

| モジュール | 取るもの | 1件を取る | まとめて取る |
|---|---|---|---|
| `stadium` | その日の開催一覧 | `stadium::fetch(&client, date)` | |
| `time` | オリジナル展示 | `time::fetch(&client, date, stadium, race_number)` | `batch::times` |
| `vote` | 発売票数 | `vote::fetch(…)`・`vote::fetch_on_sale(…)` | `batch::votes`・`batch::votes_on_sale` |
| `odds` | オッズ | `odds::fetch(…)`・`odds::fetch_on_sale(…)` | `batch::odds`・`batch::odds_on_sale` |

票数とオッズは、確定のファイルから取り、無ければ発売中のファイルを取ります（`fetch_on_sale` は発売中だけ）。ファイルごとに、読めたか・読めなかった理由（未公開・発売前・中止・想定外）を `Source` で返します。

データの無いファイルは 403（か 404）で返り、値の無い形（票数とオッズは未公開）になります。それ以外で 200 でない応答（障害など）は、無いとはせずに `Error::Status` になります。

```rust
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
```

### 取得結果の例

値を `{:#?}` で表示したものです。読みやすいよう、`Some(…)` や短い構造体は1行にまとめ、長い並びは途中から省いています。オリジナル展示は2026年8月5日の桐生 1R、それ以外は2026年8月1日の福岡 1R です。票数とオッズの `ETag` と `Last-Modified` は、例のために付けた値です。

<details>
<summary><code>stadium::fetch(&amp;client, date)</code>（開催一覧）</summary>

<!-- output: stadium -->
```text
[桐生, 多摩川, 浜名湖, 常滑, 津, 三国, びわこ, 尼崎, 丸亀, 児島, 徳山, 若松, 福岡, 唐津]
```
<!-- /output -->

</details>

<details>
<summary><code>time::fetch(&amp;client, date, Stadium::桐生, 1)</code>（オリジナル展示）</summary>

<!-- output: time -->
```text
OriginalTimes {
    racers: [
        RacerTimes {
            entry_number: 1,
            name: Some("柴田 愛梨"),
            lap_time: None,
            half_lap_time: Some(18.5),
            turn_time: Some(4.3),
            straight_time: Some(7.43),
        },
        // 残りの 5 件は同じ形なので省略
    ],
}
```
<!-- /output -->

</details>

<details>
<summary><code>vote::fetch(&amp;client, date, Stadium::福岡, 1)</code>（発売票数）</summary>

<!-- output: vote -->
```text
RaceVotes {
    sources: [
        Read { is_fixed: true, etag: Some("\"hyousu1\""), last_modified: Some(2026-08-01T03:11:05Z) },
        Read { is_fixed: true, etag: Some("\"hyousu2\""), last_modified: Some(2026-08-01T03:12:05Z) },
        Read { is_fixed: true, etag: Some("\"hyousu3\""), last_modified: Some(2026-08-01T03:13:05Z) },
    ],
    trifecta: [
        Vote { combination: [1, 2, 3], votes: Some(19241) },
        Vote { combination: [1, 2, 4], votes: Some(25522) },
        Vote { combination: [1, 2, 5], votes: Some(16430) },
        Vote { combination: [1, 2, 6], votes: Some(2199) },
        Vote { combination: [1, 3, 2], votes: Some(6742) },
        Vote { combination: [1, 3, 4], votes: Some(6375) },
        // 残りの 114 件は省略
    ],
    trio: [
        Vote { combination: [1, 2, 3], votes: Some(429) },
        Vote { combination: [1, 2, 4], votes: Some(492) },
        Vote { combination: [1, 2, 5], votes: Some(380) },
        Vote { combination: [1, 2, 6], votes: Some(66) },
        Vote { combination: [1, 3, 4], votes: Some(161) },
        Vote { combination: [1, 3, 5], votes: Some(101) },
        // 残りの 14 件は省略
    ],
    exacta: [
        Vote { combination: [1, 2], votes: Some(1333) },
        Vote { combination: [1, 3], votes: Some(414) },
        Vote { combination: [1, 4], votes: Some(752) },
        Vote { combination: [1, 5], votes: Some(536) },
        Vote { combination: [1, 6], votes: Some(44) },
        Vote { combination: [2, 1], votes: Some(163) },
        // 残りの 24 件は省略
    ],
    quinella: [
        Vote { combination: [1, 2], votes: Some(206) },
        Vote { combination: [1, 3], votes: Some(52) },
        Vote { combination: [1, 4], votes: Some(89) },
        Vote { combination: [1, 5], votes: Some(63) },
        Vote { combination: [1, 6], votes: Some(10) },
        Vote { combination: [2, 3], votes: Some(6) },
        // 残りの 9 件は省略
    ],
    quinella_place: [
        Vote { combination: [1, 2], votes: Some(35) },
        Vote { combination: [1, 3], votes: Some(50) },
        Vote { combination: [1, 4], votes: Some(36) },
        Vote { combination: [1, 5], votes: Some(59) },
        Vote { combination: [1, 6], votes: Some(7) },
        Vote { combination: [2, 3], votes: Some(8) },
        // 残りの 9 件は省略
    ],
    win: [
        Vote { combination: [1], votes: Some(127) },
        Vote { combination: [2], votes: Some(15) },
        Vote { combination: [3], votes: Some(5) },
        Vote { combination: [4], votes: Some(27) },
        Vote { combination: [5], votes: Some(10) },
        Vote { combination: [6], votes: Some(4) },
    ],
    place: [
        Vote { combination: [1], votes: Some(48) },
        Vote { combination: [2], votes: Some(7) },
        Vote { combination: [3], votes: Some(9) },
        Vote { combination: [4], votes: Some(9) },
        Vote { combination: [5], votes: Some(4) },
        Vote { combination: [6], votes: Some(7) },
    ],
    totals: VoteTotals {
        trifecta: VoteTotal { total: Some(178529), refunded: Some(0), effective: Some(178529) },
        trio: VoteTotal { total: Some(2227), refunded: Some(0), effective: Some(2227) },
        exacta: VoteTotal { total: Some(4138), refunded: Some(0), effective: Some(4138) },
        quinella: VoteTotal { total: Some(474), refunded: Some(0), effective: Some(474) },
        quinella_place: VoteTotal { total: Some(284), refunded: Some(0), effective: Some(284) },
        win: VoteTotal { total: Some(188), refunded: Some(0), effective: Some(188) },
        place: VoteTotal { total: Some(84), refunded: Some(0), effective: Some(84) },
    },
}
```
<!-- /output -->

</details>

<details>
<summary><code>odds::fetch(…)</code>（オッズ）</summary>

<!-- output: odds -->
```text
RaceOdds {
    sources: [
        Read { is_fixed: true, etag: Some("\"od1\""), last_modified: Some(2026-08-01T03:11:05Z) },
        Read { is_fixed: true, etag: Some("\"od2\""), last_modified: Some(2026-08-01T03:12:05Z) },
        Read { is_fixed: true, etag: Some("\"od3\""), last_modified: Some(2026-08-01T03:13:05Z) },
    ],
    trifecta: [
        Odds { combination: [1, 2, 3], odds: Some(6.9) },
        Odds { combination: [1, 2, 4], odds: Some(5.2) },
        Odds { combination: [1, 2, 5], odds: Some(8.1) },
        Odds { combination: [1, 2, 6], odds: Some(60.8) },
        Odds { combination: [1, 3, 2], odds: Some(19.8) },
        Odds { combination: [1, 3, 4], odds: Some(21.0) },
        // 残りの 114 件は省略
    ],
    trio: [
        Odds { combination: [1, 2, 3], odds: Some(3.8) },
        Odds { combination: [1, 2, 4], odds: Some(3.3) },
        Odds { combination: [1, 2, 5], odds: Some(4.3) },
        Odds { combination: [1, 2, 6], odds: Some(25.3) },
        Odds { combination: [1, 3, 4], odds: Some(10.3) },
        Odds { combination: [1, 3, 5], odds: Some(16.5) },
        // 残りの 14 件は省略
    ],
    exacta: [
        Odds { combination: [1, 2], odds: Some(2.3) },
        Odds { combination: [1, 3], odds: Some(7.4) },
        Odds { combination: [1, 4], odds: Some(4.1) },
        Odds { combination: [1, 5], odds: Some(5.7) },
        Odds { combination: [1, 6], odds: Some(70.5) },
        Odds { combination: [2, 1], odds: Some(19.0) },
        // 残りの 24 件は省略
    ],
    quinella: [
        Odds { combination: [1, 2], odds: Some(1.7) },
        Odds { combination: [1, 3], odds: Some(6.8) },
        Odds { combination: [1, 4], odds: Some(3.9) },
        Odds { combination: [1, 5], odds: Some(5.6) },
        Odds { combination: [1, 6], odds: Some(35.5) },
        Odds { combination: [2, 3], odds: Some(59.2) },
        // 残りの 9 件は省略
    ],
    quinella_place: [
        RangeOdds { combination: [1, 2], odds: Some(OddsRange { lower_limit: 1.7, upper_limit: 2.4 }) },
        RangeOdds { combination: [1, 3], odds: Some(OddsRange { lower_limit: 1.6, upper_limit: 1.8 }) },
        RangeOdds { combination: [1, 4], odds: Some(OddsRange { lower_limit: 1.9, upper_limit: 2.4 }) },
        RangeOdds { combination: [1, 5], odds: Some(OddsRange { lower_limit: 1.3, upper_limit: 1.6 }) },
        RangeOdds { combination: [1, 6], odds: Some(OddsRange { lower_limit: 8.3, upper_limit: 9.3 }) },
        RangeOdds { combination: [2, 3], odds: Some(OddsRange { lower_limit: 6.7, upper_limit: 9.2 }) },
        // 残りの 9 件は省略
    ],
    win: [
        Odds { combination: [1], odds: Some(1.1) },
        Odds { combination: [2], odds: Some(9.4) },
        Odds { combination: [3], odds: Some(28.2) },
        Odds { combination: [4], odds: Some(5.2) },
        Odds { combination: [5], odds: Some(14.1) },
        Odds { combination: [6], odds: Some(35.2) },
    ],
    place: [
        RangeOdds { combination: [1], odds: Some(OddsRange { lower_limit: 1.0, upper_limit: 1.0 }) },
        RangeOdds { combination: [2], odds: Some(OddsRange { lower_limit: 2.3, upper_limit: 4.6 }) },
        RangeOdds { combination: [3], odds: Some(OddsRange { lower_limit: 1.8, upper_limit: 3.7 }) },
        RangeOdds { combination: [4], odds: Some(OddsRange { lower_limit: 1.8, upper_limit: 3.7 }) },
        RangeOdds { combination: [5], odds: Some(OddsRange { lower_limit: 3.7, upper_limit: 7.5 }) },
        RangeOdds { combination: [6], odds: Some(OddsRange { lower_limit: 2.3, upper_limit: 4.6 }) },
    ],
}
```
<!-- /output -->

</details>

## ⚠️ 注意

- **ボートキャストの構造が変わると**、正しく取れなくなることがあります
- **江戸川にはオリジナル展示がありません**。取得すると、値の無い形で返ります
- 発売票数とオッズは、それぞれ1レースで3つのファイルを取ります。確定のファイルが無ければ発売中のファイルも取るので、多いと6回になります。一括取得では件数に気をつけてください
- 利用するときは、ボートキャストの利用規約を守ってください

## 📄 ライセンス

[MIT license](LICENSE) の下で公開されています。

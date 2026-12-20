# 🚤 boatrace-scraper

[![rust](https://img.shields.io/crates/msrv/boatrace-scraper?label=rust)](https://crates.io/crates/boatrace-scraper)
[![crates.io](https://img.shields.io/crates/v/boatrace-scraper)](https://crates.io/crates/boatrace-scraper)
[![docs.rs](https://img.shields.io/docsrs/boatrace-scraper)](https://docs.rs/boatrace-scraper)
[![license](https://img.shields.io/crates/l/boatrace-scraper)](https://crates.io/crates/boatrace-scraper)

競艇（ボートレース）の公式サイト（boatrace.jp）から、開催場・出走表・直前情報・オッズ・結果を取得します。

[`boatrace`](https://crates.io/crates/boatrace) からまとめて使うこともできます（`boatrace::scraper`）。

## 💾 導入

```toml
[dependencies]
boatrace-http = "0.1"
boatrace-scraper = "0.1"
boatrace-types = "0.1"
jiff = "1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## ⚡ 使い方

| モジュール | 取るもの | 1件を取る | まとめて取る |
|---|---|---|---|
| `stadium` | その日の開催場 | `stadium::fetch(&client, date)` | |
| `program` | 出走表 | `program::fetch(&client, date, stadium, race_number)` | `batch::programs` |
| `preview` | 直前情報 | `preview::fetch(…)` | `batch::previews` |
| `odds` | オッズ（5ページ） | `odds::fetch(…)` | `batch::odds` |
| `result` | 結果 | `result::fetch(…)` | `batch::results` |

`batch` の関数は、その日に開催している場と指定した場の重なり × 指定したレースを、1つずつ取ります（場・レースを空にすると、すべて）。1レースが取れなくても止まらず、レースごとに結果を返します。

データの無いページ（公式サイトは 200 で中身が空のページを返します）は、値を `None` で埋めて返します。2xx でない応答（ブロック・障害など）は `Error::Status` になります。

各モジュールの `parse` は、ページの HTML を受け取って読む同期関数です。保存したページを読み直すときに使います。`program::parse` はレース番号も受け取ります。オッズは5ページに分かれているので、`odds` にはページごとの `parse_trifecta`・`parse_trio`・`parse_exacta_and_quinella`・`parse_quinella_place`・`parse_win_and_place` があります。

```rust
use boatrace_http::Client;
use boatrace_scraper::program;
use boatrace_types::Stadium;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new()?;
    let date = "2026-08-01".parse()?;
    let program = program::fetch(&client, date, Stadium::福岡, 1).await?;
    println!("{:?} {:?}", program.title, program.racers[0].name);
    Ok(())
}
```

### 取得結果の例

2026年8月1日の福岡 1R を取ったときの値を、`{:#?}` で表示したものです。読みやすいよう、`Some(…)` や短い構造体は1行にまとめ、長い並びは途中から省いています。

<details>
<summary><code>stadium::fetch(&amp;client, date)</code>（開催場）</summary>

<!-- output: stadium -->
```text
[桐生, 多摩川, 浜名湖, 常滑, 津, 三国, びわこ, 尼崎, 丸亀, 児島, 徳山, 若松, 福岡, 唐津]
```
<!-- /output -->

</details>

<details>
<summary><code>program::fetch(&amp;client, date, Stadium::福岡, 1)</code>（出走表）</summary>

<!-- output: program -->
```text
Program {
    closed_at: Some(12:17:00),
    grade_source: Some("ippan"),
    grade: Some(OPEN),
    title: Some("西部ボートレース記者クラブ杯"),
    subtitle: Some("カタメン1予選"),
    distance_source: Some("1800m"),
    distance: Some(1800),
    is_stabilizer_used_source: None,
    is_stabilizer_used: Some(false),
    is_course_fixed_source: None,
    is_course_fixed: Some(false),
    day_number_source: Some("4日目"),
    day_number: Some(4),
    racers: [
        ProgramRacer {
            entry_number: 1,
            name: Some("金田 諭"),
            number: Some(4036),
            rank_source: Some("A1"),
            rank: Some(A1級),
            branch_source: Some("埼玉"),
            branch: Some(埼玉県),
            birthplace_source: Some("埼玉"),
            birthplace: Some(埼玉県),
            age_source: Some("47歳"),
            age: Some(47),
            weight_source: Some("52.0kg"),
            weight: Some(52.0),
            flying_count_source: Some("F0"),
            flying_count: Some(0),
            late_count_source: Some("L0"),
            late_count: Some(0),
            average_start_timing: Some(0.16),
            national_win_rate: Some(6.46),
            national_top_2_percent: Some(44.03),
            national_top_3_percent: Some(70.15),
            local_win_rate: Some(7.22),
            local_top_2_percent: Some(50.0),
            local_top_3_percent: Some(83.33),
            motor_number: Some(73),
            motor_top_2_percent: Some(28.7),
            motor_top_3_percent: Some(48.15),
            boat_number: Some(149),
            boat_top_2_percent: Some(29.49),
            boat_top_3_percent: Some(46.15),
        },
        // 残りの 5 件は同じ形なので省略
    ],
}
```
<!-- /output -->

</details>

<details>
<summary><code>preview::fetch(…)</code>（直前情報）</summary>

<!-- output: preview -->
```text
Preview {
    wind_speed_source: Some("3m"),
    wind_speed: Some(3),
    wind_direction_source: Some("8"),
    wind_direction: Some(南南東),
    wave_height_source: Some("3cm"),
    wave_height: Some(3),
    weather_source: Some("晴"),
    weather: Some(晴),
    air_temperature_source: Some("33.0℃"),
    air_temperature: Some(33.0),
    water_temperature_source: Some("29.0℃"),
    water_temperature: Some(29.0),
    weather_as_of_source: Some("18:08現在"),
    weather_as_of_race_number: None,
    weather_as_of_time: Some(18:08:00),
    racers: [
        PreviewRacer {
            entry_number: 1,
            course_number: Some(1),
            start_timing_source: Some(".12"),
            start_timing: Some(0.12),
            weight_source: Some("52.0kg"),
            weight: Some(52.0),
            weight_adjustment_source: Some("0.0"),
            weight_adjustment: Some(0.0),
            exhibition_time_source: Some("6.94"),
            exhibition_time: Some(6.94),
            tilt_adjustment_source: Some("-0.5"),
            tilt_adjustment: Some(-0.5),
            propeller: None,
            parts: Some([]),
        },
        // 残りの 5 件は同じ形なので省略
    ],
}
```
<!-- /output -->

</details>

<details>
<summary><code>odds::fetch(…)</code>（オッズ）</summary>

<!-- output: odds -->
```text
RaceOdds {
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

<details>
<summary><code>result::fetch(…)</code>（結果）</summary>

<!-- output: result -->
```text
RaceResult {
    wind_speed_source: Some("3m"),
    wind_speed: Some(3),
    wind_direction_source: Some("8"),
    wind_direction: Some(南南東),
    wave_height_source: Some("3cm"),
    wave_height: Some(3),
    weather_source: Some("晴"),
    weather: Some(晴),
    air_temperature_source: Some("33.0℃"),
    air_temperature: Some(33.0),
    water_temperature_source: Some("29.0℃"),
    water_temperature: Some(29.0),
    technique_source: Some("逃げ"),
    technique: Some(逃げ),
    remarks: None,
    racers: [
        ResultRacer {
            entry_number: 1,
            course_number: Some(1),
            start_timing_source: Some(".14"),
            start_timing: Some(0.14),
            place_source: Some("1"),
            place: Some(一着),
            number_source: Some("4036"),
            number: Some(4036),
            name: Some("金田 諭"),
        },
        // 残りの 5 件は同じ形なので省略
    ],
    payouts: Payouts {
        trifecta: [Payout { target: Combination("1-2-3"), amount: Some(690) }],
        trio: [Payout { target: Combination("1=2=3"), amount: Some(380) }],
        exacta: [Payout { target: Combination("1-2"), amount: Some(230) }],
        quinella: [Payout { target: Combination("1=2"), amount: Some(170) }],
        quinella_place: [
            Payout { target: Combination("1=2"), amount: Some(210) },
            Payout { target: Combination("1=3"), amount: Some(170) },
            Payout { target: Combination("2=3"), amount: Some(670) },
        ],
        win: [Payout { target: Combination("1"), amount: Some(110) }],
        place: [
            Payout { target: Combination("1"), amount: Some(100) },
            Payout { target: Combination("2"), amount: Some(230) },
        ],
    },
    refunds: [],
}
```
<!-- /output -->

</details>

## ⚠️ 注意

- **公式サイトの構造が変わると**、正しく取れなくなることがあります
- レースの確定から数十分のあいだは、着順の表が出ずに払戻の表だけが先に出るため、結果の選手の値（艇番を除く）がすべて `None` になることがあります
- オッズは5ページに分かれているので、1レースで5回取ります（間隔のぶん、平均で4秒かかります）。一括取得では件数に気をつけてください
- 利用するときは、公式サイトの利用規約を守ってください

## 📄 ライセンス

[MIT license](LICENSE) の下で公開されています。

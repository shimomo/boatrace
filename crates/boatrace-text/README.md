# 🚤 boatrace-text

[![rust](https://img.shields.io/crates/msrv/boatrace-text?label=rust)](https://crates.io/crates/boatrace-text)
[![crates.io](https://img.shields.io/crates/v/boatrace-text)](https://crates.io/crates/boatrace-text)
[![docs.rs](https://img.shields.io/docsrs/boatrace-text)](https://docs.rs/boatrace-text)
[![license](https://img.shields.io/crates/l/boatrace-text)](https://crates.io/crates/boatrace-text)

競艇（ボートレース）のサイトの文字列を、PHP の関数と同じ規則で変換します。[boatrace-scraper](https://crates.io/crates/boatrace-scraper) と [boatrace-scraper-boatcast](https://crates.io/crates/boatrace-scraper-boatcast) が使います。

- `to_kana`・`trim`：PHP の `mb_convert_kana($value, 'KVas')`・`mb_trim()` と同じ結果を返します
- `to_int`・`to_float`：PHP の `(int)`・`(float)` と同じく、先頭の数だけを読みます
- `to_int_or_null`・`to_float_or_null`：単位を外した残りが PHP の `is_numeric()` で数のときだけ読みます
- `is_numeric`：PHP の `is_numeric()` と同じです

どれも、PHP にかけて作った期待値と突き合わせて確かめています。Rust の標準の読み方（`str::parse` など）とは結果が違う入力があります。

## 💾 導入

```toml
[dependencies]
boatrace-text = "0.1"
```

## 📄 ライセンス

[MIT license](LICENSE) の下で公開されています。

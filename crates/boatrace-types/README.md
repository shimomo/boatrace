# 🚤 boatrace-types

[![rust](https://img.shields.io/crates/msrv/boatrace-types?label=rust)](https://crates.io/crates/boatrace-types)
[![crates.io](https://img.shields.io/crates/v/boatrace-types)](https://crates.io/crates/boatrace-types)
[![docs.rs](https://img.shields.io/docsrs/boatrace-types)](https://docs.rs/boatrace-types)
[![license](https://img.shields.io/crates/l/boatrace-types)](https://crates.io/crates/boatrace-types)

競艇（ボートレース）のデータで使う enum と型です。

場（`Stadium`）・級別（`Rank`）・グレード（`Grade`）・着順（`Place`）・決まり手（`Technique`）・天候（`Weather`）・風向（`WindDirection`）・都道府県（`Prefecture`）・部品（`Part`）・読めなかった理由（`Absence`）と、オッズ（`Odds`・`RangeOdds`）を持ちます。

enum の値の名前は日本語（`Stadium::福岡`・`Place::一着`）で、番号（`number()`）と名前（`name()`）のどちらからでも引けます。番号は値ごとに決まっていて、保存に使えます（場は公式サイトの場コードと同じです）。

## 💾 導入

```toml
[dependencies]
boatrace-types = "0.1"
```

## 📄 ライセンス

[MIT license](LICENSE) の下で公開されています。

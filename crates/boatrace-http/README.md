# 🚤 boatrace-http

[![rust](https://img.shields.io/crates/msrv/boatrace-http?label=rust)](https://crates.io/crates/boatrace-http)
[![crates.io](https://img.shields.io/crates/v/boatrace-http)](https://crates.io/crates/boatrace-http)
[![docs.rs](https://img.shields.io/docsrs/boatrace-http)](https://docs.rs/boatrace-http)
[![license](https://img.shields.io/crates/l/boatrace-http)](https://crates.io/crates/boatrace-http)

競艇（ボートレース）のサイトを取得する HTTP の層です。[boatrace-scraper](https://crates.io/crates/boatrace-scraper) と [boatrace-scraper-boatcast](https://crates.io/crates/boatrace-scraper-boatcast) が使います。

- **ブラウザらしいヘッダ**：公式サイトは、ブラウザらしくないリクエストを8〜10秒待たせて返すので、Chrome と同じヘッダを付けて HTTP/2 で送ります
- **間隔**：リクエストの間隔を平均1秒あけます。`Client` を複製しても共有され、同時に呼んでも、前のリクエストが（取り直しも含めて）終わってから1つずつ送ります
- **取り直し**：接続が切られたときや 429・5xx などで、3回まで取り直します。`Retry-After` に従いますが、60秒を超えて待てと言われたら取り直さずにその応答を返します（待っている間はほかのリクエストも止まるため）
- **観測の口**：`Observer` を渡すと、応答ごとに状態・HTTP のバージョン・`Server-Timing` を受け取れます
- **進み具合の口**：一括取得の進み具合を `Progress` で受け取れます

送る部分は `Transport` のトレイトで差し替えられます（既定は reqwest。テストではフィクスチャを返す実装を差します）。送れなかったときは `TransportError::new`（取り直す）か `TransportError::permanent`（取り直さない）を返します。`Transport` に出てくる `http` と `bytes` の crate は、版をそろえずに済むよう `boatrace_http::http`・`boatrace_http::bytes` から使えます。

## 💾 導入

```toml
[dependencies]
boatrace-http = "0.1"
```

## 📄 ライセンス

[MIT license](LICENSE) の下で公開されています。

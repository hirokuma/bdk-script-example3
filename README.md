# bdk-script-example3

Bitcoin regtest 上で P2WSH または P2TR の HTLC を生成し、in-memory の BDK wallet宛に claim または refund する教育用 CLI です。

## 前提

- Linux
- Rust 1.99.1 / edition 2024
- regtest 用 Electrum Server が `tcp://localhost:50001` で起動していること
- mainnet の鍵管理や永続ウォレットは対象外

## 使用方法

ヘルプを表示します。

```sh
cargo run -- --help
```

HTLC を生成し、送金確認後に claim または refund を実行します。

```sh
cargo run -- p2wsh claim
cargo run -- p2wsh refund
cargo run -- p2tr claim
cargo run -- p2tr refund
```

不正な引数を指定した場合は、終了コード 2 とエラー理由を stderr に出力します。

### 動作

1. P2WSH または P2TR の HTLC アドレスを stdout に出力します。
2. HTLC への送金を 1 秒周期で監視します。
3. claim は preimage、refund は CLTV のロック高到達後にトランザクションを生成します。
4. 生成したトランザクションを Electrum経由でブロードキャストし、TXID を stdout に出します。
5. 監視開始ブロック高から 32 ブロックを超えるか、送金が確認されなければ非0で終了します。

CLTV のロック高は実行時ブロック高 +16 ブロックです。通常ログは INFO、トランザクション作成時の詳細は DEBUG レベルで出力します。

## 開発コマンド

作業完了前に次のコマンドを実行します。

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run -- --help
```

## 現在の状態

- P2WSH / P2TR の HTLC アドレス生成、claim / refund トランザクション生成、異常系テストを実装済み
- ローカル Electrum による P2WSH / P2TR claim、P2TR refund、停止時の接続失敗を結合検証済み

詳細は [docs/DESIGN.md](docs/DESIGN.md)、進捗と決定事項は [docs/PROGRESS.md](docs/PROGRESS.md) を参照してください。

## ドキュメント

- [AGENTS.md](AGENTS.md) … コーディングエージェント向けの規約・コマンド
- [docs/DESIGN.md](docs/DESIGN.md) … 設計と仕様
- [docs/PROGRESS.md](docs/PROGRESS.md) … 進捗と決定事項ログ

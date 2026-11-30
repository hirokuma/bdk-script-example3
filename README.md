# bdk-script-example3

Rust (edition 2024) で作る HTLC CLIツール。P2TR/P2WSH、claim/refund を練習する。

## 現在の状態

M0 完了。M1のwalking skeletonは完了し、P2TR/P2WSHのHTLC生成、claim/refund、Electrum監視をM2以降で実装する。

## コマンド

```sh
cargo build
cargo run -- --help   # M1 実装後に有効
cargo test
cargo clippy --all-targets -- -D warnings
```

## Cline での再開方法

| 状況 | 操作 |
|------|------|
| チャットを閉じただけ | Cline の **History**（時計アイコン）からタスクを開く（会話全文が復元される） |
| コンテキストが埋まってきた | 先に `docs/PROGRESS.md` の「現在の状態」を更新し、`/newtask` で新タスクへ引き継ぐ |
| 同じタスクのまま節約したい | `/smol`（別名 `/compact`）で会話を圧縮する |
| 別マシン・他エージェントで続ける | リポジトリ内の `AGENTS.md` と `docs/` だけが引き継ぎ材料になる |

`/newtask` の引き継ぎは要約であり全文ではない。決定事項とその理由は必ず `docs/PROGRESS.md` に書くこと。

## ドキュメント

- [AGENTS.md](AGENTS.md) … コーディングエージェント向けの規約・コマンド（人間にも有用）
- [docs/DESIGN.md](docs/DESIGN.md) … 設計と仕様
- [docs/PROGRESS.md](docs/PROGRESS.md) … 進捗と決定事項ログ

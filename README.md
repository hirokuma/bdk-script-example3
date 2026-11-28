# bdk-script-example3

Rust (edition 2024) で作る CLI ツール。**現在は雛形段階（仕様未定）**。

## 現在の状態

仕様策定前。`docs/DESIGN.md` の未決事項を埋めるところから始める。

## コマンド

```sh
cargo build
cargo run -- --help   # M1 実装後に有効
cargo test
cargo clippy --all-targets -- -D warnings
```

## ドキュメント

- [AGENTS.md](AGENTS.md) … コーディングエージェント向けの規約・コマンド（人間にも有用）
- [docs/DESIGN.md](docs/DESIGN.md) … 設計と仕様
- [docs/PROGRESS.md](docs/PROGRESS.md) … 進捗と決定事項ログ

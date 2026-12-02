# 設計: bdk-script-example3

> この文書は「何を作るか」の唯一の正とする。決定したら PROGRESS.md にも記録する。
> 未記入の項目がある限り、実装には着手しない。

## 1. 目的

Bitcoinスクリプトを用いた HTLC（Hash Time-Locked Contract）を P2TR および P2WSH のそれぞれで構築し、アドレス生成・外部からの送金監視・内蔵インメモリウォレット（`bdk_wallet` + Electrum regtest）による claim / refund の一連の動作を検証するサンプル CLI アプリケーション。

## 2. スコープ外

- mainnet の鍵管理
- GUI
- DB 永続化

## 3. 利用シナリオと入出力例

```sh
$ cargo run -- p2wsh claim
# P2WSH HTLCアドレスが生成されコンソールに表示される。
# 1秒周期で入金監視を行い、送金検知後ブロック待機を経て内蔵インメモリウォレットへ claim 送金し TXID を出力して終了する。

$ cargo run -- p2tr refund
# P2TR HTLCアドレスが生成されコンソールに表示される。
# 入金検知後、OP_CLTVのロック高（現在高+16ブロック）までブロック待機を経て内蔵インメモリウォレットへ refund 送金し TXID を出力して終了する。
```

## 4. 機能要件

| ID | 要件 | 優先度 | 受け入れ条件 |
|----|------|--------|--------------|
| F1 | P2TR / P2WSH による HTLC アドレス生成と送金監視（ポーリング1秒周期、最大32ブロック待ちでタイムアウト） | Must | 指定したタイプ（p2tr / p2wsh）のHTLCアドレスが出力され、入金監視が行われること |
| F2 | claim / refund の実行（claim は preimage による解除、refund は OP_CLTV +16ブロック待ちによる回収） | Must | 入金検知後に適切な条件（claim または refund）を満たして内蔵インメモリウォレットへ送金され、TXIDが出力されること |
| F3 | セキュリティ・検証要件（claim時の leaf/スクリプトにおける `OP_SIZE 32` チェック、小数を扱える `FEE_RATE_SAT_PER_VB`、インメモリウォレット） | Must | 指定された制約を満たしてトランザクションが構築・署名されること |

## 5. 非機能要件

- 対応 OS: Linux
- ネットワーク: Regtest (`tcp://localhost:50001` Electrum Server, stop gap 20, batch size 10)
- エラー時の挙動: 非0で終了し、原因を stderr に出す
- ログ: `tracing` + `tracing_subscriber`（INFOレベル、TX作成時の詳細を `debug!` で出力）

## 6. モジュール構成（案）

```text
src/
├── main.rs      # エントリポイント・ロギング初期化
├── cli.rs       # 2段サブコマンド定義 (p2wsh/p2tr × claim/refund)
├── htlc.rs      # P2TR/P2WSH の HTLC スクリプト構築・検証ロジック
└── wallet.rs    # bdk_wallet インメモリ・Electrum 連携・送金処理
```

## 7. 依存クレート

| クレート | 用途 | 状態 |
|----------|------|------|
| `anyhow` | エラーハンドリング | 承認済 |
| `tracing` | ログ出力 | 承認済 |
| `tracing-subscriber` | ログサブスクライバー | 承認済 |

## 8. エラー処理方針

- アプリ層: `anyhow::Result` で文脈を付けて伝播
- 境界層: 必要になったら `thiserror` で列挙型エラー化

## 9. テスト方針

- 純粋ロジック: 単体テスト（境界値・異常系を含む）
- CLI: `tests/` に結合テスト（プロセスの終了コードと stdout/stderr を検証）
- 外部依存（ネットワーク等）はテストでは使わない／モックする

## 10. 受け入れ条件（Definition of Done）

- [ ] `cargo build` が警告なしで通る
- [ ] `cargo test` が全件通る
- [ ] `cargo clippy --all-targets -- -D warnings` が通る
- [ ] `cargo run -- --help` が usage を表示する
- [ ] F1/F2 のシナリオが手動実行で期待通り動く

## 11. 未決事項（Open Questions）

| # | 質問 | 状態 |
|---|------|------|
| Q1 | 何を作るか | 決定済 |
| Q2 | CLI のサブコマンド構成 | 決定済 |
| Q3 | 外部クレートの利用可否 | 決定済 |

## 12. 変更履歴

| 日付 | 内容 |
|------|------|
| 2026-11-28 | 初版（雛形） |
| 2026-12-02 | Q1〜Q3 の回答を反映し仕様を確定 |

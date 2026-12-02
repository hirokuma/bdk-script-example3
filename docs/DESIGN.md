# 設計: bdk-script-example3

> この文書は「何を作るか」の唯一の正とする。決定したら PROGRESS.md にも記録する。

## 1. 目的

BitcoinのHTLC（Hash Time Locked Contract）スクリプトを P2TR および P2WSH のそれぞれで構築し、アドレス生成・送金監視（1秒周期、最大32ブロック後まで）・claim/refundの実行（OP_CLTV利用、ブロック高+16後など）および `bdk_wallet`（インメモリ、regtest、Electrumバックエンド）を用いた検証を行うサンプルプログラム。

## 2. スコープ外

- mainnet の鍵管理
- GUI
- DB 永続化（ウォレットはインメモリ）
- ユーザによる自動送金機能（送金はユーザ自身が行う前提）

## 3. 利用シナリオと入出力例

```sh
$ cargo run -- p2wsh claim
[出力例]: HTLCアドレス生成、送金監視、ブロック待機、内蔵ウォレットからの送金およびTXID出力
```

## 4. 機能要件

| ID | 要件 | 優先度 | 受け入れ条件 |
|----|------|--------|--------------|
| F1 | P2WSH/P2TRでのHTLCアドレス生成と送金監視・claim/refund処理 | Must | 指定されたサブコマンド（p2wsh/p2tr + claim/refund）でアドレス生成、1秒周期の監視、ブロック待機、インメモリウォレットによる送金とTXID出力が動作すること |

## 5. 非機能要件

- 対応 OS: Linux
- ネットワーク: Regtest (`tcp://localhost:50001` の Electrum Server)
- エラー時の挙動: 非0で終了し、原因を stderr に出す
- ログ出力: `tracing` (INFOレベル、トランザクション作成・claim/refund時の詳細は `debug!()`)

## 6. モジュール構成（案）

```text
src/
├── main.rs      # エントリポイント・ロジックなし
├── cli.rs       # 2段サブコマンド定義 (p2wsh/p2tr × claim/refund)
└── htlc.rs      # HTLC生成、監視、claim/refund ロジック
```

## 7. 依存クレート

| クレート | 用途 | 状態 |
|----------|------|------|
| anyhow | エラーハンドリング | 承認済 |
| tracing | ログ出力 | 承認済 |
| tracing-subscriber | ログ出力サブスクライバ | 承認済 |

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
- [ ] F1 のシナリオが期待通り動く

## 11. 未決事項（Open Questions）

| # | 質問 | 状態 |
|---|------|------|
| Q1 | 何を作るか | 決着済み |
| Q2 | CLI のサブコマンド構成 | 決着済み |
| Q3 | 外部クレートの利用可否 | 決着済み |

## 12. 変更履歴

| 日付 | 内容 |
|------|------|
| 2026-11-28 | 初版（雛形） |
| 2026-12-02 | M0: Q1〜Q3の回答に基づき目的・機能要件・依存関係を確定 |

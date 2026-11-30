# 設計: bdk-script-example3

> この文書は「何を作るか」の唯一の正とする。決定したら PROGRESS.md にも記録する。
> 未記入の項目がある限り、実装には着手しない。

## 1. 目的

Bitcoin の HTLC スクリプトを P2TR または P2WSH としてアドレス化し、ローカル regtest での送金と claim/refund を練習する。
ユーザーが表示されたアドレスへ送金し、アプリは Electrum Server 経由で確認を監視する。
確認後は OP_CLTV を使う HTLC を claim または refund し、内蔵 in-memory ウォレットへ送金した TXID を出力する。

## 2. スコープ外

- mainnet の鍵管理
- GUI
- DB 永続化

（TODO: 必要に応じて追加）

## 3. 利用シナリオと入出力例

```sh
$ cargo run -- p2wsh claim
HTLC address: bcrt1...
$ cargo run -- p2tr refund
HTLC address: bcrt1...
```

1. `p2wsh claim` を実行し、P2WSH の HTLC アドレスを表示する。
2. ユーザーが表示されたアドレスへ regtest BTC を送金する。
3. アプリは 1 秒周期で送金を確認し、自作 preimage を使って claim TX を作成してブロードキャストする。
4. `p2tr refund` を実行すると、refund 用 HTLC アドレスを表示し、CLTV 到達後にウォレットへ refund する。

## 4. 機能要件

| ID | 要件 | 優先度 | 受け入れ条件 |
|----|------|--------|--------------|
| F1 | P2WSH と P2TR の HTLC アドレス生成 | Must | 指定された scriptPubKey に対応する正しい regtest アドレスを表示する |
| F2 | claim 実行 | Must | 自作 preimage と OP_SIZE 32 検証を含む witness/leaf を満たし、TXID を出力する |
| F3 | refund 実行 | Must | コマンド実行時ブロック高 +16ブロック後に有効になる CLTV refund TX を作成し、TXID を出力する |
| F4 | 入金監視 | Must | 1秒周期で Electrum Server をポーリングし、確認後に処理を進める |
| F5 | タイムアウト | Must | コマンド実行時ブロック高 +32ブロック後に監視を止め、原因を stderr に出して非0で終了する |
| F6 | 手数料レート指定 | Should | `FEE_RATE_SAT_PER_VB` を小数の sat/vB として扱う |

## 5. 非機能要件

- 対応 OS: Linux
- 実行時間 / メモリ: 制約なし（明記が必要になったら追記）
- エラー時の挙動: 非0で終了し、原因を stderr に出す
- ネットワーク: regtest のみ
- Electrum Server: `tcp://localhost:50001`
- stop gap: 20
- batch size: 10
- claim/refund リリースブロック: コマンド実行時ブロック高 +16ブロック（定数 `HTLC_CSV_BLOCKS = 16`）
- 監視タイムアウト: コマンド実行時ブロック高 +32ブロック
- ポーリング周期: 1秒（定数 `POLL_INTERVAL_SECS = 1`）
- 手数料レート: `FEE_RATE_SAT_PER_VB` を小数の sat/vB として扱う定数

## 6. モジュール構成（案）

```text
src/
├── main.rs      # エントリポイントとエラー報告
├── cli.rs       # サブコマンド定義
├── htlc.rs      # P2WSH/P2TR スクリプトとアドレス生成
├── wallet.rs    # in-memory BDK wallet、送金先生成、TX 作成/ブロードキャスト
└── monitor.rs   # Electrum Server ポーリングとタイムアウト監視
```

## 7. 依存クレート（候補）

| クレート | 用途 | 状態 |
|----------|------|------|
| anyhow 1.0.105 | エラー伝播とコンテキスト付与 | 承認済み |
| bdk_wallet | in-memory ウォレット、UTXO 追跡、TX 作成 | 承認済み・バージョン未固定 |
| bdk_electrum | Electrum Server 連携 | 承認済み・バージョン未固定 |
| tracing / tracing_subscriber | INFO ログと `debug!` のTX内容出力 | 承認済み・バージョン未固定 |
| clap | 2段サブコマンドの引数解析 | 候補・承認待ち |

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
- [ ] F1 のシナリオが手動実行で期待通り動く

## 11. 未決事項（Open Questions）

| # | 質問 | 状態 |
|---|------|------|
| Q1 | 何を作るか | 決定済み |
| Q2 | CLI のサブコマンド構成 | 決定済み |
| Q3 | 外部クレートの利用可否 | 決定済み |

## 12. 変更履歴

| 日付 | 内容 |
|------|------|
| 2026-11-28 | 初版（雛形） |

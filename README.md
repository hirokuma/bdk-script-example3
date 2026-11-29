# bdk-script-example3

Bitcoin の **HTLC（Hash Time-Locked Contract）** を **P2WSH** と **P2TR（tapscript）** の2方式で組み立て、
regtest 上で「入金 → claim（preimage 開示）/ redeem（CLTV 満了後に返金）」を実行する学習用 CLI。
bdk_wallet 製の内蔵ウォレットと Electrum バックエンドを通して、タイムロックと監視の挙動を観察する。

- 対応ネットワーク: **regtest のみ**
- 秘密鍵・シードはサンプル用の固定値（mainnet では使わない）

## できること

| 機能 | 内容 |
|------|------|
| HTLC の構築 | P2WSH（`OP_IF`/`OP_ELSE`）と P2TR（claim/redeem の2 leaf、key path は NUMS で無効） |
| 入金監視 | 1 秒間隔で `script_list_unspent` を確認し、確定（1 承認）した入金を待つ |
| claim | preimage を開示して受け取り手の鍵で署名し broadcast |
| redeem | CLTV（実行時 tip + 16）満了後に送金者の鍵で署名し broadcast |
| タイムアウト | tip が start + 32 に達したら監視を止めて exit 1 |
| 着金確認 | 送金先（内蔵ウォレット）を `full_scan` で同期し `balance` に反映 |
| ログ | `tracing` で stderr に出力。`RUST_LOG=debug` で TX ダンプ |

## 前提

- regtest の `bitcoind`（RPC）と `electrs`（Electrum プロトコル、既定 `tcp://localhost:50001`）
- Rust 1.99.1 / edition 2024

起動手順は [docs/PROGRESS.md](docs/PROGRESS.md) の「引き継ぎメモ」にまとめてある（`target/tmp/regtest-m3` を使う例）。

## 使い方

```sh
cargo run -- p2wsh claim
cargo run -- p2tr claim
cargo run -- p2wsh redeem
cargo run -- p2tr redeem --fee-rate 2.5
```

- `--fee-rate <SAT_PER_VB>` … 手数料率（sat/vB、小数可、既定 1.0）。署名を最大長で見積もって切り上げるため、実行レートが要求を下回らない
- `--electrum-url <URL>` … Electrum サーバの URL（既定 `tcp://localhost:50001`）

実行すると HTLC アドレスなどを stdout に出して入金を待つ。別ターミナルで入金する:

```sh
bitcoin-cli -datadir=target/tmp/regtest-m3 -rpcwallet=w sendtoaddress <htlc address> 0.001
bitcoin-cli -datadir=target/tmp/regtest-m3 -generate 1
```

### 出力例（stdout は結果のみ）

```text
type: p2wsh
htlc address: bcrt1qr33h2g3d6m92fg8skv4kadsqkaec4su9a4klsd4w4xgw4eq6wmcqkmyndk
witness script: 6382012088a820425ed4e...c6280ac68
locktime: 117 (tip 101 + 16), deadline: 133 (tip 101 + 32)
payout address: bcrt1q...
deposit: txid=<txid>, vout=0, value=100000 sat, height=102
spend txid: <txid>
wallet balance: 99857 sat (confirmed 0, pending 99857)
```

redeem は CLTV 待ちの間、tip が変わるたびに `waiting for locktime: 117 (tip=110)` を出す。

`wallet balance` は送金後に内蔵ウォレットを `full_scan` した残高。着金はマイニング前でも `pending` に入る。
内蔵ウォレットは固定 descriptor（in-memory）なので、過去の実行で受け取った分も `confirmed` に含まれる。

### エラー時（stderr / exit 1）

```text
error: monitoring timed out at height 133
error: failed to broadcast the spend transaction: Electrum server error: "sendrawtransaction RPC error -26: min relay fee not met, 8 < 14"
```

`--fee-rate 0`、`NaN`、不正な URL などは、待ちに入る前に検証して exit 1 する。
minrelay 未満の手数料率（bitcoind v31 の既定は 0.1 sat/vB）は broadcast 時に拒否される。

## ログ

```sh
RUST_LOG=debug cargo run -- p2wsh claim     # 構築した HTLC と署名済み TX の hex を確認できる
RUST_LOG=debug cargo run -- p2wsh claim 2> target/tmp/run.log   # 端末以外は ANSI 色なし
```

## 開発コマンド

```sh
cargo build
cargo test                              # 単体テスト + CLI の結合テスト
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## 構成

```text
src/
├── main.rs       # エントリポイント（tracing 初期化と app::run の呼び出しのみ）
├── cli.rs        # clap: <p2wsh|p2tr> <claim|redeem> と --electrum-url / --fee-rate
├── consts.rs     # 定数（CLTV_DELTA, MONITOR_DELTA, POLL_INTERVAL, STOP_GAP, ...）
├── keys.rs       # 固定テストシードから HTLC 用2鍵と内蔵ウォレット descriptor を導出
├── htlc.rs       # HTLC スクリプト構築（P2WSH / P2TR）とアドレス・control block
├── spend.rs      # claim/redeem の TX 構築・署名（BIP143 / BIP341+342）・手数料計算
├── chain.rs      # Electrum 接続、tip 高取得、入金監視、broadcast
├── wallet.rs     # bdk_wallet(in-memory)、送金先アドレス、full_scan、balance
└── app.rs        # 状態遷移（待機・判定）とオーケストレーション
```

## ドキュメント

- [AGENTS.md](AGENTS.md) … コーディングエージェント向けの規約・コマンド（人間にも有用）
- [docs/DESIGN.md](docs/DESIGN.md) … 設計と仕様（目的・機能要件・受け入れ条件）
- [docs/PROGRESS.md](docs/PROGRESS.md) … 進捗・決定事項ログ・regtest 手順

## Cline での再開方法

| 状況 | 操作 |
|------|------|
| チャットを閉じただけ | Cline の **History**（時計アイコン）からタスクを開く（会話全文が復元される） |
| コンテキストが埋まってきた | 先に `docs/PROGRESS.md` の「現在の状態」を更新し、`/newtask` で新タスクへ引き継ぐ |
| 同じタスクのまま節約したい | `/smol`（別名 `/compact`）で会話を圧縮する |
| 別マシン・他エージェントで続ける | リポジトリ内の `AGENTS.md` と `docs/` だけが引き継ぎ材料になる |

`/newtask` の引き継ぎは要約であり全文ではない。決定事項とその理由は必ず `docs/PROGRESS.md` に書くこと。

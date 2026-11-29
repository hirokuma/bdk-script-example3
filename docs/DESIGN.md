# 設計: bdk-script-example3

> この文書は「何を作るか」の唯一の正とする。決定したら PROGRESS.md にも記録する。
> 未記入の項目がある限り、実装には着手しない。

## 1. 目的

Bitcoin の HTLC（Hash Time-Locked Contract）を **P2WSH** と **P2TR（tapscript）** の2方式で組み立て、
regtest 上で「入金 → claim（preimage 開示）/ refund（CLTV 満了後）」を実行する学習用 CLI。
タイムロックと監視の挙動を、bdk_wallet 製の内蔵ウォレットと Electrum バックエンドを通して観察する。

## 2. スコープ外

- mainnet / testnet / signet（**regtest のみ**）
- GUI
- DB 永続化（内蔵ウォレットは in-memory。必要になったら `create_wallet(&mut persister)` に差し替える）
- 入金（HTLC アドレスへの送金）の自動化。利用者が手動で行う
- 二重実行の排他制御（同時起動はしない前提）

## 3. 利用シナリオと入出力例

```sh
$ cargo run -- p2wsh claim
# stdout（結果のみ。値は tip=101 / locktime=117 の例）
type: p2wsh
htlc address: bcrt1qr33h2g3d6m92fg8skv4kadsqkaec4su9a4klsd4w4xgw4eq6wmcqkmyndk
witness script: 6382012088a820425ed4e...c6280ac68
locktime: 117 (tip 101 + 16), deadline: 133 (tip 101 + 32)
payout address: bcrt1q...
deposit: txid=<txid>, vout=0, value=100000 sat, height=102
spend txid: <txid>
wallet balance: 99857 sat (confirmed 0, pending 99857)
```

```sh
$ cargo run -- p2tr refund --fee-rate 0.5
# stdout（結果のみ。値は tip=101 / locktime=117 の例）
type: p2tr
htlc address: bcrt1pk4x2zlh70mevh4sp5yt5ly7fsn0y5uv4y896hf2paxsksl0zekqqs2mvy4
internal key: 50929b74... (NUMS: key path 無効)
leaf A (claim): 82012088a820425ed4e...33b9cf0f83ac
leaf B (refund): 0175b175206add811...3c6280ac
locktime: 117 (tip 101 + 16), deadline: 133 (tip 101 + 32)
waiting for locktime: 117 (tip=110)
spend txid: <txid>
```

```sh
$ cargo run -- p2wsh claim   # 入金が無いまま deadline に到達
error: monitoring timed out at height 133
$ echo $?
1
```

- 進捗ログは stderr（`tracing`、既定 INFO）。`RUST_LOG=debug` でトランザクション内容のダンプが出る。
- stdout は結果のみを出す（パイプで扱いやすくするため）。
- `wallet balance` は送金後に内蔵ウォレットを full scan した残高。着金はマイニング前でも `pending` に入る。
  内蔵ウォレットは固定 descriptor のため、過去の実行で受け取った分も `confirmed` に含まれる。
- 手数料率の下限はサーバの minrelay に依存する（Bitcoin Core v31 の既定は 0.1 sat/vB = 100 sat/kvB）。
  `--fee-rate 0.5` は通り、`0.05` は `min relay fee not met` で拒否されて exit 1 になる（regtest で実測）。
  小数の受け付け自体は F9 の単体テストで担保する。

## 4. 機能要件

| ID | 要件 | 優先度 | 受け入れ条件 |
|----|------|--------|--------------|
| F1 | P2WSH の HTLC を構築してアドレスを出力 | Must | 同一パラメータで同一 script hex / アドレスになる（単体テスト） |
| F2 | P2TR の HTLC を 2 leaf で構築してアドレスを出力（key path は NUMS で無効） | Must | output key / control block が決定的（単体テスト） |
| F3 | HTLC アドレスへの入金を `POLL_INTERVAL`(1秒) で監視 | Must | `script_list_unspent` で検出し txid / vout / value / height を出力 |
| F4 | claim: preimage を開示し受取鍵で署名して broadcast | Must | claim 経路の witness が組まれ txid を出力して exit 0 |
| F5 | refund: CLTV（実行時 tip + 16）満了後に送金側鍵で署名して broadcast | Must | `nLockTime = locktime`、`sequence = 0xFFFFFFFE`、tip >= locktime で送出 |
| F6 | tip が start + 32 に達したら監視を止めてエラー終了 | Must | stderr に理由を出し **exit code 1** |
| F7 | 送金先は内蔵ウォレットのアドレス。事後に full_scan で着金確認 | Should | `STOP_GAP=20` / `BATCH_SIZE=10` で同期し、送金 TX をウォレットが認識するまで最大 `PAYOUT_SCAN_ATTEMPTS` 回再試行して `balance()` に反映 |
| F8 | preimage は 32 バイト固定。claim 経路が `OP_SIZE` で長さを検証 | Must | claim スクリプト / leaf A の先頭に `OP_SIZE <32> OP_EQUALVERIFY`（単体テスト） |
| F9 | 手数料率は小数 sat/vB を受け付ける | Must | `0.5` → 125 sat/kWU、0・負値・NaN はエラー（単体テスト） |
| F10 | tracing を仕込み、TX 内容を `debug!()` で出力できる | Should | 既定 INFO では出ず、`RUST_LOG=debug` で TX ダンプが出る |

## 5. 非機能要件

- 対応 OS: Linux
- 実行時間 / メモリ: 制約なし（明記が必要になったら追記）
- ネットワーク: regtest のみ。Electrum `tcp://localhost:50001`（`--electrum-url` で変更可）
- 定数: `CLTV_DELTA=16` / `MONITOR_DELTA=32` / `POLL_INTERVAL=1s` / `STOP_GAP=20` / `BATCH_SIZE=10` / `PAYOUT_SCAN_ATTEMPTS=10` / `FEE_RATE_SAT_PER_VB=1.0`
- エラー時の挙動: 非0で終了し、原因を stderr に出す（監視タイムアウトは exit 1）
- 監視の優先順位: 確定済みの入金 → deadline 超過 → 入金待ち（入金が確定していれば deadline を過ぎても送金する）
- ログ: stderr に出力（既定 INFO、`RUST_LOG` でレベル変更）。stdout は結果のみ。TTY 以外へは ANSI 色を付けない
- 秘密情報: 秘密鍵・シードはテスト用固定値のみ。**秘密鍵はログ・エラーに出力しない**（preimage は出力する）
- スケーラビリティ（**考慮のみ・本サンプルでは未対応**）: `full_scan` は `STOP_GAP` × keychain 数の spk 履歴を走査するため、
  取り扱うアドレス数に比例して遅くなる。実運用では spk を自前で管理し、初回だけ `full_scan`、以降は
  reveal 済み spk + 既知 tx を渡す `sync`（gap 探索なしの差分更新）に切り替える。
  本サンプルは 1 実行あたり数アドレス（`STOP_GAP=20` × 2 keychain）で 1 回約 250 ms のため `full_scan` のみで足りる。
  将来対応する場合に必要になるもの: descriptor / index の永続化（`PersistedWallet::persist`）、reveal 済み spk の管理、
  `start_sync_with_revealed_spks()` + `client.sync()` への切り替え

## 6. モジュール構成

```text
src/
├── main.rs       # エントリポイント。tracing 初期化と App::run の呼び出しのみ
├── cli.rs        # clap: <p2wsh|p2tr> <claim|refund> と --electrum-url / --fee-rate
├── consts.rs     # 定数（CLTV_DELTA, MONITOR_DELTA, POLL_INTERVAL, STOP_GAP, BATCH_SIZE, ...）
├── keys.rs       # 固定テストシードから HTLC 用2鍵と内蔵ウォレット descriptor を導出
├── htlc.rs       # HTLC スクリプト構築（P2WSH / P2TR）とアドレス・control block
├── spend.rs      # claim/refund の TX 構築・署名・witness 組立・手数料計算・log_tx
├── chain.rs      # Electrum 接続、tip 高取得、入金監視、broadcast
├── wallet.rs     # bdk_wallet(in-memory)、reveal_next_address、full_scan、balance
└── app.rs        # 状態遷移（待機・判定）とオーケストレーション
```

## 7. 依存クレート（承認済み）

| クレート | バージョン | 用途 |
|----------|------------|------|
| `bitcoin` | 0.32.8 | スクリプト・TX・taproot・署名（`bdk_wallet` と同一系統） |
| `bdk_wallet` | 3.2.1 | 内蔵ウォレット（descriptor / アドレス / 同期 / 残高） |
| `bdk_electrum` | 0.24.1（default-features = false） | Electrum バックエンド（`full_scan` / `transaction_broadcast`）と `electrum_client` の re-export |
| `clap` | 4（derive） | サブコマンド解析 |
| `anyhow` | =1.0.105 | エラー伝播（AGENTS.md の方針） |
| `tracing` | 0.1.44 | ログマクロ |
| `tracing-subscriber` | 0.3.23（既定 features） | stderr への出力（`env-filter` は使わない） |

- `electrum-client` は直接依存にしない（`bdk_electrum::electrum_client` を使う）
- `sha2` / `hex` / `rand` / `secp256k1` は追加しない（`bitcoin` crate の再エクスポートを使う）

## 8. エラー処理方針

- アプリ層: `anyhow::Result` で文脈を付けて伝播
- 境界層: 必要になったら `thiserror` で列挙型エラー化

## 9. テスト方針

- 純粋ロジック: 単体テスト（境界値・異常系を含む）
  - `htlc`: script hex / アドレス / output key / control block のスナップショット、`OP_SIZE <32>` の存在、CLTV の最小エンコード
  - `spend`: sighash の決定性、witness の要素順、`estimate_vsize()` >= 実 vsize、手数料の端数計算と不正値の拒否
  - `app`: `decide()` の状態遷移（入金前/後、locktime 前/後、deadline 超過）
- CLI: `tests/` に結合テスト（`--help`、不正引数で非0終了）。ネットワークには接続しない
- 外部依存（Electrum 等）はテストでは使わない。regtest での確認は手動手順として `PROGRESS.md` に記録する

## 10. 受け入れ条件（Definition of Done）

- [x] `cargo build` が警告なしで通る
- [x] `cargo test` が全件通る
- [x] `cargo clippy --all-targets -- -D warnings` が通る
- [x] `cargo fmt --check` が通る
- [x] `cargo run -- --help` が2段サブコマンド（p2wsh/p2tr × claim/refund）を表示する
- [x] 未入金のまま deadline に達すると exit code 1 で終了する
- [x] `RUST_LOG=debug` で claim/refund の TX ダンプが出る（既定では出ない）
- [x] regtest + Electrum で p2wsh claim / p2tr claim / p2tr refund が手動実行で成功する
- [x] 送金後に `full_scan` の残高（`wallet balance:`）へ着金が反映される（regtest で実測）
- [x] 異常系（`--fee-rate 0` / `NaN` / `inf` / 数値でない値、不正な Electrum URL、minrelay 未満の手数料率）で exit 1 と `error:` 出力になる

## 11. 未決事項（Open Questions）

| # | 質問 | 状態 |
|---|------|------|
| Q1 | 何を作るか | 解決: P2WSH/P2TR の HTLC を regtest で claim/refund する CLI |
| Q2 | CLI のサブコマンド構成 | 解決: `p2wsh`/`p2tr` × `claim`/`refund` の2段サブコマンド |
| Q3 | 外部クレートの利用可否 | 解決: §7 の7クレートを承認 |

残: なし（実装中に新たな未決が生じたらここに追加する）

## 12. 変更履歴

| 日付 | 内容 |
|------|------|
| 2026-11-28 | 初版（雛形） |
| 2026-11-28 | M0: 目的・機能要件 F1〜F10・依存クレート・テスト方針を確定 |
| 2026-11-28 | M2: `htlc.rs`（P2WSH/P2TR の構築、NUMS internal key、control block）とスナップショットテストを追加。ログ出力を stderr に修正 |
| 2026-11-28 | M3: 入金監視（`chain::list_deposits`、1秒ポーリング）、`app::decide()`、deadline 超過の exit 1 を追加 |
| 2026-11-28 | M4: `spend.rs`（claim/refund の TX 構築・署名（P2WSH は BIP143、P2TR は BIP341 + BIP342 の tapscript 拡張）・手数料計算・`log_tx`）と `chain::broadcast` を追加。regtest で4パターンの送金と着金を確認 |
| 2026-11-29 | M5: `wallet::full_scan`（`STOP_GAP`/`BATCH_SIZE`）と着金確認（`wallet balance:` 出力）を追加。異常系の結合テストを4件追加し、README を実装内容に合わせて更新。`consts.rs` の `#![allow(dead_code)]` を削除 |
| 2026-11-29 | CLTV 経路のサブコマンド名を `redeem` から `refund` に改名。P2SH の redeem script との混同を避けるため、`Action::Redeem` → `Action::Refund`、`redeem_leaf` → `refund_leaf`、`p2tr_redeem_leaf` → `p2tr_refund_leaf`、P2TR の出力ラベル `leaf B (refund)` と各ドキュメントも統一した |
| 2026-11-29 | §5 に「スケーラビリティ（考慮のみ・未対応）」を追記。`full_scan` は `STOP_GAP` × keychain 数の spk を走査するためアドレス数に比例して遅く、実運用では spk を自前管理して `sync` に切り替える。本サンプルは数アドレス・約 250 ms のため `full_scan` のみ（実装は変更しない） |

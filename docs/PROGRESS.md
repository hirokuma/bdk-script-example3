# 進捗と決定事項: bdk-script-example3

> 新しいセッションを始めるときは、まずこのファイルと `docs/DESIGN.md` を読む。

## 現在の状態（最終更新: 2026-11-29）

| 項目 | 内容 |
|------|------|
| 直近コミット | `054f67c` (`Merge pull request #1 from hirokuma/fix-cmd-name`) / ブランチ `main` / `origin/main` と同一 |
| 未コミットの変更 | `docs/DESIGN.md` と `docs/PROGRESS.md` のみ（コードは未変更: full_scan のみで sync を使わない理由と、アドレス数が増える場合の考慮を追記） |
| 直近の検証 | 2026-11-29 実行: build ✅（警告0）/ test ✅（47件: 単体38 + 結合9）/ clippy ✅ / fmt ✅ / `p2tr refund --help` ✅ / 旧 `p2tr redeem` は `unrecognized subcommand` で exit 2 ✅。regtest の手動確認（F7 着金・minrelay 異常系）は M5 時点の記録を参照 |
| 検証環境 | regtest データは `target/tmp/regtest-m3`（wallet `w`、tip 246）。bitcoind v31.1.0 / electrs は停止済みでポートも解放済み。起動手順は「引き継ぎメモ」参照 |
| 進行中タスク | なし（M5 完了） |
| 次にやること | なし（M0〜M5 完了）。改善候補は「残課題」を参照 |

## マイルストーン

状態: ⬜未着手 / 🟨進行中 / ✅完了 / ⛔保留

| ID | 内容 | 状態 | 完了条件 |
|----|------|------|----------|
| M0 | 仕様確定（DESIGN.md の目的・F1〜F10・依存・未決を埋める） | ✅ | DESIGN.md に未記入項目がない |
| M1 | walking skeleton（依存追加、`--help`、tracing 初期化、wallet のアドレス表示、Electrum tip 高） | ✅ | build/test/clippy/fmt と `--help` が通る |
| M2 | `htlc.rs`（OP_SIZE 版 P2WSH/P2TR）とスナップショットテスト | ✅ | F1/F2/F8 のテストが通る |
| M3 | 入金監視（1秒）・タイムアウト exit 1・`app::decide()` | ✅ | F3/F6 のテストが通る |
| M4 | `spend.rs`（claim/refund 署名・witness・`log_tx`）と broadcast | ✅ | F4/F5/F9/F10 のテストが通る |
| M5 | 異常系・README 更新・regtest 手動検証の記録 | ✅ | 受け入れ条件（DESIGN §10）を満たす |

## 決定事項ログ

| 日付 | 決定 | 理由 | 影響範囲 |
|------|------|------|----------|
| 2026-11-28 | ルールファイルは `AGENTS.md` を使う（`.clinerules` は使わない） | Cline 専用にせず他エージェントとも共有するため | リポジトリ全体 |
| 2026-11-28 | ルールは AGENTS.md に集約し、詳細は `docs/` を参照させる | 常時コンテキストに入るため肥大化を避ける | AGENTS.md |
| 2026-11-28 | セッション引き継ぎは `PROGRESS.md` 更新＋ `/newtask` の併用とする | 会話全文は引き継がれず要約のみのため、ファイルを正とする必要がある | 運用ルール |
| 2026-11-28 | Memory Bank 公式の6ファイル構成は採用しない | 更新コストが高く、現段階では `DESIGN.md` + `PROGRESS.md` で足りる | docs 構成 |
| 2026-11-28 | タスク区切りは「`PROGRESS.md` 更新 → `/newtask` → 新タスク冒頭で3行要約」を定型とする | 会話全文は引き継げないため、要約とファイルの二重化で取りこぼしを防ぐ | 運用ルール |
| 2026-11-28 | git コミットはユーザーの明示指示があるまで行わない | 破壊的操作は事前承認制とする方針に合わせる | git 運用 |
| 2026-11-28 | HTLC は P2WSH（OP_IF/OP_ELSE）と P2TR（2 leaf、key path は NUMS で無効）の2方式 | 両方式を比較でき、P2TR の refund が CLTV を迂回できない | htlc |
| 2026-11-28 | claim 経路の先頭で `OP_SIZE <32> OP_EQUALVERIFY` を実行 | preimage 長の誤りを早期に弾く（ユーザー指示） | htlc |
| 2026-11-28 | 手数料率は `f64` sat/vB で受け取り `FeeRate::from_sat_per_kwu(rate*250)` に換算 | `FeeRate` が整数 sat/kWU 表現のため（小数対応の指示） | spend/cli |
| 2026-11-28 | 内蔵ウォレットは in-memory（`create_wallet_no_persist`） | DB 永続化はスコープ外。ファイル化は `create_wallet(&mut persister)` で差し替え可能 | wallet |
| 2026-11-28 | HTLC の署名は bdk_wallet に任せず rust-bitcoin で手組み | bdk_wallet 3.x は tapscript 署名を保証せず、`SignOptions`/`KeyMap` も非推奨化 | spend |
| 2026-11-28 | ログは `tracing` のみ導入。既定 INFO、`RUST_LOG` でレベル変更。専用フラグは作らない | 必要時に TX ダンプを見られれば十分（ユーザー指示） | main |
| 2026-11-28 | CLI は `p2wsh`/`p2tr` × `claim`/`refund` の2段サブコマンド | 指定が自然に読める（Q2=A） | cli |
| 2026-11-28 | Electrum の接続・読み書きタイムアウトを 10 秒にする（`CONNECT_TIMEOUT`） | サーバ未起動時にハングせずエラー終了させるため（実測でハングを確認） | chain |
| 2026-11-28 | `consts.rs` に `#![allow(dead_code)]` を置く | 仕様の定数を先に明示しつつ build を警告なしに保つ。M5 で外す | consts |
| 2026-11-28 | P2WSH は `OP_IF` 1 本、P2TR は depth 1 の 2 leaf（control block は 65 バイト） | 分岐を素直に表現でき、BIP341 の最短 control block になる | htlc |
| 2026-11-28 | NUMS internal key は BIP341 の `50929b74...803ac0` | 離散対数が不明な既知の点で、key path を確実に封じられる | htlc |
| 2026-11-28 | `Htlc` enum の variant は `Box<T>` で持つ | `TaprootSpendInfo` により variant 間のサイズ差が大きく `clippy::large_enum_variant` に抵触するため | htlc |
| 2026-11-28 | ログ出力先を明示的に stderr にする（`.with_writer(std::io::stderr)`） | `tracing_subscriber::fmt()` の既定は stdout で、DESIGN §5（stdout は結果のみ）に反していた（実測で確認） | main |
| 2026-11-28 | `decide()` の優先順位は「確定済み入金」→「deadline 超過」→「入金待ち」 | 入金が確認できていれば deadline を過ぎても送金できるため、deadline で取り逃さない | app |
| 2026-11-28 | 複数の入金がある場合は金額が最大のものを対象にする | 誤って少額の入金で送金し、手数料負けするのを避ける（学習用の単純化） | app |
| 2026-11-28 | 入金の確定判定は `CONFIRMATIONS_REQUIRED`(1)。mempool（height=0）と tip より上の高さは 0 承認として扱う | 未承認の入金で送金するとチェーン上で失敗しうるため。将来高は electrs の異常値に対する防御 | chain |
| 2026-11-28 | `main` は `anyhow::Result` を返さず、`error: {:#}` を出して `exit(1)` する | `Result` を返すと `Error: <Debug>` の複数行になり DESIGN §3 の出力形式と合わない | main |
| 2026-11-28 | regtest 検証は既定ポート（RPC 18443 / Electrum 50001）を使う。占有されている場合のみ代替ポート（bitcoind は `rpcport=18446` + `listen=0`、electrs は `--monitoring-addr` / `--http-addr` を変更）に逃げる | 既定ポートで問題なく動作することを確認済み。代替手順はポート衝突時に electrs が 24224 で panic した実測に基づく | 検証手順 |
| 2026-11-28 | 既存 datadir の再利用時は `createwallet w` が失敗するため `loadwallet w` で読み込む | `createwallet` は `load_on_startup` を既定で設定しないため、再起動後に RPC が `-18 wallet not loaded` を返した（実測） | 検証手順 |
| 2026-11-28 | P2WSH の witness は claim `[sig, preimage, <01>, script]` / refund `[sig, <空>, script]` | `OP_IF` がスタック先頭を消費するため、claim は preimage の下に真値、refund は空を積む必要がある（regtest で確認済み） | spend |
| 2026-11-28 | claim は `nLockTime=0` / `sequence=0xFFFFFFFF`、refund は `nLockTime=locktime` / `sequence=0xFFFFFFFE` | claim に CLTV は不要。refund は CLTV を有効にしつつ RBF を無効にする（F5） | spend |
| 2026-11-28 | BIP342 の `codesep_pos` は `0xFFFFFFFF` を渡す（`OP_CODESEPARATOR` / `OP_SUCCESS` を使わないため） | tapscript の signature message extension（`tapleaf_hash` / `key_version` / `codesep_pos`）は BIP342 の規定。`0` を渡したら bitcoind が `Invalid Schnorr signature` を返した（regtest で実測）。修正後に broadcast 成功 | spend |
| 2026-11-28 | 手数料は「署名を最大長（ECDSA 73 / schnorr 64 バイト）で見積もった重量 × 手数料率（切り上げ）」 | 実署名はこれより短いため、実行レートが要求レートを下回らない（単体テストで担保） | spend |
| 2026-11-28 | `--fee-rate` の検証は `app::run` の冒頭で行う | 監視で長時間待った後に引数エラーが判明するのを避ける | app |
| 2026-11-28 | ログの ANSI 色は stderr が端末のときだけ有効にする | ファイルへリダイレクトするとエスケープが混じり、`grep` で TX ダンプを探せなかった（実測） | main |
| 2026-11-29 | 着金確認は残高 > 0 ではなく `wallet.get_tx(txid)` で判定する | 内蔵ウォレットは固定 descriptor で毎回 index 0 に送るため、前回までの着金が残高に残り誤検知する（regtest で `confirmed 699,180 sat` を観測） | wallet/app |
| 2026-11-29 | 着金確認は `POLL_INTERVAL` 間隔で最大 `PAYOUT_SCAN_ATTEMPTS`(10) 回まで再試行 | electrs が mempool を索引するまで数百 ms かかる。実測では 1 回目（約 250 ms）で反映されたが、取りこぼしを避ける | app/consts |
| 2026-11-29 | `full_scan` は `fetch_prev_txouts=false` | 手数料計算をしないので前トランザクションの出力は不要（余分な RPC を避ける） | wallet |
| 2026-11-29 | `consts.rs` の `#![allow(dead_code)]` を削除 | M5 で全定数が使用済みになり、警告なしでビルドできることを確認 | consts |
| 2026-11-29 | 異常系の結合テストは「接続できないアドレス」ではなく「解釈できない URL」を使う | `tcp://127.0.0.1:1` は `CONNECT_TIMEOUT`(10 秒) まで再試行してテストが 10 秒かかった（実測）。`bogus` なら約 0.1 秒 | tests |
| 2026-11-29 | minrelay の記述を「1 sat/vB」から「0.1 sat/vB」に修正 | bitcoind v31.1.0 の既定は 100 sat/kvB。`--fee-rate 0.5` は受理され、`0.05` が `min relay fee not met, 8 < 14` で拒否された（実測） | docs |
| 2026-11-29 | 着金確認は `full_scan` のみで `sync` は使わない | プロセスごとに in-memory で作り直すため毎回が「初回／復元」に相当する。`sync` の要求は reveal 済み spk のみ（`stop_gap` は `usize::MAX` で gap 探索なし）＋既知 tx 前提の差分更新なので、この構造に合わない。1 回の full_scan は regtest で約 250 ms（`STOP_GAP=20`/`BATCH_SIZE=10`、2 keychain で spk 数十件） | wallet/app |
| 2026-11-29 | CLTV 経路のサブコマンド名を `redeem` から `refund` に改名（`Action::Redeem` → `Action::Refund`、`redeem_leaf` → `refund_leaf`、`p2tr_redeem_leaf` → `p2tr_refund_leaf`、出力の `leaf B (refund)` とドキュメントも統一） | P2SH の redeem script（witness script の旧称）と紛らわしい。既に `keys.refund` / `refund_pubkey` を使っているため語彙を揃えられる | cli/spend/htlc/app/tests/docs |

## 引き継ぎメモ（セッション再開用）

- M2 `da4d9db` / M3 `a796609` / M4 `4de6803` / BIP342 の記述修正 `51630c5` / M5 `a9821fa`。
  その後に `fix-cmd-name` で redeem → refund 改名（`b798779`）、PR #1 として `main` にマージ（`054f67c`）。
  現在のブランチは `main` で `origin/main` と同期
- 次にやること: なし（M0〜M5 完了）。改善候補は「残課題」を参照
- M5 で確定した API と値（そのまま使える）
  - `wallet::full_scan(&mut wallet, &client) -> Result<Balance>`（`STOP_GAP`/`BATCH_SIZE`、`fetch_prev_txouts=false`）
  - `wallet::knows_tx(&wallet, txid) -> bool`（着金判定はこれを使う。残高 > 0 は前回実行分で誤検知する）
  - `consts::PAYOUT_SCAN_ATTEMPTS = 10`
  - `app::run` の流れ: … → `broadcast()` → `wait_for_payout()`（full scan を最大 10 回）→ stdout に `wallet balance: <total> sat (confirmed <n>, pending <n>)`
  - 実測: 着金は broadcast 後 1 回目（約 250 ms）の full scan で `pending` に反映された
  - 初回しかない CLI なので `sync` は使わない（理由は決定事項ログ 2026-11-29 の該当行）。
    アドレス数が増えるケースの考慮は DESIGN §5「スケーラビリティ」と「残課題」に記載（実装は未対応）
- M4 で確定した API と値（そのまま使える）
  - `spend::fee_rate_from_sat_per_vb(f64) -> Result<FeeRate>`（0.5 → 125 sat/kWU、0・負値・NaN・無限大はエラー）
  - `spend::spend(&secp, &htlc, action, deposit, &payout, fee_rate) -> Result<Spent>`（`Spent { tx, fee }`）
  - `spend::log_tx(&tx)` / `spend::estimate_weight(...)` / `spend::estimate_vsize(...)`
  - `chain::broadcast(&client, &tx) -> Result<Txid>`
  - `app::run` の流れ: `fee_rate` 検証 → HTLC 構築 → `monitor()` → `spend()` → `log_tx()` → `broadcast()` → `spend txid:` を stdout に出力
- M3 で確定した API と値（そのまま使える）
  - `chain::Deposit { txid, vout, value, height }`、`Deposit::confirmations(tip)` / `is_confirmed(tip)`、`chain::list_deposits(client, script)`
  - `app::monitor()` が「送金してよい入金」を返す
  - `app::decide(action, tip, locktime, deadline, Option<Deposit>) -> Decision`（優先順位: 確定済み入金 > deadline 超過 > 入金待ち）
  - 失敗時は `bail!` / `?` で返せば `main` が `error: <理由>` を stderr に出して exit 1 する
- M2 で確定した API と値（そのまま使える）
  - `htlc::HtlcParams::from_test_keys(&secp, locktime)?` → `htlc::Htlc::build(kind, &secp, params)?`（`P2tr` variant は `Box<P2trHtlc>`）
  - `Htlc::address()` / `script_pubkey()` / `params()`、`P2trHtlc::control_block(&leaf)` / `output_key()`、`htlc::NUMS_INTERNAL_KEY`、`htlc::PREIMAGE`
  - preimage の SHA256 = `425ed4e4a36b30ea21b90e21c712c649e8214c29b7eaf68089d1039c6e55384c`（スナップショットテストにも埋め込み済み）
  - 固定シード + locktime 117 の期待値は `src/htlc.rs` のテスト定数（P2WSH script hex / P2WSH アドレス / leaf A・B / P2TR アドレス / output key）を参照
- ログは stderr、stdout は結果のみ（M2 で修正済み）。`RUST_LOG=debug` で `built the HTLC` と taproot の control block サイズが出る
- regtest + electrs の起動（手動検証用。データは `target/tmp` 配下なのでリポジトリは汚れない）
  既定ポートで動作確認済み。既存 datadir を再利用する場合は `createwallet` ではなく `loadwallet` を使う（2回目以降）。
  ```sh
  D=$PWD/target/tmp/regtest-m3
  mkdir -p $D
  printf 'regtest=1\nserver=1\ntxindex=1\nfallbackfee=0.0001\nrpcuser=bdkuser\nrpcpassword=bdkpass\n[regtest]\nrpcbind=127.0.0.1\nrpcallowip=127.0.0.1\nrpcport=18443\n' > $D/bitcoin.conf
  bitcoind -datadir=$D -daemon
  bitcoin-cli -datadir=$D createwallet w || bitcoin-cli -datadir=$D loadwallet w
  bitcoin-cli -datadir=$D -generate 101          # 初回のみ
  nohup electrs --network regtest --daemon-dir $D --daemon-rpc-addr 127.0.0.1:18443 \
    --cookie bdkuser:bdkpass --db-dir $D/electrs --electrum-rpc-addr 127.0.0.1:50001 \
    > target/tmp/electrs.log 2>&1 &
  # 入金: bitcoin-cli -datadir=$D -rpcwallet=w sendtoaddress <htlc address> 0.001
  #       bitcoin-cli -datadir=$D -generate 1
  # 停止: bitcoin-cli -datadir=$D stop; electrs は pid を確認して kill
  ```
  ポートが他プロセスに占有されている場合のみ代替: bitcoind は `rpcport=18446` + `listen=0`、electrs は
  `--monitoring-addr 127.0.0.1:24226 --http-addr 127.0.0.1:3012`（既定の 24224 が埋まっていると panic する）
- 制約: 依存追加は禁止（承認済み7クレートのみ）。`spend.rs` は M4 で作成済み
- 注意: 手数料率の下限はサーバの minrelay に依存する。bitcoind v31.1.0 の既定は 0.1 sat/vB（100 sat/kvB）で、
  `--fee-rate 0.5` は受理され、`0.05` は `min relay fee not met, 8 < 14` で拒否される（実測）。
  さらに低いレートを試す場合は bitcoind を `-minrelaytxfee=0` 付きで起動する
- 新タスク開始時に貼る指示（例）:
  > `docs/PROGRESS.md` と `docs/DESIGN.md` を読んで、現状と次にやることを3行で要約してください。
  > その後に「残課題」から1つ選んで進めてください。

## 再開手順

1. `AGENTS.md` を確認
2. `docs/DESIGN.md` を読む
3. `docs/PROGRESS.md`（このファイル）を読む
4. `git status` / `git log --oneline -5` で実状態を確認
5. `cargo build && cargo test` で現状を再現
6. 「現在の状態」と「次にやること」を要約してから作業開始

## 却下した案（採用しなかった理由）

| 案 | 却下理由 |
|----|----------|
| `.clinerules` にルールを置く | Cline 専用になり、他エージェントと共有できない |
| Memory Bank の6ファイル構成を最初から作る | 更新コストが高く、練習段階では2ファイルで足りる |
| 仕様未定のまま実装を開始する | 手戻りが大きく、「設計 → 実装」の練習にならない |
| 内蔵ウォレットを SQLite に永続化 | DB 永続化はスコープ外。毎回同じ固定鍵で再現できる |
| bdk_wallet の `SignOptions` で HTLC に署名 | bdk_wallet 3.x は tapscript 署名を保証せず、`SignOptions`/`KeyMap` も非推奨 |
| `--verbose` フラグや `env-filter` feature を追加 | ログは仕組みだけで十分（`RUST_LOG` で代替） |
| P2TR の internal key を既知の鍵にする | key path で CLTV/preimage を迂回でき、HTLC の意味が壊れる |

## 残課題

- なし（M0〜M5 完了。受け入れ条件は DESIGN §10 を参照）。以下は任意の改善候補:
- 送金先アドレスが毎回 index 0 になる（固定 descriptor + in-memory）。避けるには descriptor の永続化が必要で、DB 永続化はスコープ外
- `wallet balance` の内訳（着金した txid・金額・承認数）を `Wallet::transactions()` で出すと観察しやすい
- `--fee-rate` の上限チェック（現状は下限のみ）や、minrelay を取得して事前に警告する仕組み
- 同一実行内の着金確認の再試行を `full_scan` → `sync` に切り替える最適化（1 回目で checkpoint が入るため、2 回目以降は差分で足りる）
- 取り扱うアドレス数が増える場合の設計（DESIGN §5「スケーラビリティ」）: `full_scan` は `STOP_GAP` 分の spk 履歴を
  走査するためアドレス数に比例して遅くなる。実運用では spk を自前管理して `sync`（reveal 済み + 既知 tx の差分更新）に
  切り替えるのが定石。本サンプルでは未対応（毎回 in-memory・数アドレス・約 250 ms のため不要）

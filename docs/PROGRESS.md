# 進捗と決定事項: bdk-script-example3

> 新しいセッションを始めるときは、まずこのファイルと `docs/DESIGN.md` を読む。

## 現在の状態（最終更新: 2026-11-28）

| 項目 | 内容 |
|------|------|
| 直近コミット | `492bceb` (`* before "newtask"`) / ブランチ `plan` |
| 未コミットの変更 | M0-M1 の変更（`Cargo.toml` / `src/*.rs` / `tests/cli.rs` / `docs/*`） |
| 直近の検証 | 2026-11-28 実行: build ✅ / test ✅（9 tests）/ clippy ✅ / fmt ✅ |
| 進行中タスク | なし |
| 次にやること | M2（`htlc.rs`: OP_SIZE 版 P2WSH/P2TR とスナップショットテスト） |

## マイルストーン

状態: ⬜未着手 / 🟨進行中 / ✅完了 / ⛔保留

| ID | 内容 | 状態 | 完了条件 |
|----|------|------|----------|
| M0 | 仕様確定（DESIGN.md の目的・F1〜F10・依存・未決を埋める） | ✅ | DESIGN.md に未記入項目がない |
| M1 | walking skeleton（依存追加、`--help`、tracing 初期化、wallet のアドレス表示、Electrum tip 高） | ✅ | build/test/clippy/fmt と `--help` が通る |
| M2 | `htlc.rs`（OP_SIZE 版 P2WSH/P2TR）とスナップショットテスト | ⬜ | F1/F2/F8 のテストが通る |
| M3 | 入金監視（1秒）・タイムアウト exit 1・`app::decide()` | ⬜ | F3/F6 のテストが通る |
| M4 | `spend.rs`（claim/redeem 署名・witness・`log_tx`）と broadcast | ⬜ | F4/F5/F9/F10 のテストが通る |
| M5 | 異常系・README 更新・regtest 手動検証の記録 | ⬜ | 受け入れ条件（DESIGN §10）を満たす |

## 決定事項ログ

| 日付 | 決定 | 理由 | 影響範囲 |
|------|------|------|----------|
| 2026-11-28 | ルールファイルは `AGENTS.md` を使う（`.clinerules` は使わない） | Cline 専用にせず他エージェントとも共有するため | リポジトリ全体 |
| 2026-11-28 | ルールは AGENTS.md に集約し、詳細は `docs/` を参照させる | 常時コンテキストに入るため肥大化を避ける | AGENTS.md |
| 2026-11-28 | セッション引き継ぎは `PROGRESS.md` 更新＋ `/newtask` の併用とする | 会話全文は引き継がれず要約のみのため、ファイルを正とする必要がある | 運用ルール |
| 2026-11-28 | Memory Bank 公式の6ファイル構成は採用しない | 更新コストが高く、現段階では `DESIGN.md` + `PROGRESS.md` で足りる | docs 構成 |
| 2026-11-28 | タスク区切りは「`PROGRESS.md` 更新 → `/newtask` → 新タスク冒頭で3行要約」を定型とする | 会話全文は引き継げないため、要約とファイルの二重化で取りこぼしを防ぐ | 運用ルール |
| 2026-11-28 | git コミットはユーザーの明示指示があるまで行わない | 破壊的操作は事前承認制とする方針に合わせる | git 運用 |
| 2026-11-28 | HTLC は P2WSH（OP_IF/OP_ELSE）と P2TR（2 leaf、key path は NUMS で無効）の2方式 | 両方式を比較でき、P2TR の redeem が CLTV を迂回できない | htlc |
| 2026-11-28 | claim 経路の先頭で `OP_SIZE <32> OP_EQUALVERIFY` を実行 | preimage 長の誤りを早期に弾く（ユーザー指示） | htlc |
| 2026-11-28 | 手数料率は `f64` sat/vB で受け取り `FeeRate::from_sat_per_kwu(rate*250)` に換算 | `FeeRate` が整数 sat/kWU 表現のため（小数対応の指示） | spend/cli |
| 2026-11-28 | 内蔵ウォレットは in-memory（`create_wallet_no_persist`） | DB 永続化はスコープ外。ファイル化は `create_wallet(&mut persister)` で差し替え可能 | wallet |
| 2026-11-28 | HTLC の署名は bdk_wallet に任せず rust-bitcoin で手組み | bdk_wallet 3.x は tapscript 署名を保証せず、`SignOptions`/`KeyMap` も非推奨化 | spend |
| 2026-11-28 | ログは `tracing` のみ導入。既定 INFO、`RUST_LOG` でレベル変更。専用フラグは作らない | 必要時に TX ダンプを見られれば十分（ユーザー指示） | main |
| 2026-11-28 | CLI は `p2wsh`/`p2tr` × `claim`/`redeem` の2段サブコマンド | 指定が自然に読める（Q2=A） | cli |
| 2026-11-28 | Electrum の接続・読み書きタイムアウトを 10 秒にする（`CONNECT_TIMEOUT`） | サーバ未起動時にハングせずエラー終了させるため（実測でハングを確認） | chain |
| 2026-11-28 | `consts.rs` に `#![allow(dead_code)]` を置く | 仕様の定数を先に明示しつつ build を警告なしに保つ。M5 で外す | consts |

## 引き継ぎメモ（セッション再開用）

- 次にやること: M1。`Cargo.toml` に7クレートを追加し、`consts.rs` / `cli.rs` / `main.rs`（tracing 初期化）/ `keys.rs` / `wallet.rs` / `chain.rs` の骨格を作る
- 注意: `bdk_wallet 3.2.1` + `bdk_electrum 0.24.1` がコンパイルできない場合は `bdk_electrum 0.23.2` に固定して報告する
- 注意: taproot スクリプトパスの署名は bdk_wallet に任せず `spend.rs` で手組みする
- 新タスク開始時に貼る指示（例）:
  > `docs/PROGRESS.md` と `docs/DESIGN.md` を読んで、現状と次にやることを3行で要約してください。
  > その後に M1 の作業を進めてください。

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

- M5: `src/consts.rs` の `#![allow(dead_code)]` を削除する（全定数が使われる状態にする）
- M5: `README.md` を実装内容（コマンド例、`RUST_LOG` の使い方）に合わせて更新する
- 手動検証: regtest + Electrum（`tcp://localhost:50001`）での claim / redeem は M4〜M5 で実施する

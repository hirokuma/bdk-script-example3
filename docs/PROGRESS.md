# 進捗と決定事項: bdk-script-example3

> 新しいセッションを始めるときは、まずこのファイルと `docs/DESIGN.md` を読む。

## 現在の状態（最終更新: 2026-12-03）

| 項目 | 内容 |
|------|------|
| 直近コミット | なし（初回コミット前・全ファイル untracked） |
| 未コミットの変更 | 仕様文書、Cargo依存、walking skeleton、HTLC/Electrum/wallet基盤を更新 |
| 直近の検証 | 2026-12-03 実行: build ✅ / test ✅（18 tests）/ clippy ✅ / fmt ✅ / P2WSH/P2TR claim ✅ / P2TR refund ✅ / Electrum停止系 ✅ |
| 進行中タスク | M5完了。ローカルElectrum結合検証とP2TR witness修正まで完了済み |
| 引き継ぎ方法 | このファイルを更新 → `/newtask` で新タスク開始 → 冒頭で `PROGRESS.md` と `DESIGN.md` を読み3行で要約 |
| 次にやること | 必要に応じて新しい機能要件を決定し、DESIGN.mdを更新して承認を得る |

## マイルストーン

状態: ⬜未着手 / 🟨進行中 / ✅完了 / ⛔保留

| ID | 内容 | 状態 | 完了条件 |
|----|------|------|----------|
| M0 | 仕様確定（DESIGN.md の TODO と Q1〜Q3 を埋める） | ✅ | DESIGN.md に未記入項目がなく、Q1〜Q3の決定を記録済み |
| M1 | walking skeleton（`--help` と最小サブコマンドが動く） | ✅ | 受け入れ条件の build/test/clippy/help が通る |
| M2 | 主要機能の実装 | ✅ | F1/F2/F3/F4の実装とユニットテストを満たす |
| M3 | 異常系・入力検証 | ✅ | 異常系テストが通る |
| M4 | ドキュメント整備と仕上げ | ✅ | README と DESIGN が実装と一致 |
| M5 | ローカルElectrum結合検証とP2TR修正 | ✅ | P2WSH/P2TR claim、P2TR refund、Electrum停止系を実環境で確認 |

## 決定事項ログ

| 日付 | 決定 | 理由 | 影響範囲 |
|------|------|------|----------|
| 2026-11-28 | ルールファイルは `AGENTS.md` を使う（`.clinerules` は使わない） | Cline 専用にせず他エージェントとも共有するため | リポジトリ全体 |
| 2026-11-28 | ルールは AGENTS.md に集約し、詳細は `docs/` を参照させる | 常時コンテキストに入るため肥大化を避ける | AGENTS.md |
| 2026-11-28 | セッション引き継ぎは `PROGRESS.md` 更新＋ `/newtask` の併用とする | 会話全文は引き継がれず要約のみのため、ファイルを正とする必要がある | 運用ルール |
| 2026-11-28 | Memory Bank 公式の6ファイル構成は採用しない | 更新コストが高く、現段階では `DESIGN.md` + `PROGRESS.md` で足りる | docs 構成 |
| 2026-11-28 | タスク区切りは「`PROGRESS.md` 更新 → `/newtask` → 新タスク冒頭で3行要約」を定型とする | 会話全文は引き継げないため、要約とファイルの二重化で取りこぼしを防ぐ | 運用ルール |
| 2026-11-28 | git コミットはユーザーの明示指示があるまで行わない | 破壊的操作は事前承認制とする方針に合わせる | git 運用 |
| 2026-12-03 | HTLCはP2TR/P2WSH、CLTV locktimeは実行時ブロック高+16、監視上限は+32、ポーリング間隔1秒と決定 | ユーザー回答を実装可能な定数と受け入れ条件へ落とすため | HTLC・監視・CLI仕様 |
| 2026-12-03 | walletはbdk_wallet 3.2.1のin-memory、バックエンドはElectrum tcp://localhost:50001、stop gap 20・batch size 10と決定 | regtestのローカル環境とユーザー回答を反映するため | wallet・同期仕様 |
| 2026-12-03 | tracing/tracing_subscriberをINFOレベルで導入し、トランザクション作成時はDEBUG出力と決定 | 通常運用で詳細ログを抑えつつ作成内容を検査可能にするため | ログ仕様・依存 |
| 2026-12-03 | M2の承認済み依存をCargo.tomlへ追加し、INFO tracingとanyhowエラー処理を導入 | build/testが依存解決後も通る土台を作るため | M2依存・エラー処理 |
| 2026-12-03 | 2段サブコマンドのP2WSH/P2TRとclaim/refundのCLI解析を実装し、単体テストを追加 | M1のwalking skeletonを完了するため | src/cli.rs・src/main.rs |
| 2026-12-03 | M1の全検証を通過し、M2でHTLCとwalletロジックへ進む状態を確認 | 現在の実装範囲を明確にするため | プロジェクト全体 |
| 2026-12-03 | P2TR/P2WSH HTLCアドレスとElectrum 1秒監視の基盤を実装 | M2のHTLC生成・確認経路を先に検証可能にするため | src/htlc.rs・src/electrum.rs・src/wallet.rs・src/main.rs |
| 2026-12-03 | HTLC funding UTXO取得、P2WSH/P2TR署名済みclaim/refund TX生成、Electrumブロードキャストを実装 | M2の資金確認からTX公開までを一貫して実装するため | src/electrum.rs・src/wallet.rs・src/main.rs |
| 2026-12-03 | M3の異常系として不正CLI引数、最小資金、0件/複数UTXO、期限前refund、監視高さオーバーフローをテスト化 | エラー経路を外部Electrumなしで検証可能にし、異常系の仕様を固定するため | src/cli.rs・src/electrum.rs・src/htlc.rs・src/wallet.rs・src/main.rs |
| 2026-12-03 | READMEを現行CLI・運用前提・残課題に合わせて更新しM4を完了 | 仕様書と実装だけでなく利用者向けREADMEにも実状態を反映するため | README.md・docs/PROGRESS.md |
| 2026-12-03 | P2TR script-spend witnessにleaf scriptを追加し、claim引数順を修正 | 実regtest結合検証でWitness/OP_EQUALVERIFY失敗を検出したため | src/wallet.rs・src/htlc.rs |
| 2026-12-03 | ローカルElectrumのP2WSH/P2TR claim、P2TR refund、停止系を結合検証 | 外部依存を含む成功系と失敗系の実動作を確認するため | src/main.rs・src/electrum.rs・src/wallet.rs |

## 引き継ぎメモ（セッション再開用）

- 次にやること: 新しい機能要件が決まるまで追加実装は不要
- 完了: P2WSH/P2TR claim、P2TR refund、Electrum停止系をローカルregtest/Electrumで結合検証済み
- M4完了: READMEを現行CLI、実行前提、検証済み範囲に合わせて更新済み
- 新タスク開始時に貼る指示（例）:
  > `docs/PROGRESS.md` と `docs/DESIGN.md` を読んで、現状と次にやることを3行で要約してください。
  > まだコードは書かないでください。その後に M0 として Q1〜Q3 を私に質問してください。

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

## 残課題

- なし

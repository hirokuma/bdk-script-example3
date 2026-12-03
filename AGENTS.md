# AGENTS.md

Rust (edition 2024) の単一バイナリクレート `bdk-script-example3`。
このファイルは Cline 以外のエージェント（Codex / Cursor / Gemini CLI 等）も読む前提で書く。

## プロジェクト概要
- 目的: BitcoinのHTLC（Hash Time Locked Contract）スクリプトを P2TR および P2WSH のそれぞれで構築し、アドレス生成・送金監視（1秒周期、最大32ブロック後まで）・claim/refundの実行（OP_CLTV利用）およびインメモリ `bdk_wallet` による検証を行う。
- 入力 / 出力: `cargo run -- p2wsh claim` / `cargo run -- p2tr refund` などの2段サブコマンドにより、HTLCアドレス生成、監視状況、送金結果およびTXIDを出力する。
- スコープ外: mainnet の鍵管理、GUI、DB 永続化（必要になったら提案すること）

> 目的が未記入の間は機能実装に着手しないこと。
> まず `docs/DESIGN.md` の「目的」「機能要件」「受け入れ条件」を埋めて承認を得る。

## コマンド（作業完了前に必ず実行し、結果を報告する）
- ビルド: `cargo build`
- 実行: `cargo run -- <args>`
- テスト: `cargo test`
- Lint: `cargo clippy --all-targets -- -D warnings`
- 整形: `cargo fmt --check`（修正は `cargo fmt`）
- ツールチェーン: rustc/cargo 1.99.1 / edition 2024

build / test / clippy が通らない状態で「完了」と報告しないこと。
失敗したら、まずエラー全文を貼って原因を説明し、それから修正する（当てずっぽうの修正を禁止）。

## 構成
- `src/main.rs` … エントリポイントのみ。ロジックを書かない
- `src/cli.rs` … 引数・サブコマンド定義
- `src/<domain>.rs` … ドメインロジック
- 単体テストは各モジュール内 `#[cfg(test)] mod tests`、結合テストは `tests/`
- `docs/DESIGN.md` … 設計（実装前に必ず読む）
- `docs/PROGRESS.md` … マイルストーン進捗と決定事項ログ

## コーディング規約
- `unsafe` 禁止
- エラーは `anyhow::Result`（ライブラリ的境界では `thiserror`）
- `unwrap` / `expect` / `panic!` はテストと `main` の最上位のみ
- 公開する関数・型には doc コメントを付ける
- 秘密鍵・シードはテスト用固定値のみ。秘密情報をログ・エラーメッセージに出さない

## 依存クレート
- `Cargo.toml` を変更する前に、クレート名・バージョン・用途・代替案を提示して承認を得る
- 現在の依存: なし

## 進め方
1. 実装前に、モジュール構成・データフロー・テスト方針を提示する
2. マイルストーン単位で実装し、各単位の終わりに build / test / clippy を実行して報告
3. 仕様の決定・変更は `docs/PROGRESS.md` に追記する
4. 依存追加・公開 API 変更・破壊的変更は事前承認を得る
5. 不明点は推測で埋めず、箇条書きで質問する

## セッションの引き継ぎ（Cline）
- セッション開始時は `docs/PROGRESS.md` → `docs/DESIGN.md` → `git status` の順に確認し、
  「現在の状態」と「次にやること」を要約してから着手する
- 区切りが来たら（コンテキストが 75% 目安、またはマイルストーン完了時）:
  1. `docs/PROGRESS.md` の「現在の状態」と「決定事項ログ」を更新する
  2. ユーザーに `/newtask` での新タスクへの引き継ぎを提案する
- 過去のタスクは Cline の History（時計アイコン）から開いて続行できる（会話全文が復元される）
- `/newtask` の引き継ぎは要約であり全文ではない。決定とその理由は必ずファイルに残す

## ファイル操作
- 一時ファイルは `target/tmp/` 配下に作る
- 生成物をリポジトリ直下に置かない

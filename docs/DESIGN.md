# 設計: bdk-script-example3

> この文書は「何を作るか」の唯一の正とする。決定したら PROGRESS.md にも記録する。
> 未記入の項目がある限り、実装には着手しない。

## 1. 目的

Bitcoin の HTLC スクリプトを P2TR または P2WSH として生成し、アドレスへの送金を監視する。
ユーザーは preimage で claim、または CLTV のタイムアウト到達後に refund を行い、in-memory の BDK wallet宛に送金する。
本プロジェクトは regtest 上で使う教育用サンプルであり、mainnet の鍵管理や永続ウォレットは扱わない。

## 2. スコープ外

- mainnet の鍵管理
- GUI
- DB 永続化
- 永続ウォレットファイル
- ユーザーによる送金操作の自動化

## 3. 利用シナリオと入出力例

P2WSHでclaim:

```sh
$ cargo run -- p2wsh claim
<HTLCアドレスをstdoutに出力>
<送金確認後にclaimトランザクションを作成>
<生成したTXIDをstdoutに出力>
```

P2TRでrefund:

```sh
$ cargo run -- p2tr refund
<HTLCアドレスをstdoutに出力>
<送金確認後にタイムアウトまでブロックを待機>
<refundトランザクションを作成しTXIDをstdoutに出力>
```

アプリは Electrum Server `tcp://localhost:50001` を使用し、送金監視中は1秒周期で確認状況をポーリングする。
監視開始時のブロック高から32ブロックを超えると、監視を停止して非0終了する。

## 4. 機能要件

| ID | 要件 | 優先度 | 受け入れ条件 |
|----|------|--------|--------------|
| F1 | P2WSHまたはP2TRのHTLCアドレスを生成する | Must | 指定した形式とclaim/refund分岐に対応したアドレスをstdoutへ出力し、生成したアドレスへ送金できる |
| F2 | claimまたはrefundトランザクションを生成しブロードキャストする | Must | HTLCへの送金を確認後、claimはpreimage、refundはCLTV条件で有効なトランザクションを生成しTXIDをstdoutへ出力する |
| F3 | HTLC残高を監視しタイムアウトする | Must | 1秒周期で送金を確認し、確認時は次工程へ進み、開始ブロック高から32ブロック到達で非0終了する |
| F4 | 結果とトランザクション内容をログ出力する | Should | INFOログが通常出力され、トランザクション作成時のみDEBUGログで内容を確認できる |

## 5. 非機能要件

- 対応 OS: Linux
- 実行時間 / メモリ: 制約なし（明記が必要になったら追記）
- エラー時の挙動: 非0で終了し、原因を stderr に出す
- HTLC timeout: 実行時ブロック高 +16ブロックをCLTVのロック高とする
- 監視上限: 実行時ブロック高 +32ブロック
- ポーリング間隔: 1秒
- Electrum stop gap: 20
- Electrum batch size: 10
- 手数料レート: 小数対応の定数 `FEE_RATE_SAT_PER_VB = 1.0`

## 6. モジュール構成

```text
src/
├── main.rs      # エントリポイント、tracing初期化、CLIディスパッチ
├── cli.rs       # 実装済み: 2段サブコマンドの引数定義・検証・単体テスト
├── htlc.rs      # 実装済み: P2TR/P2WSHスクリプトとpreimage/claim/refundロジック
├── wallet.rs    # 実装済み: in-memory walletと署名済みclaim/refund TX作成
└── electrum.rs  # 実装済み: Electrum接続、監視、UTXO取得、ブロードキャスト補助
```

`main.rs`、`cli.rs`、`htlc.rs`、`wallet.rs`、`electrum.rs` は実装済み。claim/refund TX生成とブロードキャスト配線、ユニットテストまで完了している。

## 7. 依存クレート

| クレート | 用途 | 状態 |
|----------|------|------|
| `bdk_wallet` v3.2.1 | in-memory regtestウォレット、UTXO選択、トランザクション作成、ブロードキャスト | 導入済み・使用開始待ち |
| `bdk_electrum` v0.24.1 | BDKのElectrumチェーンソースとウォレット同期 | 導入済み・使用開始待ち |
| `tracing` v0.1.44 | INFO/DEBUGログの発行 | 導入済み |
| `tracing_subscriber` v0.3.23 | INFOレベルのログ初期化 | 導入済み |
| `anyhow` v1.0.105 | アプリ層のエラー伝播と文脈付け | 導入済み |

CLI引数解析が必要になった場合は、クレート追加前に再度承認を得る。

## 8. エラー処理方針

- アプリ層: `anyhow::Result` で文脈を付けて伝播
- 境界層: 必要になったら `thiserror` で列挙型エラー化

## 9. テスト方針

- 純粋ロジック: 単体テスト（境界値・異常系を含む）
- HTLC: P2WSH/P2TRのアドレス、claim leafの最初のopcodeが`OP_SIZE`で続くPush値が32バイト、CLTVロック高が実行時ブロック高+16であることを検証
- CLI: 2段サブコマンドと不正な組み合わせの終了コード・stdout/stderrを検証
- CLI: `tests/` に結合テスト（プロセスの終了コードと stdout/stderr を検証）
- 外部依存（ネットワーク等）はテストでは使わない／モックする

## 10. 受け入れ条件（Definition of Done）

- [ ] `cargo build` が警告なしで通る
- [ ] `cargo test` が全件通る
- [ ] `cargo clippy --all-targets -- -D warnings` が通る
- [ ] `cargo run -- --help` が usage を表示する
- [x] `cargo run -- p2wsh claim` と `cargo run -- p2tr refund` が仕様通り動く（ローカルElectrum結合検証済み）
- [x] P2WSH/P2TRのHTLCアドレス生成とclaim/refundトランザクション生成がテストされる
- [x] Electrum未起動時や送金未確認時に原因がstderrへ出て非0終了する

## データフロー（M2以降）

1. CLIが`p2wsh|p2tr`と`claim|refund`を解析する。
2. 現在ブロック高を取得し、CLTV lock heightを+16としてHTLCスクリプトを構築する。
3. P2WSHまたはP2TRアドレスをstdoutへ出力し、in-memory walletとElectrum同期を開始する。
4. 1秒周期でwallet/Electrumを同期し、HTLC UTXOの確認を監視する。
5. 未確認のまま開始ブロック高+32に達した場合はstderrへ理由を出して終了する。
6. 確認後、claimはpreimage、refundはCLTV条件に従ってwallet内宛ての出力を持つTXを作成する。
7. 作成したTXをブロードキャストし、TXIDをstdoutへ出力する。トランザクション詳細は`debug!`でのみ出力する。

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
| 2026-12-03 | M0で目的、CLI、HTLC仕様、wallet/backend、依存方針を確定 |
| 2026-12-03 | M1のCLI walking skeleton、テスト、承認済み依存とtracing基盤を実装 |
| 2026-12-03 | M2のHTLC UTXO取得、署名済みclaim/refund TX生成、ブロードキャスト配線を実装 |
| 2026-12-03 | M3の異常系と入力検証テスト、監視高さ・refund境界を実装 |
| 2026-12-03 | M5のP2TR witness修正とローカルElectrum結合検証を完了 |

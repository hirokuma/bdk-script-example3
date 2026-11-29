//! アプリ全体で使う定数。

use std::time::Duration;

use bitcoin::Network;

/// 使用するネットワーク（regtest のみ対応）。
pub const NETWORK: Network = Network::Regtest;

/// HTLC の CLTV に使うブロック数。
pub const CLTV_DELTA: u32 = 16;

/// 入金監視を打ち切るまでのブロック数（`CLTV_DELTA` の倍）。
pub const MONITOR_DELTA: u32 = CLTV_DELTA * 2;

/// 入金とブロック高のポーリング間隔。
pub const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// 送金先への着金確認（full scan）の再試行回数。
///
/// Electrum サーバが mempool のトランザクションを索引するまで少し時間がかかるため、
/// `POLL_INTERVAL` 間隔でこの回数まで再試行する。
pub const PAYOUT_SCAN_ATTEMPTS: u32 = 10;

/// 内蔵ウォレットの full scan で許容する未使用アドレス数。
pub const STOP_GAP: usize = 20;

/// full scan のバッチサイズ。
pub const BATCH_SIZE: usize = 10;

/// 既定の Electrum サーバ URL。
pub const ELECTRUM_URL: &str = "tcp://localhost:50001";

/// Electrum サーバへの接続・読み書きのタイムアウト。
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// preimage の長さ（バイト）。スクリプトの `OP_SIZE` と一致させる。
pub const PREIMAGE_LEN: usize = 32;

/// 既定の手数料率（sat/vB、小数可）。
pub const FEE_RATE_SAT_PER_VB: f64 = 1.0;

/// 1 vB あたりの重量単位（sat/vB から sat/kWU への換算に使う）。
pub const WU_PER_VB: f64 = 4.0;

/// 1 kWU あたりの vB 数（1000 / `WU_PER_VB`）。
pub const VB_PER_KWU: f64 = 1000.0 / WU_PER_VB;

/// HTLC への入金がこれを下回る場合は警告する（sat）。
pub const MIN_DEPOSIT_SAT: u64 = 10_000;

/// 入金を確定とみなすまでの承認数。
pub const CONFIRMATIONS_REQUIRED: u32 = 1;

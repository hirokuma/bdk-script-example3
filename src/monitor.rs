//! Electrum-backed HTLC funding monitor.

/// Polling interval in seconds.
pub const POLL_INTERVAL_SECS: u64 = 1;

/// Electrum server endpoint.
pub const ELECTRUM_ENDPOINT: &str = "tcp://localhost:50001";

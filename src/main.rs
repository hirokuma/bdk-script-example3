mod cli;
mod htlc;
mod monitor;
mod wallet;

use anyhow::Result;
use tracing::info;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let args = cli::parse();
    let htlc_address_type = match &args.address_type {
        cli::AddressType::P2wsh { .. } => htlc::AddressType::P2wsh,
        cli::AddressType::P2tr { .. } => htlc::AddressType::P2tr,
    };
    info!(
        address_type = ?htlc_address_type,
        action = ?args.action,
        refund_blocks = htlc::HTLC_REFUND_BLOCKS,
        monitor_blocks = htlc::HTLC_MONITOR_BLOCKS,
        poll_interval_secs = monitor::POLL_INTERVAL_SECS,
        electrum_endpoint = monitor::ELECTRUM_ENDPOINT,
        stop_gap = wallet::STOP_GAP,
        batch_size = wallet::BATCH_SIZE,
        "HTLC command started"
    );
    println!(
        "HTLC skeleton: {} {}",
        args.address_type.as_str(),
        args.action.as_str()
    );
    Ok(())
}

//! アプリケーションのオーケストレーション。

use anyhow::Result;
use bitcoin::secp256k1::Secp256k1;
use tracing::{debug, info};

use crate::chain;
use crate::cli::Cli;
use crate::consts;
use crate::keys;
use crate::wallet;

/// エントリポイントから呼ばれる本体。
///
/// 現時点（M1）は walking skeleton で、内蔵ウォレットのアドレスと Electrum の tip 高を表示する。
/// HTLC の構築と入金監視は M2 以降で実装する。
pub fn run(cli: Cli) -> Result<()> {
    let kind = cli.command.kind();
    let action = cli.command.action();

    info!(
        kind = kind.as_str(),
        action = action.as_str(),
        electrum_url = %cli.electrum_url,
        fee_rate = cli.fee_rate,
        "starting"
    );

    let mut wallet = wallet::create()?;
    let payout_address = wallet::next_payout_address(&mut wallet);

    // HTLC 用の鍵（固定テストシード由来）。公開鍵のみを debug ログに出す。
    let secp = Secp256k1::new();
    let htlc_keys = keys::htlc_keys(&secp)?;
    debug!(
        claim = %htlc_keys.claim.x_only_public_key().0,
        refund = %htlc_keys.refund.x_only_public_key().0,
        "derived HTLC keys from the test seeds"
    );

    let client = chain::connect(&cli.electrum_url)?;
    let tip = chain::tip_height(&client)?;

    let locktime = tip + consts::CLTV_DELTA;
    let deadline = tip + consts::MONITOR_DELTA;

    println!("type: {}", kind.as_str());
    println!("action: {}", action.as_str());
    println!("payout address: {payout_address}");
    println!("fee rate: {} sat/vB", cli.fee_rate);
    println!("tip height: {tip}");
    println!("locktime: {locktime} (tip {tip} + {})", consts::CLTV_DELTA);
    println!(
        "deadline: {deadline} (tip {tip} + {})",
        consts::MONITOR_DELTA
    );

    Ok(())
}

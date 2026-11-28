//! アプリケーションのオーケストレーション。

use anyhow::Result;
use bitcoin::secp256k1::Secp256k1;
use tracing::{debug, info};

use crate::chain;
use crate::cli::Cli;
use crate::consts;
use crate::htlc::{self, Htlc};
use crate::wallet;

/// エントリポイントから呼ばれる本体。
///
/// 現時点（M2）は HTLC の構築とアドレスの表示までを行う。入金監視と署名は M3 / M4 で実装する。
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

    let secp = Secp256k1::new();

    let mut wallet = wallet::create()?;
    let payout_address = wallet::next_payout_address(&mut wallet);

    let client = chain::connect(&cli.electrum_url)?;
    let tip = chain::tip_height(&client)?;
    let locktime = tip + consts::CLTV_DELTA;
    let deadline = tip + consts::MONITOR_DELTA;

    // HTLC の鍵は固定テストシードから導出する（公開鍵のみを使う）。
    let params = htlc::HtlcParams::from_test_keys(&secp, locktime)?;
    let htlc = Htlc::build(kind, &secp, params)?;
    debug!(
        address = %htlc.address(),
        script_pubkey = %htlc.script_pubkey(),
        preimage_hash = %htlc.params().preimage_hash(),
        tip,
        locktime,
        deadline,
        "built the HTLC"
    );
    if let Htlc::P2tr(htlc) = &htlc {
        debug!(
            output_key = %htlc.output_key(),
            claim_control_block_size = htlc.control_block(&htlc.claim_leaf)?.size(),
            redeem_control_block_size = htlc.control_block(&htlc.redeem_leaf)?.size(),
            "taproot spend info"
        );
    }

    println!("type: {}", kind.as_str());
    println!("htlc address: {}", htlc.address());
    match &htlc {
        Htlc::P2wsh(htlc) => println!("witness script: {}", htlc.witness_script.to_hex_string()),
        Htlc::P2tr(htlc) => {
            println!(
                "internal key: {} (NUMS: key path 無効)",
                htlc::NUMS_INTERNAL_KEY
            );
            println!("leaf A (claim): {}", htlc.claim_leaf.to_hex_string());
            println!("leaf B (redeem): {}", htlc.redeem_leaf.to_hex_string());
        }
    }
    println!(
        "locktime: {locktime} (tip {tip} + {}), deadline: {deadline} (tip {tip} + {})",
        consts::CLTV_DELTA,
        consts::MONITOR_DELTA
    );
    println!("payout address: {payout_address}");

    Ok(())
}

mod cli;
mod electrum;
mod htlc;
mod wallet;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .try_init()
        .map_err(|error| anyhow::anyhow!(error.to_string()))?;

    match cli::parse(std::env::args()) {
        Ok(Some(command)) => {
            let script_type = match command.script_type {
                cli::ScriptType::P2wsh => htlc::ScriptType::P2wsh,
                cli::ScriptType::P2tr => htlc::ScriptType::P2tr,
            };

            let electrum = electrum::connect().map_err(|message| anyhow::anyhow!(message))?;
            let start_height =
                electrum::tip_height(&electrum).map_err(|message| anyhow::anyhow!(message))?;
            let htlc = htlc::Htlc::create(
                script_type,
                start_height,
                bdk_wallet::bitcoin::Network::Regtest,
            )
            .map_err(|message| anyhow::anyhow!(message))?;
            let mut wallet =
                wallet::create_in_memory().map_err(|message| anyhow::anyhow!(message))?;
            let destination = wallet
                .reveal_next_address(bdk_wallet::KeychainKind::External)
                .address;

            tracing::debug!(
                claim_script = ?htlc.claim_script,
                refund_script = ?htlc.refund_script,
                witness_script = ?htlc.witness_script,
                destination = %destination,
                "HTLC transaction metadata"
            );
            tracing::info!(
                script_type = ?command.script_type,
                action = ?command.action,
                start_height,
                lock_height = htlc.lock_height,
                "HTLC monitoring started"
            );
            println!("{}", htlc.address);

            let monitor_limit = start_height
                .checked_add(htlc::MONITOR_LIMIT_BLOCKS)
                .ok_or_else(|| anyhow::anyhow!("HTLC monitor height overflow"))?;

            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));

                let tip =
                    electrum::tip_height(&electrum).map_err(|message| anyhow::anyhow!(message))?;
                if electrum::script_confirmed(&electrum, htlc.address.script_pubkey().as_script())
                    .map_err(|message| anyhow::anyhow!(message))?
                {
                    match command.action {
                        cli::Action::Claim => {
                            tracing::info!(tip, "HTLC funding confirmed for claim");
                        }
                        cli::Action::Refund => {
                            if tip >= htlc.lock_height {
                                tracing::info!(
                                    tip,
                                    lock_height = htlc.lock_height,
                                    "HTLC funding confirmed for refund"
                                );
                            } else {
                                tracing::info!(
                                    tip,
                                    lock_height = htlc.lock_height,
                                    "refund lock height not reached"
                                );
                                continue;
                            }
                        }
                    }

                    let funding =
                        electrum::funding_utxo(&electrum, htlc.address.script_pubkey().as_script())
                            .map_err(|message| anyhow::anyhow!(message))?;
                    let tx = wallet::build_claim_refund_tx(
                        &funding,
                        &htlc,
                        destination.clone(),
                        match command.action {
                            cli::Action::Claim => cli::Action::Claim,
                            cli::Action::Refund => cli::Action::Refund,
                        },
                    )
                    .map_err(|message| anyhow::anyhow!(message))?;
                    let txid = wallet::broadcast(&electrum, &tx)
                        .map_err(|message| anyhow::anyhow!(message))?;
                    println!("{txid}");
                    break;
                }

                if tip >= monitor_limit {
                    return Err(anyhow::anyhow!(
                        "HTLC funding was not confirmed before block height {monitor_limit}"
                    ));
                }

                tracing::info!(tip, monitor_limit, "waiting for HTLC funding confirmation");
            }
        }
        Ok(None) => print!("{}", cli::HELP),
        Err(message) => {
            eprintln!("error: {message}");
            std::process::exit(2);
        }
    }

    Ok(())
}

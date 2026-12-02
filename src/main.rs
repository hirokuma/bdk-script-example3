//! Entrypoint for bdk-script-example3.

mod cli;
mod htlc;
mod wallet;

use bitcoin::blockdata::locktime::absolute::LockTime;
use bitcoin::hashes::Hash;
use clap::Parser;
use tracing::Level;
use tracing_subscriber::fmt;

fn main() -> anyhow::Result<()> {
    fmt().with_max_level(Level::INFO).init();

    let args = cli::Cli::parse();

    // Use htlc functions to suppress dead_code warnings and demonstrate wiring
    let dummy_hash = bitcoin::hashes::sha256::Hash::hash(&[0u8; 32]);
    let secp = bitcoin::key::Secp256k1::new();
    let sk = bitcoin::key::PrivateKey::generate(bitcoin::Network::Regtest);
    let pk = bitcoin::PublicKey::from_private_key(&secp, &sk);
    let _script = htlc::create_wsh_htlc_script(dummy_hash, &pk, &pk, LockTime::from_height(0)?);
    let _valid = htlc::validate_preimage(&[0u8; 32], &dummy_hash);

    match args.command {
        cli::Commands::P2wsh { action } => {
            println!("Executing P2WSH action: {:?}", action);
            let _w = wallet::init_wallet()?;
            println!("Wallet initialized successfully.");
        }
        cli::Commands::P2tr { action } => {
            println!("Executing P2TR action: {:?}", action);
            let _w = wallet::init_wallet()?;
            println!("Wallet initialized successfully.");
        }
    }

    Ok(())
}

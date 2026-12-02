//! Wallet and Electrum integration for BDK.

use anyhow::Result;
use bdk_wallet::Wallet;
use bitcoin::Network;
use tracing::info;

/// Initialize an in-memory BDK wallet for regtest.
pub fn init_wallet() -> Result<Wallet> {
    info!("Initializing in-memory BDK wallet for regtest...");

    let external_descriptor = "wpkh(tprv8ZgxMBicQKsPe4WzB6Vv5Qv7n3Kk6g2Gk7d3Z3b4h5n6p7q8r9s0t1u2v3w4x5y6z7A8B9C0D1E2F3G4H5I6J7K8L9M0N1O2P3Q4/84'/1'/0'/0/*)";
    let internal_descriptor = "wpkh(tprv8ZgxMBicQKsPe4WzB6Vv5Qv7n3Kk6g2Gk7d3Z3b4h5n6p7q8r9s0t1u2v3w4x5y6z7A8B9C0D1E2F3G4H5I6J7K8L9M0N1O2P3Q4/84'/1'/0'/1/*)";

    let mut params = Wallet::create(external_descriptor, internal_descriptor);
    params = params.network(Network::Regtest);
    let wallet = Wallet::create_with_params(params)?;

    Ok(wallet)
}

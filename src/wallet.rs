use std::str::FromStr;

use bdk_wallet::{KeychainKind, Wallet, bitcoin::Network, bitcoin::bip32::Xpriv, template::Bip84};

pub fn create_in_memory() -> Result<Wallet, String> {
    let key = Xpriv::from_str(
        "tprv8ZgxMBicQKsPeZRHk4rTG6orPS2CRNFX3njhUXx5vj9qGog5ZMH4uGReDWN5kCkY3jmWEtWause41CDvBRXD1shKknAMKxT99o9qUTRVC6m",
    )
    .map_err(|error| format!("invalid in-memory wallet test key: {error}"))?;

    Wallet::create(
        Bip84(key, KeychainKind::External),
        Bip84(key, KeychainKind::Internal),
    )
    .network(Network::Regtest)
    .create_wallet_no_persist()
    .map_err(|error| format!("failed to create in-memory wallet: {error}"))
}

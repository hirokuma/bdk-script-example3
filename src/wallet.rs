//! 内蔵ウォレット（bdk_wallet、in-memory）。

use anyhow::{Context, Result};
use bdk_wallet::bitcoin::Address;
use bdk_wallet::{KeychainKind, Wallet};

use crate::consts;
use crate::keys;

/// 内蔵ウォレットを生成する（永続化なし）。
///
/// DB 永続化が必要になった場合は `create_wallet(&mut persister)` に差し替える。
pub fn create() -> Result<Wallet> {
    let descriptor = keys::wallet_descriptor()?;
    Wallet::create_single(descriptor)
        .network(consts::NETWORK)
        .create_wallet_no_persist()
        .context("failed to create the internal wallet")
}

/// 送金先として使う新しいアドレスを 1 つ返す。
pub fn next_payout_address(wallet: &mut Wallet) -> Address {
    wallet.reveal_next_address(KeychainKind::External).address
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_wallet_and_reveals_fresh_addresses() {
        let mut wallet = create().expect("wallet");
        let first = next_payout_address(&mut wallet);
        let second = next_payout_address(&mut wallet);

        assert!(
            first.to_string().starts_with("bcrt1"),
            "unexpected address: {first}"
        );
        assert_ne!(first, second);
    }
}

//! 内蔵ウォレット（bdk_wallet、in-memory）。

use anyhow::{Context, Result};
use bdk_wallet::bitcoin::{Address, Txid};
use bdk_wallet::{Balance, KeychainKind, Wallet};

use crate::chain::ElectrumClient;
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

/// 内蔵ウォレットを Electrum サーバと full scan して同期し、最新の残高を返す。
///
/// 未使用アドレスが `STOP_GAP` 個続くまでスキャンし、`BATCH_SIZE` 件ずつ問い合わせる。
/// mempool にある着金も未承認残高として `balance()` に反映される。
/// 手数料の計算はしないので、前のトランザクションの出力は取得しない（`fetch_prev_txouts` は false）。
pub fn full_scan(wallet: &mut Wallet, client: &ElectrumClient) -> Result<Balance> {
    let request = wallet.start_full_scan().build();
    let response = client
        .full_scan(request, consts::STOP_GAP, consts::BATCH_SIZE, false)
        .context("failed to full-scan the internal wallet against the Electrum server")?;
    wallet
        .apply_update(response)
        .context("failed to apply the full scan result to the internal wallet")?;
    Ok(wallet.balance())
}

/// ウォレットが指定したトランザクションを認識しているか。
///
/// 残高が 0 より大きいかではなくこの判定を使うのは、内蔵ウォレットが毎回同じ descriptor で
/// 作り直され、前回の送金先アドレス（index 0）に残った資金を誤って今回の着金とみなさないため。
pub fn knows_tx(wallet: &Wallet, txid: Txid) -> bool {
    wallet.get_tx(txid).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bdk_wallet::bitcoin::hashes::Hash;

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
        assert!(
            wallet.is_mine(first.script_pubkey()),
            "the payout address must belong to the wallet"
        );
    }

    #[test]
    fn fresh_wallet_has_no_balance_and_knows_no_transaction() {
        let wallet = create().expect("wallet");
        assert_eq!(wallet.balance().total().to_sat(), 0);
        assert!(!knows_tx(&wallet, Txid::from_byte_array([0x44; 32])));
    }
}

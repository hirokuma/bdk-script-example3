use std::str::FromStr;

use bdk_electrum::electrum_client::ElectrumApi;
use bdk_wallet::{
    KeychainKind, Wallet,
    bitcoin::bip32::Xpriv,
    bitcoin::{
        Amount, Network, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Witness,
        absolute::LockTime,
        consensus::encode,
        hashes::Hash,
        sighash::{EcdsaSighashType, SighashCache, TapSighashType},
        taproot::{LeafVersion, TapLeafHash},
    },
    template::Bip84,
};

use crate::{cli, electrum::FundingUtxo, htlc::Htlc};

pub const HTLC_FEE_SATS: u64 = 300;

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

pub fn build_claim_refund_tx(
    funding: &FundingUtxo,
    htlc: &Htlc,
    destination: bdk_wallet::bitcoin::Address,
    action: cli::Action,
) -> Result<Transaction, String> {
    let output_value = funding
        .txout
        .value
        .checked_sub(Amount::from_sat(HTLC_FEE_SATS))
        .ok_or_else(|| "HTLC funding amount is too small to pay the fee".to_string())?;
    if output_value == Amount::ZERO {
        return Err("HTLC funding amount leaves no output after the fee".to_string());
    }

    let mut tx = Transaction {
        version: bdk_wallet::bitcoin::transaction::Version::TWO,
        lock_time: if matches!(action, cli::Action::Refund) {
            LockTime::from_height(htlc.lock_height)
                .map_err(|error| format!("invalid HTLC refund lock height: {error}"))?
        } else {
            LockTime::ZERO
        },
        input: vec![TxIn {
            previous_output: funding.outpoint,
            script_sig: ScriptBuf::new(),
            sequence: if matches!(action, cli::Action::Refund) {
                Sequence::from_height(0)
            } else {
                Sequence::MAX
            },
            witness: Witness::default(),
        }],
        output: vec![TxOut {
            value: output_value,
            script_pubkey: destination.script_pubkey(),
        }],
    };

    match htlc.address.address_type() {
        Some(bdk_wallet::bitcoin::address::AddressType::P2wsh) => {
            let secp = bdk_wallet::bitcoin::secp256k1::Secp256k1::new();
            let secret = if matches!(action, cli::Action::Claim) {
                &htlc.claim_secret
            } else {
                &htlc.refund_secret
            };
            let mut cache = SighashCache::new(&tx);
            let sighash = cache
                .p2wsh_signature_hash(
                    0,
                    &htlc.witness_script,
                    funding.txout.value,
                    EcdsaSighashType::All,
                )
                .map_err(|error| format!("failed to calculate P2WSH sighash: {error}"))?;
            let signature = secp.sign_ecdsa(
                &bdk_wallet::bitcoin::secp256k1::Message::from_digest_slice(
                    &sighash.to_byte_array(),
                )
                .map_err(|error| format!("invalid P2WSH sighash: {error}"))?,
                secret,
            );
            let mut signature = signature.serialize_der().as_ref().to_vec();
            signature.push(0x01);

            let witness = if matches!(action, cli::Action::Claim) {
                vec![
                    signature,
                    htlc.preimage.to_vec(),
                    vec![1],
                    htlc.witness_script.as_bytes().to_vec(),
                ]
            } else {
                vec![signature, vec![0], htlc.witness_script.as_bytes().to_vec()]
            };
            tx.input[0].witness =
                Witness::from_slice(&witness.iter().map(Vec::as_slice).collect::<Vec<_>>());
        }
        Some(bdk_wallet::bitcoin::address::AddressType::P2tr) => {
            let secp = bdk_wallet::bitcoin::secp256k1::Secp256k1::new();
            let (leaf_script, secret) = if matches!(action, cli::Action::Claim) {
                (
                    htlc.taproot_claim_script
                        .as_ref()
                        .ok_or_else(|| "missing P2TR claim leaf".to_string())?,
                    &htlc.claim_secret,
                )
            } else {
                (
                    htlc.taproot_refund_script
                        .as_ref()
                        .ok_or_else(|| "missing P2TR refund leaf".to_string())?,
                    &htlc.refund_secret,
                )
            };
            let leaf_hash = TapLeafHash::from_script(leaf_script, LeafVersion::TapScript);
            let prevouts =
                bdk_wallet::bitcoin::sighash::Prevouts::All(std::slice::from_ref(&funding.txout));
            let mut cache = SighashCache::new(&tx);
            let sighash = cache
                .taproot_script_spend_signature_hash(
                    0,
                    &prevouts,
                    leaf_hash,
                    TapSighashType::Default,
                )
                .map_err(|error| format!("failed to calculate P2TR sighash: {error}"))?;
            let keypair = bdk_wallet::bitcoin::secp256k1::Keypair::from_secret_key(&secp, secret);
            let message = bdk_wallet::bitcoin::secp256k1::Message::from_digest_slice(
                &sighash.to_byte_array(),
            )
            .map_err(|error| format!("invalid P2TR sighash: {error}"))?;
            let signature = secp.sign_schnorr(&message, &keypair);
            let spend_info = htlc
                .taproot_spend_info
                .as_ref()
                .ok_or_else(|| "missing P2TR spend info".to_string())?;
            let control_block = spend_info
                .control_block(&(leaf_script.clone(), LeafVersion::TapScript))
                .ok_or_else(|| "failed to create P2TR control block".to_string())?;
            let witness = if matches!(action, cli::Action::Claim) {
                vec![
                    signature.as_ref().to_vec(),
                    htlc.preimage.to_vec(),
                    leaf_script.as_bytes().to_vec(),
                    control_block.serialize(),
                ]
            } else {
                vec![
                    signature.as_ref().to_vec(),
                    leaf_script.as_bytes().to_vec(),
                    control_block.serialize(),
                ]
            };
            tx.input[0].witness =
                Witness::from_slice(&witness.iter().map(Vec::as_slice).collect::<Vec<_>>());
        }
        _ => return Err("unsupported HTLC address type".to_string()),
    }

    tracing::debug!(tx_hex = %encode::serialize_hex(&tx), "signed HTLC transaction");
    Ok(tx)
}

pub fn broadcast(
    client: &bdk_electrum::electrum_client::Client,
    tx: &Transaction,
) -> Result<bdk_wallet::bitcoin::Txid, String> {
    client
        .transaction_broadcast(tx)
        .map_err(|error| format!("failed to broadcast HTLC transaction: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bdk_wallet::bitcoin::Amount;

    fn funding(htlc_script: ScriptBuf) -> FundingUtxo {
        let previous_tx = Transaction {
            version: bdk_wallet::bitcoin::transaction::Version::TWO,
            lock_time: LockTime::ZERO,
            input: Vec::new(),
            output: vec![TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: htlc_script,
            }],
        };
        let txid = previous_tx.compute_txid();
        FundingUtxo {
            outpoint: bdk_wallet::bitcoin::OutPoint { txid, vout: 0 },
            previous_tx,
            txout: TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: bdk_wallet::bitcoin::ScriptBuf::new(),
            },
        }
    }

    #[test]
    fn p2wsh_claim_tx_has_claim_witness_and_output() {
        let htlc = Htlc::create(crate::htlc::ScriptType::P2wsh, 100, Network::Regtest).unwrap();
        let mut funding = funding(htlc.address.script_pubkey());
        funding.txout.script_pubkey = htlc.address.script_pubkey();
        let mut wallet = create_in_memory().unwrap();
        let destination = wallet.reveal_next_address(KeychainKind::External).address;
        let tx = build_claim_refund_tx(&funding, &htlc, destination, cli::Action::Claim).unwrap();

        assert_eq!(tx.input.len(), 1);
        assert_eq!(tx.output.len(), 1);
        assert_eq!(tx.output[0].value, Amount::from_sat(99_700));
        assert_eq!(tx.input[0].witness.iter().count(), 4);
        assert_eq!(tx.lock_time, LockTime::ZERO);
    }

    #[test]
    fn p2tr_claim_tx_has_claim_witness() {
        let htlc = Htlc::create(crate::htlc::ScriptType::P2tr, 100, Network::Regtest).unwrap();
        let mut funding = funding(htlc.address.script_pubkey());
        funding.txout.script_pubkey = htlc.address.script_pubkey();
        let mut wallet = create_in_memory().unwrap();
        let destination = wallet.reveal_next_address(KeychainKind::External).address;
        let tx = build_claim_refund_tx(&funding, &htlc, destination, cli::Action::Claim).unwrap();

        assert_eq!(tx.lock_time, LockTime::ZERO);
        assert_eq!(tx.input[0].witness.iter().count(), 4);
        assert_eq!(
            tx.input[0].witness.iter().nth(1),
            Some(htlc.preimage.as_slice())
        );
    }

    #[test]
    fn p2tr_refund_tx_has_cltv_lock_and_witness() {
        let htlc = Htlc::create(crate::htlc::ScriptType::P2tr, 100, Network::Regtest).unwrap();
        let mut funding = funding(htlc.address.script_pubkey());
        funding.txout.script_pubkey = htlc.address.script_pubkey();
        let mut wallet = create_in_memory().unwrap();
        let destination = wallet.reveal_next_address(KeychainKind::External).address;
        let tx = build_claim_refund_tx(&funding, &htlc, destination, cli::Action::Refund).unwrap();

        assert_eq!(tx.lock_time.to_consensus_u32(), 116);
        assert_eq!(tx.input[0].witness.iter().count(), 3);
    }

    #[test]
    fn rejects_funding_too_small_for_fee() {
        let htlc = Htlc::create(crate::htlc::ScriptType::P2wsh, 100, Network::Regtest).unwrap();
        let mut funding = funding(htlc.address.script_pubkey());
        funding.txout.value = Amount::from_sat(HTLC_FEE_SATS - 1);
        funding.txout.script_pubkey = htlc.address.script_pubkey();
        let mut wallet = create_in_memory().unwrap();
        let destination = wallet.reveal_next_address(KeychainKind::External).address;

        assert_eq!(
            build_claim_refund_tx(&funding, &htlc, destination, cli::Action::Claim).unwrap_err(),
            "HTLC funding amount is too small to pay the fee"
        );
    }

    #[test]
    fn rejects_funding_equal_to_fee() {
        let htlc = Htlc::create(crate::htlc::ScriptType::P2wsh, 100, Network::Regtest).unwrap();
        let mut funding = funding(htlc.address.script_pubkey());
        funding.txout.value = Amount::from_sat(HTLC_FEE_SATS);
        funding.txout.script_pubkey = htlc.address.script_pubkey();
        let mut wallet = create_in_memory().unwrap();
        let destination = wallet.reveal_next_address(KeychainKind::External).address;

        assert_eq!(
            build_claim_refund_tx(&funding, &htlc, destination, cli::Action::Claim).unwrap_err(),
            "HTLC funding amount leaves no output after the fee"
        );
    }
}

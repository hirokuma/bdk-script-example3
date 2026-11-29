//! テスト用固定シードから鍵と descriptor を導出する。
//!
//! 秘密鍵・シードはサンプル用途の固定値のみを使い、ログやエラーには出力しない。

use anyhow::{Context, Result};
use bitcoin::bip32::Xpriv;
use bitcoin::key::PublicKey;
use bitcoin::secp256k1::{All, Keypair, Secp256k1};

use crate::consts;

/// claim 側（受け取る人）の鍵を導出するためのテスト用シード。
const CLAIM_SEED: [u8; 32] = [0x11; 32];

/// refund 側（送金した人）の鍵を導出するためのテスト用シード。
const REFUND_SEED: [u8; 32] = [0x22; 32];

/// 内蔵ウォレットの descriptor を作るためのテスト用シード。
const WALLET_SEED: [u8; 32] = [0x33; 32];

/// HTLC に使う鍵ペア一式。
#[derive(Debug, Clone, Copy)]
pub struct HtlcKeys {
    /// claim 経路で使う受け取り手の鍵。
    pub claim: Keypair,
    /// refund 経路で使う送金者の鍵。
    pub refund: Keypair,
}

impl HtlcKeys {
    /// claim 側の公開鍵（33 バイト圧縮）。
    pub fn claim_public_key(&self) -> PublicKey {
        PublicKey::new(self.claim.public_key())
    }

    /// refund 側の公開鍵（33 バイト圧縮）。
    pub fn refund_public_key(&self) -> PublicKey {
        PublicKey::new(self.refund.public_key())
    }
}

/// 固定シードから HTLC 用の鍵ペアを導出する。
pub fn htlc_keys(secp: &Secp256k1<All>) -> Result<HtlcKeys> {
    let claim = master_key(&CLAIM_SEED, "claim")?.to_keypair(secp);
    let refund = master_key(&REFUND_SEED, "refund")?.to_keypair(secp);
    Ok(HtlcKeys { claim, refund })
}

/// 内蔵ウォレット用の descriptor（`wpkh` の単一パス）を返す。
pub fn wallet_descriptor() -> Result<String> {
    let xprv = master_key(&WALLET_SEED, "wallet")?;
    Ok(format!("wpkh({xprv}/84'/1'/0'/0/*)"))
}

/// 固定シードからマスター鍵を作る。
fn master_key(seed: &[u8; 32], label: &str) -> Result<Xpriv> {
    Xpriv::new_master(consts::NETWORK, seed)
        .with_context(|| format!("failed to derive the {label} master key"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_is_deterministic() {
        let descriptor = wallet_descriptor().expect("descriptor");
        assert!(
            descriptor.starts_with("wpkh(tprv"),
            "unexpected descriptor: {descriptor}"
        );
        assert!(
            descriptor.ends_with("/84'/1'/0'/0/*)"),
            "unexpected descriptor: {descriptor}"
        );
        assert_eq!(descriptor, wallet_descriptor().expect("descriptor"));
    }

    #[test]
    fn htlc_keys_are_deterministic_and_distinct() {
        let secp = Secp256k1::new();
        let first = htlc_keys(&secp).expect("keys");
        let second = htlc_keys(&secp).expect("keys");
        assert_eq!(
            first.claim.x_only_public_key(),
            second.claim.x_only_public_key()
        );
        assert_ne!(
            first.claim.x_only_public_key().0,
            first.refund.x_only_public_key().0
        );
    }
}

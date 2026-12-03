use bdk_wallet::bitcoin::{
    Address, Network, PublicKey, ScriptBuf, XOnlyPublicKey,
    hashes::Hash,
    opcodes::all::{
        OP_CHECKSIG, OP_CLTV, OP_DROP, OP_ELSE, OP_ENDIF, OP_EQUALVERIFY, OP_IF, OP_SHA256, OP_SIZE,
    },
    script::Builder,
    secp256k1::{Secp256k1, SecretKey},
    taproot::{TaprootBuilder, TaprootSpendInfo},
};

pub const TIMEOUT_BLOCKS: u32 = 16;
pub const MONITOR_LIMIT_BLOCKS: u32 = 32;

pub fn monitor_limit(start_height: u32) -> Result<u32, String> {
    start_height
        .checked_add(MONITOR_LIMIT_BLOCKS)
        .ok_or_else(|| "HTLC monitor height overflow".to_string())
}

pub fn refund_allowed(tip_height: u32, lock_height: u32) -> bool {
    tip_height >= lock_height
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptType {
    P2wsh,
    P2tr,
}

#[derive(Debug)]
pub struct Htlc {
    pub claim_script: ScriptBuf,
    pub refund_script: ScriptBuf,
    pub witness_script: ScriptBuf,
    pub address: Address,
    pub lock_height: u32,
    pub preimage: [u8; 32],
    pub claim_secret: SecretKey,
    pub refund_secret: SecretKey,
    pub taproot_claim_script: Option<ScriptBuf>,
    pub taproot_refund_script: Option<ScriptBuf>,
    pub taproot_spend_info: Option<TaprootSpendInfo>,
}

impl Htlc {
    pub fn create(
        script_type: ScriptType,
        current_height: u32,
        network: Network,
    ) -> Result<Self, String> {
        let secp = Secp256k1::new();
        let claim_secret = SecretKey::from_slice(&[2; 32])
            .map_err(|error| format!("invalid claim test key: {error}"))?;
        let refund_secret = SecretKey::from_slice(&[3; 32])
            .map_err(|error| format!("invalid refund test key: {error}"))?;
        let claim_key = claim_secret.public_key(&secp);
        let refund_key = refund_secret.public_key(&secp);
        let preimage = [7; 32];

        let mut hash = [0u8; 32];
        hash.copy_from_slice(&bdk_wallet::bitcoin::hashes::sha256::Hash::hash(&preimage)[..]);
        let lock_height = current_height
            .checked_add(TIMEOUT_BLOCKS)
            .ok_or_else(|| "HTLC lock height overflow".to_string())?;

        let claim_script = Builder::new()
            .push_opcode(OP_SIZE)
            .push_int(32)
            .push_opcode(OP_EQUALVERIFY)
            .push_opcode(OP_SHA256)
            .push_slice(hash)
            .push_opcode(OP_EQUALVERIFY)
            .push_key(&PublicKey::new(claim_key))
            .push_opcode(OP_CHECKSIG)
            .into_script();

        let refund_script = Builder::new()
            .push_int(lock_height as i64)
            .push_opcode(OP_CLTV)
            .push_opcode(OP_DROP)
            .push_key(&PublicKey::new(refund_key))
            .push_opcode(OP_CHECKSIG)
            .into_script();

        let mut witness_bytes = Vec::new();
        witness_bytes.push(OP_IF.to_u8());
        witness_bytes.extend_from_slice(claim_script.as_bytes());
        witness_bytes.push(OP_ELSE.to_u8());
        witness_bytes.extend_from_slice(refund_script.as_bytes());
        witness_bytes.push(OP_ENDIF.to_u8());
        let witness_script = ScriptBuf::from_bytes(witness_bytes);

        let mut taproot_spend_info = None;
        let mut taproot_claim_script = None;
        let mut taproot_refund_script = None;
        let address = match script_type {
            ScriptType::P2wsh => Address::p2wsh(&witness_script, network),
            ScriptType::P2tr => {
                let claim_xonly = XOnlyPublicKey::from(claim_secret.public_key(&secp));
                let refund_xonly = XOnlyPublicKey::from(refund_secret.public_key(&secp));
                let tap_claim = Builder::new()
                    .push_opcode(OP_SIZE)
                    .push_int(32)
                    .push_opcode(OP_EQUALVERIFY)
                    .push_opcode(OP_SHA256)
                    .push_slice(hash)
                    .push_opcode(OP_EQUALVERIFY)
                    .push_slice(claim_xonly.serialize())
                    .push_opcode(OP_CHECKSIG)
                    .into_script();
                let tap_refund = Builder::new()
                    .push_int(lock_height as i64)
                    .push_opcode(OP_CLTV)
                    .push_opcode(OP_DROP)
                    .push_slice(refund_xonly.serialize())
                    .push_opcode(OP_CHECKSIG)
                    .into_script();
                taproot_claim_script = Some(tap_claim.clone());
                taproot_refund_script = Some(tap_refund.clone());
                let (claim_leaf, refund_leaf) = tap_leaves(&tap_claim, &tap_refund)?;
                let internal_secret = SecretKey::from_slice(&[4; 32])
                    .map_err(|error| format!("invalid internal test key: {error}"))?;
                let internal_key = XOnlyPublicKey::from(internal_secret.public_key(&secp));
                let taproot = TaprootBuilder::new()
                    .add_leaf(1, claim_leaf)
                    .and_then(|builder| builder.add_leaf(1, refund_leaf))
                    .map_err(|error| format!("failed to build taproot: {error}"))?
                    .finalize(&secp, internal_key)
                    .map_err(|error| format!("failed to finalize taproot: {error:?}"))?;
                taproot_spend_info = Some(taproot.clone());
                Address::p2tr_tweaked(taproot.output_key(), network)
            }
        };

        Ok(Self {
            claim_script,
            refund_script,
            witness_script,
            address,
            lock_height,
            preimage,
            claim_secret,
            refund_secret,
            taproot_claim_script,
            taproot_refund_script,
            taproot_spend_info,
        })
    }
}

fn tap_leaves(
    claim_script: &ScriptBuf,
    refund_script: &ScriptBuf,
) -> Result<(ScriptBuf, ScriptBuf), String> {
    if claim_script.is_empty() || refund_script.is_empty() {
        return Err("HTLC tap leaves cannot be empty".to_string());
    }
    Ok((claim_script.clone(), refund_script.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p2wsh_address_contains_lock_height_and_preimage() {
        let htlc = Htlc::create(ScriptType::P2wsh, 100, Network::Regtest).unwrap();

        assert_eq!(htlc.lock_height, 116);
        assert!(htlc.claim_script.to_bytes().len() > 32);
        assert!(htlc.address.to_string().starts_with("bcrt1"));
    }

    #[test]
    fn p2tr_address_is_regtest_taproot() {
        let htlc = Htlc::create(ScriptType::P2tr, 100, Network::Regtest).unwrap();

        assert_eq!(htlc.lock_height, 116);
        assert!(htlc.address.to_string().starts_with("bcrt1p"));

        let secp = Secp256k1::new();
        let spend_info = htlc.taproot_spend_info.as_ref().unwrap();
        let output_key = spend_info.output_key().to_x_only_public_key();

        for leaf in [
            htlc.taproot_claim_script.as_ref().unwrap(),
            htlc.taproot_refund_script.as_ref().unwrap(),
        ] {
            let control_block = spend_info
                .control_block(&(
                    leaf.clone(),
                    bdk_wallet::bitcoin::taproot::LeafVersion::TapScript,
                ))
                .unwrap();
            assert!(control_block.verify_taproot_commitment(&secp, output_key, leaf,));
        }
    }

    #[test]
    fn timeout_overflow_is_rejected() {
        assert!(Htlc::create(ScriptType::P2wsh, u32::MAX, Network::Regtest).is_err());
    }

    #[test]
    fn monitor_limit_overflow_is_rejected() {
        assert_eq!(
            monitor_limit(u32::MAX).unwrap_err(),
            "HTLC monitor height overflow"
        );
    }

    #[test]
    fn refund_requires_lock_height() {
        assert!(!refund_allowed(115, 116));
        assert!(refund_allowed(116, 116));
        assert!(refund_allowed(117, 116));
    }
}

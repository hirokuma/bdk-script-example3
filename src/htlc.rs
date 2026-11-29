//! HTLC（Hash Time-Locked Contract）のスクリプト構築。
//!
//! - P2WSH: 1 本の witness script に `OP_IF`（claim）/ `OP_ELSE`（refund）を入れる
//! - P2TR: claim と refund を別々の tapscript leaf に分ける（key path は NUMS で無効化）
//!
//! claim 経路は先頭で `OP_SIZE <32> OP_EQUALVERIFY` を実行し、preimage の長さの誤りを早期に弾く。

use anyhow::{Context, Result};
use bitcoin::address::Address;
use bitcoin::hashes::{Hash, sha256};
use bitcoin::key::{PublicKey, XOnlyPublicKey};
use bitcoin::opcodes::all::{
    OP_CHECKSIG, OP_CLTV, OP_DROP, OP_ELSE, OP_ENDIF, OP_EQUALVERIFY, OP_IF, OP_SHA256, OP_SIZE,
};
use bitcoin::script::{Builder, ScriptBuf};
use bitcoin::secp256k1::{All, Secp256k1};
use bitcoin::taproot::{ControlBlock, LeafVersion, TaprootBuilder, TaprootSpendInfo};

use crate::cli::ScriptKind;
use crate::consts;
use crate::keys;

/// BIP341 の NUMS 点（離散対数が誰にも分からない点）の x-only 公開鍵。
///
/// P2TR の internal key に使うことで key path での使用を封じ、必ずスクリプト経由でしか使えないようにする。
pub const NUMS_INTERNAL_KEY: &str =
    "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// claim で開示するテスト用 preimage（長さは `consts::PREIMAGE_LEN` 固定）。
pub const PREIMAGE: [u8; consts::PREIMAGE_LEN] = [0x42; consts::PREIMAGE_LEN];

/// HTLC のパラメータ（スクリプト方式に依存しない部分）。
#[derive(Debug, Clone)]
pub struct HtlcParams {
    /// claim 経路で受け取る側の公開鍵（33 バイト圧縮）。
    pub claim_pubkey: PublicKey,
    /// refund 経路で取り戻す側の公開鍵（33 バイト圧縮）。
    pub refund_pubkey: PublicKey,
    /// claim で開示する preimage。
    pub preimage: [u8; consts::PREIMAGE_LEN],
    /// refund 経路が有効になるブロック高（CLTV）。
    pub locktime: u32,
}

impl HtlcParams {
    /// パラメータを組み立てる。
    pub fn new(
        claim_pubkey: PublicKey,
        refund_pubkey: PublicKey,
        preimage: [u8; consts::PREIMAGE_LEN],
        locktime: u32,
    ) -> Self {
        Self {
            claim_pubkey,
            refund_pubkey,
            preimage,
            locktime,
        }
    }

    /// 固定テストシードの鍵からパラメータを作る。
    pub fn from_test_keys(secp: &Secp256k1<All>, locktime: u32) -> Result<Self> {
        let keys = keys::htlc_keys(secp)?;
        Ok(Self::new(
            keys.claim_public_key(),
            keys.refund_public_key(),
            PREIMAGE,
            locktime,
        ))
    }

    /// preimage の SHA256。
    pub fn preimage_hash(&self) -> sha256::Hash {
        sha256::Hash::hash(&self.preimage)
    }

    /// claim 側公開鍵の x-only 表現（tapscript 用）。
    fn claim_xonly(&self) -> XOnlyPublicKey {
        XOnlyPublicKey::from(self.claim_pubkey)
    }

    /// refund 側公開鍵の x-only 表現（tapscript 用）。
    fn refund_xonly(&self) -> XOnlyPublicKey {
        XOnlyPublicKey::from(self.refund_pubkey)
    }
}

/// NUMS 点を x-only 公開鍵として返す。
pub fn nums_internal_key() -> Result<XOnlyPublicKey> {
    NUMS_INTERNAL_KEY
        .parse()
        .context("failed to parse the NUMS internal key")
}

/// `OP_SIZE <32> OP_EQUALVERIFY OP_SHA256 <hash> OP_EQUALVERIFY` を積む。
///
/// スタックの先頭が preimage であることを前提とする。
fn push_preimage_check(builder: Builder, params: &HtlcParams) -> Builder {
    builder
        .push_opcode(OP_SIZE)
        .push_int(consts::PREIMAGE_LEN as i64)
        .push_opcode(OP_EQUALVERIFY)
        .push_opcode(OP_SHA256)
        .push_slice(params.preimage_hash().to_byte_array())
        .push_opcode(OP_EQUALVERIFY)
}

/// P2WSH の witness script を組み立てる（`OP_IF` で claim / refund を分岐）。
pub fn p2wsh_script(params: &HtlcParams) -> ScriptBuf {
    push_preimage_check(Builder::new().push_opcode(OP_IF), params)
        .push_key(&params.claim_pubkey)
        .push_opcode(OP_CHECKSIG)
        .push_opcode(OP_ELSE)
        .push_int(params.locktime as i64)
        .push_opcode(OP_CLTV)
        .push_opcode(OP_DROP)
        .push_key(&params.refund_pubkey)
        .push_opcode(OP_CHECKSIG)
        .push_opcode(OP_ENDIF)
        .into_script()
}

/// P2TR の claim leaf（leaf A）を組み立てる。
pub fn p2tr_claim_leaf(params: &HtlcParams) -> ScriptBuf {
    push_preimage_check(Builder::new(), params)
        .push_slice(params.claim_xonly().serialize())
        .push_opcode(OP_CHECKSIG)
        .into_script()
}

/// P2TR の refund leaf（leaf B）を組み立てる。
pub fn p2tr_refund_leaf(params: &HtlcParams) -> ScriptBuf {
    Builder::new()
        .push_int(params.locktime as i64)
        .push_opcode(OP_CLTV)
        .push_opcode(OP_DROP)
        .push_slice(params.refund_xonly().serialize())
        .push_opcode(OP_CHECKSIG)
        .into_script()
}

/// P2WSH の HTLC。
#[derive(Debug, Clone)]
pub struct P2wshHtlc {
    /// 構築に使ったパラメータ。
    pub params: HtlcParams,
    /// witness script。
    pub witness_script: ScriptBuf,
    /// 入金先アドレス。
    pub address: Address,
}

impl P2wshHtlc {
    /// パラメータから HTLC を構築する（鍵操作が無いため失敗しない）。
    pub fn build(params: HtlcParams) -> Self {
        let witness_script = p2wsh_script(&params);
        let address = Address::p2wsh(&witness_script, consts::NETWORK);
        Self {
            params,
            witness_script,
            address,
        }
    }
}

/// P2TR の HTLC（2 leaf、key path は NUMS で無効）。
#[derive(Debug, Clone)]
pub struct P2trHtlc {
    /// 構築に使ったパラメータ。
    pub params: HtlcParams,
    /// claim 用の tapscript（leaf A）。
    pub claim_leaf: ScriptBuf,
    /// refund 用の tapscript（leaf B）。
    pub refund_leaf: ScriptBuf,
    /// taproot の内部情報（output key と control block の導出に使う）。
    pub spend_info: TaprootSpendInfo,
    /// 入金先アドレス。
    pub address: Address,
}

impl P2trHtlc {
    /// パラメータから HTLC を構築する。
    ///
    /// 2 leaf の balanced tree を作り、internal key に NUMS 点を使って key path を無効化する。
    pub fn build(secp: &Secp256k1<All>, params: HtlcParams) -> Result<Self> {
        let claim_leaf = p2tr_claim_leaf(&params);
        let refund_leaf = p2tr_refund_leaf(&params);
        let internal_key = nums_internal_key()?;

        let spend_info = TaprootBuilder::new()
            .add_leaf(1, claim_leaf.clone())
            .context("failed to add the claim leaf")?
            .add_leaf(1, refund_leaf.clone())
            .context("failed to add the refund leaf")?
            .finalize(secp, internal_key)
            .map_err(|_| anyhow::anyhow!("failed to finalize the taptree"))?;

        let address = Address::p2tr(
            secp,
            internal_key,
            spend_info.merkle_root(),
            consts::NETWORK,
        );

        Ok(Self {
            params,
            claim_leaf,
            refund_leaf,
            spend_info,
            address,
        })
    }

    /// leaf に対応する control block を返す。
    pub fn control_block(&self, leaf: &ScriptBuf) -> Result<ControlBlock> {
        self.spend_info
            .control_block(&(leaf.clone(), LeafVersion::TapScript))
            .with_context(|| format!("no control block for the leaf {}", leaf.to_hex_string()))
    }

    /// tweak 後の output key（x-only）。
    pub fn output_key(&self) -> XOnlyPublicKey {
        self.spend_info.output_key().to_x_only_public_key()
    }
}

/// スクリプト方式ごとの HTLC。
#[derive(Debug, Clone)]
pub enum Htlc {
    /// P2WSH の HTLC。
    P2wsh(Box<P2wshHtlc>),
    /// P2TR の HTLC。
    P2tr(Box<P2trHtlc>),
}

impl Htlc {
    /// 方式に応じて HTLC を構築する。
    pub fn build(kind: ScriptKind, secp: &Secp256k1<All>, params: HtlcParams) -> Result<Self> {
        Ok(match kind {
            ScriptKind::P2wsh => Self::P2wsh(Box::new(P2wshHtlc::build(params))),
            ScriptKind::P2tr => Self::P2tr(Box::new(P2trHtlc::build(secp, params)?)),
        })
    }

    /// 入金先アドレス。
    pub fn address(&self) -> &Address {
        match self {
            Self::P2wsh(htlc) => &htlc.address,
            Self::P2tr(htlc) => &htlc.address,
        }
    }

    /// 構築に使ったパラメータ。
    pub fn params(&self) -> &HtlcParams {
        match self {
            Self::P2wsh(htlc) => &htlc.params,
            Self::P2tr(htlc) => &htlc.params,
        }
    }

    /// 入金先の scriptPubKey。
    pub fn script_pubkey(&self) -> ScriptBuf {
        self.address().script_pubkey()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// スナップショット用の locktime（tip 101 + `CLTV_DELTA` 16 を想定）。
    const LOCKTIME: u32 = 117;

    // 固定シード・固定 preimage・locktime=117 でのスナップショット。
    const P2WSH_SCRIPT_HEX: &str = "6382012088a820425ed4e4a36b30ea21b90e21c712c649e8214c29b7eaf68089d1039c6e55384c88210296928602758150d2b4a8a253451b887625b94ab0a91f801f1408cb33b9cf0f83ac670175b17521026add811de19c2f67798ebf3cdfff8abec89a2b628d58b099b9ebd7ca4e3c6280ac68";
    const P2WSH_ADDRESS: &str = "bcrt1qr33h2g3d6m92fg8skv4kadsqkaec4su9a4klsd4w4xgw4eq6wmcqkmyndk";
    const P2TR_CLAIM_LEAF_HEX: &str = "82012088a820425ed4e4a36b30ea21b90e21c712c649e8214c29b7eaf68089d1039c6e55384c882096928602758150d2b4a8a253451b887625b94ab0a91f801f1408cb33b9cf0f83ac";
    const P2TR_REFUND_LEAF_HEX: &str =
        "0175b175206add811de19c2f67798ebf3cdfff8abec89a2b628d58b099b9ebd7ca4e3c6280ac";
    const P2TR_ADDRESS: &str = "bcrt1pk4x2zlh70mevh4sp5yt5ly7fsn0y5uv4y896hf2paxsksl0zekqqs2mvy4";
    const P2TR_OUTPUT_KEY: &str =
        "b54ca17efe7ef2cbd601a1174f93c984de4a719521cbaba541e9a1687de2cd80";

    fn secp() -> Secp256k1<All> {
        Secp256k1::new()
    }

    fn params() -> HtlcParams {
        HtlcParams::from_test_keys(&secp(), LOCKTIME).expect("params")
    }

    #[test]
    fn p2wsh_is_deterministic() {
        let first = P2wshHtlc::build(params());
        let second = P2wshHtlc::build(params());

        assert_eq!(first.witness_script, second.witness_script);
        assert_eq!(first.address, second.address);
        assert!(
            first.address.to_string().starts_with("bcrt1q"),
            "unexpected address: {}",
            first.address
        );
    }

    #[test]
    fn p2wsh_matches_snapshot() {
        let htlc = P2wshHtlc::build(params());

        assert_eq!(htlc.witness_script.to_hex_string(), P2WSH_SCRIPT_HEX);
        assert_eq!(htlc.address.to_string(), P2WSH_ADDRESS);
    }

    #[test]
    fn p2wsh_claim_branch_starts_with_size_check() {
        let htlc = P2wshHtlc::build(params());
        let bytes = htlc.witness_script.as_bytes();

        // OP_IF OP_SIZE <32> OP_EQUALVERIFY OP_SHA256 <hash> OP_EQUALVERIFY ...
        assert_eq!(bytes[0], OP_IF.to_u8());
        assert_eq!(bytes[1], OP_SIZE.to_u8());
        assert_eq!(&bytes[2..4], &[0x01, consts::PREIMAGE_LEN as u8]);
        assert_eq!(bytes[4], OP_EQUALVERIFY.to_u8());
        assert_eq!(bytes[5], OP_SHA256.to_u8());
        assert_eq!(bytes[6], 0x20);
        assert_eq!(&bytes[7..39], htlc.params.preimage_hash().as_byte_array());
    }

    #[test]
    fn p2tr_claim_leaf_matches_snapshot_and_starts_with_size_check() {
        let htlc = P2trHtlc::build(&secp(), params()).expect("p2tr htlc");
        let bytes = htlc.claim_leaf.as_bytes();

        // OP_SIZE <32> OP_EQUALVERIFY OP_SHA256 <hash> OP_EQUALVERIFY ...
        assert_eq!(bytes[0], OP_SIZE.to_u8());
        assert_eq!(&bytes[1..3], &[0x01, consts::PREIMAGE_LEN as u8]);
        assert_eq!(bytes[3], OP_EQUALVERIFY.to_u8());
        assert_eq!(bytes[4], OP_SHA256.to_u8());
        assert_eq!(bytes[5], 0x20);
        assert_eq!(&bytes[6..38], htlc.params.preimage_hash().as_byte_array());

        assert_eq!(htlc.claim_leaf.to_hex_string(), P2TR_CLAIM_LEAF_HEX);
    }

    #[test]
    fn p2tr_refund_leaf_matches_snapshot_and_encodes_locktime_minimally() {
        let htlc = P2trHtlc::build(&secp(), params()).expect("p2tr htlc");
        let bytes = htlc.refund_leaf.as_bytes();

        // <locktime> OP_CLTV OP_DROP <refund_xonly(32)> OP_CHECKSIG
        assert_eq!(&bytes[0..3], &[0x01, 0x75, OP_CLTV.to_u8()]);
        assert_eq!(bytes[3], OP_DROP.to_u8());
        assert_eq!(bytes[4], 0x20);
        assert_eq!(
            &bytes[5..37],
            XOnlyPublicKey::from(htlc.params.refund_pubkey).serialize()
        );
        assert_eq!(bytes[37], OP_CHECKSIG.to_u8());
        assert_eq!(bytes.len(), 38);

        assert_eq!(htlc.refund_leaf.to_hex_string(), P2TR_REFUND_LEAF_HEX);
    }

    #[test]
    fn p2tr_output_key_and_control_blocks_are_deterministic() {
        let first = P2trHtlc::build(&secp(), params()).expect("p2tr htlc");
        let second = P2trHtlc::build(&secp(), params()).expect("p2tr htlc");

        assert_eq!(first.output_key(), second.output_key());
        assert_eq!(
            first.spend_info.merkle_root(),
            second.spend_info.merkle_root()
        );
        assert!(first.spend_info.merkle_root().is_some());
        assert_eq!(first.output_key().to_string(), P2TR_OUTPUT_KEY);
        assert_eq!(first.address.to_string(), P2TR_ADDRESS);

        let claim = first.control_block(&first.claim_leaf).expect("claim cb");
        let refund = first.control_block(&first.refund_leaf).expect("refund cb");
        assert_eq!(claim.size(), 65);
        assert_eq!(refund.size(), 65);
        assert_eq!(claim.internal_key, nums_internal_key().expect("nums"));
        assert_eq!(
            claim.serialize(),
            second
                .control_block(&second.claim_leaf)
                .expect("claim cb")
                .serialize()
        );

        // key path を無効化するため、internal key と output key は一致しない。
        assert_ne!(first.output_key(), nums_internal_key().expect("nums"));
    }

    #[test]
    fn script_kinds_produce_distinct_deposit_targets() {
        let secp = secp();
        let p2wsh = Htlc::build(ScriptKind::P2wsh, &secp, params()).expect("p2wsh");
        let p2tr = Htlc::build(ScriptKind::P2tr, &secp, params()).expect("p2tr");

        assert_ne!(p2wsh.address(), p2tr.address());
        assert_eq!(p2wsh.params().locktime, LOCKTIME);
        assert_eq!(
            p2tr.params().preimage_hash(),
            p2wsh.params().preimage_hash()
        );
        assert!(p2wsh.address().to_string().starts_with("bcrt1q"));
        assert!(p2tr.address().to_string().starts_with("bcrt1p"));
        assert_eq!(p2wsh.script_pubkey().len(), 34);
        assert_eq!(p2tr.script_pubkey().len(), 34);
    }
}

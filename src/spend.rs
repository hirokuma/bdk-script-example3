//! claim / refund のトランザクション構築・署名・手数料計算。
//!
//! HTLC の署名は bdk_wallet に任せず rust-bitcoin で手組みする（PROGRESS の決定事項を参照）。
//! witness の要素順はスクリプトの評価順に合わせてある。
//!
//! - P2WSH claim: `[sig, preimage, <真>, witness_script]`
//! - P2WSH refund: `[sig, <空>, witness_script]`（`OP_IF` を偽にして `OP_ELSE` 側へ進む）
//! - P2TR claim: `[sig, preimage, claim_leaf, control_block]`
//! - P2TR refund: `[sig, refund_leaf, control_block]`

use anyhow::{Context, Result, anyhow, bail};
use bitcoin::absolute::LockTime;
use bitcoin::consensus::encode::serialize_hex;
use bitcoin::hashes::Hash;
use bitcoin::script::Script;
use bitcoin::secp256k1::{All, Message, Secp256k1};
use bitcoin::sighash::{Prevouts, SighashCache};
use bitcoin::taproot::{LeafVersion, TapLeafHash};
use bitcoin::transaction::Version;
use bitcoin::{
    Address, Amount, EcdsaSighashType, FeeRate, OutPoint, ScriptBuf, Sequence, TapSighashType,
    Transaction, TxIn, TxOut, Weight, Witness,
};
use tracing::debug;

use crate::chain::Deposit;
use crate::cli::Action;
use crate::consts;
use crate::htlc::{Htlc, P2trHtlc, P2wshHtlc};
use crate::keys;

/// DER 署名（最大 72 バイト）+ `SIGHASH_ALL`（1 バイト）。
const ECDSA_SIGNATURE_MAX: usize = 73;

/// `SIGHASH_DEFAULT` の schnorr 署名（64 バイト）。
const SCHNORR_SIGNATURE: usize = 64;

/// leaf 1 段の taproot の control block（33 + 32 バイト）。
const CONTROL_BLOCK: usize = 65;

/// 署名済みの送金トランザクションと、その手数料。
#[derive(Debug, Clone)]
pub struct Spent {
    /// 署名済みトランザクション。
    pub tx: Transaction,
    /// 実際に支払う手数料。
    pub fee: Amount,
}

/// sat/vB の手数料率を `FeeRate`（sat/kWU の整数表現）に変換する。
///
/// 1 vB = 4 WU なので sat/kWU = sat/vB × 250。小数は最も近い整数に丸める。
/// 0 以下・NaN・無限大、および丸めると 0 sat/kWU になる極小値は受け付けない。
pub fn fee_rate_from_sat_per_vb(rate: f64) -> Result<FeeRate> {
    if !rate.is_finite() || rate <= 0.0 {
        bail!("the fee rate must be a positive finite number of sat/vB (got {rate})");
    }
    let sat_per_kwu = (rate * consts::VB_PER_KWU).round();
    if sat_per_kwu < 1.0 {
        bail!("the fee rate {rate} sat/vB is too small to be represented");
    }
    Ok(FeeRate::from_sat_per_kwu(sat_per_kwu as u64))
}

/// 入金を送金するトランザクションを組み立てて署名する。
///
/// 出力は `payout` 宛の 1 つだけで、金額は「入金額 - 手数料」。
/// claim は `nLockTime = 0` / `sequence = 0xFFFFFFFF`、refund は `nLockTime = locktime` /
/// `sequence = 0xFFFFFFFE`（CLTV を有効にしつつ RBF は無効）にする。
pub fn spend(
    secp: &Secp256k1<All>,
    htlc: &Htlc,
    action: Action,
    deposit: Deposit,
    payout: &Address,
    fee_rate: FeeRate,
) -> Result<Spent> {
    let payout_script = payout.script_pubkey();
    let weight = estimate_weight(htlc, action, &payout_script);
    let fee = fee_rate
        .fee_wu(weight)
        .context("the fee rate is too large to compute the fee")?;
    if deposit.value <= fee.to_sat() {
        bail!(
            "the deposit of {} sat cannot cover the {} sat fee ({} sat/kWU)",
            deposit.value,
            fee.to_sat(),
            fee_rate.to_sat_per_kwu()
        );
    }
    let value = Amount::from_sat(deposit.value - fee.to_sat());

    let (lock_time, sequence) = match action {
        Action::Claim => (LockTime::ZERO, Sequence::MAX),
        Action::Refund => (
            LockTime::from_height(htlc.params().locktime)
                .map_err(|error| anyhow!("the locktime is out of range: {error}"))?,
            Sequence::ENABLE_LOCKTIME_NO_RBF,
        ),
    };

    let mut tx = Transaction {
        version: Version::TWO,
        lock_time,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: deposit.txid,
                vout: deposit.vout,
            },
            script_sig: ScriptBuf::new(),
            sequence,
            witness: Witness::default(),
        }],
        output: vec![TxOut {
            value,
            script_pubkey: payout_script,
        }],
    };

    let prevout = TxOut {
        value: Amount::from_sat(deposit.value),
        script_pubkey: htlc.script_pubkey(),
    };
    match htlc {
        Htlc::P2wsh(inner) => sign_p2wsh(secp, &mut tx, inner, action, prevout)?,
        Htlc::P2tr(inner) => sign_p2tr(secp, &mut tx, inner, action, prevout)?,
    }

    debug!(
        txid = %tx.compute_txid(),
        fee = fee.to_sat(),
        estimated_vsize = estimate_vsize(htlc, action, &tx.output[0].script_pubkey),
        "signed the spend transaction"
    );

    Ok(Spent { tx, fee })
}

/// 署名済みトランザクションの内容を `debug!` で出力する（既定 INFO では出ない）。
pub fn log_tx(tx: &Transaction) {
    debug!(
        txid = %tx.compute_txid(),
        vsize = tx.vsize(),
        weight = tx.weight().to_wu(),
        lock_time = %tx.lock_time,
        raw = %serialize_hex(tx),
        "spend transaction"
    );
}

/// 署名済みトランザクションの重量を、署名を最大長として見積もる。
///
/// 実際の signature はこれより短くなるため、見積もりは常に実際の重量以上になる。
pub fn estimate_weight(htlc: &Htlc, action: Action, payout_script: &Script) -> Weight {
    // version(4) + input 数(1) + outpoint(36) + scriptSig 長(1) + sequence(4)
    // + output 数(1) + value(8) + scriptPubKey 長(1) + scriptPubKey + locktime(4)
    let base = 4 + 1 + (36 + 1 + 4) + 1 + (8 + 1 + payout_script.len()) + 4;

    let witness = match (htlc, action) {
        (Htlc::P2wsh(htlc), Action::Claim) => witness_size(&[
            ECDSA_SIGNATURE_MAX,
            consts::PREIMAGE_LEN,
            1,
            htlc.witness_script.len(),
        ]),
        (Htlc::P2wsh(htlc), Action::Refund) => {
            witness_size(&[ECDSA_SIGNATURE_MAX, 0, htlc.witness_script.len()])
        }
        (Htlc::P2tr(htlc), Action::Claim) => witness_size(&[
            SCHNORR_SIGNATURE,
            consts::PREIMAGE_LEN,
            htlc.claim_leaf.len(),
            CONTROL_BLOCK,
        ]),
        (Htlc::P2tr(htlc), Action::Refund) => {
            witness_size(&[SCHNORR_SIGNATURE, htlc.refund_leaf.len(), CONTROL_BLOCK])
        }
    };

    // segwit の marker + flag は 2 WU。base は 4 WU/バイト、witness は 1 WU/バイト。
    Weight::from_wu(base as u64 * 4 + 2 + witness as u64)
}

/// 見積もった重量から vsize（切り上げ）を返す。
pub fn estimate_vsize(htlc: &Htlc, action: Action, payout_script: &Script) -> u64 {
    estimate_weight(htlc, action, payout_script)
        .to_wu()
        .div_ceil(4)
}

/// witness のシリアライズ後のサイズ（要素数 + 各要素の長さ前置 + データ）。
///
/// 署名・スクリプトは 252 バイト未満なので、長さ前置は 1 バイトとして数える。
fn witness_size(items: &[usize]) -> usize {
    1 + items.iter().map(|len| 1 + len).sum::<usize>()
}

/// P2WSH の witness を組んで署名する（BIP143）。
fn sign_p2wsh(
    secp: &Secp256k1<All>,
    tx: &mut Transaction,
    htlc: &P2wshHtlc,
    action: Action,
    prevout: TxOut,
) -> Result<()> {
    let keys = keys::htlc_keys(secp)?;
    let keypair = match action {
        Action::Claim => keys.claim,
        Action::Refund => keys.refund,
    };

    let sighash = SighashCache::new(&*tx)
        .p2wsh_signature_hash(
            0,
            &htlc.witness_script,
            prevout.value,
            EcdsaSighashType::All,
        )
        .map_err(|error| anyhow!("failed to compute the BIP143 sighash: {error}"))?;
    let signature = secp.sign_ecdsa(
        &Message::from_digest(sighash.to_byte_array()),
        &keypair.secret_key(),
    );
    let mut signature = signature.serialize_der().to_vec();
    signature.push(EcdsaSighashType::All.to_u32() as u8);

    let mut witness = Witness::new();
    witness.push(signature.as_slice());
    match action {
        Action::Claim => {
            // OP_IF を真にして claim 経路へ進む（preimage は OP_SIZE で長さを検証）。
            witness.push(htlc.params.preimage);
            witness.push([1u8]);
        }
        Action::Refund => {
            // OP_IF を偽にして OP_ELSE 側（CLTV）へ進む。
            witness.push(&[] as &[u8]);
        }
    }
    witness.push(htlc.witness_script.as_bytes());

    tx.input[0].witness = witness;
    Ok(())
}

/// P2TR の witness を組んで署名する。
///
/// script path の署名対象は BIP341 の共通部分に **BIP342（tapscript）の拡張**
/// （`tapleaf_hash` / `key_version` / `codesep_pos`）を加えたメッセージで、
/// sighash type は `SIGHASH_DEFAULT`（署名は 64 バイト）にする。
fn sign_p2tr(
    secp: &Secp256k1<All>,
    tx: &mut Transaction,
    htlc: &P2trHtlc,
    action: Action,
    prevout: TxOut,
) -> Result<()> {
    let keys = keys::htlc_keys(secp)?;
    let keypair = match action {
        Action::Claim => keys.claim,
        Action::Refund => keys.refund,
    };
    let leaf = match action {
        Action::Claim => &htlc.claim_leaf,
        Action::Refund => &htlc.refund_leaf,
    };

    let leaf_hash = TapLeafHash::from_script(leaf, LeafVersion::TapScript);
    let prevouts = [prevout];
    let sighash = SighashCache::new(&*tx)
        .taproot_signature_hash(
            0,
            &Prevouts::All(&prevouts),
            None,
            // rust-bitcoin の第 2 要素は `codesep_pos`（BIP342 の signature message extension）。
            // スクリプトに `OP_CODESEPARATOR` / `OP_SUCCESS` が無いので `0xFFFFFFFF` を渡す
            // （0 を渡すと sighash が変わり署名が無効になる。regtest で実測）。
            Some((leaf_hash, u32::MAX)),
            TapSighashType::Default,
        )
        .map_err(|error| anyhow!("failed to compute the BIP341/342 sighash: {error}"))?;
    let signature =
        secp.sign_schnorr_no_aux_rand(&Message::from_digest(sighash.to_byte_array()), &keypair);
    let control_block = htlc.control_block(leaf)?;

    let mut witness = Witness::new();
    witness.push(signature.serialize());
    if action == Action::Claim {
        witness.push(htlc.params.preimage);
    }
    witness.push(leaf.as_bytes());
    witness.push(control_block.serialize());

    tx.input[0].witness = witness;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::ScriptKind;
    use crate::htlc::HtlcParams;
    use crate::wallet;
    use bitcoin::Txid;

    /// 単体テスト用の locktime（HTLC の CLTV）。
    const LOCKTIME: u32 = 117;
    /// 入金額（sat）。手数料を引いても十分な額。
    const DEPOSIT_VALUE: u64 = 100_000;

    fn secp() -> Secp256k1<All> {
        Secp256k1::new()
    }

    fn htlc(kind: ScriptKind) -> Htlc {
        let secp = secp();
        let params = HtlcParams::from_test_keys(&secp, LOCKTIME).expect("params");
        Htlc::build(kind, &secp, params).expect("htlc")
    }

    fn deposit() -> Deposit {
        Deposit {
            txid: Txid::from_byte_array([0x44; 32]),
            vout: 0,
            value: DEPOSIT_VALUE,
            height: 102,
        }
    }

    fn payout() -> Address {
        let mut wallet = wallet::create().expect("wallet");
        wallet::next_payout_address(&mut wallet)
    }

    fn signed(kind: ScriptKind, action: Action) -> Spent {
        let fee_rate = fee_rate_from_sat_per_vb(1.0).expect("fee rate");
        spend(&secp(), &htlc(kind), action, deposit(), &payout(), fee_rate).expect("spent")
    }

    #[test]
    fn fee_rate_conversion_matches_the_design() {
        assert_eq!(
            fee_rate_from_sat_per_vb(1.0).expect("1.0").to_sat_per_kwu(),
            250
        );
        assert_eq!(
            fee_rate_from_sat_per_vb(0.5).expect("0.5").to_sat_per_kwu(),
            125
        );
        assert_eq!(
            fee_rate_from_sat_per_vb(2.5).expect("2.5").to_sat_per_kwu(),
            625
        );
    }

    #[test]
    fn rejects_invalid_fee_rates() {
        for rate in [0.0, -0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.001] {
            assert!(
                fee_rate_from_sat_per_vb(rate).is_err(),
                "accepted an invalid fee rate: {rate}"
            );
        }
    }

    #[test]
    fn estimate_covers_the_signed_transaction() {
        for kind in [ScriptKind::P2wsh, ScriptKind::P2tr] {
            for action in [Action::Claim, Action::Refund] {
                let htlc = htlc(kind);
                let spent = signed(kind, action);
                let payout_script = &spent.tx.output[0].script_pubkey;

                assert!(
                    estimate_weight(&htlc, action, payout_script) >= spent.tx.weight(),
                    "estimate_weight {} is below the actual weight {} for {kind:?} {action:?}",
                    estimate_weight(&htlc, action, payout_script).to_wu(),
                    spent.tx.weight().to_wu()
                );
                assert!(
                    estimate_vsize(&htlc, action, payout_script) >= spent.tx.vsize() as u64,
                    "estimate_vsize is below the actual vsize for {kind:?} {action:?}"
                );
            }
        }
    }

    #[test]
    fn signing_is_deterministic() {
        for kind in [ScriptKind::P2wsh, ScriptKind::P2tr] {
            for action in [Action::Claim, Action::Refund] {
                let first = signed(kind, action);
                let second = signed(kind, action);
                assert_eq!(
                    first.tx.compute_txid(),
                    second.tx.compute_txid(),
                    "signing is not deterministic for {kind:?} {action:?}"
                );
                assert_eq!(first.tx, second.tx);
            }
        }
    }

    #[test]
    fn fee_is_paid_from_the_deposit() {
        let spent = signed(ScriptKind::P2wsh, Action::Claim);
        assert_eq!(
            spent.tx.output[0].value.to_sat() + spent.fee.to_sat(),
            DEPOSIT_VALUE
        );
        assert_eq!(spent.tx.output.len(), 1);
        assert_eq!(spent.tx.input.len(), 1);
        assert_eq!(spent.tx.input[0].previous_output.txid, deposit().txid);
        assert_eq!(spent.tx.input[0].previous_output.vout, deposit().vout);
        assert!(spent.tx.input[0].script_sig.is_empty());
    }

    #[test]
    fn fee_is_not_below_the_requested_rate() {
        let fee_rate = fee_rate_from_sat_per_vb(0.5).expect("fee rate");
        let spent = spend(
            &secp(),
            &htlc(ScriptKind::P2tr),
            Action::Claim,
            deposit(),
            &payout(),
            fee_rate,
        )
        .expect("spent");

        // 手数料は見積もり重量に対して切り上げているので、実重量でも要求レート以上になる。
        let required = fee_rate.to_sat_per_kwu() * spent.tx.weight().to_wu();
        assert!(spent.fee.to_sat() * 1000 >= required);
    }

    #[test]
    fn claim_does_not_enable_locktime() {
        for kind in [ScriptKind::P2wsh, ScriptKind::P2tr] {
            let spent = signed(kind, Action::Claim);
            assert_eq!(spent.tx.lock_time, LockTime::ZERO);
            assert_eq!(spent.tx.input[0].sequence, Sequence::MAX);
        }
    }

    #[test]
    fn refund_sets_locktime_and_sequence() {
        for kind in [ScriptKind::P2wsh, ScriptKind::P2tr] {
            let spent = signed(kind, Action::Refund);
            assert_eq!(
                spent.tx.lock_time,
                LockTime::from_height(LOCKTIME).expect("locktime")
            );
            assert_eq!(spent.tx.input[0].sequence, Sequence::ENABLE_LOCKTIME_NO_RBF);
            assert_eq!(spent.tx.input[0].sequence.0, 0xFFFF_FFFE);
        }
    }

    #[test]
    fn p2wsh_claim_witness_layout() {
        let htlc = htlc(ScriptKind::P2wsh);
        let Htlc::P2wsh(inner) = &htlc else {
            panic!("expected p2wsh");
        };
        let spent = signed(ScriptKind::P2wsh, Action::Claim);
        let witness = &spent.tx.input[0].witness;

        assert_eq!(witness.len(), 4);
        let signature = witness.nth(0).expect("signature");
        assert!(signature.len() >= 71 && signature.len() <= ECDSA_SIGNATURE_MAX);
        assert_eq!(
            signature.last().copied(),
            Some(EcdsaSighashType::All.to_u32() as u8)
        );
        assert_eq!(witness.nth(1).expect("preimage"), &inner.params.preimage);
        assert_eq!(witness.nth(2).expect("branch"), &[1u8]);
        assert_eq!(
            witness.nth(3).expect("witness script"),
            inner.witness_script.as_bytes()
        );
    }

    #[test]
    fn p2wsh_refund_witness_layout_takes_the_else_branch() {
        let htlc = htlc(ScriptKind::P2wsh);
        let Htlc::P2wsh(inner) = &htlc else {
            panic!("expected p2wsh");
        };
        let spent = signed(ScriptKind::P2wsh, Action::Refund);
        let witness = &spent.tx.input[0].witness;

        assert_eq!(witness.len(), 3);
        assert!(witness.nth(0).expect("signature").len() >= 71);
        assert!(
            witness.nth(1).expect("branch").is_empty(),
            "OP_IF must be false for the refund path"
        );
        assert_eq!(
            witness.nth(2).expect("witness script"),
            inner.witness_script.as_bytes()
        );
    }

    #[test]
    fn p2tr_claim_witness_layout() {
        let htlc = htlc(ScriptKind::P2tr);
        let Htlc::P2tr(inner) = &htlc else {
            panic!("expected p2tr");
        };
        let spent = signed(ScriptKind::P2tr, Action::Claim);
        let witness = &spent.tx.input[0].witness;

        assert_eq!(witness.len(), 4);
        assert_eq!(
            witness.nth(0).expect("signature").len(),
            SCHNORR_SIGNATURE,
            "SIGHASH_DEFAULT signatures are 64 bytes"
        );
        assert_eq!(witness.nth(1).expect("preimage"), &inner.params.preimage);
        assert_eq!(witness.nth(2).expect("leaf"), inner.claim_leaf.as_bytes());
        assert_eq!(
            witness.nth(3).expect("control block"),
            inner
                .control_block(&inner.claim_leaf)
                .expect("control block")
                .serialize()
        );
    }

    #[test]
    fn p2tr_refund_witness_layout() {
        let htlc = htlc(ScriptKind::P2tr);
        let Htlc::P2tr(inner) = &htlc else {
            panic!("expected p2tr");
        };
        let spent = signed(ScriptKind::P2tr, Action::Refund);
        let witness = &spent.tx.input[0].witness;

        assert_eq!(witness.len(), 3);
        assert_eq!(witness.nth(0).expect("signature").len(), SCHNORR_SIGNATURE);
        assert_eq!(witness.nth(1).expect("leaf"), inner.refund_leaf.as_bytes());
        let control_block = witness.nth(2).expect("control block");
        assert_eq!(control_block.len(), CONTROL_BLOCK);
        assert_eq!(
            control_block,
            inner
                .control_block(&inner.refund_leaf)
                .expect("control block")
                .serialize()
        );
    }

    #[test]
    fn rejects_a_deposit_that_cannot_cover_the_fee() {
        let mut deposit = deposit();
        deposit.value = 10;
        let fee_rate = fee_rate_from_sat_per_vb(1.0).expect("fee rate");
        let error = spend(
            &secp(),
            &htlc(ScriptKind::P2wsh),
            Action::Claim,
            deposit,
            &payout(),
            fee_rate,
        )
        .expect_err("a tiny deposit must be rejected");
        assert!(
            error.to_string().contains("cannot cover"),
            "unexpected error: {error}"
        );
    }
}

//! アプリケーションのオーケストレーション（状態遷移と監視）。

use std::thread::sleep;

use anyhow::{Result, anyhow, bail};
use bdk_wallet::{Balance, Wallet};
use bitcoin::Txid;
use bitcoin::secp256k1::Secp256k1;
use tracing::{debug, info, warn};

use crate::chain::{self, Deposit, ElectrumClient};
use crate::cli::{Action, Cli};
use crate::consts;
use crate::htlc::{self, Htlc};
use crate::spend;
use crate::wallet;

/// エントリポイントから呼ばれる本体。
///
/// HTLC を構築してアドレスを表示し、入金を監視したうえで claim / refund の
/// トランザクションを組み立て・署名して broadcast する。
pub fn run(cli: Cli) -> Result<()> {
    let kind = cli.command.kind();
    let action = cli.command.action();

    info!(
        kind = kind.as_str(),
        action = action.as_str(),
        electrum_url = %cli.electrum_url,
        fee_rate = cli.fee_rate,
        "starting"
    );

    // 手数料率は待ち時間の前に検証しておく（不正値ならすぐエラー終了する）。
    let fee_rate = spend::fee_rate_from_sat_per_vb(cli.fee_rate)?;

    let secp = Secp256k1::new();

    let mut wallet = wallet::create()?;
    let payout_address = wallet::next_payout_address(&mut wallet);

    let client = chain::connect(&cli.electrum_url)?;
    let tip = chain::tip_height(&client)?;
    let locktime = tip + consts::CLTV_DELTA;
    let deadline = tip + consts::MONITOR_DELTA;

    // HTLC の鍵は固定テストシードから導出する（公開鍵のみを使う）。
    let params = htlc::HtlcParams::from_test_keys(&secp, locktime)?;
    let htlc = Htlc::build(kind, &secp, params)?;
    debug!(
        address = %htlc.address(),
        script_pubkey = %htlc.script_pubkey(),
        preimage_hash = %htlc.params().preimage_hash(),
        tip,
        locktime,
        deadline,
        "built the HTLC"
    );
    if let Htlc::P2tr(htlc) = &htlc {
        debug!(
            output_key = %htlc.output_key(),
            claim_control_block_size = htlc.control_block(&htlc.claim_leaf)?.size(),
            refund_control_block_size = htlc.control_block(&htlc.refund_leaf)?.size(),
            "taproot spend info"
        );
    }

    println!("type: {}", kind.as_str());
    println!("htlc address: {}", htlc.address());
    match &htlc {
        Htlc::P2wsh(htlc) => println!("witness script: {}", htlc.witness_script.to_hex_string()),
        Htlc::P2tr(htlc) => {
            println!(
                "internal key: {} (NUMS: key path 無効)",
                htlc::NUMS_INTERNAL_KEY
            );
            println!("leaf A (claim): {}", htlc.claim_leaf.to_hex_string());
            println!("leaf B (refund): {}", htlc.refund_leaf.to_hex_string());
        }
    }
    println!(
        "locktime: {locktime} (tip {tip} + {}), deadline: {deadline} (tip {tip} + {})",
        consts::CLTV_DELTA,
        consts::MONITOR_DELTA
    );
    println!("payout address: {payout_address}");

    let deposit = monitor(&client, &htlc, action, locktime, deadline)?;
    info!(
        txid = %deposit.txid,
        vout = deposit.vout,
        value = deposit.value,
        height = deposit.height,
        "the deposit can be spent"
    );

    let spent = spend::spend(&secp, &htlc, action, deposit, &payout_address, fee_rate)?;
    spend::log_tx(&spent.tx);
    let txid = chain::broadcast(&client, &spent.tx)?;
    println!("spend txid: {txid}");
    info!(
        txid = %txid,
        fee = spent.fee.to_sat(),
        vsize = spent.tx.vsize(),
        "broadcast the spend transaction"
    );

    // F7: 送金先（内蔵ウォレット）への着金を full scan で確認する。
    let balance = wait_for_payout(&mut wallet, &client, txid)?;
    println!(
        "wallet balance: {} sat (confirmed {}, pending {})",
        balance.total().to_sat(),
        balance.confirmed.to_sat(),
        (balance.trusted_pending + balance.untrusted_pending).to_sat()
    );

    Ok(())
}

/// 送金先への着金を内蔵ウォレットの full scan で確認する。
///
/// Electrum サーバが mempool のトランザクションを索引するまで少し時間がかかるため、
/// `POLL_INTERVAL` 間隔で最大 `PAYOUT_SCAN_ATTEMPTS` 回まで再試行する。
/// 未承認でも `balance()` の pending に反映されるので、マイニングは待たない。
fn wait_for_payout(wallet: &mut Wallet, client: &ElectrumClient, txid: Txid) -> Result<Balance> {
    for attempt in 1..=consts::PAYOUT_SCAN_ATTEMPTS {
        let balance = wallet::full_scan(wallet, client)?;
        if wallet::knows_tx(wallet, txid) {
            info!(
                attempt,
                txid = %txid,
                balance = %balance,
                "the payout is visible to the internal wallet"
            );
            return Ok(balance);
        }
        debug!(
            attempt,
            txid = %txid,
            "the internal wallet does not know the spend transaction yet"
        );
        if attempt < consts::PAYOUT_SCAN_ATTEMPTS {
            sleep(consts::POLL_INTERVAL);
        }
    }

    bail!(
        "the payout transaction {txid} did not show up in the internal wallet after {} full scans",
        consts::PAYOUT_SCAN_ATTEMPTS
    )
}

/// 監視ループの判定結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// 入金がまだ無い（または未承認）。
    WaitingForDeposit,
    /// 入金は確定したが CLTV が満たされていない（refund のみ）。
    WaitingForLocktime,
    /// 送金してよい。
    Ready,
    /// `deadline` に達した。監視を打ち切ってエラー終了する。
    TimedOut,
}

/// 現在の tip と入金状況から次の行動を決める。
///
/// 優先順位は「確定済みの入金」→「deadline 超過」→「入金待ち」。
/// 入金が確認できていれば deadline を過ぎていても送金できるため、入金を先に見る。
pub fn decide(
    action: Action,
    tip: u32,
    locktime: u32,
    deadline: u32,
    deposit: Option<Deposit>,
) -> Decision {
    match deposit {
        Some(deposit) if deposit.is_confirmed(tip) => {
            if action == Action::Refund && tip < locktime {
                Decision::WaitingForLocktime
            } else {
                Decision::Ready
            }
        }
        _ if tip >= deadline => Decision::TimedOut,
        _ => Decision::WaitingForDeposit,
    }
}

/// 送金可能な入金が現れるまで監視する。
///
/// - 入金を初めて見つけた時点（mempool / 承認済み）で `deposit:` 行を stdout に出す
/// - refund で CLTV 待ちの間は、tip が変わるたびに `waiting for locktime:` 行を出す
/// - `deadline` に達したらエラーを返す（呼び出し側で exit code 1 になる）
fn monitor(
    client: &ElectrumClient,
    htlc: &Htlc,
    action: Action,
    locktime: u32,
    deadline: u32,
) -> Result<Deposit> {
    let script_pubkey = htlc.script_pubkey();
    info!(
        address = %htlc.address(),
        locktime,
        deadline,
        poll_interval = ?consts::POLL_INTERVAL,
        "watching the HTLC address for a deposit"
    );

    let mut reported_deposit: Option<Deposit> = None;
    let mut reported_wait_tip: Option<u32> = None;

    loop {
        let tip = chain::tip_height(client)?;
        // 複数入金がある場合は金額が最大のものを対象にする。
        let deposit = chain::list_deposits(client, script_pubkey.as_script())?
            .into_iter()
            .max_by_key(|deposit| deposit.value);

        if let Some(deposit) = deposit
            && reported_deposit != Some(deposit)
        {
            println!(
                "deposit: txid={}, vout={}, value={} sat, height={}",
                deposit.txid, deposit.vout, deposit.value, deposit.height
            );
            if deposit.value < consts::MIN_DEPOSIT_SAT {
                warn!(
                    value = deposit.value,
                    minimum = consts::MIN_DEPOSIT_SAT,
                    "the deposit may be too small to pay the fee"
                );
            }
            reported_deposit = Some(deposit);
        }

        match decide(action, tip, locktime, deadline, deposit) {
            Decision::Ready => {
                let deposit =
                    deposit.ok_or_else(|| anyhow!("internal error: ready without a deposit"))?;
                info!(
                    txid = %deposit.txid,
                    vout = deposit.vout,
                    tip,
                    "the deposit can be spent now"
                );
                return Ok(deposit);
            }
            Decision::TimedOut => bail!("monitoring timed out at height {deadline}"),
            Decision::WaitingForLocktime => {
                if reported_wait_tip != Some(tip) {
                    println!("waiting for locktime: {locktime} (tip={tip})");
                    reported_wait_tip = Some(tip);
                }
            }
            Decision::WaitingForDeposit => debug!(tip, "no spendable deposit yet"),
        }

        sleep(consts::POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitcoin::hashes::Hash;

    const LOCKTIME: u32 = 117;
    const DEADLINE: u32 = 133;

    fn deposit(height: u32) -> Deposit {
        Deposit {
            txid: bitcoin::Txid::from_byte_array([0x22; 32]),
            vout: 1,
            value: 100_000,
            height,
        }
    }

    #[test]
    fn claim_keeps_waiting_before_the_deadline() {
        assert_eq!(
            decide(Action::Claim, 132, LOCKTIME, DEADLINE, None),
            Decision::WaitingForDeposit
        );
    }

    #[test]
    fn claim_times_out_at_the_deadline() {
        assert_eq!(
            decide(Action::Claim, DEADLINE, LOCKTIME, DEADLINE, None),
            Decision::TimedOut
        );
        assert_eq!(
            decide(Action::Claim, DEADLINE + 5, LOCKTIME, DEADLINE, None),
            Decision::TimedOut
        );
    }

    #[test]
    fn claim_waits_for_an_unconfirmed_deposit() {
        assert_eq!(
            decide(Action::Claim, 102, LOCKTIME, DEADLINE, Some(deposit(0))),
            Decision::WaitingForDeposit
        );
    }

    #[test]
    fn claim_is_ready_once_the_deposit_is_confirmed() {
        assert_eq!(
            decide(Action::Claim, 102, LOCKTIME, DEADLINE, Some(deposit(102))),
            Decision::Ready
        );
    }

    #[test]
    fn claim_can_spend_even_after_the_deadline() {
        assert_eq!(
            decide(
                Action::Claim,
                DEADLINE,
                LOCKTIME,
                DEADLINE,
                Some(deposit(102))
            ),
            Decision::Ready
        );
    }

    #[test]
    fn refund_waits_for_the_locktime() {
        assert_eq!(
            decide(Action::Refund, 110, LOCKTIME, DEADLINE, Some(deposit(102))),
            Decision::WaitingForLocktime
        );
        assert_eq!(
            decide(
                Action::Refund,
                LOCKTIME - 1,
                LOCKTIME,
                DEADLINE,
                Some(deposit(102))
            ),
            Decision::WaitingForLocktime
        );
    }

    #[test]
    fn refund_is_ready_at_and_after_the_locktime() {
        assert_eq!(
            decide(
                Action::Refund,
                LOCKTIME,
                LOCKTIME,
                DEADLINE,
                Some(deposit(102))
            ),
            Decision::Ready
        );
        assert_eq!(
            decide(
                Action::Refund,
                LOCKTIME + 3,
                LOCKTIME,
                DEADLINE,
                Some(deposit(102))
            ),
            Decision::Ready
        );
    }

    #[test]
    fn unconfirmed_deposit_still_times_out() {
        assert_eq!(
            decide(
                Action::Refund,
                DEADLINE,
                LOCKTIME,
                DEADLINE,
                Some(deposit(0))
            ),
            Decision::TimedOut
        );
    }
}

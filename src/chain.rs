//! Electrum バックエンドとのやり取り。

use anyhow::{Context, Result};
use bdk_electrum::BdkElectrumClient;
use bdk_electrum::electrum_client::{Client, Config, ElectrumApi};
use bitcoin::{Script, Transaction, Txid};

use crate::consts;

/// Electrum クライアント。
pub type ElectrumClient = BdkElectrumClient<Client>;

/// Electrum サーバへ接続する。
///
/// サーバが応答しない場合にハングしないよう、タイムアウトを設定する。
pub fn connect(url: &str) -> Result<ElectrumClient> {
    let config = Config::builder()
        .timeout(Some(consts::CONNECT_TIMEOUT))
        .build();
    let client = Client::from_config(url, config)
        .with_context(|| format!("failed to connect to the Electrum server ({url})"))?;
    Ok(BdkElectrumClient::new(client))
}

/// 現在のブロック高（tip）を取得する。
///
/// `blockchain.headers.subscribe` を都度呼ぶため、ポーリング用途でも最新値が返る。
pub fn tip_height(client: &ElectrumClient) -> Result<u32> {
    let notification = client
        .inner
        .block_headers_subscribe()
        .context("failed to fetch the tip height")?;
    Ok(notification.height as u32)
}

/// HTLC アドレスへの入金（`script_list_unspent` の1件）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deposit {
    /// 入金トランザクションの txid。
    pub txid: Txid,
    /// 出力番号。
    pub vout: u32,
    /// 金額（sat）。
    pub value: u64,
    /// 承認されたブロック高。mempool にある間は 0。
    pub height: u32,
}

impl Deposit {
    /// tip を基準にした承認数（mempool なら 0）。
    ///
    /// `tip` が入金の高さに届いていない場合も 0 を返す（防御的措置）。
    pub fn confirmations(self, tip: u32) -> u32 {
        if self.height == 0 || self.height > tip {
            0
        } else {
            tip - self.height + 1
        }
    }

    /// `CONFIRMATIONS_REQUIRED` 以上の承認が付いているか。
    pub fn is_confirmed(self, tip: u32) -> bool {
        self.confirmations(tip) >= consts::CONFIRMATIONS_REQUIRED
    }
}

/// スクリプト宛の未使用アウトプット（＝入金候補）を取得する。
///
/// 各要素の `height` は承認済みならブロック高、mempool なら 0。
pub fn list_deposits(client: &ElectrumClient, script: &Script) -> Result<Vec<Deposit>> {
    let unspent = client
        .inner
        .script_list_unspent(script)
        .context("failed to list the unspent outputs of the HTLC")?;
    Ok(unspent
        .into_iter()
        .map(|utxo| Deposit {
            txid: utxo.tx_hash,
            vout: utxo.tx_pos as u32,
            value: utxo.value,
            height: utxo.height as u32,
        })
        .collect())
}

/// 署名済みトランザクションを Electrum サーバ経由でブロードキャストする。
///
/// 成功するとネットワークが返した txid を返す（手元の `compute_txid()` と一致するはず）。
pub fn broadcast(client: &ElectrumClient, tx: &Transaction) -> Result<Txid> {
    client
        .transaction_broadcast(tx)
        .context("failed to broadcast the spend transaction")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bitcoin::hashes::Hash;

    fn deposit(height: u32) -> Deposit {
        Deposit {
            txid: Txid::from_byte_array([0x11; 32]),
            vout: 0,
            value: 100_000,
            height,
        }
    }

    #[test]
    fn mempool_deposit_has_no_confirmations() {
        let deposit = deposit(0);
        assert_eq!(deposit.confirmations(110), 0);
        assert!(!deposit.is_confirmed(110));
    }

    #[test]
    fn confirmations_are_counted_from_the_deposit_height() {
        let deposit = deposit(102);
        assert_eq!(deposit.confirmations(102), 1);
        assert_eq!(deposit.confirmations(110), 9);
        assert_eq!(deposit.confirmations(101), 0, "the tip is below the height");
    }

    #[test]
    fn deposits_at_the_required_depth_are_confirmed() {
        let deposit = deposit(102);
        assert!(!deposit.is_confirmed(101));
        assert!(deposit.is_confirmed(102));
    }
}

use bdk_electrum::electrum_client::{Client, ElectrumApi};
use bdk_wallet::bitcoin::{OutPoint, Script, Transaction, TxOut};

pub const ELECTRUM_URL: &str = "tcp://localhost:50001";

pub fn connect() -> Result<Client, String> {
    Client::new(ELECTRUM_URL).map_err(|error| format!("failed to connect to Electrum: {error}"))
}

pub fn tip_height(client: &Client) -> Result<u32, String> {
    let notification = client
        .block_headers_subscribe()
        .map_err(|error| format!("failed to read Electrum tip: {error}"))?;
    u32::try_from(notification.height)
        .map_err(|_| format!("invalid Electrum tip height: {}", notification.height))
}

pub fn script_confirmed(client: &Client, script: &Script) -> Result<bool, String> {
    let history = client
        .script_get_history(script)
        .map_err(|error| format!("failed to read HTLC script history: {error}"))?;
    Ok(history.iter().any(|entry| entry.height > 0))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundingUtxo {
    pub outpoint: OutPoint,
    pub previous_tx: Transaction,
    pub txout: TxOut,
}

pub fn funding_utxo(client: &Client, script: &Script) -> Result<FundingUtxo, String> {
    let history = client
        .script_get_history(script)
        .map_err(|error| format!("failed to read HTLC script history: {error}"))?;

    let mut matches = Vec::new();
    for entry in history {
        if entry.height <= 0 {
            continue;
        }
        let tx = client
            .transaction_get(&entry.tx_hash)
            .map_err(|error| format!("failed to fetch HTLC funding transaction: {error}"))?;
        for (vout, txout) in tx.output.iter().enumerate() {
            if txout.script_pubkey == *script {
                matches.push(FundingUtxo {
                    outpoint: OutPoint {
                        txid: tx.compute_txid(),
                        vout: u32::try_from(vout)
                            .map_err(|_| "HTLC output index overflow".to_string())?,
                    },
                    previous_tx: tx.clone(),
                    txout: txout.clone(),
                });
            }
        }
    }

    select_funding_utxo(&matches)
}

fn select_funding_utxo(matches: &[FundingUtxo]) -> Result<FundingUtxo, String> {
    match matches {
        [funding] => Ok(funding.clone()),
        [] => Err("HTLC funding UTXO was not found".to_string()),
        _ => Err("multiple HTLC funding UTXOs were found".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bdk_wallet::bitcoin::{Amount, ScriptBuf, Transaction, absolute::LockTime};

    fn funding(vout: u32) -> FundingUtxo {
        let previous_tx = Transaction {
            version: bdk_wallet::bitcoin::transaction::Version::TWO,
            lock_time: LockTime::ZERO,
            input: Vec::new(),
            output: vec![TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: ScriptBuf::new(),
            }],
        };
        FundingUtxo {
            outpoint: OutPoint {
                txid: previous_tx.compute_txid(),
                vout,
            },
            previous_tx,
            txout: TxOut {
                value: Amount::from_sat(100_000),
                script_pubkey: ScriptBuf::new(),
            },
        }
    }

    #[test]
    fn rejects_missing_funding_utxo() {
        assert_eq!(
            select_funding_utxo(&[]).unwrap_err(),
            "HTLC funding UTXO was not found"
        );
    }

    #[test]
    fn rejects_multiple_funding_utxos() {
        let matches = vec![funding(0), funding(1)];

        assert_eq!(
            select_funding_utxo(&matches).unwrap_err(),
            "multiple HTLC funding UTXOs were found"
        );
    }

    #[test]
    fn accepts_single_funding_utxo() {
        let matches = vec![funding(0)];

        assert_eq!(select_funding_utxo(&matches).unwrap().outpoint.vout, 0);
    }
}

//! Electrum バックエンドとのやり取り。

use anyhow::{Context, Result};
use bdk_electrum::BdkElectrumClient;
use bdk_electrum::electrum_client::{Client, Config, ElectrumApi};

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

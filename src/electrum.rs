use bdk_electrum::electrum_client::{Client, ElectrumApi};
use bdk_wallet::bitcoin::Script;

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

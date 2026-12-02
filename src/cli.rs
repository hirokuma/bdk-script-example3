use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// P2WSH HTLC operations
    P2wsh {
        #[command(subcommand)]
        action: HtlcAction,
    },
    /// P2TR HTLC operations
    P2tr {
        #[command(subcommand)]
        action: HtlcAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum HtlcAction {
    /// Claim the HTLC funds using preimage
    Claim,
    /// Refund the HTLC funds after timelock
    Refund,
}

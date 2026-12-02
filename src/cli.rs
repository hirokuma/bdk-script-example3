use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "bdk-script-example3")]
#[command(about = "BDK HTLC script example (p2wsh / p2tr)", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// P2WSH HTLC commands
    P2wsh {
        #[command(subcommand)]
        action: HtlcAction,
    },
    /// P2TR HTLC commands
    P2tr {
        #[command(subcommand)]
        action: HtlcAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum HtlcAction {
    /// Claim the HTLC funds
    Claim,
    /// Refund the HTLC funds
    Refund,
}

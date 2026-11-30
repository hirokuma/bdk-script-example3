use clap::{Parser, Subcommand};

/// Command-line arguments for the HTLC example.
#[derive(Debug, Parser)]
#[command(name = "bdk-script-example3")]
#[command(about = "Create and exercise P2TR/P2WSH HTLC transactions on regtest")]
pub struct Cli {
    #[command(subcommand)]
    pub address_type: AddressType,
}

/// HTLC address type and its action.
#[derive(Debug, Subcommand)]
pub enum AddressType {
    /// Build and monitor a P2WSH HTLC.
    P2wsh {
        #[command(subcommand)]
        action: Action,
    },
    /// Build and monitor a P2TR HTLC.
    P2tr {
        #[command(subcommand)]
        action: Action,
    },
}

impl AddressType {
    /// Returns the address type name.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::P2wsh { .. } => "p2wsh",
            Self::P2tr { .. } => "p2tr",
        }
    }
}

/// HTLC transaction action.
#[derive(Debug, Subcommand, Clone, Copy)]
pub enum Action {
    /// Claim the HTLC with the preimage.
    Claim,
    /// Refund the HTLC after the CLTV lock height.
    Refund,
}

impl Action {
    /// Returns the action name.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Claim => "claim",
            Self::Refund => "refund",
        }
    }
}

/// Parsed CLI arguments containing the HTLC address type and action.
#[derive(Debug)]
pub struct Args {
    pub address_type: AddressType,
    pub action: Action,
}

/// Parses process arguments and dispatches the Clap subcommands.
pub fn parse() -> Args {
    let cli = Cli::parse();
    match cli.address_type {
        AddressType::P2wsh { action } => Args {
            address_type: AddressType::P2wsh { action },
            action,
        },
        AddressType::P2tr { action } => Args {
            address_type: AddressType::P2tr { action },
            action,
        },
    }
}

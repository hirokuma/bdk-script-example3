//! コマンドライン引数の定義。

use clap::{Parser, Subcommand};

use crate::consts;

/// HTLC のスクリプト方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptKind {
    /// P2WSH（witness script）
    P2wsh,
    /// P2TR（tapscript、key path は無効）
    P2tr,
}

impl ScriptKind {
    /// 表示用の名前。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::P2wsh => "p2wsh",
            Self::P2tr => "p2tr",
        }
    }
}

/// claim / refund のどちらを行うか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum Action {
    /// preimage を開示して受け取る
    #[command(name = "claim")]
    Claim,
    /// CLTV 満了後に送金者が取り戻す
    #[command(name = "refund")]
    Refund,
}

impl Action {
    /// 表示用の名前。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claim => "claim",
            Self::Refund => "refund",
        }
    }
}

/// トップレベルのサブコマンド。
#[derive(Debug, Subcommand)]
pub enum Command {
    /// P2WSH の HTLC を扱う
    #[command(name = "p2wsh")]
    P2wsh {
        /// claim または refund
        #[command(subcommand)]
        action: Action,
    },
    /// P2TR（tapscript）の HTLC を扱う
    #[command(name = "p2tr")]
    P2tr {
        /// claim または refund
        #[command(subcommand)]
        action: Action,
    },
}

impl Command {
    /// スクリプト方式を返す。
    pub fn kind(&self) -> ScriptKind {
        match self {
            Self::P2wsh { .. } => ScriptKind::P2wsh,
            Self::P2tr { .. } => ScriptKind::P2tr,
        }
    }

    /// claim / refund を返す。
    pub fn action(&self) -> Action {
        match self {
            Self::P2wsh { action } | Self::P2tr { action } => *action,
        }
    }
}

/// CLI 全体の引数。
#[derive(Debug, Parser)]
#[command(
    name = "bdk-script-example3",
    version,
    about = "P2WSH / P2TR の HTLC を regtest で claim / refund する学習用 CLI"
)]
pub struct Cli {
    /// サブコマンド（p2wsh / p2tr と claim / refund）
    #[command(subcommand)]
    pub command: Command,

    /// Electrum サーバの URL
    #[arg(
        long,
        global = true,
        default_value = consts::ELECTRUM_URL,
        value_name = "URL"
    )]
    pub electrum_url: String,

    /// 手数料率（sat/vB、小数可）
    #[arg(
        long,
        global = true,
        default_value_t = consts::FEE_RATE_SAT_PER_VB,
        value_name = "SAT_PER_VB"
    )]
    pub fee_rate: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_subcommands() {
        let cli = Cli::try_parse_from(["bdk-script-example3", "p2tr", "refund"]).expect("parse");
        assert_eq!(cli.command.kind(), ScriptKind::P2tr);
        assert_eq!(cli.command.action(), Action::Refund);
        assert_eq!(cli.electrum_url, consts::ELECTRUM_URL);
        assert_eq!(cli.fee_rate, consts::FEE_RATE_SAT_PER_VB);
    }

    #[test]
    fn accepts_fractional_fee_rate() {
        let cli =
            Cli::try_parse_from(["bdk-script-example3", "p2wsh", "claim", "--fee-rate", "0.5"])
                .expect("parse");
        assert!((cli.fee_rate - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn rejects_unknown_action() {
        assert!(Cli::try_parse_from(["bdk-script-example3", "p2wsh", "bogus"]).is_err());
    }
}

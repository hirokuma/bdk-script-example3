mod cli;
mod htlc;

use clap::Parser;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    let args = cli::Cli::parse();
    tracing::info!(?args, "parsed cli arguments");

    match args.command {
        cli::Commands::P2wsh { action } => {
            let is_claim = matches!(action, cli::HtlcAction::Claim);
            htlc::run_htlc(true, is_claim)?;
        }
        cli::Commands::P2tr { action } => {
            let is_claim = matches!(action, cli::HtlcAction::Claim);
            htlc::run_htlc(false, is_claim)?;
        }
    }

    Ok(())
}

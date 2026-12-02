mod cli;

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
            println!("P2WSH action: {:?}", action);
        }
        cli::Commands::P2tr { action } => {
            println!("P2TR action: {:?}", action);
        }
    }

    Ok(())
}

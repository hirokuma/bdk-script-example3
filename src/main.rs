mod cli;

use anyhow::Result;
use clap::Parser;
use tracing_subscriber::fmt;

fn main() -> Result<()> {
    fmt::init();
    let _cli = cli::Cli::parse();
    Ok(())
}

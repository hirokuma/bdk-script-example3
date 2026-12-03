mod cli;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .try_init()
        .map_err(|error| anyhow::anyhow!(error.to_string()))?;

    match cli::parse(std::env::args()) {
        Ok(Some(command)) => {
            tracing::info!(
                script_type = ?command.script_type,
                action = ?command.action,
                "walkthrough mode"
            );
            println!("skeleton: {:?} {:?}", command.script_type, command.action);
        }
        Ok(None) => print!("{}", cli::HELP),
        Err(message) => {
            eprintln!("error: {message}");
            std::process::exit(2);
        }
    }

    Ok(())
}

mod cli;

fn main() {
    match cli::parse(std::env::args()) {
        Ok(Some(command)) => {
            println!("skeleton: {:?} {:?}", command.script_type, command.action);
        }
        Ok(None) => print!("{}", cli::HELP),
        Err(message) => {
            eprintln!("error: {message}");
            std::process::exit(2);
        }
    }
}

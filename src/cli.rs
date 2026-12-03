pub const HELP: &str = r"bdk-script-example3 - Bitcoin HTLC regtest sample

Usage:
  bdk-script-example3 p2wsh claim
  bdk-script-example3 p2wsh refund
  bdk-script-example3 p2tr claim
  bdk-script-example3 p2tr refund

Options:
  -h, --help  Print help
";

#[derive(Debug, PartialEq, Eq)]
pub enum ScriptType {
    P2wsh,
    P2tr,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Claim,
    Refund,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Command {
    pub script_type: ScriptType,
    pub action: Action,
}

pub fn parse(args: impl Iterator<Item = String>) -> Result<Option<Command>, String> {
    let args: Vec<String> = args.collect();

    if args.len() == 1 {
        return Ok(None);
    }

    if args.len() == 2 && matches!(args[1].as_str(), "-h" | "--help") {
        return Ok(None);
    }

    if args.len() != 3 {
        return Err("usage: bdk-script-example3 <p2wsh|p2tr> <claim|refund>".to_string());
    }

    let script_type = match args[1].as_str() {
        "p2wsh" => ScriptType::P2wsh,
        "p2tr" => ScriptType::P2tr,
        _ => return Err(format!("unknown script type: {}", args[1])),
    };

    let action = match args[2].as_str() {
        "claim" => Action::Claim,
        "refund" => Action::Refund,
        _ => return Err(format!("unknown action: {}", args[2])),
    };

    Ok(Some(Command {
        script_type,
        action,
    }))
}

#[cfg(test)]
mod tests {
    use super::{Action, Command, ScriptType, parse};

    #[test]
    fn parses_p2wsh_claim() {
        let args = ["bdk-script-example3", "p2wsh", "claim"]
            .into_iter()
            .map(str::to_string);

        assert_eq!(
            parse(args).ok().flatten(),
            Some(Command {
                script_type: ScriptType::P2wsh,
                action: Action::Claim,
            })
        );
    }

    #[test]
    fn rejects_unknown_script_type() {
        let args = ["bdk-script-example3", "taproot", "claim"]
            .into_iter()
            .map(str::to_string);

        assert!(parse(args).is_err());
    }

    #[test]
    fn rejects_unknown_action() {
        let args = ["bdk-script-example3", "p2wsh", "redeem"]
            .into_iter()
            .map(str::to_string);

        assert_eq!(parse(args).unwrap_err(), "unknown action: redeem");
    }

    #[test]
    fn rejects_wrong_argument_count() {
        let args = ["bdk-script-example3", "p2tr"]
            .into_iter()
            .map(str::to_string);

        assert_eq!(
            parse(args).unwrap_err(),
            "usage: bdk-script-example3 <p2wsh|p2tr> <claim|refund>"
        );
    }

    #[test]
    fn help_arguments_are_not_commands() {
        for help in ["-h", "--help"] {
            let args = ["bdk-script-example3", help]
                .into_iter()
                .map(str::to_string);

            assert_eq!(parse(args).unwrap(), None);
        }
    }
}

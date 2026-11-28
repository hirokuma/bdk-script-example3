//! CLI の骨格に関する結合テスト（ネットワークには接続しない）。

use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_bdk-script-example3");

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("failed to run the binary")
}

#[test]
fn help_lists_both_script_kinds() {
    let output = run(&["--help"]);
    assert!(output.status.success(), "--help failed");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("p2wsh"), "help output: {stdout}");
    assert!(stdout.contains("p2tr"), "help output: {stdout}");
}

#[test]
fn claim_subcommand_is_available_for_both_kinds() {
    for kind in ["p2wsh", "p2tr"] {
        let output = run(&[kind, "claim", "--help"]);
        assert!(output.status.success(), "{kind} claim --help failed");
    }
}

#[test]
fn unknown_action_is_rejected() {
    let output = run(&["p2wsh", "bogus"]);
    assert!(!output.status.success());
}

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
fn refund_subcommand_is_available_for_both_kinds() {
    for kind in ["p2wsh", "p2tr"] {
        let output = run(&[kind, "refund", "--help"]);
        assert!(output.status.success(), "{kind} refund --help failed");
    }
}

#[test]
fn old_redeem_subcommand_is_rejected() {
    // P2SH の redeem script と紛らわしいため、CLTV 経路のサブコマンドは `refund` に改名した。
    let output = run(&["p2tr", "redeem"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "clap must reject the removed subcommand"
    );
    assert!(
        output.stdout.is_empty(),
        "nothing must be printed on stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn unknown_action_is_rejected() {
    let output = run(&["p2wsh", "bogus"]);
    assert!(!output.status.success());
}

#[test]
fn non_numeric_fee_rate_is_a_usage_error() {
    let output = run(&["p2wsh", "claim", "--fee-rate", "abc"]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "clap must reject an unparsable value"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--fee-rate"), "stderr: {stderr}");
}

#[test]
fn zero_fee_rate_exits_with_an_error_before_connecting() {
    let output = run(&["p2wsh", "claim", "--fee-rate", "0"]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "an invalid fee rate must exit 1"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("error: "), "stderr: {stderr}");
    assert!(stderr.contains("fee rate"), "stderr: {stderr}");
    assert!(
        output.stdout.is_empty(),
        "nothing must be printed on stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn non_finite_fee_rate_exits_with_an_error() {
    for rate in ["NaN", "inf"] {
        let output = run(&["p2tr", "refund", "--fee-rate", rate]);
        assert_eq!(output.status.code(), Some(1), "--fee-rate {rate}");

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("fee rate"), "stderr: {stderr}");
    }
}

#[test]
fn unreachable_electrum_server_exits_with_an_error() {
    // 接続できるアドレスが無い場合、`CONNECT_TIMEOUT`（10 秒）まで再試行するため、
    // ここではアドレスとして解釈できない URL を使って即座に失敗させる。
    let output = run(&["p2wsh", "claim", "--electrum-url", "bogus"]);
    assert_eq!(output.status.code(), Some(1));

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("error: "), "stderr: {stderr}");
    assert!(stderr.contains("Electrum"), "stderr: {stderr}");
    assert!(
        output.stdout.is_empty(),
        "nothing must be printed on stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

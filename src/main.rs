//! P2WSH / P2TR の HTLC を regtest で claim / redeem する学習用 CLI。

mod app;
mod chain;
mod cli;
mod consts;
mod htlc;
mod keys;
mod spend;
mod wallet;

use clap::Parser;
use std::io::IsTerminal;
use tracing_subscriber::filter::LevelFilter;

use crate::cli::Cli;

fn main() {
    init_tracing();
    if let Err(error) = app::run(Cli::parse()) {
        // DESIGN §3 の出力形式（`error: <理由>`）に合わせて 1 行で出す。
        // `Result` を main から返すと `Error: <Debug>` 形式になり、原因が複数行に分かれる。
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}

/// `RUST_LOG` が指定されていればそのレベル、無ければ INFO でログを初期化する。
///
/// ログは stderr に出す（stdout は結果のみにしてパイプで扱いやすくする）。
/// トランザクション内容は `debug!()` で出力しているため、`RUST_LOG=debug` で確認できる。
/// 端末以外（ファイルやパイプ）へ出すときは ANSI エスケープを付けない（`grep` しやすくするため）。
fn init_tracing() {
    let level = std::env::var("RUST_LOG")
        .ok()
        .and_then(|raw| raw.parse::<LevelFilter>().ok())
        .unwrap_or(LevelFilter::INFO);
    let stderr = std::io::stderr();
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(stderr.is_terminal())
        .with_max_level(level)
        .init();
}

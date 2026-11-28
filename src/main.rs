//! P2WSH / P2TR の HTLC を regtest で claim / redeem する学習用 CLI。

mod app;
mod chain;
mod cli;
mod consts;
mod htlc;
mod keys;
mod wallet;

use clap::Parser;
use tracing_subscriber::filter::LevelFilter;

use crate::cli::Cli;

fn main() -> anyhow::Result<()> {
    init_tracing();
    app::run(Cli::parse())
}

/// `RUST_LOG` が指定されていればそのレベル、無ければ INFO でログを初期化する。
///
/// ログは stderr に出す（stdout は結果のみにしてパイプで扱いやすくする）。
/// トランザクション内容は `debug!()` で出力しているため、`RUST_LOG=debug` で確認できる。
fn init_tracing() {
    let level = std::env::var("RUST_LOG")
        .ok()
        .and_then(|raw| raw.parse::<LevelFilter>().ok())
        .unwrap_or(LevelFilter::INFO);
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(level)
        .init();
}

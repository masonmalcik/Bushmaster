mod config;
mod engine;
mod health;
mod market;
mod monitoring;
mod preflight;
mod risk;
mod strategy;
mod types;
mod yellowstone;

use crate::{
    config::Settings, engine::ArbitrageEngine, market::JupiterMarket, monitoring::AppState,
};
use anyhow::{Context, Result};
use clap::Parser;
use std::{path::PathBuf, sync::Arc};
use tokio::sync::RwLock;
use tracing::info;

#[derive(Debug, Parser)]
#[command(name = "bushmaster", version, about = "Solana DeFi arbitrage service")]
struct Cli {
    #[arg(
        short,
        long,
        env = "BUSHMASTER_CONFIG",
        default_value = "bushmaster.toml"
    )]
    config: PathBuf,
    /// Simulate an existing base64 transaction stored in a file.
    #[arg(long, requires = "rpc_url")]
    simulate: Option<PathBuf>,
    /// Check whether the configured execution program is deployed and executable.
    #[arg(long, requires = "rpc_url", conflicts_with = "simulate")]
    check_execution_program: bool,
    /// RPC endpoint for simulation. Set BUSHMASTER_RPC_URL for authenticated endpoints.
    #[arg(long, env = "BUSHMASTER_RPC_URL", hide_env_values = true)]
    rpc_url: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(path) = cli.simulate {
        return preflight::run(&path, cli.rpc_url.as_deref().expect("required by CLI")).await;
    }
    let settings = Settings::load(&cli.config)?;
    if cli.check_execution_program {
        let program_id = settings
            .execution_program
            .program_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
            .context("set execution_program.program_id in the local config")?;
        return preflight::check_program(
            program_id,
            cli.rpc_url.as_deref().expect("required by CLI"),
        )
        .await;
    }
    init_logging(&settings.log_filter);
    anyhow::ensure!(!settings.trading.live, "live execution is unavailable");
    info!("observation mode active");
    let state = Arc::new(RwLock::new(AppState::new(settings.trading.live)));
    let market = JupiterMarket::new(settings.jupiter.clone())?;
    let risk = risk::RiskPolicy::new(&settings.trading)?;
    let strategy = strategy::ArbitrageStrategy::new(market, risk);
    let feed = yellowstone::SlotFeed::new(&settings.yellowstone)?;
    let (slots_tx, slots_rx) = tokio::sync::watch::channel(None);
    let health_task = tokio::spawn(health::serve(
        settings.http.bind.clone(),
        state.clone(),
        slots_rx.clone(),
    ));
    let feed_task = tokio::spawn(feed.run(slots_tx));
    let engine = ArbitrageEngine::new(settings.markets, settings.trading, strategy, state);
    let engine_task = tokio::spawn(async move { engine.run(slots_rx).await });
    tokio::select! {
        result = engine_task => result??,
        result = health_task => result??,
        result = feed_task => { result?; anyhow::bail!("Yellowstone feed exited"); },
        signal = tokio::signal::ctrl_c() => { signal?; info!("shutdown signal received"); }
    }
    Ok(())
}

fn init_logging(filter: &str) {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .json()
        .with_current_span(false)
        .init();
}

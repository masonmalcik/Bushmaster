use anyhow::{Context, Result};
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Deserialize)]
pub struct Settings {
    #[serde(default = "default_log_filter")]
    pub log_filter: String,
    pub http: HttpSettings,
    pub trading: TradingSettings,
    pub jupiter: JupiterSettings,
    pub yellowstone: YellowstoneSettings,
    #[serde(default)]
    pub program_ids: BTreeMap<String, String>,
    #[serde(default)]
    pub execution_program: ExecutionProgramSettings,
    pub markets: Vec<MarketPair>,
}

#[derive(Clone, Default, Deserialize)]
pub struct ExecutionProgramSettings {
    pub program_id: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct HttpSettings {
    pub bind: String,
}
#[derive(Clone, Debug, Deserialize)]
pub struct TradingSettings {
    #[serde(default)]
    pub live: bool,
    pub poll_interval_ms: u64,
    #[serde(default = "default_error_limit")]
    pub max_consecutive_scan_errors: u32,
    pub min_profit_bps: i64,
    pub max_trade_lamports: u64,
    pub max_daily_loss_lamports: u64,
    #[serde(default = "default_base_fee")]
    pub estimated_base_fee_lamports: u64,
    #[serde(default = "default_priority_fee")]
    pub estimated_priority_fee_lamports: u64,
    #[serde(default = "default_jito_tip")]
    pub estimated_jito_tip_lamports: u64,
}
#[derive(Clone, Deserialize)]
pub struct JupiterSettings {
    pub base_url: String,
    #[serde(default)]
    pub api_key: Option<String>,
    pub slippage_bps: u16,
    #[serde(default)]
    pub excluded_dexes: Vec<String>,
}

#[derive(Clone, Deserialize)]
pub struct YellowstoneSettings {
    pub endpoint: String,
    pub x_token: String,
}
#[derive(Clone, Debug, Deserialize)]
pub struct MarketPair {
    pub name: String,
    pub input_mint: String,
    pub output_mint: String,
    pub amount: u64,
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self> {
        let contents = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let mut settings: Self = toml::from_str(&contents)
            .map_err(|_| anyhow::anyhow!("invalid TOML or setting type in {}", path.display()))?;
        for (name, address) in &settings.program_ids {
            anyhow::ensure!(!address.trim().is_empty(), "program ID for {name} is empty");
        }
        if let Ok(api_key) = std::env::var("BUSHMASTER_JUPITER_API_KEY") {
            settings.jupiter.api_key = Some(api_key);
        }
        anyhow::ensure!(
            settings.trading.poll_interval_ms > 0,
            "poll_interval_ms must be positive"
        );
        anyhow::ensure!(
            settings.trading.max_consecutive_scan_errors > 0,
            "max_consecutive_scan_errors must be positive"
        );
        anyhow::ensure!(
            settings.trading.max_daily_loss_lamports > 0,
            "max_daily_loss_lamports must be positive"
        );
        anyhow::ensure!(
            settings.jupiter.slippage_bps <= 10_000,
            "slippage exceeds 10000 bps"
        );
        anyhow::ensure!(
            !settings.markets.is_empty(),
            "at least one market is required"
        );
        for market in &settings.markets {
            anyhow::ensure!(
                market.input_mint == "So11111111111111111111111111111111111111112",
                "market {} must start in wrapped SOL for lamport-denominated risk limits",
                market.name
            );
            anyhow::ensure!(
                market.input_mint != market.output_mint,
                "market {} must use distinct mints",
                market.name
            );
            anyhow::ensure!(market.amount > 0, "{} amount must be positive", market.name);
            anyhow::ensure!(
                market.amount <= settings.trading.max_trade_lamports,
                "{} amount exceeds max_trade_lamports",
                market.name
            );
        }
        Ok(settings)
    }
}
fn default_log_filter() -> String {
    "bushmaster=info".into()
}

fn default_error_limit() -> u32 {
    5
}

fn default_base_fee() -> u64 {
    5_000
}
fn default_priority_fee() -> u64 {
    10_000
}
fn default_jito_tip() -> u64 {
    1_000
}

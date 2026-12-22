use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    #[serde(rename = "inputMint")]
    pub input_mint: String,
    #[serde(rename = "inAmount")]
    pub in_amount: String,
    #[serde(rename = "outputMint")]
    pub output_mint: String,
    pub out_amount: String,
    #[serde(default)]
    #[serde(rename = "priceImpactPct")]
    pub _price_impact_pct: String,
    #[serde(default)]
    pub route_plan: Vec<RouteStep>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteStep {
    pub swap_info: SwapInfo,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapInfo {
    pub label: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Opportunity {
    pub observed_at: DateTime<Utc>,
    pub market: String,
    pub input_amount: u64,
    pub output_amount: u64,
    pub gross_profit: i128,
    pub estimated_cost_lamports: u64,
    pub estimated_net_profit: i128,
    pub profit_bps: i128,
    pub outbound_venues: Vec<String>,
    pub return_venues: Vec<String>,
}

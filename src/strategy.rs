use crate::{
    config::MarketPair,
    market::MarketData,
    risk::RiskPolicy,
    types::{Opportunity, Quote},
};
use anyhow::{Result, ensure};
use chrono::Utc;

pub struct ArbitrageStrategy<M> {
    market: M,
    risk: RiskPolicy,
}

impl<M: MarketData> ArbitrageStrategy<M> {
    pub fn new(market: M, risk: RiskPolicy) -> Self {
        Self { market, risk }
    }
    pub async fn scan(&self, pair: &MarketPair) -> Result<Option<Opportunity>> {
        let outbound = self
            .market
            .quote(&pair.input_mint, &pair.output_mint, pair.amount)
            .await?;
        let intermediate =
            validate_quote(&outbound, &pair.input_mint, &pair.output_mint, pair.amount)?;
        let returned = self
            .market
            .quote(&pair.output_mint, &pair.input_mint, intermediate)
            .await?;
        let final_amount =
            validate_quote(&returned, &pair.output_mint, &pair.input_mint, intermediate)?;
        let Some(profit) = self.risk.evaluate(pair.amount, final_amount)? else {
            return Ok(None);
        };
        Ok(Some(Opportunity {
            observed_at: Utc::now(),
            market: pair.name.clone(),
            input_amount: pair.amount,
            output_amount: final_amount,
            gross_profit: profit.gross,
            estimated_cost_lamports: profit.cost,
            estimated_net_profit: profit.net,
            profit_bps: profit.bps,
            outbound_venues: venues(&outbound),
            return_venues: venues(&returned),
        }))
    }
}

fn validate_quote(quote: &Quote, input: &str, output: &str, amount: u64) -> Result<u64> {
    ensure!(
        quote.input_mint == input && quote.output_mint == output,
        "quote mint mismatch"
    );
    ensure!(
        quote.in_amount.parse::<u64>()? == amount,
        "quote input amount mismatch"
    );
    let out = quote.out_amount.parse::<u64>()?;
    ensure!(out > 0, "quote returned zero output");
    ensure!(!quote.route_plan.is_empty(), "quote has no route");
    Ok(out)
}

fn venues(quote: &Quote) -> Vec<String> {
    quote
        .route_plan
        .iter()
        .filter_map(|step| step.swap_info.label.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_mismatched_and_empty_quotes() {
        let mut quote: Quote = serde_json::from_value(serde_json::json!({
            "inputMint":"a","outputMint":"b","inAmount":"10","outAmount":"11",
            "routePlan":[{"swapInfo":{"label":"test"}}]
        }))
        .unwrap();
        assert_eq!(validate_quote(&quote, "a", "b", 10).unwrap(), 11);
        assert!(validate_quote(&quote, "wrong", "b", 10).is_err());
        assert!(validate_quote(&quote, "a", "b", 9).is_err());
        quote.route_plan.clear();
        assert!(validate_quote(&quote, "a", "b", 10).is_err());
    }
}

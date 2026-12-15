use crate::{
    config::Settings,
    health::AppState,
    market::MarketData,
    types::{Opportunity, Quote},
};
use anyhow::Result;
use chrono::Utc;
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{RwLock, watch},
    time::Instant,
};
use tracing::{info, warn};

pub struct ArbitrageEngine<M> {
    settings: Settings,
    market: M,
    state: Arc<RwLock<AppState>>,
}
impl<M: MarketData> ArbitrageEngine<M> {
    pub fn new(settings: Settings, market: M, state: Arc<RwLock<AppState>>) -> Self {
        Self {
            settings,
            market,
            state,
        }
    }
    pub async fn run(self, mut slots: watch::Receiver<Option<(u64, Instant)>>) -> Result<()> {
        let interval = Duration::from_millis(self.settings.trading.poll_interval_ms);
        let mut last_scan = None;
        let mut last_slot = 0;
        let mut consecutive_errors = 0;
        loop {
            slots.changed().await?;
            let Some((slot, received)) = *slots.borrow_and_update() else {
                continue;
            };
            let now = Instant::now();
            if slot <= last_slot
                || now - received > Duration::from_secs(5)
                || last_scan.is_some_and(|previous| now - previous < interval)
            {
                continue;
            }
            last_slot = slot;
            last_scan = Some(now);
            for pair in &self.settings.markets {
                match self.scan(pair).await {
                    Ok(Some(op)) => {
                        consecutive_errors = 0;
                        info!(opportunity = %serde_json::to_string(&op)?, "arbitrage opportunity");
                        self.state.write().await.record_opportunity(op);
                    }
                    Ok(None) => {
                        consecutive_errors = 0;
                        self.state.write().await.record_scan();
                    }
                    Err(error) => {
                        warn!(market = %pair.name, %error, "market scan failed");
                        self.state.write().await.record_error(error.to_string());
                        consecutive_errors += 1;
                        anyhow::ensure!(
                            consecutive_errors < self.settings.trading.max_consecutive_scan_errors,
                            "scan circuit breaker tripped after {consecutive_errors} consecutive errors"
                        );
                    }
                }
            }
        }
    }
    async fn scan(&self, pair: &crate::config::MarketPair) -> Result<Option<Opportunity>> {
        let outbound = self
            .market
            .quote(&pair.input_mint, &pair.output_mint, pair.amount)
            .await?;
        let intermediate: u64 = outbound.out_amount.parse()?;
        let returned = self
            .market
            .quote(&pair.output_mint, &pair.input_mint, intermediate)
            .await?;
        let final_amount: u64 = returned.out_amount.parse()?;
        let gross_profit = final_amount as i128 - pair.amount as i128;
        let profit_bps = ((gross_profit * 10_000) / pair.amount as i128) as i64;
        if profit_bps < self.settings.trading.min_profit_bps {
            return Ok(None);
        }
        Ok(Some(Opportunity {
            observed_at: Utc::now(),
            market: pair.name.clone(),
            input_amount: pair.amount,
            output_amount: final_amount,
            gross_profit,
            profit_bps,
            outbound_venues: venues(&outbound),
            return_venues: venues(&returned),
        }))
    }
}
fn venues(quote: &Quote) -> Vec<String> {
    quote
        .route_plan
        .iter()
        .filter_map(|s| s.swap_info.label.clone())
        .collect()
}

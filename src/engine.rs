use crate::{
    config::{MarketPair, TradingSettings},
    market::MarketData,
    monitoring::AppState,
    risk::CircuitBreaker,
    strategy::ArbitrageStrategy,
};
use anyhow::Result;
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{RwLock, watch},
    time::Instant,
};
use tracing::{info, warn};

pub struct ArbitrageEngine<M> {
    markets: Vec<MarketPair>,
    trading: TradingSettings,
    strategy: ArbitrageStrategy<M>,
    state: Arc<RwLock<AppState>>,
}
impl<M: MarketData> ArbitrageEngine<M> {
    pub fn new(
        markets: Vec<MarketPair>,
        trading: TradingSettings,
        strategy: ArbitrageStrategy<M>,
        state: Arc<RwLock<AppState>>,
    ) -> Self {
        Self {
            markets,
            trading,
            strategy,
            state,
        }
    }
    pub async fn run(self, mut slots: watch::Receiver<Option<(u64, Instant)>>) -> Result<()> {
        let interval = Duration::from_millis(self.trading.poll_interval_ms);
        let mut last_scan = None;
        let mut last_slot = 0;
        let mut breaker = CircuitBreaker::new(self.trading.max_consecutive_scan_errors);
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
            for (index, pair) in self.markets.iter().enumerate() {
                if !slots
                    .borrow()
                    .is_some_and(|(_, received)| received.elapsed() <= Duration::from_secs(5))
                {
                    break;
                }
                match self.strategy.scan(pair).await {
                    Ok(Some(op)) => {
                        breaker.success(index);
                        info!(opportunity = %serde_json::to_string(&op)?, "arbitrage opportunity");
                        self.state.write().await.record_opportunity(op);
                    }
                    Ok(None) => {
                        breaker.success(index);
                        self.state.write().await.record_scan();
                    }
                    Err(error) => {
                        warn!(market = %pair.name, %error, "market scan failed");
                        self.state.write().await.record_error(error.to_string());
                        anyhow::ensure!(
                            !breaker.failure(index),
                            "scan circuit breaker tripped for {}",
                            pair.name
                        );
                    }
                }
            }
        }
    }
}

use crate::config::TradingSettings;
use anyhow::{Context, Result, ensure};
use std::collections::HashMap;

pub struct RiskPolicy {
    min_profit_bps: i128,
    estimated_cost: u64,
}

impl RiskPolicy {
    pub fn new(settings: &TradingSettings) -> Result<Self> {
        let estimated_cost = settings
            .estimated_base_fee_lamports
            .checked_add(settings.estimated_priority_fee_lamports)
            .and_then(|sum| sum.checked_add(settings.estimated_jito_tip_lamports))
            .context("estimated trading fees overflow")?;
        ensure!(
            settings.min_profit_bps >= 0,
            "min_profit_bps must be nonnegative"
        );
        Ok(Self {
            min_profit_bps: i128::from(settings.min_profit_bps),
            estimated_cost,
        })
    }

    pub fn evaluate(&self, input: u64, output: u64) -> Result<Option<Profit>> {
        ensure!(input > 0, "input amount is zero");
        let gross = i128::from(output) - i128::from(input);
        let net = gross - i128::from(self.estimated_cost);
        let bps = net * 10_000 / i128::from(input);
        Ok(
            (net > 0 && net * 10_000 >= self.min_profit_bps * i128::from(input)).then_some(
                Profit {
                    gross,
                    net,
                    bps,
                    cost: self.estimated_cost,
                },
            ),
        )
    }
}

pub struct Profit {
    pub gross: i128,
    pub net: i128,
    pub bps: i128,
    pub cost: u64,
}

pub struct CircuitBreaker {
    limit: u32,
    failures: HashMap<usize, u32>,
}

impl CircuitBreaker {
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            failures: HashMap::new(),
        }
    }
    pub fn success(&mut self, market: usize) {
        self.failures.remove(&market);
    }
    pub fn failure(&mut self, market: usize) -> bool {
        let count = self.failures.entry(market).or_default();
        *count = count.saturating_add(1);
        *count >= self.limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn positive_gross_can_have_negative_net() {
        let policy = RiskPolicy {
            min_profit_bps: 15,
            estimated_cost: 100,
        };
        assert!(policy.evaluate(1000, 1050).unwrap().is_none());
        assert!(policy.evaluate(1000, 1101).unwrap().is_none());
        let profit = policy.evaluate(1000, 1102).unwrap().unwrap();
        assert_eq!((profit.net, profit.bps), (2, 20));
    }
    #[test]
    fn full_range_has_no_narrowing_overflow() {
        let policy = RiskPolicy {
            min_profit_bps: 0,
            estimated_cost: 0,
        };
        assert!(policy.evaluate(1, u64::MAX).unwrap().unwrap().bps > i128::from(i64::MAX));
        assert!(policy.evaluate(0, 1).is_err());
    }
    #[test]
    fn healthy_market_cannot_reset_failing_market() {
        let mut breaker = CircuitBreaker::new(2);
        assert!(!breaker.failure(0));
        breaker.success(1);
        assert!(breaker.failure(0));
        breaker.success(0);
        assert!(!breaker.failure(0));
    }
}

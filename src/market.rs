use crate::{config::JupiterSettings, types::Quote};
use anyhow::{Context, Result};
use async_trait::async_trait;
use reqwest::{Client, Url};

#[async_trait]
pub trait MarketData: Send + Sync {
    async fn quote(&self, input_mint: &str, output_mint: &str, amount: u64) -> Result<Quote>;
}
pub struct JupiterMarket {
    client: Client,
    settings: JupiterSettings,
}
impl JupiterMarket {
    pub fn new(settings: JupiterSettings) -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .user_agent("Bushmaster/0.1")
                .build()?,
            settings,
        })
    }
}
#[async_trait]
impl MarketData for JupiterMarket {
    async fn quote(&self, input_mint: &str, output_mint: &str, amount: u64) -> Result<Quote> {
        let mut url = Url::parse(&format!(
            "{}/quote",
            self.settings.base_url.trim_end_matches('/')
        ))?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("inputMint", input_mint)
                .append_pair("outputMint", output_mint)
                .append_pair("amount", &amount.to_string())
                .append_pair("slippageBps", &self.settings.slippage_bps.to_string())
                .append_pair("restrictIntermediateTokens", "true");
            if !self.settings.excluded_dexes.is_empty() {
                q.append_pair("excludeDexes", &self.settings.excluded_dexes.join(","));
            }
        }
        let mut request = self.client.get(url);
        if let Some(key) = &self.settings.api_key {
            request = request.header("x-api-key", key);
        }
        request
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
            .context("invalid quote response")
    }
}

use crate::{config::JupiterSettings, types::Quote};
use anyhow::{Context, Result, ensure};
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
        let url =
            Url::parse(&settings.base_url).map_err(|_| anyhow::anyhow!("invalid Jupiter URL"))?;
        ensure!(
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "Jupiter requires a HTTPS endpoint without embedded credentials"
        );
        Ok(Self {
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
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
            let mut header =
                reqwest::header::HeaderValue::from_str(key).context("invalid Jupiter API key")?;
            header.set_sensitive(true);
            request = request.header("x-api-key", header);
        }
        request
            .send()
            .await
            .map_err(reqwest::Error::without_url)?
            .error_for_status()
            .map_err(reqwest::Error::without_url)?
            .json()
            .await
            .map_err(reqwest::Error::without_url)
            .context("invalid quote response")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_cleartext_and_embedded_credentials() {
        for url in [
            "http://example.com",
            "https://user:password@example.com",
            "https://example.com?key=secret",
        ] {
            let settings = JupiterSettings {
                base_url: url.into(),
                api_key: None,
                slippage_bps: 10,
                excluded_dexes: Vec::new(),
            };
            assert!(JupiterMarket::new(settings).is_err());
        }
    }
}

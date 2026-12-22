use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

pub async fn run(path: &Path, endpoint: &str) -> Result<()> {
    let (client, url) = rpc_connection(endpoint)?;
    let transaction = tokio::fs::read_to_string(path)
        .await
        .context("read transaction file")?;
    let transaction = transaction.trim();
    ensure!(
        !transaction.is_empty() && transaction.len() <= 1644,
        "invalid transaction length"
    );
    let simulation = rpc(
        &client,
        &url,
        "simulateTransaction",
        json!([
            transaction, {"encoding":"base64", "sigVerify":false, "replaceRecentBlockhash":true}
        ]),
    )
    .await?;
    ensure!(
        matches!(simulation.pointer("/value/err"), Some(Value::Null)),
        "transaction simulation rejected"
    );
    let samples = rpc(&client, &url, "getRecentPrioritizationFees", json!([])).await?;
    let mut fees: Vec<_> = samples
        .as_array()
        .context("invalid fee samples")?
        .iter()
        .map(|sample| {
            sample["prioritizationFee"]
                .as_u64()
                .context("invalid fee sample")
        })
        .collect::<Result<_>>()?;
    fees.sort_unstable();
    println!(
        "{}",
        json!({
            "units_consumed": simulation.pointer("/value/unitsConsumed"),
            "median_micro_lamports_per_cu": fees.get(fees.len() / 2)
        })
    );
    Ok(())
}

pub async fn check_program(program_id: &str, endpoint: &str) -> Result<()> {
    let (client, url) = rpc_connection(endpoint)?;
    let result = rpc(&client, &url, "getAccountInfo", json!([
        program_id, {"encoding":"base64", "commitment":"finalized", "dataSlice":{"offset":0,"length":0}}
    ])).await?;
    ensure!(
        result.pointer("/value/executable").and_then(Value::as_bool) == Some(true),
        "execution program is missing or not executable on this RPC cluster"
    );
    println!("{}", json!({"program_id": program_id, "executable": true}));
    Ok(())
}

fn rpc_connection(endpoint: &str) -> Result<(reqwest::Client, reqwest::Url)> {
    let url = reqwest::Url::parse(endpoint).map_err(|_| anyhow::anyhow!("invalid RPC URL"))?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    ensure!(
        url.scheme() == "https" || (loopback && url.scheme() == "http"),
        "RPC requires HTTPS or a loopback HTTP endpoint"
    );
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()?;
    Ok((client, url))
}

async fn rpc(
    client: &reqwest::Client,
    url: &reqwest::Url,
    method: &str,
    params: Value,
) -> Result<Value> {
    let response: Value = client
        .post(url.clone())
        .json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
        .send()
        .await
        .map_err(reqwest::Error::without_url)?
        .error_for_status()
        .map_err(reqwest::Error::without_url)?
        .json()
        .await
        .map_err(reqwest::Error::without_url)?;
    ensure!(
        response.get("error").is_none(),
        "{method} returned an RPC error"
    );
    response
        .get("result")
        .cloned()
        .with_context(|| format!("{method} result missing"))
}

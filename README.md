# Bushmaster

Bushmaster is a background-running Rust service that scans Solana DeFi liquidity for round-trip arbitrage. It uses Jupiter routing for broad venue discovery. Version 0.1 is deliberately observation-only: it never signs or submits a transaction.

## Safety model

- Paper mode is the default.
- Never put a seed phrase or private key in the config or repository.
- Startup rejects `live = true`.
- Quotes are indicative; fees, latency, price impact, failed transactions, and MEV can erase apparent profit.

## Start and stop on Windows

Open PowerShell in the Bushmaster folder. On first run, copy the example config:

```powershell
Copy-Item .\bushmaster.example.toml .\bushmaster.toml
```

Set `api_key` under `[jupiter]` in `bushmaster.toml`. The `BUSHMASTER_JUPITER_API_KEY` environment variable takes precedence when set.

### Configure Alchemy Yellowstone

In your local `bushmaster.toml`, fill in the existing `[yellowstone]` section or add it once if you are upgrading. Use the API key from your Alchemy Solana app as `x_token`. The endpoint contains only the hostname, and Bushmaster sends the key in the gRPC `x-token` header. [Alchemy Yellowstone quickstart](https://www.alchemy.com/docs/reference/yellowstone-grpc-quickstart)

```toml
[yellowstone]
endpoint = "https://solana-mainnet.streaming.alchemy.com"
x_token = "your-alchemy-api-key"
```

Keep both API keys in the Git-ignored local config. Leave the token blank in `bushmaster.example.toml` and restart Bushmaster after editing the local config.

New processed Yellowstone slots trigger scans. `trading.poll_interval_ms` sets the minimum time between scan batches. Jupiter still supplies the quotes. Scans pause when slot updates stop and resume after the stream reconnects.

### Run Bushmaster

From a GitHub checkout with Rust and Cargo installed, build and start Bushmaster:

```powershell
cargo run --release --locked -- --config .\bushmaster.toml
```

If you have the locally installed executable, start it with:

```powershell
.\bin\bushmaster.exe --config .\bushmaster.toml
```

Open [health](http://127.0.0.1:9187/health) to check scan and error counts or [opportunities](http://127.0.0.1:9187/opportunities) to view recent results. To stop Bushmaster, press **Ctrl+C** in the PowerShell window where it is running.

Keep the API key in the Git-ignored `bushmaster.toml` and keep that plaintext file private. Put public Solana program addresses under `[program_ids]` as named entries. The scanner loads this section for future direct integrations. Current routing still uses Jupiter.

## Background operation on Windows

Build with `cargo build --release --locked`, then set up Task Scheduler to run `target\release\bushmaster.exe --config bushmaster.toml` at startup. Set the task working directory to the Bushmaster folder. To stop a scheduled instance, select the task and choose **End**. Choose **Disable** to prevent future scheduled launches.

## Roadmap before live funds

The scanner exits after five consecutive scan failures by default. Override the threshold with `trading.max_consecutive_scan_errors`.

To simulate an existing base64 transaction from a text file, run
`bin\bushmaster.exe --simulate transaction.txt --rpc-url https://your-rpc-endpoint`.
For authenticated URLs use `BUSHMASTER_RPC_URL`. The command replaces the recent blockhash, skips signature verification, and reports compute usage and the median network-wide priority fee sample in micro-lamports per compute unit.

Atomic transaction construction, fresh blockhash management, compute-budget and priority-fee estimation, durable storage, RPC/WebSocket ingestion, simulation before submission, Jito bundles, per-venue adapters, inventory limits, daily-loss enforcement, circuit breakers, alerting, and devnet/local-validator tests are required before live trading.

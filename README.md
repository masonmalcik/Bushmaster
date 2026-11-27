# Bushmaster

Bushmaster is a background-running Rust service that scans Solana DeFi liquidity for round-trip arbitrage. It uses Jupiter routing for broad venue discovery. Version 0.1 is deliberately observation-only: it never signs or submits a transaction.

## Safety model

- Paper mode is the default.
- Never put a seed phrase or private key in the config or repository.
- Startup rejects `live = true`.
- Quotes are indicative; fees, latency, price impact, failed transactions, and MEV can erase apparent profit.

## Run

1. Copy `bushmaster.example.toml` to `bushmaster.toml`.
2. Set `api_key` under `[jupiter]` in your local config. If set, the `BUSHMASTER_JUPITER_API_KEY` environment variable takes precedence.
3. Run `cargo run --release -- --config bushmaster.toml`.
4. Open `http://127.0.0.1:9187/health` or `/opportunities`.

Keep the API key in the Git-ignored `bushmaster.toml` and keep that plaintext file private. Put public Solana program addresses under `[program_ids]` as named entries. The scanner loads this section for future direct integrations. Current routing still uses Jupiter.

## Background operation on Windows

Build with `cargo build --release`, then use Task Scheduler to run `target\\release\\bushmaster.exe --config bushmaster.toml` at startup under a dedicated, low-privilege account. Set the task working directory to the Bushmaster folder and enable restart on failure.

## Roadmap before live funds

The scanner exits after five consecutive scan failures by default. Override the threshold with `trading.max_consecutive_scan_errors`.

To simulate an existing base64 transaction from a text file, run
`bin\bushmaster.exe --simulate transaction.txt --rpc-url https://your-rpc-endpoint`.
For authenticated URLs use `BUSHMASTER_RPC_URL`. The command replaces the recent blockhash, skips signature verification, and reports compute usage and the median network-wide priority fee sample in micro-lamports per compute unit.

Atomic transaction construction, fresh blockhash management, compute-budget and priority-fee estimation, durable storage, RPC/WebSocket ingestion, simulation before submission, Jito bundles, per-venue adapters, inventory limits, daily-loss enforcement, circuit breakers, alerting, and devnet/local-validator tests are required before live trading.

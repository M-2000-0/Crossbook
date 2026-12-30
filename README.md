# crossbook

[![ci](https://github.com/M-2000-0/Crossbook/actions/workflows/ci.yml/badge.svg)](https://github.com/M-2000-0/Crossbook/actions/workflows/ci.yml)

Deterministic in-memory limit-order-book (LOB) matching engine (price–time FIFO) plus a seeded market simulator, baseline strategy, and metrics.

## Scope / invariant
- **Scope:** single-process Rust library + CLI that accepts orders (limit/market/cancel), matches them against a price–time book, and can run a seeded simulated order flow against a baseline market-maker strategy.
- **Core invariant (code/tests):** for the same input sequence, the engine produces the same event sequence and final book state (`deterministic_same_sequence_same_result` in `src/book.rs`); matching follows price–time priority and trade-at-maker-price rules (`src/book.rs`, `docs/spec.md`).

## Assumes / Guarantees / Non-Goals

| Category | Statement | Grounding |
|---|---|---|
| Assumes | Orders have integer tick price (`i64`) and quantity (`u64`); timestamps/sequencing are provided by caller/engine sequence (`next_seq`). | `src/types.rs`, `src/book.rs` |
| Assumes | Simulation uses the built-in deterministic xorshift64* RNG (`src/rng.rs`) and the configured `SimConfig` (`src/sim.rs`). | `src/rng.rs`, `src/sim.rs` |
| Guarantees | Price–time matching: resting orders at the same price fill FIFO. | `limit_orders_match_by_price_time` (`src/book.rs`) |
| Guarantees | Non-crossing limit orders do not trade and rest on the book. | `no_trade_when_not_crossed` (`src/book.rs`) |
| Guarantees | Market orders walk available opposite levels in price order. | `market_order_walks_book` (`src/book.rs`) |
| Guarantees | Cancel removes a resting order; cancelling an unknown id yields an explicit reject event. | `cancel_removes_order` (`src/book.rs`) |
| Guarantees | Zero-quantity and invalid-price limit orders are rejected (no trade/book mutation). | `rejects_zero_qty_and_bad_price` (`src/book.rs`) |
| Guarantees | In the tested scenario, traded quantity conserves and resting quantities remain positive. | `invariant_no_negative_and_qty_conserved` (`src/book.rs`) |
| Guarantees | Deterministic engine result for identical input sequence. | `deterministic_same_sequence_same_result` (`src/book.rs`) |
| Guarantees | Full sim run is deterministic for same config/seed (metrics/events/mid). | `full_sim_is_deterministic` (`src/runner.rs`) |
| Guarantees | A calm-regime sim run produces trades (smoke property). | `sim_produces_trades` (`src/runner.rs`) |
| Guarantees | RNG is deterministic for same seed. | `rng::tests::deterministic` (`src/rng.rs`) |
| Non-Goal | No real exchange connectivity, no real-money trading, no order-routing. | No networking/exchange adapters in source |
| Non-Goal | No claim of alpha/P&L edge; metrics are accounting/simulation outputs. | `src/metrics.rs`, `docs/design-notes.md` |
| Non-Goal | No persistence/database; in-memory only (CSV tape export is available via CLI). | `src/tape.rs`, `src/main.rs` |
| Non-Goal | Not a distributed/multi-process system. | Single-process design |

## Verification (exact commands)

```powershell
cargo test --all
cargo run -- --regime calm --steps 200 --seed 42
cargo run -- --bench
cargo run -- --regime volatile --steps 1000 --seed 42 --export-tape tape.csv
```

CI (GitHub Actions, `.github/workflows/ci.yml`): runs on `push`/`pull_request` on `ubuntu-latest` with stable Rust and executes:
```sh
cargo test --all
cargo run -- --regime calm --steps 200 --seed 42
```

## CLI (from `src/main.rs`)
- `crossbook [--regime calm|volatile|trending] [--steps N] [--seed N] [--export-tape out.csv]`
- `crossbook --bench`
- `--help` / `-h`

Defaults (code): `steps=1000`, `seed=42`; default mode runs demo + all 3 regimes + benchmark.

## Known failure modes / limits
- **Market-order remainder is discarded** when book liquidity is insufficient (no resting market orders). See `match_incoming` in `src/book.rs` and `docs/spec.md`.
- **Duplicate order IDs are rejected** (`InvalidPrice` reject path in current code). See `src/book.rs`.
- **No IOC/FOK/post-only/self-trade-prevention** order types/rules. Only limit/market/cancel are implemented.
- **Price/quantity validation is minimal** (rejects `qty==0`, limit `price<=0`); no tick-size/lot-size/min-notional policy.
- **Throughput depends on machine/build mode**; `--bench` prints measured throughput for the local run (`--release` recommended for perf measurement). No benchmark number is guaranteed.
- **Simulation P&L is model-dependent** (seed/regime/strategy parameters) and is not evidence of real-market performance.
- **Strategy is a simple baseline** (`MarketMaker` refreshes quotes each step; no latency/adverse-selection model).

## Artifacts / notes
- Postmortem (design/bugs/decisions): `docs/postmortem.md`
- Release benchmark capture (local run artifact): `reports/bench-release.txt`
- Design notes: `docs/design-notes.md`
- Spec: `docs/spec.md`

## Maintenance status
- **Status:** active prototype / research artifact (v1).
- **Evidence:** initial implementation and hardening commits present in git history; CI configured for tests + demo run.
- **No stability/SLA guarantee.**

## License
MIT (`LICENSE`, Copyright (c) 2026 Patricio Zambrano).

# crossbook

A small, deterministic **limit-order-book matching engine + market simulator** written in Rust (std-only).

`crossbook` builds the core of an exchange-style matching system from scratch: a price–time (FIFO) book, explicit matching rules, a seeded market simulator, a baseline market-making strategy, and an honest evaluation/metrics layer.

> Built to be read and measured: clear invariants, deterministic runs, and no hidden "alpha" claims.

## What it includes

- **Matching engine** — limit / market / cancel, price–time priority, maker-price execution, explicit event tape.
- **Deterministic simulation** — seeded order flow with regimes (`calm`, `volatile`, `trending`).
- **Strategy harness** — pluggable `Strategy` trait + baseline inventory-skewed market maker.
- **Metrics** — trades/volume, position, cash, mark-to-mid equity, max drawdown.
- **Event tape export** — CSV export for inspection/replay analysis.
- **Tests** — invariant tests + randomized fuzz-style sequence (5000 ops) + deterministic sim tests.

## Quick start

```powershell
cargo test
cargo run
cargo run --release
```

### Useful commands

```powershell
# Run one regime
cargo run -- --regime calm --steps 1000 --seed 42

# Export the event tape
cargo run -- --regime volatile --steps 1000 --seed 42 --export-tape tape.csv

# Throughput benchmark
cargo run --release -- --bench
```

## Example (debug, seed=42, 1000 steps/regime)

| Regime   | Mid  | Trades (total / ours) | Position | Equity (mark) | Max drawdown |
|----------|------|-----------------------:|---------:|--------------:|-------------:|
| calm     | 1022 | 2348 / 202             | 31       | 823           | 616          |
| volatile | 1075 | 2634 / 618             | 20       | 2097          | 1290         |
| trending | 1235 | 2513 / 427             | 9        | 4198          | 837          |

Debug benchmark (reference machine): ~150k orders/sec on a fixed 220k-order scenario (19,999 trades, 239,999 events). Use `--release` for real performance numbers.

**Note:** P&L is a wiring sanity check, not evidence of trading edge.

## How matching works

- **Price–time (FIFO):** bids rank by highest price then earliest arrival; asks rank by lowest price then earliest arrival.
- **Limit orders:** cross immediately when possible; any remainder rests on the book.
- **Market orders:** cross until filled or the opposite book is empty; unfilled remainder is discarded (v1 rule).
- **Cancels:** remove a resting order by id; unknown ids produce an explicit reject event.
- **Trade price:** resting maker price.

Full rules and invariants: [`docs/spec.md`](docs/spec.md).  
Design rationale and limits: [`docs/design-notes.md`](docs/design-notes.md).

## Invariants

- No crossed resting book (`best_bid < best_ask`).
- No negative/zero-quantity resting orders.
- Price–time priority is preserved.
- Trade quantities reconcile (no silent overfill).
- Invalid/cancel-unknown operations emit explicit events.
- Deterministic: same input/seed => same events and metrics.

## Project layout

```text
crossbook/
  src/
    main.rs       # CLI, demo, regime runs, benchmark
    lib.rs
    types.rs      # Order/Trade/Event/Side
    book.rs       # matching engine (price-time FIFO)
    rng.rs        # deterministic xorshift64* PRNG
    sim.rs        # seeded order-flow simulator
    strategy.rs   # Strategy trait + baseline market maker
    metrics.rs    # position/cash/equity/drawdown accounting
    runner.rs     # sim + strategy + engine + metrics loop
    tape.rs       # CSV event tape export
  docs/
    spec.md
    design-notes.md
  .github/workflows/ci.yml
  LICENSE
```

## Roadmap

- [ ] Per-event latency percentiles (p50/p99) in release benchmarks
- [ ] Property tests over longer random traces / CI fuzz job
- [ ] IOC / FOK / post-only order types
- [ ] Event tape replay mode
- [ ] Depth snapshot / L2 view
- [ ] Stronger market-maker (quote lifetime, adverse-selection guard)

## License

MIT — see [`LICENSE`](LICENSE).

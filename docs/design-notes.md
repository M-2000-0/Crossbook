# Design Notes

## Why this project
A matching engine is a small system where correctness is visible. The interesting part is not "a trading bot" but the invariants: price–time priority, deterministic execution, and honest accounting under simulated flow.

## Key decisions
- **Integer ticks (i64) for price, u64 for qty.** Avoids floating-point rounding in matching/accounting.
- **Price–time priority with BTreeMap + FIFO queue.** Bids are read from the highest key; asks from the lowest. Each price level is a `VecDeque` to preserve arrival order.
- **Trade at maker price.** Standard for resting-limit books; the incoming order crosses and receives the resting price.
- **Deterministic sequence (`ts`) instead of wall-clock.** Makes runs reproducible and tests stable.
- **Market-order remainder is discarded.** Simple/explicit v1 rule (no resting market orders). Documented rather than hidden.
- **No external dependencies.** The engine, RNG, sim, metrics, and tape are std-only for portability and auditability.

## Invariants enforced/tested
- No crossed book after matching (`best_bid < best_ask`).
- No negative/zero-quantity resting orders.
- Price–time priority (earlier maker at same price fills first).
- Quantity conservation on fills (trade qty <= incoming remaining; totals reconcile).
- Cancel/invalid input produces explicit events (no silent corruption).
- Determinism: same seed/sequence => identical events, trades, and metrics.
- A randomized fuzz-style sequence (5000 ops) asserts book invariants after every operation.

## What the P&L means (and doesn't)
The market-maker P&L is a wiring/behavior sanity check, not proof of alpha. It verifies that fills, inventory, cash, mark-to-mid equity, and drawdown accounting are consistent. A "profitable" regime here only means the naive quoting logic survived that simulated flow; it says nothing about real markets.

## Known limits / next work
- No IOC/FOK/post-only/self-trade prevention.
- Latency measured as bulk throughput, not per-event percentile distribution.
- Strategy is intentionally naive (refresh-each-step quoting).
- No persistence beyond CSV tape export.
- Property tests are built-in randomized invariants, not a full formal proof.

## Bugs/lessons worth noting
- Borrow-checker shape: matching mutates the book and emits events; trades must be constructed before pushing to the event log to avoid overlapping mutable borrows.
- Determinism is a feature: once the event model was explicit, replay/debugging became trivial.
- Accounting needs side-aware fills; adding `taker_side` to `Trade` removed ambiguity.

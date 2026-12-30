# Postmortem / build notes (grounded)

This note documents real design decisions and issues encountered while building `crossbook`. It only references behavior present in the code/tests.

## Decisions (in code)
- **Price–time FIFO with explicit levels:** bids/asks stored in `BTreeMap<price, VecDeque<Order>>` with per-side best selection (`src/book.rs`).
- **Maker-price execution:** trades use the resting order price (`match_incoming` sets `price` from the crossed resting level).
- **Deterministic sequencing:** engine assigns/uses sequence (`next_seq`) for ordering; sim/runner use seeded RNG (`src/rng.rs`, `src/sim.rs`).
- **Explicit event tape:** engine records `Ack/Trade/Cancelled/Rejected` events (`src/types.rs`, `src/book.rs`).
- **Market remainder policy:** unfilled market remainder is not rested (documented in code comment and spec).

## Bugs / issues found and fixed during build
- **Borrow conflict in matching path:** constructing/pushing trade events while mutating book levels required careful scope separation (mutable borrow of level queue vs event push). Fixed by computing trade/fill state inside a narrow scope, then pushing the event after.
- **Determinism/test ergonomics:** initial `next_seq()` borrowing pattern in tests caused borrow-checker errors; fixed by binding sequence before `place()`.
- **Duplicate order IDs:** duplicate IDs are rejected to avoid index corruption.
- **Invalid inputs:** zero-qty and non-positive limit prices are rejected with explicit events.

## Evidence
- Tests: `src/book.rs`, `src/runner.rs`, `src/rng.rs` (see `cargo test --all`).
- CI: `.github/workflows/ci.yml` runs tests and a calm-regime demo.
- Bench artifact: `reports/bench-release.txt` (local release run capture).

## Limits (still true)
- No IOC/FOK/post-only/self-trade prevention.
- No latency percentiles; benchmark reports aggregate throughput for one scenario.
- P&L/metrics are simulation accounting, not trading edge.

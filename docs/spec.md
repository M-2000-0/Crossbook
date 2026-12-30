# matchbook spec (v1)

## Matching rules
- **Price-time priority (FIFO)**.
  - Bids: highest price first; ties broken by earlier arrival (`ts`).
  - Asks: lowest price first; ties broken by earlier arrival (`ts`).
- **Limit order**: matches immediately against resting opposite orders while it crosses; any remainder rests on the book at its limit price.
- **Market order**: matches immediately against the best available opposite prices until filled or the book is empty; any remainder is discarded (no resting market orders).
- **Cancel**: removes a resting order by id; unknown id is rejected.
- **Trade price**: the resting (maker) order's price.

## Crossing condition
- Incoming buy crosses when `buy.price >= best_ask` (or market).
- Incoming sell crosses when `sell.price <= best_bid` (or market).

## Invariants
- Best bid < best ask at rest (no crossed book remains after matching).
- No negative or zero-quantity resting orders.
- Price-time priority is never violated.
- Sum of trade quantities for an incoming order <= incoming quantity.
- Cancel/unknown/invalid inputs produce explicit events (no silent corruption).
- Determinism: same input sequence => same events and final book.

## Event model
- `Ack` — order accepted.
- `Trade { taker, maker, price, qty, ts }` — execution.
- `Cancelled { id, remaining }` — resting order removed.
- `Rejected { id, reason }` — invalid input.

## Current status (M0/M1)
Implemented: limit/market/cancel, price-time matching, deterministic sequence, invariant tests, seeded demo.
Next: simulator (M2), strategy harness + market maker (M3), metrics/bench (M4), writeup (M5).

use crate::rng::Rng;
use crate::types::{Order, Side};

#[derive(Debug, Clone, Copy)]
pub enum Regime {
    Calm,
    Volatile,
    Trending,
}

#[derive(Debug, Clone)]
pub struct SimConfig {
    pub seed: u64,
    pub steps: usize,
    pub start_mid: i64,
    pub tick_size: i64,
    pub regime: Regime,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            seed: 42,
            steps: 500,
            start_mid: 1000,
            tick_size: 1,
            regime: Regime::Calm,
        }
    }
}

/// Generates a deterministic stream of market "noise" orders around a fair price.
/// This simulates external order flow; the strategy's own orders are separate.
pub struct Simulator {
    pub cfg: SimConfig,
    pub rng: Rng,
    pub mid: i64,
    pub step: usize,
    next_id: u64,
}

impl Simulator {
    pub fn new(cfg: SimConfig) -> Self {
        let rng = Rng::new(cfg.seed);
        let mid = cfg.start_mid;
        Self {
            cfg,
            rng,
            mid,
            step: 0,
            next_id: 10_000, // reserve low ids for manual/strategy orders
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Advance one step and return the noise orders to place this step.
    pub fn step(&mut self, ts: u64) -> Vec<Order> {
        if self.step >= self.cfg.steps {
            return vec![];
        }
        self.step += 1;

        let (vol, drift, market_p): (i64, f64, f64) = match self.cfg.regime {
            Regime::Calm => (1, 0.0, 0.10),
            Regime::Volatile => (4, 0.0, 0.25),
            Regime::Trending => (2, 0.15, 0.15),
        };

        // random walk mid
        let shock = self.rng.range_i64(-vol, vol + 1) * self.cfg.tick_size;
        let drift_tick = if self.rng.chance(drift.abs()) {
            drift.signum() as i64 * self.cfg.tick_size
        } else {
            0
        };
        self.mid = (self.mid + shock + drift_tick).max(self.cfg.tick_size);

        let mut out = Vec::new();

        // Add two-sided passive liquidity around mid
        let spread = self.cfg.tick_size * self.rng.range_i64(1, 4);
        let bid_px = self.mid - spread;
        let ask_px = self.mid + spread;
        let bid_qty = self.rng.range_i64(1, 8) as u64;
        let ask_qty = self.rng.range_i64(1, 8) as u64;

        out.push(Order::limit(self.alloc_id(), Side::Buy, bid_px, bid_qty, ts));
        out.push(Order::limit(self.alloc_id(), Side::Sell, ask_px, ask_qty, ts));

        // Occasionally add deeper liquidity
        if self.rng.chance(0.35) {
            let d = self.cfg.tick_size * self.rng.range_i64(2, 6);
            out.push(Order::limit(
                self.alloc_id(),
                Side::Buy,
                self.mid - d,
                self.rng.range_i64(1, 10) as u64,
                ts,
            ));
            out.push(Order::limit(
                self.alloc_id(),
                Side::Sell,
                self.mid + d,
                self.rng.range_i64(1, 10) as u64,
                ts,
            ));
        }

        // Occasional market order (aggressor) to create trades
        if self.rng.chance(market_p) {
            let side = if self.rng.chance(0.5) { Side::Buy } else { Side::Sell };
            let qty = self.rng.range_i64(1, 6) as u64;
            out.push(Order::market(self.alloc_id(), side, qty, ts));
        }

        out
    }

    pub fn done(&self) -> bool {
        self.step >= self.cfg.steps
    }
}

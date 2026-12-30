use crate::rng::Rng;
use crate::types::{Order, OrderId, Side};

#[derive(Debug, Clone)]
pub enum Action {
    Place(Order),
    Cancel(OrderId),
}

pub struct StrategyContext<'a> {
    pub best_bid: Option<i64>,
    pub best_ask: Option<i64>,
    pub mid: i64,
    pub position: i64, // +long, -short
    pub ts: u64,
    pub rng: &'a mut Rng,
}

pub trait Strategy {
    fn name(&self) -> &str;
    fn on_step(&mut self, ctx: &mut StrategyContext<'_>) -> Vec<Action>;
    fn on_fills(&mut self, _fills: &[Fill]) {}
}

#[derive(Debug, Clone)]
pub struct Fill {
    pub side: Side, // side of our order
    pub price: i64,
    pub qty: u64,
}

/// Baseline market maker: quotes both sides around mid, skews for inventory.
pub struct MarketMaker {
    pub order_size: u64,
    pub half_spread: i64,
    pub skew_per_unit: i64,
    pub max_inventory: i64,
    next_id: u64,
    live_bids: Vec<OrderId>,
    live_asks: Vec<OrderId>,
}

impl MarketMaker {
    pub fn new() -> Self {
        Self {
            order_size: 3,
            half_spread: 2,
            skew_per_unit: 1,
            max_inventory: 30,
            next_id: 1, // strategy ids in low range
            live_bids: Vec::new(),
            live_asks: Vec::new(),
        }
    }

    fn alloc(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl Default for MarketMaker {
    fn default() -> Self {
        Self::new()
    }
}

impl Strategy for MarketMaker {
    fn name(&self) -> &str {
        "market-maker-v1"
    }

    fn on_step(&mut self, ctx: &mut StrategyContext<'_>) -> Vec<Action> {
        let mut actions = Vec::new();

        // cancel previous quotes (simple refresh-each-step behavior)
        for id in self.live_bids.drain(..) {
            actions.push(Action::Cancel(id));
        }
        for id in self.live_asks.drain(..) {
            actions.push(Action::Cancel(id));
        }

        // inventory skew: if long, lower prices to encourage selling to us? 
        // standard: skew quotes down when long (sell more aggressively, bid less)
        let skew = (ctx.position * self.skew_per_unit).clamp(-20, 20);
        let bid_px = (ctx.mid - self.half_spread - skew).max(1);
        let ask_px = (ctx.mid + self.half_spread - skew).max(bid_px + 1);

        // don't quote a side that would blow inventory limits
        if ctx.position < self.max_inventory {
            let id = self.alloc();
            let oid = OrderId(id);
            self.live_bids.push(oid);
            actions.push(Action::Place(Order::limit(id, Side::Buy, bid_px, self.order_size, ctx.ts)));
        }
        if ctx.position > -self.max_inventory {
            let id = self.alloc();
            let oid = OrderId(id);
            self.live_asks.push(oid);
            actions.push(Action::Place(Order::limit(id, Side::Sell, ask_px, self.order_size, ctx.ts)));
        }

        actions
    }

    fn on_fills(&mut self, fills: &[Fill]) {
        // remove filled/cancelled ids lazily (we refresh every step anyway)
        if fills.is_empty() {
            return;
        }
    }
}

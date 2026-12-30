use crate::types::{Event, OrderId, Side, Trade};

#[derive(Debug, Clone, Default)]
pub struct Metrics {
    pub trades_total: u64,
    pub trades_ours: u64,
    pub volume_total: u64,
    pub volume_ours: u64,
    pub position: i64, // +long, -short (qty)
    pub cash: i64,     // cash in ticks*qty units
    pub peak_equity: i64,
    pub max_drawdown: i64,
    pub fills: Vec<FillRecord>,
}

#[derive(Debug, Clone)]
pub struct FillRecord {
    pub side: Side,
    pub price: i64,
    pub qty: u64,
    pub ts: u64,
}

impl Metrics {
    pub fn new() -> Self {
        Self::default()
    }

    /// Convention: strategy-owned orders use id < 10_000.
    pub fn is_ours(id: OrderId) -> bool {
        id.0 < 10_000
    }

    pub fn on_event(&mut self, event: &Event) {
        if let Event::Trade(t) = event {
            self.on_trade(t);
        }
    }

    pub fn on_trade(&mut self, t: &Trade) {
        self.trades_total += 1;
        self.volume_total += t.qty;

        if Self::is_ours(t.taker) {
            self.apply_fill(t.taker_side, t.price, t.qty, t.ts);
        }
        if Self::is_ours(t.maker) {
            self.apply_fill(t.taker_side.opposite(), t.price, t.qty, t.ts);
        }
    }

    fn apply_fill(&mut self, side: Side, price: i64, qty: u64, ts: u64) {
        self.trades_ours += 1;
        self.volume_ours += qty;
        let q = qty as i64;
        match side {
            Side::Buy => {
                self.cash -= price * q;
                self.position += q;
            }
            Side::Sell => {
                self.cash += price * q;
                self.position -= q;
            }
        }
        self.fills.push(FillRecord { side, price, qty, ts });
        self.update_equity(price);
    }

    pub fn update_equity(&mut self, mark: i64) {
        let equity = self.equity(mark);
        if equity > self.peak_equity {
            self.peak_equity = equity;
        }
        let dd = self.peak_equity - equity;
        if dd > self.max_drawdown {
            self.max_drawdown = dd;
        }
    }

    pub fn equity(&self, mark: i64) -> i64 {
        self.cash + self.position * mark
    }

    pub fn mark_to_mid(&mut self, mid: i64) {
        self.update_equity(mid);
    }

    pub fn summary(&self, mid: i64) -> String {
        format!(
            "trades_total={}\ntrades_ours={}\nvolume_total={}\nvolume_ours={}\nposition={}\ncash={}\nequity(mark={})={}\nmax_drawdown={}\nfills={}",
            self.trades_total,
            self.trades_ours,
            self.volume_total,
            self.volume_ours,
            self.position,
            self.cash,
            mid,
            self.equity(mid),
            self.max_drawdown,
            self.fills.len(),
        )
    }
}

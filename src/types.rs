#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Side::Buy => Side::Sell,
            Side::Sell => Side::Buy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderType {
    Limit,
    Market,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrderId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub id: OrderId,
    pub side: Side,
    pub kind: OrderType,
    pub price: i64, // limit price in ticks; ignored for market orders
    pub qty: u64,   // remaining quantity
    pub ts: u64,    // arrival sequence (price-time priority)
}

impl Order {
    pub fn limit(id: u64, side: Side, price: i64, qty: u64, ts: u64) -> Self {
        Self {
            id: OrderId(id),
            side,
            kind: OrderType::Limit,
            price,
            qty,
            ts,
        }
    }

    pub fn market(id: u64, side: Side, qty: u64, ts: u64) -> Self {
        Self {
            id: OrderId(id),
            side,
            kind: OrderType::Market,
            price: 0,
            qty,
            ts,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub taker: OrderId,
    pub maker: OrderId,
    pub taker_side: Side,
    pub price: i64,
    pub qty: u64,
    pub ts: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RejectReason {
    ZeroQuantity,
    InvalidPrice,
    UnknownOrder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Ack {
        id: OrderId,
    },
    Trade(Trade),
    Cancelled {
        id: OrderId,
        remaining: u64,
    },
    Rejected {
        id: OrderId,
        reason: RejectReason,
    },
}

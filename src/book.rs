use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::types::{Event, Order, OrderId, OrderType, RejectReason, Side, Trade};

#[derive(Debug, Default)]
pub struct OrderBook {
    // bids: highest price first
    bids: BTreeMap<i64, VecDeque<Order>>,
    // asks: lowest price first
    asks: BTreeMap<i64, VecDeque<Order>>,
    index: HashMap<OrderId, (Side, i64)>, // order id -> (side, price) for cancels
    pub events: Vec<Event>,
    seq: u64,
}

impl OrderBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Next arrival sequence number (deterministic clock).
    pub fn next_seq(&mut self) -> u64 {
        let s = self.seq;
        self.seq += 1;
        s
    }

    pub fn best_bid(&self) -> Option<i64> {
        self.bids.keys().next_back().copied()
    }

    pub fn best_ask(&self) -> Option<i64> {
        self.asks.keys().next().copied()
    }

    pub fn bid_levels(&self) -> impl Iterator<Item = (i64, u64)> + '_ {
        self.bids.iter().rev().map(|(p, q)| (*p, sum_qty(q)))
    }

    pub fn ask_levels(&self) -> impl Iterator<Item = (i64, u64)> + '_ {
        self.asks.iter().map(|(p, q)| (*p, sum_qty(q)))
    }

    pub fn place(&mut self, mut order: Order) {
        if order.qty == 0 {
            self.events.push(Event::Rejected {
                id: order.id,
                reason: RejectReason::ZeroQuantity,
            });
            return;
        }
        if order.kind == OrderType::Limit && order.price <= 0 {
            self.events.push(Event::Rejected {
                id: order.id,
                reason: RejectReason::InvalidPrice,
            });
            return;
        }
        if self.index.contains_key(&order.id) {
            // duplicate id - reject to keep invariants simple
            self.events.push(Event::Rejected {
                id: order.id,
                reason: RejectReason::InvalidPrice,
            });
            return;
        }

        self.events.push(Event::Ack { id: order.id });
        self.match_incoming(&mut order);

        if order.qty > 0 && order.kind == OrderType::Limit {
            let side = order.side;
            let price = order.price;
            self.index.insert(order.id, (side, price));
            self.book_side_mut(side)
                .entry(price)
                .or_default()
                .push_back(order);
        }
        // Market orders with leftover qty are discarded (no resting market orders).
    }

    pub fn cancel(&mut self, id: OrderId) {
        let Some((side, price)) = self.index.remove(&id) else {
            self.events.push(Event::Rejected {
                id,
                reason: RejectReason::UnknownOrder,
            });
            return;
        };
        let book = self.book_side_mut(side);
        if let Some(queue) = book.get_mut(&price) {
            if let Some(pos) = queue.iter().position(|o| o.id == id) {
                let removed = queue.remove(pos).unwrap();
                if queue.is_empty() {
                    book.remove(&price);
                }
                self.events.push(Event::Cancelled {
                    id,
                    remaining: removed.qty,
                });
                return;
            }
        }
        // index said it existed but book didn't - should never happen; treat as unknown
        self.events.push(Event::Rejected {
            id,
            reason: RejectReason::UnknownOrder,
        });
    }

    fn match_incoming(&mut self, incoming: &mut Order) {
        loop {
            if incoming.qty == 0 {
                break;
            }
            let crossed_price = match incoming.side {
                Side::Buy => match self.best_ask() {
                    Some(ask) if incoming.kind == OrderType::Market || incoming.price >= ask => {
                        Some(ask)
                    }
                    _ => None,
                },
                Side::Sell => match self.best_bid() {
                    Some(bid) if incoming.kind == OrderType::Market || incoming.price <= bid => {
                        Some(bid)
                    }
                    _ => None,
                },
            };

            let Some(price) = crossed_price else {
                break;
            };

            // Fill against best maker at this price level (FIFO).
            let maker_side = incoming.side.opposite();
            let (trade, maker_id, maker_empty, level_empty) = {
                let book = self.book_side_mut(maker_side);
                let queue = book.get_mut(&price).expect("crossed price must exist");
                let maker = queue.front_mut().expect("level must not be empty");
                let fill = incoming.qty.min(maker.qty);
                maker.qty -= fill;
                incoming.qty -= fill;
                let trade = Trade {
                    taker: incoming.id,
                    maker: maker.id,
                    taker_side: incoming.side,
                    price, // trade at maker (resting) price
                    qty: fill,
                    ts: incoming.ts,
                };
                let maker_id = maker.id;
                let maker_empty = maker.qty == 0;
                if maker_empty {
                    queue.pop_front();
                }
                let level_empty = queue.is_empty();
                (trade, maker_id, maker_empty, level_empty)
            };

            self.events.push(Event::Trade(trade));

            if maker_empty {
                self.index.remove(&maker_id);
                if level_empty {
                    self.book_side_mut(maker_side).remove(&price);
                }
            }
        }
    }

    fn book_side_mut(&mut self, side: Side) -> &mut BTreeMap<i64, VecDeque<Order>> {
        match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        }
    }
}

fn sum_qty(q: &VecDeque<Order>) -> u64 {
    q.iter().map(|o| o.qty).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Event, Order, OrderId, RejectReason, Side};

    fn trade_count(events: &[Event]) -> usize {
        events.iter().filter(|e| matches!(e, Event::Trade(_))).count()
    }

    fn trades(events: &[Event]) -> Vec<crate::types::Trade> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Trade(t) => Some(t.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn limit_orders_match_by_price_time() {
        let mut b = OrderBook::new();
        // two asks at same price, different times
        let ts = b.next_seq();
        b.place(Order::limit(1, Side::Sell, 100, 5, ts));
        let ts = b.next_seq();
        b.place(Order::limit(2, Side::Sell, 100, 5, ts));
        // incoming buy takes 7 -> fills order 1 fully (5) then order 2 partially (2)
        let ts = b.next_seq();
        b.place(Order::limit(3, Side::Buy, 100, 7, ts));

        let ts = trades(&b.events);
        assert_eq!(ts.len(), 2);
        assert_eq!(ts[0].maker, OrderId(1));
        assert_eq!(ts[0].qty, 5);
        assert_eq!(ts[0].price, 100);
        assert_eq!(ts[1].maker, OrderId(2));
        assert_eq!(ts[1].qty, 2);
        // remaining ask is 3 at 100
        assert_eq!(b.best_ask(), Some(100));
        let levels: Vec<_> = b.ask_levels().collect();
        assert_eq!(levels, vec![(100, 3)]);
    }

    #[test]
    fn no_trade_when_not_crossed() {
        let mut b = OrderBook::new();
        let ts = b.next_seq();
        b.place(Order::limit(1, Side::Sell, 101, 5, ts));
        let ts = b.next_seq();
        b.place(Order::limit(2, Side::Buy, 100, 5, ts));
        assert_eq!(trade_count(&b.events), 0);
        assert_eq!(b.best_bid(), Some(100));
        assert_eq!(b.best_ask(), Some(101));
    }

    #[test]
    fn market_order_walks_book() {
        let mut b = OrderBook::new();
        let ts = b.next_seq();
        b.place(Order::limit(1, Side::Sell, 101, 5, ts));
        let ts = b.next_seq();
        b.place(Order::limit(2, Side::Sell, 102, 5, ts));
        let ts = b.next_seq();
        b.place(Order::market(3, Side::Buy, 8, ts));
        let tr = trades(&b.events);
        assert_eq!(tr.len(), 2);
        assert_eq!(tr[0].price, 101);
        assert_eq!(tr[0].qty, 5);
        assert_eq!(tr[1].price, 102);
        assert_eq!(tr[1].qty, 3);
        assert_eq!(b.best_ask(), Some(102));
        let levels: Vec<_> = b.ask_levels().collect();
        assert_eq!(levels, vec![(102, 2)]);
    }

    #[test]
    fn cancel_removes_order() {
        let mut b = OrderBook::new();
        let ts = b.next_seq();
        b.place(Order::limit(1, Side::Buy, 100, 10, ts));
        b.cancel(OrderId(1));
        assert_eq!(b.best_bid(), None);
        assert!(b.events.iter().any(
            |e| matches!(e, Event::Cancelled { id, remaining } if *id == OrderId(1) && *remaining == 10)
        ));
        // cancel again -> rejected
        b.cancel(OrderId(1));
        assert!(matches!(
            b.events.last(),
            Some(Event::Rejected {
                id,
                reason: RejectReason::UnknownOrder
            }) if *id == OrderId(1)
        ));
    }

    #[test]
    fn rejects_zero_qty_and_bad_price() {
        let mut b = OrderBook::new();
        let ts = b.next_seq();
        b.place(Order::limit(1, Side::Buy, 100, 0, ts));
        let ts = b.next_seq();
        b.place(Order::limit(2, Side::Buy, 0, 10, ts));
        let ts = b.next_seq();
        b.place(Order::limit(3, Side::Buy, -5, 10, ts));
        assert_eq!(trade_count(&b.events), 0);
        assert_eq!(b.best_bid(), None);
        assert!(b.events.iter().all(|e| matches!(e, Event::Rejected { .. })));
    }

    #[test]
    fn invariant_no_negative_and_qty_conserved() {
        let mut b = OrderBook::new();
        let ts = b.next_seq();
        b.place(Order::limit(1, Side::Sell, 100, 10, ts));
        let ts = b.next_seq();
        b.place(Order::limit(2, Side::Sell, 100, 10, ts));
        let ts = b.next_seq();
        b.place(Order::limit(3, Side::Buy, 100, 15, ts));
        let tr = trades(&b.events);
        let total_traded: u64 = tr.iter().map(|t| t.qty).sum();
        assert_eq!(total_traded, 15);
        // remaining on book = 5
        let resting: u64 = b.ask_levels().map(|(_, q)| q).sum();
        assert_eq!(resting, 5);
        // no negative qtys anywhere
        for (_, q) in b.ask_levels().chain(b.bid_levels()) {
            assert!(q > 0);
        }
    }

    #[test]
    fn deterministic_same_sequence_same_result() {
        let run = || {
            let mut b = OrderBook::new();
            let mut seq = 0u64;
            let mut next = || {
                let s = seq;
                seq += 1;
                s
            };
            b.place(Order::limit(1, Side::Sell, 101, 10, next()));
            b.place(Order::limit(2, Side::Buy, 99, 10, next()));
            b.place(Order::limit(3, Side::Buy, 101, 4, next()));
            b.place(Order::market(4, Side::Sell, 2, next()));
            (b.best_bid(), b.best_ask(), b.events.clone())
        };
        let a = run();
        let b = run();
        assert_eq!(a, b);
    }

    #[test]
    fn fuzz_invariants_random_sequence() {
        use crate::rng::Rng;
        let mut rng = Rng::new(12345);
        let mut b = OrderBook::new();
        let mut next_id: u64 = 1;

        for _ in 0..5000 {
            let ts = b.next_seq();
            let roll = rng.range_i64(0, 100);
            if roll < 45 {
                // limit
                let side = if rng.chance(0.5) { Side::Buy } else { Side::Sell };
                let price = rng.range_i64(90, 111); // around 100
                let qty = rng.range_i64(1, 10) as u64;
                b.place(Order::limit(next_id, side, price, qty, ts));
                next_id += 1;
            } else if roll < 70 {
                // market
                let side = if rng.chance(0.5) { Side::Buy } else { Side::Sell };
                let qty = rng.range_i64(1, 10) as u64;
                b.place(Order::market(next_id, side, qty, ts));
                next_id += 1;
            } else if roll < 90 {
                // crossing limit
                let side = if rng.chance(0.5) { Side::Buy } else { Side::Sell };
                let price = if side == Side::Buy { rng.range_i64(100, 115) } else { rng.range_i64(85, 101) };
                let qty = rng.range_i64(1, 10) as u64;
                b.place(Order::limit(next_id, side, price, qty, ts));
                next_id += 1;
            } else {
                // cancel random existing-ish id
                let id = if next_id > 1 { rng.range_i64(1, next_id as i64) as u64 } else { 1 };
                b.cancel(OrderId(id));
            }

            // invariants
            let bid = b.best_bid();
            let ask = b.best_ask();
            if let (Some(bb), Some(ba)) = (bid, ask) {
                assert!(bb < ba, "crossed book: bid={} ask={}", bb, ba);
            }
            for (_, q) in b.bid_levels().chain(b.ask_levels()) {
                assert!(q > 0, "zero qty level");
            }
        }

        // conservation sanity: total traded qty > 0
        let traded: u64 = trades(&b.events).iter().map(|t| t.qty).sum();
        assert!(traded > 0);
    }

}

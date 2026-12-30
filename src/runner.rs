use crate::book::OrderBook;
use crate::metrics::Metrics;
use crate::rng::Rng;
use crate::sim::{SimConfig, Simulator};
use crate::strategy::{Action, Fill, Strategy, StrategyContext};
use crate::types::Event;

#[derive(Debug, Clone)]
pub struct RunReport {
    pub steps: usize,
    pub events: usize,
    pub mid: i64,
    pub metrics: Metrics,
    pub tape: Vec<Event>,
}

pub fn run_sim<S: Strategy>(cfg: SimConfig, mut strategy: S) -> RunReport {
    let mut sim = Simulator::new(cfg.clone());
    let mut book = OrderBook::new();
    let mut metrics = Metrics::new();
    let mut strategy_rng = Rng::new(cfg.seed ^ 0xA5A5_A5A5_A5A5_A5A5);
    let mut processed_events: usize = 0;

    while !sim.done() {
        let ts = book.next_seq();

        // 1) External noise flow
        let noise = sim.step(ts);
        for o in noise {
            book.place(o);
        }

        // 2) Strategy step
        let mut ctx = StrategyContext {
            best_bid: book.best_bid(),
            best_ask: book.best_ask(),
            mid: sim.mid,
            position: metrics.position,
            ts,
            rng: &mut strategy_rng,
        };
        let actions = strategy.on_step(&mut ctx);
        for a in actions {
            match a {
                Action::Place(o) => {
                    book.place(o);
                }
                Action::Cancel(id) => {
                    book.cancel(id);
                }
            }
        }

        // 3) Process new events
        let new_events = book.events.len();
        let mut fills_for_strategy: Vec<Fill> = Vec::new();
        for ev in book.events[processed_events..new_events].iter() {
            metrics.on_event(ev);
            if let Event::Trade(t) = ev {
                if Metrics::is_ours(t.taker) {
                    fills_for_strategy.push(Fill {
                        side: t.taker_side,
                        price: t.price,
                        qty: t.qty,
                    });
                }
                if Metrics::is_ours(t.maker) {
                    // maker side is opposite of taker side
                    let maker_side = t.taker_side.opposite();
                    fills_for_strategy.push(Fill {
                        side: maker_side,
                        price: t.price,
                        qty: t.qty,
                    });
                }
            }
        }
        processed_events = new_events;
        if !fills_for_strategy.is_empty() {
            strategy.on_fills(&fills_for_strategy);
        }

        metrics.mark_to_mid(sim.mid);
    }

    RunReport {
        steps: sim.step,
        events: book.events.len(),
        mid: sim.mid,
        metrics,
        tape: book.events,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Regime, SimConfig};
    use crate::strategy::MarketMaker;

    #[test]
    fn full_sim_is_deterministic() {
        let cfg = SimConfig {
            seed: 42,
            steps: 200,
            start_mid: 1000,
            tick_size: 1,
            regime: Regime::Volatile,
        };
        let a = run_sim(cfg.clone(), MarketMaker::new());
        let b = run_sim(cfg, MarketMaker::new());
        assert_eq!(a.steps, b.steps);
        assert_eq!(a.mid, b.mid);
        assert_eq!(a.events, b.events);
        assert_eq!(a.metrics.trades_total, b.metrics.trades_total);
        assert_eq!(a.metrics.position, b.metrics.position);
        assert_eq!(a.metrics.cash, b.metrics.cash);
        assert_eq!(a.metrics.max_drawdown, b.metrics.max_drawdown);
        assert_eq!(a.metrics.equity(a.mid), b.metrics.equity(b.mid));
    }

    #[test]
    fn sim_produces_trades() {
        let cfg = SimConfig {
            seed: 7,
            steps: 200,
            start_mid: 1000,
            tick_size: 1,
            regime: Regime::Calm,
        };
        let r = run_sim(cfg, MarketMaker::new());
        assert!(r.metrics.trades_total > 0);
        assert!(r.metrics.trades_ours > 0);
        assert!(r.events > 0);
    }
}

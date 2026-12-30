use std::env;
use std::path::PathBuf;
use std::time::Instant;

use crossbook::book::OrderBook;
use crossbook::runner::run_sim;
use crossbook::sim::{Regime, SimConfig};
use crossbook::strategy::MarketMaker;
use crossbook::tape::write_events_csv;
use crossbook::types::{Order, Side};

struct Args {
    regime: Option<Regime>,
    steps: usize,
    seed: u64,
    bench: bool,
    export_tape: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut args = Args {
        regime: None,
        steps: 1000,
        seed: 42,
        bench: false,
        export_tape: None,
    };
    let mut it = env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--regime" => {
                if let Some(v) = it.next() {
                    args.regime = Some(match v.as_str() {
                        "calm" => Regime::Calm,
                        "volatile" => Regime::Volatile,
                        "trending" => Regime::Trending,
                        _ => {
                            eprintln!("unknown regime: {v} (use calm|volatile|trending)");
                            std::process::exit(2);
                        }
                    });
                }
            }
            "--steps" => {
                if let Some(v) = it.next() {
                    args.steps = v.parse().unwrap_or(1000);
                }
            }
            "--seed" => {
                if let Some(v) = it.next() {
                    args.seed = v.parse().unwrap_or(42);
                }
            }
            "--bench" => args.bench = true,
            "--export-tape" => {
                if let Some(v) = it.next() {
                    args.export_tape = Some(PathBuf::from(v));
                }
            }
            "--help" | "-h" => {
                println!("crossbook — limit-order-book matching engine + market simulator");
                println!();
                println!("Usage:");
                println!("  crossbook [--regime calm|volatile|trending] [--steps N] [--seed N] [--export-tape out.csv]");
                println!("  crossbook --bench");
                println!();
                println!("Default: runs engine demo + all 3 regimes + benchmark.");
                std::process::exit(0);
            }
            _ => {
                eprintln!("unknown arg: {a} (try --help)");
                std::process::exit(2);
            }
        }
    }
    args
}

fn main() {
    let args = parse_args();
    println!("crossbook — limit-order-book matching engine + market simulator\n");

    if args.bench {
        bench_engine();
        return;
    }

    if let Some(regime) = args.regime {
        let name = match regime {
            Regime::Calm => "calm",
            Regime::Volatile => "volatile",
            Regime::Trending => "trending",
        };
        let report = run_regime(name, regime, args.seed, args.steps);
        if let Some(path) = args.export_tape {
            if let Err(e) = write_events_csv(&path, &report.tape) {
                eprintln!("failed to write tape {}: {e}", path.display());
                std::process::exit(1);
            }
            println!("tape exported: {} ({} events)", path.display(), report.tape.len());
        }
        return;
    }

    demo_engine();
    println!();
    run_regime("calm", Regime::Calm, args.seed, args.steps);
    run_regime("volatile", Regime::Volatile, args.seed, args.steps);
    run_regime("trending", Regime::Trending, args.seed, args.steps);
    println!();
    bench_engine();
}

fn demo_engine() {
    let mut book = OrderBook::new();
    let place =
        |order_id: u64, side: Side, kind: crossbook::OrderType, price: i64, qty: u64, b: &mut OrderBook| {
            let ts = b.next_seq();
            let o = match kind {
                crossbook::OrderType::Limit => Order::limit(order_id, side, price, qty, ts),
                crossbook::OrderType::Market => Order::market(order_id, side, qty, ts),
            };
            b.place(o);
        };

    place(1, Side::Sell, crossbook::OrderType::Limit, 101, 10, &mut book);
    place(2, Side::Sell, crossbook::OrderType::Limit, 102, 15, &mut book);
    place(3, Side::Buy, crossbook::OrderType::Limit, 99, 10, &mut book);
    place(4, Side::Buy, crossbook::OrderType::Limit, 100, 12, &mut book);
    place(5, Side::Buy, crossbook::OrderType::Limit, 101, 8, &mut book); // crosses
    place(6, Side::Sell, crossbook::OrderType::Market, 0, 15, &mut book); // walks book
    book.cancel(crossbook::OrderId(2));

    println!("=== engine demo ===");
    println!("best bid: {:?}  best ask: {:?}", book.best_bid(), book.best_ask());
    println!("events: {}", book.events.len());
    let trades = book
        .events
        .iter()
        .filter(|e| matches!(e, crossbook::types::Event::Trade(_)))
        .count();
    println!("trades: {}", trades);
}

fn run_regime(name: &str, regime: Regime, seed: u64, steps: usize) -> crossbook::RunReport {
    let cfg = SimConfig {
        seed,
        steps,
        start_mid: 1000,
        tick_size: 1,
        regime,
    };
    let report = run_sim(cfg, MarketMaker::new());
    println!("=== sim: {} (seed={}, steps={}) ===", name, seed, report.steps);
    println!("mid: {}", report.mid);
    println!("events: {}", report.events);
    println!("{}", report.metrics.summary(report.mid));
    println!();
    report
}

fn bench_engine() {
    // Throughput benchmark: deterministic mix of resting + crossing orders.
    let mut book = OrderBook::new();
    let n: u64 = 200_000;
    let start = Instant::now();
    for i in 0..n {
        let ts = book.next_seq();
        let side = if i % 2 == 0 { Side::Buy } else { Side::Sell };
        let price = if side == Side::Buy {
            1000 - (i as i64 % 5)
        } else {
            1001 + (i as i64 % 5)
        };
        book.place(Order::limit(i + 1, side, price, 2, ts));

        if i % 10 == 0 {
            let ts = book.next_seq();
            book.place(Order::market(n + i + 1, Side::Buy, 1, ts));
        }
    }
    let elapsed = start.elapsed();
    let total = n + (n / 10);
    let eps = total as f64 / elapsed.as_secs_f64();
    let trades = book
        .events
        .iter()
        .filter(|e| matches!(e, crossbook::types::Event::Trade(_)))
        .count();
    println!("=== benchmark ===");
    println!("orders placed: {}", total);
    println!("trades: {}", trades);
    println!("events: {}", book.events.len());
    println!("elapsed: {:.3}s", elapsed.as_secs_f64());
    println!("throughput: {:.0} orders/sec", eps);
    println!("note: run with --release for performance measurement");
}

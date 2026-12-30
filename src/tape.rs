use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use crate::types::{Event, Order, Side};

pub fn write_events_csv(path: &Path, events: &[Event]) -> io::Result<()> {
    let mut f = File::create(path)?;
    writeln!(f, "kind,order_id,side,price,qty,ts,maker_id,taker_id,remaining,reason")?;
    for e in events {
        match e {
            Event::Ack { id } => {
                writeln!(f, "ack,{},{},{},{},{},{},{},{},{}", id.0, "", "", "", "", "", "", "", "")?;
            }
            Event::Trade(t) => {
                let side = match t.taker_side {
                    Side::Buy => "buy",
                    Side::Sell => "sell",
                };
                writeln!(
                    f,
                    "trade,{},{},{},{},{},{},{},{},{}",
                    t.taker.0, side, t.price, t.qty, t.ts, t.maker.0, t.taker.0, "", ""
                )?;
            }
            Event::Cancelled { id, remaining } => {
                writeln!(f, "cancel,{},{},{},{},{},{},{},{},{}", id.0, "", "", "", "", "", "", remaining, "")?;
            }
            Event::Rejected { id, reason } => {
                writeln!(f, "reject,{},{},{},{},{},{},{},{},{:?}", id.0, "", "", "", "", "", "", "", reason)?;
            }
        }
    }
    Ok(())
}

pub fn write_orders_csv(path: &Path, orders: &[Order]) -> io::Result<()> {
    let mut f = File::create(path)?;
    writeln!(f, "id,side,kind,price,qty,ts")?;
    for o in orders {
        let side = match o.side { Side::Buy => "buy", Side::Sell => "sell" };
        let kind = match o.kind { crate::types::OrderType::Limit => "limit", crate::types::OrderType::Market => "market" };
        writeln!(f, "{},{},{},{},{},{}", o.id.0, side, kind, o.price, o.qty, o.ts)?;
    }
    Ok(())
}

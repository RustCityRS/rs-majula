//! Rev-647: the Grand Exchange's commands (rs-runec 0.7.6, opcodes 2193-2206).
//!
//! The reads take the client's names and meanings for its own clientscript
//! commands 3903-3913 (647 `ScriptRunner`): a slot's type is 1 for a sell,
//! and it is empty, trading ("stable"), finished or adding when its status
//! is 0, 2, 5 or 1. The server's versions read the active player's slots.

use crate::engine::{ScriptEngine, ScriptPlayer, StockmarketOffer, engine};
use crate::register::OpsRegistry;
use crate::session::EngineHost;
use crate::state::ScriptState;
use crate::util::{get_active_player, pop_obj};
use crate::{ScriptError, active_player_mut, handlers, none};
use rs_ver::TypeId;
use runec::opcodes::*;

/// The sell bit of an offer's state (`StockMarketOffer.get_type`).
const SELL: u8 = 8;

/// The offer in the slot on top of the stack, of the active player (or the
/// `.active_player` a dot command names).
fn offer<E: ScriptEngine + 'static>(s: &mut ScriptState) -> crate::Result<StockmarketOffer> {
    let slot = s.pop_int();
    let player = get_active_player::<E>(s, s.int_operand() != 0)?;
    usize::try_from(slot)
        .ok()
        .and_then(|slot| player.stockmarket_offer(slot))
        .ok_or_else(|| ScriptError::Runtime(format!("no Grand Exchange slot {slot}")))
}

/// Registers the Grand Exchange's commands.
pub fn build<E: ScriptEngine + 'static>() -> OpsRegistry<EngineHost<E>> {
    handlers! { |m|
        // 2196: 0 to buy, 1 to sell.
        none!(m, STOCKMARKET_GETOFFERTYPE => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(i32::from(offer.state & SELL == SELL));
        });
        // 2197: the obj, or -1 for an empty slot.
        none!(m, STOCKMARKET_GETOFFERITEM => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(if offer.state & 7 == 0 { -1 } else { i32::from(offer.obj) });
        });
        // 2198
        none!(m, STOCKMARKET_GETOFFERPRICE => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(offer.price);
        });
        // 2199
        none!(m, STOCKMARKET_GETOFFERCOUNT => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(offer.count);
        });
        // 2200
        none!(m, STOCKMARKET_GETOFFERCOMPLETEDCOUNT => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(offer.completed_count);
        });
        // 2201
        none!(m, STOCKMARKET_GETOFFERCOMPLETEDGOLD => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(offer.completed_gold);
        });
        // 2202
        none!(m, STOCKMARKET_ISOFFEREMPTY => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(i32::from(offer.state & 7 == 0));
        });
        // 2203: the client's 3911, true while the offer trades (status 2).
        none!(m, STOCKMARKET_ISOFFERSTABLE => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(i32::from(offer.state & 7 == 2));
        });
        // 2204
        none!(m, STOCKMARKET_ISOFFERADDING => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(i32::from(offer.state & 7 == 1));
        });
        // 2205
        none!(m, STOCKMARKET_ISOFFERFINISHED => |s| {
            let offer = offer::<E>(s)?;
            s.push_int(i32::from(offer.state & 7 == 5));
        });
        // 2206: the guide price, or -1 for an obj not on the exchange.
        none!(m, STOCKMARKET_GUIDEPRICE => |s| {
            let obj = pop_obj::<E>(s)?.id;
            s.push_int(engine::<E>().guide_price(obj).unwrap_or(-1));
        });
        // 2193: stockmarket_buy(slot, obj, count, price)(boolean).
        active_player_mut!(m, STOCKMARKET_BUY => |s, player| {
            let (slot, obj, count, price) = pop_place::<E>(s)?;
            s.push_int(i32::from(player.stockmarket_place(slot, false, obj, count, price)));
        });
        // 2194: stockmarket_sell(slot, obj, count, price)(boolean).
        active_player_mut!(m, STOCKMARKET_SELL => |s, player| {
            let (slot, obj, count, price) = pop_place::<E>(s)?;
            s.push_int(i32::from(player.stockmarket_place(slot, true, obj, count, price)));
        });
        // 2195: stockmarket_abort(slot)(boolean).
        active_player_mut!(m, STOCKMARKET_ABORT => |s, player| {
            let slot = s.pop_int();
            let aborted = usize::try_from(slot).is_ok_and(|slot| player.stockmarket_abort(slot));
            s.push_int(i32::from(aborted));
        });
    }
}

/// An offer to place, popped as `(slot, obj, count, price)`. A count or
/// price under 1, or a total past what a 32-bit int holds (2011's client
/// shows "Too high!"), is the script's mistake.
fn pop_place<E: ScriptEngine + 'static>(
    s: &mut ScriptState,
) -> crate::Result<(usize, TypeId, i32, i32)> {
    let price = s.pop_int();
    let count = s.pop_int();
    let obj = pop_obj::<E>(s)?.id;
    let slot = s.pop_int();
    if count < 1 || price < 1 || (count as i64) * (price as i64) > i32::MAX as i64 {
        return Err(ScriptError::Runtime(format!(
            "stockmarket offer of {count} at {price} gp"
        )));
    }
    let slot = usize::try_from(slot)
        .map_err(|_| ScriptError::Runtime(format!("no Grand Exchange slot {slot}")))?;
    Ok((slot, obj, count, price))
}

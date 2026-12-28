//! The Grand Exchange's rules, apart from where its book is kept: a
//! player's steps (place, abort, collect) on their slots, and the trade
//! between two offers. The database runs them on the shared book
//! (`stockmarket.rs`, one transaction a save); a world with no database
//! runs them on its own players.
//!
//! 2011's rules (wiki "Grand Exchange", rev 535135, 2011-05-22): offers
//! trade oldest first, at the earlier offer's price; a buyer who offered
//! more gets the difference back. An offer trades bit by bit until it is
//! done.

use crate::stockmarket::StockmarketSlot;

/// Offer slots per player: the 647 client's `SetMemberRank.offers` has six.
pub const SLOTS: usize = 6;

/// Spaces in a slot's collection box: `stockmarket_collect0` is size 2.
pub const COLLECT: usize = 2;

/// The client's offer status (`StockMarketOffer.get_status`, `flags & 7`).
pub mod status {
    /// "Submitting offer...": placed, not yet in the book.
    pub const ADDING: i16 = 1;
    /// In the book, trading.
    pub const TRADING: i16 = 2;
    /// Done: all traded, or aborted.
    pub const FINISHED: i16 = 5;
}

/// The bit of the offer state that marks a sell offer
/// (`StockMarketOffer.get_type`).
pub const SELL: i16 = 8;

/// A player's step on their own slots. The world that holds the player
/// numbers them; the book applies each number once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockmarketOp {
    /// An offer in an empty slot, `count` of `obj` at `price` gp each. The
    /// world has taken the coins or the objs.
    Place {
        slot: i16,
        sell: bool,
        obj: i32,
        count: i32,
        price: i32,
    },
    /// Abort the offer in `slot`: what it has not traded goes to its box.
    Abort { slot: i16 },
    /// `count` of `obj` taken from `slot`'s box into the backpack.
    Take { slot: i16, obj: i32, count: i32 },
}

impl StockmarketOp {
    pub fn slot(&self) -> i16 {
        match *self {
            StockmarketOp::Place { slot, .. }
            | StockmarketOp::Abort { slot }
            | StockmarketOp::Take { slot, .. } => slot,
        }
    }
}

/// What one step did to a player's slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    /// Nothing: the step no longer fits (an abort of a finished offer, a
    /// place on a taken slot, a take of what is not there).
    Nothing,
    /// The slot changed.
    Changed,
    /// The slot now holds a new offer, which trades against the book.
    Placed,
    /// The slot is empty now: its finished offer's box was emptied.
    Cleared,
}

/// An empty box.
pub fn empty_box() -> (Vec<i32>, Vec<i32>) {
    (vec![-1; COLLECT], vec![0; COLLECT])
}

/// Adds `n` of `obj` to a box: onto its stack of `obj`, else into the first
/// empty space. Returns `false` if it has no room.
pub fn put(objs: &mut Vec<i32>, counts: &mut Vec<i32>, obj: i32, n: i32) -> bool {
    objs.resize(COLLECT, -1);
    counts.resize(COLLECT, 0);
    if let Some(i) = objs.iter().position(|&o| o == obj) {
        counts[i] = counts[i].saturating_add(n);
        return true;
    }
    match objs.iter().position(|&o| o == -1) {
        Some(i) => {
            objs[i] = obj;
            counts[i] = n;
            true
        }
        None => false,
    }
}

fn box_empty(slot: &StockmarketSlot) -> bool {
    slot.collect_objs.iter().all(|&o| o == -1)
}

/// Applies one step to `slots` (the player's, any order). `coins` is the
/// coins obj. A placed offer gets `seq`, its place in the book's order.
pub fn apply(
    slots: &mut Vec<StockmarketSlot>,
    op: &StockmarketOp,
    coins: i32,
    seq: i64,
) -> Applied {
    let at = slots.iter().position(|s| s.slot == op.slot());
    match *op {
        StockmarketOp::Place {
            slot,
            sell,
            obj,
            count,
            price,
        } => {
            if at.is_some() || !(0..SLOTS as i16).contains(&slot) || count < 1 || price < 1 {
                return Applied::Nothing;
            }
            let (collect_objs, collect_counts) = empty_box();
            slots.push(StockmarketSlot {
                slot,
                state: status::TRADING | if sell { SELL } else { 0 },
                obj,
                price,
                count,
                completed_count: 0,
                completed_gold: 0,
                seq,
                collect_objs,
                collect_counts,
                rev: 0,
            });
            slots.sort_by_key(|s| s.slot);
            Applied::Placed
        }
        StockmarketOp::Abort { .. } => {
            let Some(s) = at.map(|i| &mut slots[i]) else {
                return Applied::Nothing;
            };
            if s.state & 7 != status::TRADING {
                return Applied::Nothing;
            }
            let left = (s.count - s.completed_count).max(0);
            let (obj, n) = if s.state & SELL == SELL {
                (s.obj, left)
            } else {
                (
                    coins,
                    (left as i64 * s.price as i64).min(i32::MAX as i64) as i32,
                )
            };
            if n > 0 && !put(&mut s.collect_objs, &mut s.collect_counts, obj, n) {
                return Applied::Nothing;
            }
            s.state = status::FINISHED | (s.state & SELL);
            Applied::Changed
        }
        StockmarketOp::Take { obj, count, .. } => {
            let Some(i) = at else {
                return Applied::Nothing;
            };
            let s = &mut slots[i];
            let Some(space) = s.collect_objs.iter().position(|&o| o == obj) else {
                return Applied::Nothing;
            };
            let taken = count.clamp(0, s.collect_counts[space]);
            if taken == 0 {
                return Applied::Nothing;
            }
            s.collect_counts[space] -= taken;
            if s.collect_counts[space] == 0 {
                s.collect_objs[space] = -1;
            }
            if s.state & 7 == status::FINISHED && box_empty(s) {
                slots.remove(i);
                return Applied::Cleared;
            }
            Applied::Changed
        }
    }
}

/// Whether `new` trades with `resting`, an offer placed before it: the same
/// obj, one to buy and one to sell, both trading, and the buyer's price at
/// least the seller's.
pub fn crosses(new: &StockmarketSlot, resting: &StockmarketSlot) -> bool {
    let trading = |s: &StockmarketSlot| s.state & 7 == status::TRADING;
    let sell = |s: &StockmarketSlot| s.state & SELL == SELL;
    if !trading(new) || !trading(resting) || new.obj != resting.obj || sell(new) == sell(resting) {
        return false;
    }
    let (buy, sale) = if sell(new) {
        (resting, new)
    } else {
        (new, resting)
    };
    buy.price >= sale.price && remaining(new) > 0 && remaining(resting) > 0
}

/// How many an offer still has to trade.
pub fn remaining(s: &StockmarketSlot) -> i32 {
    (s.count - s.completed_count).max(0)
}

/// One trade between two offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    pub count: i32,
    /// The price each: the earlier offer's.
    pub price: i32,
}

/// Trades `new` with `resting`, which was placed before it and crosses it:
/// as many as both still have, at `resting`'s price. The buyer's box gets
/// the objs, and coins for the difference if they offered more; the
/// seller's gets the coins. An offer with nothing left is finished.
pub fn trade(new: &mut StockmarketSlot, resting: &mut StockmarketSlot, coins: i32) -> Trade {
    let price = resting.price;
    let count = remaining(new).min(remaining(resting));
    let gold = (count as i64 * price as i64).min(i32::MAX as i64) as i32;
    for s in [&mut *new, &mut *resting] {
        s.completed_count += count;
        s.completed_gold = s.completed_gold.saturating_add(gold);
        if s.state & SELL == SELL {
            put(&mut s.collect_objs, &mut s.collect_counts, coins, gold);
        } else {
            let change = (count as i64 * (s.price - price) as i64).min(i32::MAX as i64) as i32;
            if change > 0 {
                put(&mut s.collect_objs, &mut s.collect_counts, coins, change);
            }
            put(&mut s.collect_objs, &mut s.collect_counts, s.obj, count);
        }
        if remaining(s) == 0 {
            s.state = status::FINISHED | (s.state & SELL);
        }
    }
    Trade { count, price }
}

/// Trades the offers of one obj that cross. `offers` is in the book's order,
/// oldest first: each offer, from the oldest on, trades with the ones placed
/// before it, oldest first, at their price, until it is done. Returns the
/// offers that traded.
pub fn match_offers(offers: &mut [StockmarketSlot], coins: i32) -> Vec<usize> {
    let mut traded = std::collections::BTreeSet::new();
    for b in 1..offers.len() {
        let (older, newer) = offers.split_at_mut(b);
        let new = &mut newer[0];
        for (a, resting) in older.iter_mut().enumerate() {
            if remaining(new) == 0 {
                break;
            }
            if crosses(new, resting) {
                trade(new, resting, coins);
                traded.insert(a);
                traded.insert(b);
            }
        }
    }
    traded.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COINS: i32 = 995;
    const COAL: i32 = 453;

    fn place(
        slots: &mut Vec<StockmarketSlot>,
        slot: i16,
        sell: bool,
        count: i32,
        price: i32,
        seq: i64,
    ) {
        let op = StockmarketOp::Place {
            slot,
            sell,
            obj: COAL,
            count,
            price,
        };
        assert_eq!(apply(slots, &op, COINS, seq), Applied::Placed);
    }

    fn boxed(s: &StockmarketSlot) -> Vec<(i32, i32)> {
        s.collect_objs
            .iter()
            .zip(&s.collect_counts)
            .map(|(&o, &n)| (o, n))
            .collect()
    }

    #[test]
    fn a_trade_is_at_the_earlier_offers_price_and_the_buyer_gets_the_difference() {
        let (mut seller, mut buyer) = (Vec::new(), Vec::new());
        place(&mut seller, 0, true, 10, 200, 1);
        place(&mut buyer, 0, false, 4, 214, 2);
        assert!(crosses(&buyer[0], &seller[0]));
        let t = trade(&mut buyer[0], &mut seller[0], COINS);
        assert_eq!(
            t,
            Trade {
                count: 4,
                price: 200
            }
        );
        assert_eq!(buyer[0].state, status::FINISHED);
        assert_eq!(
            (buyer[0].completed_count, buyer[0].completed_gold),
            (4, 800)
        );
        assert_eq!(
            boxed(&buyer[0]),
            [(COINS, 56), (COAL, 4)],
            "change, then the coal"
        );
        assert_eq!(seller[0].state, status::TRADING | SELL, "6 still to sell");
        assert_eq!(boxed(&seller[0]), [(COINS, 800), (-1, 0)]);
    }

    #[test]
    fn a_buy_placed_first_sets_the_price() {
        let (mut buyer, mut seller) = (Vec::new(), Vec::new());
        place(&mut buyer, 0, false, 5, 230, 1);
        place(&mut seller, 0, true, 5, 200, 2);
        let t = trade(&mut seller[0], &mut buyer[0], COINS);
        assert_eq!(t.price, 230);
        assert_eq!(boxed(&buyer[0]), [(COAL, 5), (-1, 0)], "no change");
        assert_eq!(boxed(&seller[0]), [(COINS, 1150), (-1, 0)]);
    }

    #[test]
    fn offers_that_do_not_cross_do_not_trade() {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        place(&mut a, 0, true, 5, 300, 1);
        place(&mut b, 0, false, 5, 299, 2);
        assert!(
            !crosses(&b[0], &a[0]),
            "buying for less than the seller asks"
        );
        place(&mut a, 1, false, 5, 300, 3);
        assert!(!crosses(&b[0], &a[1]), "two buys");
    }

    #[test]
    fn an_abort_returns_what_was_not_traded() {
        let mut s = Vec::new();
        place(&mut s, 2, false, 100, 200, 1);
        s[0].completed_count = 30;
        assert_eq!(
            apply(&mut s, &StockmarketOp::Abort { slot: 2 }, COINS, 0),
            Applied::Changed
        );
        assert_eq!(s[0].state, status::FINISHED);
        assert_eq!(boxed(&s[0]), [(COINS, 14_000), (-1, 0)]);
        assert_eq!(
            apply(&mut s, &StockmarketOp::Abort { slot: 2 }, COINS, 0),
            Applied::Nothing,
            "finished: no second refund"
        );
    }

    #[test]
    fn taking_the_last_of_a_finished_offers_box_clears_the_slot() {
        let mut s = Vec::new();
        place(&mut s, 1, true, 3, 100, 1);
        apply(&mut s, &StockmarketOp::Abort { slot: 1 }, COINS, 0);
        let take = |count| StockmarketOp::Take {
            slot: 1,
            obj: COAL,
            count,
        };
        assert_eq!(
            apply(&mut s, &take(5), COINS, 0),
            Applied::Cleared,
            "takes only what is there"
        );
        assert!(s.is_empty());
        assert_eq!(apply(&mut s, &take(1), COINS, 0), Applied::Nothing);
    }

    #[test]
    fn the_oldest_offer_trades_first_until_the_new_one_is_done() {
        let mut book = Vec::new();
        // Two sellers at 210 and 190, placed in that order, then a buyer.
        place(&mut book, 0, true, 3, 210, 1);
        place(&mut book, 1, true, 3, 190, 2);
        place(&mut book, 2, false, 4, 220, 3);
        assert_eq!(match_offers(&mut book, COINS), [0, 1, 2]);
        assert_eq!(
            book[0].completed_count, 3,
            "the older seller first, though dearer"
        );
        assert_eq!(book[1].completed_count, 1);
        assert_eq!(book[2].completed_count, 4);
        assert_eq!(book[2].completed_gold, 3 * 210 + 190);
        assert_eq!(boxed(&book[2]), [(COINS, 3 * 10 + 30), (COAL, 4)]);
        assert_eq!(
            match_offers(&mut book, COINS),
            Vec::<usize>::new(),
            "nothing left to cross"
        );
    }

    #[test]
    fn a_place_on_a_taken_slot_does_nothing() {
        let mut s = Vec::new();
        place(&mut s, 0, true, 3, 100, 1);
        let again = StockmarketOp::Place {
            slot: 0,
            sell: false,
            obj: COAL,
            count: 1,
            price: 1,
        };
        assert_eq!(apply(&mut s, &again, COINS, 2), Applied::Nothing);
        assert_eq!(s.len(), 1);
    }
}

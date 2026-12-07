//! The Grand Exchange's offers (rev 647).
//!
//! Every player has six offer slots, each with a two-space collection box
//! (invs `stockmarket_collect0`-`5`, which the clientscripts read through
//! enum 1079).
//!
//! The database is the one book every world shares, as 2011's one Grand
//! Exchange served every world. A player's slots are read with their save
//! when they log in. While they play, what they do to their slots (place,
//! abort, collect) is a numbered step, sent with their next save; the
//! database applies each step once, trades new offers against the book, and
//! answers with its copy of the slots (`rs_db::stockbook`). Another world's
//! trade with one of their offers reaches this world as a Postgres NOTIFY,
//! and the database's new copy follows. The player sees the database's copy
//! with their own unapplied steps on top ([`StockBook::shown`]). A world
//! without a database keeps its own book ([`LocalBook`]) under the same
//! rules.
//!
//! While a player is online, their collection boxes are ordinary invs that
//! scripts take from; each tick's takes become steps. The
//! client learns a slot's offer from UPDATE_STOCKMARKET_SLOT: all six at
//! login and on a reconnect, and a slot whenever it changes.

use crate::active_player::ActivePlayer;
use crate::core::Engine;
use rs_db::stockbook::{self, Applied};
use rs_db::{StockmarketOp, StockmarketSlot, StockmarketState};
use rs_inv::{Inventory, StackMode};
use rs_io::Packet;
use rs_pack::cache::CacheStore;
use rs_protocol::network::game::server::update_stockmarket_slot::UpdateStockmarketSlot;
use rs_ver::TypeId;
use rustc_hash::FxHashMap;
use std::sync::OnceLock;

/// Offer slots per player: the client's `SetMemberRank.offers` has six.
pub const SLOTS: usize = 6;

/// Spaces in a slot's collection box: `stockmarket_collect0` is size 2.
pub const COLLECT: usize = 2;

/// The client's offer status (`StockMarketOffer.get_status`, `flags & 7`).
pub mod status {
    /// `stockmarket_isofferadding`: "Submitting offer...".
    pub const ADDING: u8 = 1;
    /// `stockmarket_isofferstable`: trading, the progress bar part full.
    pub const IN_PROGRESS: u8 = 2;
    /// `stockmarket_isofferfinished`: "Completed", or "Aborted" when fewer
    /// than all were traded.
    pub const FINISHED: u8 = 5;
}

/// The bit of the offer state that marks a sell offer
/// (`StockMarketOffer.get_type`).
pub const SELL: u8 = 8;

/// One offer, as the client draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StockOffer {
    /// The status (see [`status`]), with [`SELL`] for a sell offer.
    pub state: u8,
    pub obj: u16,
    /// The price each.
    pub price: i32,
    /// How many to trade.
    pub count: i32,
    /// How many have traded so far.
    pub completed_count: i32,
    /// The coins those came to.
    pub completed_gold: i32,
    /// When it was placed: first come, first served.
    pub seq: u64,
}

/// A slot: its offer, if any, and its collection box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StockSlot {
    pub offer: Option<StockOffer>,
    /// `(obj, count)` per space.
    pub collect: [Option<(u16, i32)>; COLLECT],
}

impl StockSlot {
    /// Holds no offer and nothing to collect.
    pub fn is_empty(&self) -> bool {
        self.offer.is_none() && self.collect.iter().all(Option::is_none)
    }

    /// The slot packet that shows this slot as slot `slot`.
    pub fn packet(&self, slot: u8) -> UpdateStockmarketSlot {
        let o = self.offer.unwrap_or_default();
        UpdateStockmarketSlot {
            slot,
            state: o.state,
            obj: o.obj,
            price: o.price,
            count: o.count,
            completed_count: o.completed_count,
            completed_gold: o.completed_gold,
        }
    }

    pub(crate) fn to_row(self, slot: usize) -> StockmarketSlot {
        let o = self.offer.unwrap_or_default();
        StockmarketSlot {
            slot: slot as i16,
            state: o.state.into(),
            obj: o.obj.into(),
            price: o.price,
            count: o.count,
            completed_count: o.completed_count,
            completed_gold: o.completed_gold,
            seq: o.seq as i64,
            collect_objs: self
                .collect
                .iter()
                .map(|c| c.map_or(-1, |(obj, _)| obj.into()))
                .collect(),
            collect_counts: self
                .collect
                .iter()
                .map(|c| c.map_or(0, |(_, count)| count))
                .collect(),
            rev: 0,
        }
    }

    fn from_row(row: &StockmarketSlot) -> Self {
        let offer = (row.state != 0).then_some(StockOffer {
            state: row.state as u8,
            obj: row.obj as u16,
            price: row.price,
            count: row.count,
            completed_count: row.completed_count,
            completed_gold: row.completed_gold,
            seq: row.seq as u64,
        });
        let mut collect = [None; COLLECT];
        for (i, space) in collect.iter_mut().enumerate() {
            let obj = row.collect_objs.get(i).copied().unwrap_or(-1);
            let count = row.collect_counts.get(i).copied().unwrap_or(0);
            if obj >= 0 && count > 0 {
                *space = Some((obj as u16, count));
            }
        }
        Self { offer, collect }
    }
}

/// A player's slots as `stockmarket_slots` rows: the ones that hold
/// something.
pub fn to_rows(slots: &[StockSlot; SLOTS]) -> Vec<StockmarketSlot> {
    slots
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.is_empty())
        .map(|(i, s)| s.to_row(i))
        .collect()
}

/// A player's slots from their rows. A row for a slot past the sixth is
/// ignored.
pub fn from_rows(rows: &[StockmarketSlot]) -> [StockSlot; SLOTS] {
    let mut slots = [StockSlot::default(); SLOTS];
    for row in rows {
        if let Some(slot) = slots.get_mut(row.slot as usize) {
            *slot = StockSlot::from_row(row);
        }
    }
    slots
}

/// Writes a player's book to a `.sav` file. v11: the book's copy of the
/// slots that hold something, a count then
/// [`SAV_STOCKMARKET_SLOT_BYTES`](crate::save::SAV_STOCKMARKET_SLOT_BYTES)
/// each. v12: then the book's `op_seq` and `rev`, and the steps it has not
/// applied, a count then
/// [`SAV_STOCKMARKET_OP_BYTES`](crate::save::SAV_STOCKMARKET_OP_BYTES) each.
pub fn write_binary(sav: &mut Packet, book: &StockBook) {
    let slots = from_rows(&book.state.slots);
    let held: Vec<(usize, &StockSlot)> = slots
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.is_empty())
        .collect();
    sav.p1(held.len() as u8);
    for (i, slot) in held {
        let o = slot.offer.unwrap_or_default();
        sav.p1(i as u8);
        sav.p1(o.state);
        sav.p2(o.obj);
        sav.p4(o.price);
        sav.p4(o.count);
        sav.p4(o.completed_count);
        sav.p4(o.completed_gold);
        sav.p8(o.seq as i64);
        for space in slot.collect {
            let (obj, count) = space.unwrap_or((u16::MAX, 0));
            sav.p2(obj);
            sav.p4(count);
        }
    }
    sav.p8(book.state.op_seq);
    sav.p8(book.state.rev);
    sav.p2(book.ops.len() as u16);
    for (n, op) in &book.ops {
        let (kind, slot, sell, obj, count, price) = match *op {
            StockmarketOp::Place {
                slot,
                sell,
                obj,
                count,
                price,
            } => (0, slot, sell, obj, count, price),
            StockmarketOp::Abort { slot } => (1, slot, false, 0, 0, 0),
            StockmarketOp::Take { slot, obj, count } => (2, slot, false, obj, count, 0),
        };
        sav.p8(*n);
        sav.p1(kind);
        sav.p1(slot as u8);
        sav.p1(sell as u8);
        sav.p4(obj);
        sav.p4(count);
        sav.p4(price);
    }
}

/// Reads what [`write_binary`] wrote in a `.sav` of `version`. A v11 file's
/// slots were the player's whole truth then, and its book has no steps.
pub fn read_binary(sav: &mut Packet, version: u16) -> StockBook {
    let mut slots = [StockSlot::default(); SLOTS];
    for _ in 0..sav.g1() {
        let i = sav.g1() as usize;
        let state = sav.g1();
        let offer = StockOffer {
            state,
            obj: sav.g2(),
            price: sav.g4s(),
            count: sav.g4s(),
            completed_count: sav.g4s(),
            completed_gold: sav.g4s(),
            seq: sav.g8s() as u64,
        };
        let mut collect = [None; COLLECT];
        for space in collect.iter_mut() {
            let (obj, count) = (sav.g2(), sav.g4s());
            if obj != u16::MAX && count > 0 {
                *space = Some((obj, count));
            }
        }
        if let Some(slot) = slots.get_mut(i) {
            *slot = StockSlot {
                offer: (state != 0).then_some(offer),
                collect,
            };
        }
    }
    let mut state = StockmarketState {
        slots: to_rows(&slots),
        ..Default::default()
    };
    let mut ops = Vec::new();
    if version >= 12 {
        state.op_seq = sav.g8s();
        state.rev = sav.g8s();
        for _ in 0..sav.g2() {
            let n = sav.g8s();
            let (kind, slot, sell) = (sav.g1(), sav.g1() as i16, sav.g1() != 0);
            let (obj, count, price) = (sav.g4s(), sav.g4s(), sav.g4s());
            let op = match kind {
                0 => StockmarketOp::Place {
                    slot,
                    sell,
                    obj,
                    count,
                    price,
                },
                1 => StockmarketOp::Abort { slot },
                _ => StockmarketOp::Take { slot, obj, count },
            };
            ops.push((n, op));
        }
    }
    let last_op = ops
        .last()
        .map_or(state.op_seq, |(n, _)| *n)
        .max(state.op_seq);
    StockBook {
        state,
        ops,
        last_op,
    }
}

/// The six collection-box invs, slot by slot: each one's id and size.
pub fn collect_invs(cache: &CacheStore) -> &'static [Option<(TypeId, usize)>; SLOTS] {
    static INVS: OnceLock<[Option<(TypeId, usize)>; SLOTS]> = OnceLock::new();
    INVS.get_or_init(|| {
        std::array::from_fn(|slot| {
            cache
                .invs
                .get_by_debugname(&format!("stockmarket_collect{slot}"))
                .map(|inv| (inv.id, inv.size as usize))
        })
    })
}

/// Fills `inv` with collection box `collect`.
fn fill(inv: &mut Inventory, collect: &[Option<(u16, i32)>; COLLECT]) {
    for (i, space) in collect.iter().enumerate() {
        match space {
            Some((obj, count)) => inv.set(i as u16, TypeId::new(*obj), *count as u32),
            None => {
                if inv.get(i as u16).is_some() {
                    inv.delete_slot(i as u16);
                }
            }
        }
    }
}

/// A collection box as `inv` holds it.
fn read(inv: &Inventory) -> [Option<(u16, i32)>; COLLECT] {
    std::array::from_fn(|i| {
        inv.get(i as u16)
            .filter(|item| item.num > 0)
            .map(|item| (item.obj.g2(), item.num.min(i32::MAX as u32) as i32))
    })
}

/// What this world knows of a player's slots: the book's copy, the newest
/// it has been told about, and the player's steps the book has not applied
/// yet. The player sees the two together ([`StockBook::shown`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StockBook {
    pub state: StockmarketState,
    /// Numbered steps, oldest first.
    pub ops: Vec<(i64, StockmarketOp)>,
    /// The number of the player's last step.
    pub last_op: i64,
}

impl StockBook {
    /// The book's copy as `state` (at login).
    pub fn new(state: StockmarketState) -> Self {
        let last_op = state.op_seq;
        Self {
            state,
            ops: Vec::new(),
            last_op,
        }
    }

    /// The slots as the player sees them: the book's copy with their steps
    /// on top. A placed offer shows as being submitted until the book has
    /// it. An abort shows once the book has applied it, with what the book
    /// gives back: a box never shows more than the book holds, so nothing
    /// can be collected twice.
    pub fn shown(&self) -> [StockSlot; SLOTS] {
        let mut rows = self.state.slots.clone();
        for (_, op) in &self.ops {
            if matches!(op, StockmarketOp::Abort { .. }) {
                continue;
            }
            if stockbook::apply(&mut rows, op, coins(), 0) == Applied::Placed
                && let Some(row) = rows.iter_mut().find(|r| r.slot == op.slot())
            {
                row.state = stockbook::status::ADDING | (row.state & stockbook::SELL);
            }
        }
        from_rows(&rows)
    }

    /// Numbers `op` and keeps it until the book applies it.
    fn step(&mut self, op: StockmarketOp) {
        self.last_op += 1;
        self.ops.push((self.last_op, op));
    }

    /// Takes `state` if it is newer than the copy held, slot by slot, and
    /// drops the steps it has applied. Returns whether anything changed.
    pub fn take(&mut self, state: StockmarketState) -> bool {
        let newer = state.newer_than(&self.state);
        if state.rev > self.state.rev {
            self.state = state;
        } else if let Some(newer) = &newer {
            for &slot in newer {
                self.state.slots.retain(|s| s.slot != slot);
                if let Some(row) = state.slots.iter().find(|s| s.slot == slot) {
                    self.state.slots.push(row.clone());
                }
            }
            self.state.slots.sort_by_key(|s| s.slot);
        }
        // The steps the copy held now has applied are in it.
        let applied = self.state.op_seq;
        let pending = self.ops.len();
        self.ops.retain(|(n, _)| *n > applied);
        self.last_op = self.last_op.max(applied);
        newer.is_some() || self.ops.len() != pending
    }
}

/// The coins obj, which trades and refunds pay in (set from the cache when
/// the engine starts: [`set_coins`]).
static COINS: OnceLock<i32> = OnceLock::new();

/// Records the coins obj.
pub fn set_coins(cache: &CacheStore) {
    if let Some(obj) = cache.objs.get_by_debugname("coins") {
        set_coins_obj(obj.id.g2().into());
    }
}

/// Records `obj` as the coins obj (once; later calls change nothing).
pub fn set_coins_obj(obj: i32) {
    let _ = COINS.set(obj);
}

/// The coins obj.
pub fn coins() -> i32 {
    COINS.get().copied().unwrap_or(-1)
}

impl ActivePlayer {
    /// Shows every slot: its offer to the client, and its collection box in
    /// its inv.
    pub(crate) fn stockmarket_show(&mut self, invs: &[Option<(TypeId, usize)>; SLOTS]) {
        let slots = self.stockmarket;
        for (i, (slot, inv)) in slots.iter().zip(invs).enumerate() {
            self.stockmarket_show_slot(i, slot, *inv);
        }
    }

    /// Shows slot `i` as `slot`.
    pub(crate) fn stockmarket_show_slot(
        &mut self,
        i: usize,
        slot: &StockSlot,
        inv: Option<(TypeId, usize)>,
    ) {
        self.write(slot.packet(i as u8));
        if let Some((id, size)) = inv {
            let inv = self
                .player
                .invs
                .entry(id)
                .or_insert_with(|| Inventory::with_stack_mode(size, StackMode::Always));
            fill(inv, &slot.collect);
        }
    }

    /// Shows the slots that the book's copy or a step changed. What scripts
    /// took from the boxes since they were last shown becomes steps first,
    /// as a box shown again is filled again.
    fn stockmarket_refresh(&mut self, invs: &[Option<(TypeId, usize)>; SLOTS]) {
        for op in self.stockmarket_box_takes(invs) {
            self.stockmarket_book.step(op);
            self.stockmarket_save = true;
        }
        let shown = self.stockmarket_book.shown();
        for (i, slot) in shown.iter().enumerate() {
            if *slot != self.stockmarket[i] {
                self.stockmarket[i] = *slot;
                self.stockmarket_show_slot(i, slot, invs[i]);
            }
        }
    }

    /// A step on the player's slots: kept until the book applies it, and
    /// sent with a save on the next tick.
    fn stockmarket_step(&mut self, op: StockmarketOp) {
        self.stockmarket_book.step(op);
        self.stockmarket_save = true;
        self.stockmarket_refresh(collect_invs(crate::core::engine().cache));
    }

    /// Places an offer in slot `slot`, `count` of `obj` at `price` gp each,
    /// to buy or to `sell`. The slot must be empty: no offer and nothing to
    /// collect. It shows as being submitted ("Submitting offer..." in 2011's
    /// window) until the book has it. Returns whether it was placed.
    pub(crate) fn stockmarket_place_offer(
        &mut self,
        slot: usize,
        sell: bool,
        obj: u16,
        count: i32,
        price: i32,
    ) -> bool {
        if !self.stockmarket.get(slot).is_some_and(StockSlot::is_empty) {
            return false;
        }
        self.stockmarket_step(StockmarketOp::Place {
            slot: slot as i16,
            sell,
            obj: obj.into(),
            count,
            price,
        });
        true
    }

    /// Aborts the offer in slot `slot`: once the book has applied it, the
    /// offer is finished and what it has not traded is in its box. Returns
    /// `false` if the slot has no offer still trading, or one already being
    /// aborted.
    pub(crate) fn stockmarket_abort_offer(&mut self, slot: usize) -> bool {
        let trading = self
            .stockmarket
            .get(slot)
            .and_then(|s| s.offer)
            .is_some_and(|o| o.state & 7 != status::FINISHED);
        let aborting =
            self.stockmarket_book.ops.iter().any(
                |(_, op)| matches!(*op, StockmarketOp::Abort { slot: s } if s as usize == slot),
            );
        if !trading || aborting {
            return false;
        }
        self.stockmarket_step(StockmarketOp::Abort { slot: slot as i16 });
        true
    }

    /// What scripts took from the collection boxes since the slots were
    /// last shown: each a step, in slot order.
    pub(crate) fn stockmarket_box_takes(
        &self,
        invs: &[Option<(TypeId, usize)>; SLOTS],
    ) -> Vec<StockmarketOp> {
        let mut takes = Vec::new();
        for (i, id) in invs.iter().enumerate() {
            let Some(inv) = id.and_then(|(id, _)| self.player.invs.get(&id)) else {
                continue;
            };
            let now = read(inv);
            for (obj, had) in self.stockmarket[i].collect.iter().flatten() {
                let left: i32 = now
                    .iter()
                    .flatten()
                    .filter(|(o, _)| o == obj)
                    .map(|(_, n)| *n)
                    .sum();
                if left < *had {
                    takes.push(StockmarketOp::Take {
                        slot: i as i16,
                        obj: (*obj).into(),
                        count: had - left,
                    });
                }
            }
        }
        takes
    }

    /// The player's steps for a save: the ones kept, then what scripts took
    /// from the boxes this tick, numbered as [`Engine::stockmarket_sync`]
    /// will number them.
    pub(crate) fn stockmarket_ops_now(
        &self,
        invs: &[Option<(TypeId, usize)>; SLOTS],
    ) -> Vec<(i64, StockmarketOp)> {
        let mut ops = self.stockmarket_book.ops.clone();
        let mut n = self.stockmarket_book.last_op;
        for op in self.stockmarket_box_takes(invs) {
            n += 1;
            ops.push((n, op));
        }
        ops
    }

    /// Takes the book's copy `state` if it is newer, and tells the player
    /// what changed ([`news`]). `name` names an obj.
    pub(crate) fn stockmarket_take(
        &mut self,
        state: StockmarketState,
        invs: &[Option<(TypeId, usize)>; SLOTS],
        name: impl Fn(u16) -> String,
    ) {
        let before = self.stockmarket;
        if !self.stockmarket_book.take(state) {
            return;
        }
        self.stockmarket_refresh(invs);
        for (kind, text) in news(&before, &self.stockmarket, name) {
            self.message_game_typed(kind, &text);
        }
    }
}

/// The book of a world without a database (a local server, the tests): its
/// own players' slots, kept under the same rules as the database's book
/// (`rs_db::stockbook`). A save applies a player's steps here at once; the
/// players it changed hear of it on the next tick, as from the database.
#[derive(Debug, Default)]
pub struct LocalBook {
    players: FxHashMap<u64, StockmarketState>,
    seq: i64,
    rev: i64,
    /// Copies to give to the players they belong to, on the next tick.
    due: Vec<(u64, StockmarketState)>,
}

impl LocalBook {
    /// Player `user37`'s slots at login: the book's copy, as the database
    /// would give; `saved` (their save's) if the book does not have them.
    pub fn login(&mut self, user37: u64, saved: &StockmarketState) -> StockmarketState {
        self.players
            .entry(user37)
            .or_insert_with(|| saved.clone())
            .clone()
    }

    /// Puts `state` in the book as player `user37`'s (for tests: what the
    /// database holds).
    pub fn put(&mut self, user37: u64, state: StockmarketState) {
        self.players.insert(user37, state);
    }

    fn next_rev(&mut self) -> i64 {
        self.rev += 1;
        self.rev
    }

    /// Applies player `user37`'s steps the book has not, then trades each
    /// new offer, as the database does in a save. The player, and every
    /// other player whose offer traded, get their new copy on the next tick.
    pub fn apply(&mut self, user37: u64, ops: &[(i64, StockmarketOp)]) {
        let coins = coins();
        let done = self.players.get(&user37).map_or(0, |s| s.op_seq);
        let mut told = vec![user37];
        let mut stepped = false;
        for (n, op) in ops.iter().filter(|(n, _)| *n > done) {
            self.seq += 1;
            let seq = self.seq;
            let rev = self.next_rev();
            let state = self.players.entry(user37).or_default();
            let applied = stockbook::apply(&mut state.slots, op, coins, seq);
            if applied != Applied::Nothing
                && let Some(row) = state.slots.iter_mut().find(|r| r.slot == op.slot())
            {
                row.rev = rev;
            }
            state.op_seq = *n;
            stepped = true;
            if let (Applied::Placed, StockmarketOp::Place { obj, .. }) = (applied, *op) {
                told.extend(self.match_obj(obj, coins));
            }
        }
        if stepped {
            let rev = self.next_rev();
            self.players.entry(user37).or_default().rev = rev;
        }
        told.sort_unstable();
        told.dedup();
        for who in told {
            if let Some(state) = self.players.get(&who) {
                self.due.push((who, state.clone()));
            }
        }
    }

    /// Trades the crossing offers of `obj`, oldest first. Returns the
    /// players whose offers traded.
    fn match_obj(&mut self, obj: i32, coins: i32) -> Vec<u64> {
        let mut offers: Vec<(u64, StockmarketSlot)> = self
            .players
            .iter()
            .flat_map(|(who, state)| state.slots.iter().map(move |s| (*who, s.clone())))
            .filter(|(_, s)| s.obj == obj && s.state & 7 == stockbook::status::TRADING)
            .collect();
        offers.sort_by_key(|(who, s)| (s.seq, *who, s.slot));
        let owners: Vec<u64> = offers.iter().map(|(w, _)| *w).collect();
        let mut rows: Vec<StockmarketSlot> = offers.into_iter().map(|(_, s)| s).collect();
        let traded = stockbook::match_offers(&mut rows, coins);
        let mut told = Vec::new();
        for i in traded {
            let rev = self.next_rev();
            let Some(state) = self.players.get_mut(&owners[i]) else {
                continue;
            };
            if let Some(row) = state.slots.iter_mut().find(|r| r.slot == rows[i].slot) {
                *row = rows[i].clone();
                row.rev = rev;
            }
            told.push(owners[i]);
        }
        told
    }

    /// Sets slot `slot` of player `user37` to `row` (`None` empties it), as
    /// a trade would. The player gets the new copy on the next tick.
    pub fn set(&mut self, user37: u64, slot: i16, row: Option<StockmarketSlot>) {
        let rev = self.next_rev();
        let state = self.players.entry(user37).or_default();
        state.slots.retain(|s| s.slot != slot);
        if let Some(mut row) = row {
            row.slot = slot;
            row.rev = rev;
            state.slots.push(row);
            state.slots.sort_by_key(|s| s.slot);
        } else {
            state.rev = rev;
        }
        let state = state.clone();
        self.due.push((user37, state));
    }

    /// The copies due this tick.
    pub fn take_due(&mut self) -> Vec<(u64, StockmarketState)> {
        std::mem::take(&mut self.due)
    }
}

impl Engine {
    /// Takes the guide prices the database sent, (obj, price), in place of
    /// any it sent before.
    pub(crate) fn stockmarket_prices_read(&mut self, prices: Vec<(u16, i32)>) {
        tracing::info!("{} Grand Exchange guide prices read", prices.len());
        self.stockmarket_prices = prices.into_iter().collect();
    }

    /// The Grand Exchange's guide price of `obj`: its price on 2011-05-12, the
    /// 647 client's build (the database's `stockmarket_prices`). A note's is
    /// its obj's (`certlink`, as `oc_uncert`). `None` for an obj not on the
    /// exchange, or before the world has read the prices.
    pub fn guide_price(&self, obj: TypeId) -> Option<i32> {
        let obj = match self.cache.objs.get_by_id(obj) {
            Some(o) if o.certtemplate.is_some() => o.certlink.unwrap_or(obj),
            _ => obj,
        };
        self.stockmarket_prices.get(&obj.g2()).copied()
    }

    /// Turns this tick's takes from the collection boxes of the player in
    /// slot `pid` into steps, saved on the next tick.
    pub(crate) fn stockmarket_sync(&mut self, pid: u16) {
        let invs = collect_invs(self.cache);
        let Some(active) = self.player_list.get_mut(pid) else {
            return;
        };
        let changed = invs
            .iter()
            .flatten()
            .any(|(id, _)| active.player.invs.get(id).is_some_and(|inv| inv.dirty));
        if active.player.bot || !changed {
            return;
        }
        active.stockmarket_refresh(invs);
    }

    /// The book's copy of player `user37`'s slots (a save's answer, or a
    /// trade another world made): shown to them if they are here, with
    /// 2011's message when an offer traded.
    pub(crate) fn stockmarket_state_read(&mut self, user37: u64, state: StockmarketState) {
        let Some(pid) = self.find_pid_by_user37(user37) else {
            return;
        };
        let Some(active) = self.player_list.get_mut(pid) else {
            return;
        };
        let cache = self.cache;
        active.stockmarket_take(state, collect_invs(cache), |obj| {
            cache
                .objs
                .get_by_id(TypeId::new(obj))
                .and_then(|o| o.name.as_deref())
                .unwrap_or("null")
                .to_owned()
        });
    }

    /// A world without a database: applies the steps of the player in slot
    /// `pid` to its own book.
    pub(crate) fn stockmarket_apply_local(&mut self, pid: u16) {
        let invs = collect_invs(self.cache);
        let Some(active) = self.player_list.get(pid) else {
            return;
        };
        let user37 = active.player.uid.username37();
        let ops = active.stockmarket_ops_now(invs);
        self.stockmarket_local.apply(user37, &ops);
    }

    /// Gives the copies a world without a database made last tick to the
    /// players they belong to.
    pub(crate) fn stockmarket_deliver_local(&mut self) {
        for (user37, state) in self.stockmarket_local.take_due() {
            self.stockmarket_state_read(user37, state);
        }
    }

    /// Sets slot `slot` of the player named `user37`, as a trade would: in
    /// a world without a database, its own book (for tests). Returns whether
    /// they are online here.
    pub fn stockmarket_update(&mut self, user37: u64, slot: usize, value: StockSlot) -> bool {
        let row = (!value.is_empty()).then(|| value.to_row(slot));
        self.stockmarket_local.set(user37, slot as i16, row);
        self.find_pid_by_user37(user37).is_some()
    }
}

/// May 2011's line when the book has applied an abort: once, however many
/// (3ussM7P1j00 @ 397.5, 2011-05-13: two aborts, one line). After a trade
/// it was gone by then (see [`news`]).
const UPDATED: &str = "One or more of your Grand Exchange offers have been updated.";

/// The chat type of [`UPDATED`]: 109, the one the Game "Filter" hides (the
/// 647 client's `filtertest`). With Game on "Filter", 4y1sAc3N20Q
/// (2011-05-15) shows aborts without the line, and the "Finished" lines.
const FILTERABLE: i32 = 109;

/// The colour of the "Finished" lines, lavender in 2011's recordings.
/// Measured from video (vxZTur6E5QE @ 768.8, XfqvQ3UmQG0 @ 262, calibrated
/// by the black and the public-chat blue in the same frames): the exact
/// value is unknown; 7f7fff is the estimate Tyler chose (2026-12-07).
const FINISHED_COLOUR: &str = "<col=7f7fff>";

/// `n` with commas: 2,206.
fn commas(n: i32) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// What the player is told when the book's copy changes their offers from
/// `before` to `after`, as from April 2011 (vxZTur6E5QE 2011-04-23,
/// XfqvQ3UmQG0 2011-05-03, 4y1sAc3N20Q and mBvmKIsn044 2011-05-15). `name`
/// names an obj. For each offer that traded, in slot order:
/// - still trading: "Grand Exchange: Bought 3/10 x Armadyl chestplate" (or
///   "Sold"), in black;
/// - done: "Grand Exchange: Finished buying 10 x Armadyl chestplate" (or
///   "selling"), in lavender.
///
/// Then, once, [`UPDATED`] if an offer was aborted.
pub fn news(
    before: &[StockSlot; SLOTS],
    after: &[StockSlot; SLOTS],
    name: impl Fn(u16) -> String,
) -> Vec<(i32, String)> {
    let mut lines = Vec::new();
    let mut aborted = false;
    for (a, b) in before.iter().zip(after) {
        let (Some(x), Some(y)) = (a.offer, b.offer) else {
            continue;
        };
        // The same offer: a placed one shows before the book has it.
        if (x.obj, x.state & SELL, x.count, x.price) != (y.obj, y.state & SELL, y.count, y.price) {
            continue;
        }
        let sell = y.state & SELL == SELL;
        if y.completed_count > x.completed_count {
            let item = name(y.obj);
            lines.push(if y.completed_count >= y.count {
                let done = if sell { "selling" } else { "buying" };
                let n = commas(y.count);
                (
                    0,
                    format!("{FINISHED_COLOUR}Grand Exchange: Finished {done} {n} x {item}"),
                )
            } else {
                let did = if sell { "Sold" } else { "Bought" };
                let (n, of) = (commas(y.completed_count), commas(y.count));
                (0, format!("Grand Exchange: {did} {n}/{of} x {item}"))
            });
        }
        if y.state & 7 == status::FINISHED
            && x.state & 7 != status::FINISHED
            && y.completed_count < y.count
        {
            aborted = true;
        }
    }
    if aborted {
        lines.push((FILTERABLE, UPDATED.to_owned()));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{SAV_STOCKMARKET_OP_BYTES, SAV_STOCKMARKET_SLOT_BYTES};

    fn coal() -> StockSlot {
        StockSlot {
            offer: Some(StockOffer {
                state: status::IN_PROGRESS | SELL,
                obj: 453,
                price: 228,
                count: 1000,
                completed_count: 400,
                completed_gold: 91_200,
                seq: 7,
            }),
            collect: [None, Some((995, 91_200))],
        }
    }

    fn slots() -> [StockSlot; SLOTS] {
        let mut slots = [StockSlot::default(); SLOTS];
        slots[2] = coal();
        slots[5] = StockSlot {
            offer: None,
            collect: [Some((1333, 1)), None],
        };
        slots
    }

    #[test]
    fn a_players_slots_survive_their_rows() {
        let rows = to_rows(&slots());
        assert_eq!(
            rows.iter().map(|r| r.slot).collect::<Vec<_>>(),
            [2, 5],
            "only the slots that hold something"
        );
        assert_eq!(from_rows(&rows), slots());
    }

    fn book() -> StockBook {
        StockBook {
            state: StockmarketState {
                slots: to_rows(&slots()),
                op_seq: 4,
                rev: 99,
            },
            ops: vec![
                (
                    5,
                    StockmarketOp::Place {
                        slot: 0,
                        sell: false,
                        obj: 453,
                        count: 10,
                        price: 214,
                    },
                ),
                (6, StockmarketOp::Abort { slot: 2 }),
                (
                    7,
                    StockmarketOp::Take {
                        slot: 5,
                        obj: 1333,
                        count: 1,
                    },
                ),
            ],
            last_op: 7,
        }
    }

    #[test]
    fn a_players_book_survives_a_save_file() {
        let size = 1 + SLOTS * SAV_STOCKMARKET_SLOT_BYTES + 18 + 3 * SAV_STOCKMARKET_OP_BYTES;
        let mut sav = Packet::new(size);
        write_binary(&mut sav, &book());
        assert_eq!(
            sav.pos,
            1 + 2 * SAV_STOCKMARKET_SLOT_BYTES + 18 + 3 * SAV_STOCKMARKET_OP_BYTES
        );
        sav.pos = 0;
        assert_eq!(read_binary(&mut sav, 12), book());
    }

    #[test]
    fn a_v11_files_slots_are_the_books_copy_without_steps() {
        let mut sav = Packet::new(1 + SLOTS * SAV_STOCKMARKET_SLOT_BYTES + 18);
        write_binary(&mut sav, &StockBook::new(book().state));
        sav.pos = 0;
        let read = read_binary(&mut sav, 11);
        assert_eq!(read.state.slots, book().state.slots);
        assert_eq!((read.state.op_seq, read.ops.len(), read.last_op), (0, 0, 0));
    }

    #[test]
    fn the_player_sees_their_steps_on_the_books_copy() {
        let shown = book().shown();
        let placed = shown[0].offer.unwrap();
        assert_eq!(
            (placed.state, placed.obj, placed.count),
            (status::ADDING, 453, 10),
            "submitting until the book has it"
        );
        assert_eq!(shown[2], coal(), "an abort shows once the book applies it");
        assert!(shown[5].is_empty(), "taken: the slot is empty");
    }

    #[test]
    fn a_newer_copy_is_taken_slot_by_slot_and_drops_the_steps_it_applied() {
        let mut held = book();
        // A trade: the same rev, one slot newer.
        let mut traded = held.state.clone();
        traded.slots[0].completed_count = 500;
        traded.slots[0].rev = 1;
        assert!(held.take(traded.clone()));
        assert_eq!(held.state.slots[0].completed_count, 500);
        assert_eq!(held.ops.len(), 3, "no step applied yet");
        assert!(!held.take(traded), "the same copy again: nothing new");

        // The book applied steps 5 and 6.
        let mut stepped = held.state.clone();
        stepped.rev = 100;
        stepped.op_seq = 6;
        assert!(held.take(stepped));
        assert_eq!(held.ops.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [7]);

        // An older copy, read before, arrives late: ignored.
        let mut old = book().state;
        old.rev = 99;
        assert!(!held.take(old));
        assert_eq!(held.state.rev, 100);
    }
}

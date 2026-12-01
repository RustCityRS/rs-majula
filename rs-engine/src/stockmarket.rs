//! The Grand Exchange's offers (rev 647).
//!
//! Every player has six offer slots, each with a two-space collection box
//! (invs `stockmarket_collect0`-`5`, which the clientscripts read through
//! enum 1079).
//!
//! The database is the one book every world shares, as 2011's one Grand
//! Exchange served every world. A player's slots are read with their save
//! when they log in and kept on them while they play here. They are written
//! with their save, in its transaction and under its claim on the player's
//! session, so only the world that holds a player ever writes their slots.
//! A change to a slot or its box saves the player on the next tick.
//!
//! While a player is online, their collection boxes are ordinary invs that
//! scripts change; each tick's changes are copied back to their slots. The
//! client learns a slot's offer from UPDATE_STOCKMARKET_SLOT: all six at
//! login and on a reconnect, and a slot whenever it changes.

use crate::active_player::ActivePlayer;
use crate::core::Engine;
use rs_db::StockmarketSlot;
use rs_inv::{Inventory, StackMode};
use rs_io::Packet;
use rs_pack::cache::CacheStore;
use rs_protocol::network::game::server::update_stockmarket_slot::UpdateStockmarketSlot;
use rs_ver::TypeId;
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

    fn to_row(self, slot: usize) -> StockmarketSlot {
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

/// Writes the slots that hold something to a `.sav` file (v11): a count,
/// then [`SAV_STOCKMARKET_SLOT_BYTES`](crate::save::SAV_STOCKMARKET_SLOT_BYTES) per slot.
pub fn write_binary(sav: &mut Packet, slots: &[StockSlot; SLOTS]) {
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
}

/// Reads what [`write_binary`] wrote.
pub fn read_binary(sav: &mut Packet) -> [StockSlot; SLOTS] {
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
    slots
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

/// Adds `n` of `obj` to collection box `collect`: onto its stack of `obj`,
/// else into an empty space. Returns `false` if it has no room.
fn put(collect: &mut [Option<(u16, i32)>; COLLECT], obj: u16, n: i32) -> bool {
    if let Some((_, count)) = collect.iter_mut().flatten().find(|(o, _)| *o == obj) {
        *count = count.saturating_add(n);
        return true;
    }
    match collect.iter_mut().find(|space| space.is_none()) {
        Some(space) => {
            *space = Some((obj, n));
            true
        }
        None => false,
    }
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

    /// Places an offer in slot `slot`, `count` of `obj` at `price` gp each,
    /// to buy or to `sell`, placed at `seq` (the world's clock in ms: the
    /// earlier offer trades first). The slot must be empty: no offer and
    /// nothing to collect. It shows as being submitted (status 1, "Submitting..."
    /// in 2011's window) until the next tick, when it trades (see
    /// [`Engine::stockmarket_submit`]). Returns whether it was placed.
    pub(crate) fn stockmarket_place_offer(
        &mut self,
        slot: usize,
        sell: bool,
        obj: u16,
        count: i32,
        price: i32,
        seq: i64,
    ) -> bool {
        let invs = collect_invs(crate::core::engine().cache);
        let Some(now) = self.stockmarket_now(invs).get(slot).copied() else {
            return false;
        };
        if !now.is_empty() {
            return false;
        }
        let value = StockSlot {
            offer: Some(StockOffer {
                state: status::ADDING | if sell { SELL } else { 0 },
                obj,
                price,
                count,
                completed_count: 0,
                completed_gold: 0,
                seq: seq.max(0) as u64,
            }),
            collect: [None; COLLECT],
        };
        self.stockmarket_set(slot, value, invs);
        true
    }

    /// Aborts the offer in slot `slot`: it is finished, and what it has not
    /// traded goes to its collection box. A sell gets back its unsold objs;
    /// a buy the coins held for the objs it has not bought, `price` each
    /// (the change on a trade at a lower price is returned when the trade
    /// is made). Returns `false` if the slot has no offer still trading.
    pub(crate) fn stockmarket_abort_offer(&mut self, slot: usize) -> bool {
        let cache = crate::core::engine().cache;
        let invs = collect_invs(cache);
        let Some(mut value) = self.stockmarket_now(invs).get(slot).copied() else {
            return false;
        };
        let Some(mut offer) = value.offer else {
            return false;
        };
        if offer.state & 7 == status::FINISHED {
            return false;
        }
        let left = (offer.count - offer.completed_count).max(0);
        let back = if offer.state & SELL == SELL {
            Some((offer.obj, left))
        } else {
            let coins = cache.objs.get_by_debugname("coins").map(|o| o.id.g2());
            let gold = (left as i64 * offer.price as i64).min(i32::MAX as i64) as i32;
            coins.map(|coins| (coins, gold))
        };
        if let Some((obj, n)) = back.filter(|&(_, n)| n > 0)
            && !put(&mut value.collect, obj, n)
        {
            return false;
        }
        offer.state = status::FINISHED | (offer.state & SELL);
        value.offer = Some(offer);
        self.stockmarket_set(slot, value, invs);
        true
    }

    /// Sets slot `slot` to `value`: shows it, and saves the player on the
    /// next tick.
    fn stockmarket_set(
        &mut self,
        slot: usize,
        value: StockSlot,
        invs: &[Option<(TypeId, usize)>; SLOTS],
    ) {
        self.stockmarket[slot] = value;
        self.stockmarket_save = true;
        self.stockmarket_show_slot(slot, &value, invs[slot]);
    }

    /// The player's slots, with each collection box as its inv holds it now.
    pub(crate) fn stockmarket_now(
        &self,
        invs: &[Option<(TypeId, usize)>; SLOTS],
    ) -> [StockSlot; SLOTS] {
        let mut slots = self.stockmarket;
        for (slot, id) in slots.iter_mut().zip(invs) {
            if let Some(inv) = id.and_then(|(id, _)| self.player.invs.get(&id)) {
                slot.collect = read(inv);
            }
        }
        slots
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
    /// its obj's (`certlink`, as `oc_uncert`). `None` for an obj not on the exchange, or before the world
    /// has read the prices.
    pub fn guide_price(&self, obj: TypeId) -> Option<i32> {
        let obj = match self.cache.objs.get_by_id(obj) {
            Some(o) if o.certtemplate.is_some() => o.certlink.unwrap_or(obj),
            _ => obj,
        };
        self.stockmarket_prices.get(&obj.g2()).copied()
    }

    /// Offers placed last tick start trading (status 2): 2011's box showed
    /// "Submitting..." for about a second, then its bar (recordings
    /// 3ussM7P1j00 @ 310 and 576, 2011-05-13; -Gn-5jo_nAI @ 120, 2011-05-22).
    /// Each is saved to the database, the one shared book, this tick. Runs
    /// before the tick's input, so an offer placed this tick waits for the
    /// next.
    pub(crate) fn stockmarket_submit(&mut self) {
        let invs = collect_invs(self.cache);
        for &pid in self.player_list.processing.iter() {
            let Some(active) = self.player_list.players[pid as usize].as_mut() else {
                continue;
            };
            for slot in 0..SLOTS {
                let mut value = active.stockmarket[slot];
                let Some(offer) = value
                    .offer
                    .as_mut()
                    .filter(|o| o.state & 7 == status::ADDING)
                else {
                    continue;
                };
                offer.state = status::IN_PROGRESS | (offer.state & SELL);
                active.stockmarket[slot] = value;
                active.stockmarket_save = true;
                active.stockmarket_show_slot(slot, &value, invs[slot]);
            }
        }
    }

    /// Copies this tick's changes to the collection boxes of the player in
    /// slot `pid` back to their slots, to be saved on the next tick. A
    /// finished offer whose box is now empty is cleared, and its slot sent
    /// empty.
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
        let mut now = active.stockmarket_now(invs);
        for (i, slot) in now.iter_mut().enumerate() {
            // A finished offer whose box has been emptied is gone: the box
            // shows "Empty" again (2011: 2uLy7NXh9aU @ 17-22, 2011-02-24).
            let finished = slot.offer.is_some_and(|o| o.state & 7 == status::FINISHED);
            if finished && slot.collect.iter().all(Option::is_none) {
                *slot = StockSlot::default();
                active.write(slot.packet(i as u8));
            }
        }
        if now != active.stockmarket {
            active.stockmarket = now;
            active.stockmarket_save = true;
        }
    }

    /// Sets slot `slot` of the player named `user37` if they are online
    /// here: shows it to them and saves them on the next tick. Returns
    /// whether they were. Another world's players, and players who are
    /// offline, have their slots in the database only.
    pub fn stockmarket_update(&mut self, user37: u64, slot: usize, value: StockSlot) -> bool {
        let invs = collect_invs(self.cache);
        let Some(pid) = self.find_pid_by_user37(user37) else {
            return false;
        };
        let Some(active) = self.player_list.get_mut(pid) else {
            return false;
        };
        active.stockmarket[slot] = value;
        active.stockmarket_save = true;
        active.stockmarket_show_slot(slot, &value, invs[slot]);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::SAV_STOCKMARKET_SLOT_BYTES;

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

    #[test]
    fn a_players_slots_survive_a_save_file() {
        let mut sav = Packet::new(1 + SLOTS * SAV_STOCKMARKET_SLOT_BYTES);
        write_binary(&mut sav, &slots());
        assert_eq!(sav.pos, 1 + 2 * SAV_STOCKMARKET_SLOT_BYTES);
        sav.pos = 0;
        assert_eq!(read_binary(&mut sav), slots());
    }
}

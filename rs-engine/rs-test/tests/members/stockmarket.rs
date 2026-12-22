//! The Grand Exchange's offer slots at 647: they travel with the player's
//! save, and the client is told.
//!
//! The 647 client keeps six offers (`SetMemberRank.offers`), filled only by
//! UPDATE_STOCKMARKET_SLOT (id 33, 20 bytes, `client.java:3074`), and reads
//! each slot's collection box from invs `stockmarket_collect0`-`5`
//! (enum 1079, `sm_updaterunninglayer`). A player's slots come with their
//! save; what they do to them goes back as steps the book applies. So:
//!
//! - a player logging in is sent all six slots, and their collection boxes
//!   are filled;
//! - a slot the book changes while they are online (a trade) goes to them
//!   at once;
//! - what a script takes from a collection box is in their save, as the
//!   database applies it and in the save file alike, even on the tick they
//!   leave, and is there when they come back;
//! - a step of theirs saves them on the next tick; a trade is the book's,
//!   with nothing for their world to save.
//!
//! Two worlds sharing the book are tested where the database is:
//! `two_worlds_never_overwrite_each_others_stockmarket_rows` in
//! `rs-engine/src/clients/client_db.rs`, and the matching tests in
//! `rs-db/tests/db.rs`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::stockmarket::{SELL, StockOffer, StockSlot, status};
use rs_test::runner;
use rs_test::server::{self, StockSlot as SentSlot};
use rs_util::Pid;
use rs_ver::TypeId;

const COAL: u16 = 453;
const COINS: u16 = 995;
const RUNE_SCIMITAR: u16 = 1333;

/// 2011's login line when a collection box holds something.
const WAITING: &str = "You have items from the Grand Exchange waiting in your collection box.";

fn inv_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.invs.get_by_debugname(name).expect(name).id
}

/// A sell offer of 1,000 coal at 228 gp, 400 sold for 91,200 gp: the coins
/// wait in its box.
fn selling_coal() -> StockSlot {
    StockSlot {
        offer: Some(StockOffer {
            state: status::IN_PROGRESS | SELL,
            obj: COAL,
            price: 228,
            count: 1000,
            completed_count: 400,
            completed_gold: 91_200,
            seq: 7,
        }),
        collect: [Some((COINS, 91_200)), None],
    }
}

/// A finished buy of one rune scimitar, bought for 14,800 of 15,000 gp: the
/// scimitar and the 200 gp change wait in its box.
fn bought_scimitar() -> StockSlot {
    StockSlot {
        offer: Some(StockOffer {
            state: status::FINISHED,
            obj: RUNE_SCIMITAR,
            price: 15_000,
            count: 1,
            completed_count: 1,
            completed_gold: 14_800,
            seq: 3,
        }),
        collect: [Some((RUNE_SCIMITAR, 1)), Some((COINS, 200))],
    }
}

fn sent(slot: i32, s: &StockSlot) -> SentSlot {
    SentSlot {
        slot,
        offer: s.offer.map(|o| server::StockOffer {
            flags: o.state as i32,
            item: o.obj as i32,
            price: o.price,
            count: o.count,
            completed_count: o.completed_count,
            completed_gold: o.completed_gold,
        }),
    }
}

/// The objs and counts in collection box `slot` of player `pid`.
fn collect_box(engine: &Engine, pid: Pid, slot: usize) -> Vec<Option<(u16, u32)>> {
    let inv = inv_id(engine, &format!("stockmarket_collect{slot}"));
    let player = engine.harness_player(pid).unwrap();
    let Some(inv) = player.invs.get(&inv) else {
        return vec![None, None];
    };
    (0..2)
        .map(|i| inv.get(i).map(|item| (item.obj.g2(), item.num)))
        .collect()
}

#[test]
fn a_player_logging_in_is_sent_all_six_slots_and_their_collection_boxes() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning_stockmarket(
                "gecoal",
                &[(1, selling_coal()), (4, bought_scimitar())],
            )
            .expect("login");
        engine.cycle();
        let packets = client.packets();

        // Told after the welcome (7ErF1QfKE7o @ 345, 2011-03-15; wAtBnxSxgiA
        // @ 258, 2011-08-12).
        let said: Vec<String> = rs_engine::harness::HarnessClient::game_messages(&packets)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        let welcome = said
            .iter()
            .position(|t| t == "Welcome to RuneScape.")
            .expect("the welcome");
        assert_eq!(said.get(welcome + 1).map(String::as_str), Some(WAITING));

        let slots = server::stockmarket_slots(&packets);
        let empty = StockSlot::default();
        assert_eq!(
            slots,
            vec![
                sent(0, &empty),
                sent(1, &selling_coal()),
                sent(2, &empty),
                sent(3, &empty),
                sent(4, &bought_scimitar()),
                sent(5, &empty),
            ],
            "all six slots, in order"
        );
        assert_eq!(
            collect_box(engine, client.pid, 1),
            [Some((COINS, 91_200)), None]
        );
        assert_eq!(
            collect_box(engine, client.pid, 4),
            [Some((RUNE_SCIMITAR, 1)), Some((COINS, 200))]
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn a_slot_that_changes_while_online_goes_to_the_client_at_once() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("gelive").expect("login");
        engine.cycle();
        let said = rs_engine::harness::HarnessClient::game_messages(&client.packets());
        assert!(
            !said.iter().any(|(_, t)| t == WAITING),
            "nothing waiting, nothing said"
        );

        let mut coal = selling_coal();
        assert!(engine.harness_stockmarket_set("gelive", 2, coal));
        engine.cycle();
        assert_eq!(
            server::stockmarket_slots(&client.packets()),
            vec![sent(2, &coal)]
        );
        assert_eq!(
            collect_box(engine, client.pid, 2),
            [Some((COINS, 91_200)), None]
        );

        // The rest sells: finished, all 1,000 for 228,000 gp.
        let offer = coal.offer.as_mut().unwrap();
        offer.state = status::FINISHED | SELL;
        offer.completed_count = 1000;
        offer.completed_gold = 228_000;
        coal.collect = [Some((COINS, 228_000)), None];
        assert!(engine.harness_stockmarket_set("gelive", 2, coal));
        engine.cycle();
        assert_eq!(
            server::stockmarket_slots(&client.packets()),
            vec![sent(2, &coal)]
        );
        assert_eq!(
            collect_box(engine, client.pid, 2),
            [Some((COINS, 228_000)), None]
        );

        // Collected and cleared: the slot goes back to empty.
        assert!(engine.harness_stockmarket_set("gelive", 2, StockSlot::default()));
        engine.cycle();
        assert_eq!(
            server::stockmarket_slots(&client.packets()),
            vec![sent(2, &StockSlot::default())]
        );
        assert_eq!(collect_box(engine, client.pid, 2), [None, None]);
    });
}

#[test]
fn what_a_script_takes_from_a_collection_box_stays_taken_after_logout() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let client = engine
            .harness_login_returning_stockmarket("gekeep", &[(4, bought_scimitar())])
            .expect("login");
        engine.cycle();

        // The scimitar is collected (as a script's inv_delslot would), the
        // change left.
        let inv = inv_id(engine, "stockmarket_collect4");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .delete_slot(0);
        engine.cycle();
        let mut left = bought_scimitar();
        left.collect = [None, Some((COINS, 200))];
        assert_eq!(engine.harness_stockmarket(client.pid)[4], left);
        let (row, file) = engine.harness_saved_stockmarket(client.pid).unwrap();
        assert_eq!((row[4], file[4]), (left, left), "in the row and the file");

        // Taken the tick they leave, too: the logout save reads the box. The
        // finished offer's box is empty, so the offer is gone.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .delete_slot(1);
        let gone = StockSlot::default();
        let (row, file) = engine.harness_saved_stockmarket(client.pid).unwrap();
        assert_eq!((row[4], file[4]), (gone, gone), "in the logout save");
        engine.remove_player(client.pid);

        let mut client = engine
            .harness_login_returning_stockmarket("gekeep", &[(4, row[4])])
            .expect("login");
        engine.cycle();
        assert_eq!(
            server::stockmarket_slots(&client.packets())[4],
            sent(4, &gone)
        );
        assert_eq!(collect_box(engine, client.pid, 4), [None, None]);
    });
}

#[test]
fn a_change_saves_the_player_on_the_next_tick() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let client = engine
            .harness_login_returning_stockmarket("gesave", &[(4, bought_scimitar())])
            .expect("login");
        engine.cycle();
        assert!(
            !engine.harness_stockmarket_save_due(client.pid),
            "showing the slots at login changes nothing"
        );

        // A trade: the book has it already.
        assert!(engine.harness_stockmarket_set("gesave", 1, selling_coal()));
        engine.cycle();
        assert_eq!(engine.harness_stockmarket(client.pid)[1], selling_coal());
        assert!(
            !engine.harness_stockmarket_save_due(client.pid),
            "nothing to save"
        );

        // A box a script takes from.
        let inv = inv_id(engine, "stockmarket_collect4");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .delete_slot(1);
        engine.cycle();
        assert!(engine.harness_stockmarket_save_due(client.pid));
        engine.cycle();
        assert!(!engine.harness_stockmarket_save_due(client.pid), "saved");
        engine.cycle();
        assert!(
            !engine.harness_stockmarket_save_due(client.pid),
            "nothing new"
        );

        // A player who isn't here is the database's.
        assert!(!engine.harness_stockmarket_set("geaway", 1, selling_coal()));
    });
}

/// A box a script took from is filled again on the same tick by a trade
/// (the database's answer comes after the scripts): the take is kept, and
/// the trade's coal is added to what was left, never the taken coal again.
#[test]
fn a_trade_shown_on_the_tick_a_script_takes_from_the_box_keeps_the_take() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let buying = StockSlot {
            offer: Some(StockOffer {
                state: status::IN_PROGRESS,
                obj: COAL,
                price: 200,
                count: 100,
                completed_count: 30,
                completed_gold: 6_000,
                seq: 9,
            }),
            collect: [Some((COAL, 30)), None],
        };
        let client = engine
            .harness_login_returning_stockmarket("getake", &[(0, buying)])
            .expect("login");
        engine.cycle();

        // A script collects the 30 coal; then, the same tick, the book's
        // copy after 10 more were bought arrives, the 30 still in it.
        let inv = inv_id(engine, "stockmarket_collect0");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .delete_slot(0);
        let mut traded = buying;
        let offer = traded.offer.as_mut().unwrap();
        offer.completed_count = 40;
        offer.completed_gold = 8_000;
        traded.collect = [Some((COAL, 40)), None];
        engine.harness_stockmarket_traded("getake", 0, traded);

        assert_eq!(collect_box(engine, client.pid, 0), [Some((COAL, 10)), None]);
        let shown = engine.harness_stockmarket(client.pid)[0];
        assert_eq!(shown.collect, [Some((COAL, 10)), None]);
        assert_eq!(shown.offer.unwrap().completed_count, 40);
        let (row, file) = engine.harness_saved_stockmarket(client.pid).unwrap();
        assert_eq!(
            (row[0].collect, file[0].collect),
            (shown.collect, shown.collect)
        );
        assert!(
            engine.harness_stockmarket_save_due(client.pid),
            "the take, to save"
        );
    });
}

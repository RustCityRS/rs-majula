//! Lumbridge and Draynor Tasks 89 (Wise Old Man's bank check), 90 (his telescope) and 111 (Beefy
//! Bill banks something): each completes by the action its text names. Vars from cache 786's task
//! structs (89: varp 1257 bit 5, 90: varp 1257 bit 6, 111: varp 1258 bit 8).

// 2009 has no task system, and 742 has its own task set.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_inv::{Inventory, StackMode};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

/// Whether the task whose var is bit `bit` of varp `id` is done.
fn done(engine: &Engine, client: &HarnessClient, id: u16, bit: u32) -> bool {
    (varp(engine, client, id) as u32 >> bit) & 1 == 1
}

fn login(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    client.packets();
    client
}

fn completed(messages: &[String], task: &str) -> bool {
    let line = format!("You have completed the Task '{task}'!");
    messages.contains(&line)
}

/// The spawned npc `name` nearest the origin of the list: its nid, level and a walkable tile beside
/// it.
fn beside(engine: &Engine, name: &str) -> (u16, u16, u8, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    // A walkable tile can still be across a wall from the npc (Father Urhney's at 3210,3149 has
    // one east of him), so the step from the npc to the tile must be open too.
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {name}"));
    (nid, sx, y, sz)
}

/// Stands a new player beside npc `name`, talks to it, answers the dialogue with `choices`, and
/// gives the game messages said.
fn talk(
    engine: &mut Engine,
    name: &str,
    player: &str,
    setup: impl Fn(&mut Engine, &HarnessClient),
    choices: &[&str],
) -> (HarnessClient, Vec<String>) {
    let mut client = login(engine, player, 3222, 3218);
    let (nid, x, y, z) = beside(engine, name);
    engine.harness_telejump(client.pid, x, y, z);
    setup(engine, &client);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    talk_to(&mut client, nid);
    let talk = converse(engine, &mut client, choices, 400);
    let mut messages = talk.messages;
    for _ in 0..4 {
        engine.cycle();
        messages.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    (client, messages)
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("obj.pack names {name}"))
        .id
}

fn give(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str, n: u32) {
    let id = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let o = obj(engine, name);
    let size = if inv == "bank" { 516 } else { 28 };
    let stack = if inv == "bank" {
        StackMode::Always
    } else {
        StackMode::Normal
    };
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .entry(id)
        .or_insert_with(|| Inventory::with_stack_mode(size, stack))
        .set(slot, o, n);
}

fn held(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> u32 {
    let id = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let o = obj(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&id)
        .map_or(0, |i| i.total(o))
}

/// Task 89: the bank check completes it; the inventory check does not.
#[test]
fn the_wise_old_mans_bank_check_completes_klept_old_man_ia() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(
            engine,
            "wom_multi",
            "task_wom_bank",
            |engine, client| give(engine, client, "bank", 0, "rats_tail", 1),
            &["Could you check my bank for junk, please?"],
        );
        assert!(completed(&messages, "Klept-Old-Man-ia"), "{messages:?}");
        assert!(done(engine, &client, 1257, 5));
    });
}

#[test]
fn the_wise_old_mans_inventory_check_does_not_complete_klept_old_man_ia() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (client, messages) = talk(
            engine,
            "wom_multi",
            "task_wom_inv",
            |_, _| {},
            &["Could you check my inventory for junk, please?"],
        );
        assert!(!completed(&messages, "Klept-Old-Man-ia"), "{messages:?}");
        assert!(!done(engine, &client, 1257, 5));
    });
}

/// Task 90: observing the telescope (level 1, 3089,3251).
#[test]
fn observing_the_telescope_completes_eye_on_the_prize() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "task_wom_scope", 3089, 3252);
        engine.harness_telejump(client.pid, 3089, 1, 3252);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        let loc = engine
            .cache
            .locs
            .get_by_debugname("wise_old_man_telescope")
            .expect("loc.pack names the telescope")
            .id;
        client.op_loc(1, 3089, 3251, loc);
        let mut messages = Vec::new();
        for _ in 0..6 {
            engine.cycle();
            messages.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        assert!(completed(&messages, "Eye on the Prize"), "{messages:?}");
        assert!(done(engine, &client, 1257, 6));
    });
}

/// Task 111: using cowhides on Beefy Bill banks them less his cut.
#[test]
fn banking_cowhides_with_beefy_bill_completes_wheres_the_beef() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "task_bill", 3222, 3218);
        let (nid, x, y, z) = beside(engine, "gnomecopter_merchant");
        engine.harness_telejump(client.pid, x, y, z);
        for n in 0..3 {
            give(engine, &client, "inv", n, "cow_hide", 1);
        }
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        let hide = obj(engine, "cow_hide");
        client.op_npc_t(nid, BACKPACK, 0, hide);
        let talk = converse(engine, &mut client, &["Bank 2, Bill keeps 1."], 400);
        let mut messages = talk.messages;
        for _ in 0..4 {
            engine.cycle();
            messages.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        assert!(completed(&messages, "Where's The Beef?"), "{messages:?}");
        assert!(done(engine, &client, 1258, 8));
        assert_eq!(held(engine, &client, "bank", "cow_hide"), 2);
        assert_eq!(held(engine, &client, "inv", "cow_hide"), 0);
    });
}

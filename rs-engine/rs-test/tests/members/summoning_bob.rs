//! Summoning's beasts of burden at 2011: Store and Interact on the familiar, the Familiar
//! Inventory (671 beside 665) with its Store and Withdraw ops, what a beast of burden will not
//! carry, Take BoB (orb, Follower Details and the panel), the bank's deposit button, the items
//! dropped when the familiar goes (dismiss, expiry, death) with the dismiss question, and inv 530
//! sent to the client (Items Kept on Death reads it).
//!
//! Sources are the script's (`skill_animallore/scripts/lore_bob.rs2`) and
//! `.claude/647-summoning-recordings.md` section 4: dated 2010-11 recordings, cache 786, the 2011
//! wiki; lines with no 2011 source are marked where they are asserted.

// 647 only: the Summoning scripts live in content/647 alone; content/742 has none.
#![cfg(all(since_647, before_742))]

use std::collections::HashMap;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::inv::InvScope;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com, iface};
use rs_test::runner;
use rs_test::server::{self, Arg};
use rs_test::talk::converse;
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::subject::ScriptSubject;

static TURN: Mutex<()> = Mutex::new(());

const ANIMALLORE: usize = 23;
const WOLF_COMPLETE: i32 = 110;
const XP_99: i32 = 130_344_310;
/// Lumbridge's castle courtyard: open ground on level 0.
const OPEN: (u16, u16) = (3222, 3218);
const LORE_BOB: i32 = 530;

const NO_MORE: &str = "Your beast of burden has no more items.";
const NOTE: &str =
    "Note: anything your familiar is carrying when it disappears will be placed on the floor.";
const DROPPED: &str = "Your familiar has dropped all the items it was holding.";

fn bob_slots() -> HashMap<String, i32> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/647/scripts/skill_animallore/configs/lore_familiar.dbrow"
    );
    let text = std::fs::read_to_string(path).expect("lore_familiar.dbrow");
    let mut out = HashMap::new();
    let mut pouch = String::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("data=pouch,") {
            pouch = v.to_string();
        } else if let Some(v) = line.strip_prefix("data=bob_slots,") {
            out.insert(pouch.clone(), v.parse().unwrap());
        }
    }
    out
}

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn set_time_left(engine: &mut Engine, client: &HarnessClient, halves: i32) {
    let t = varp(engine, client, "lore_timer_var") & 0x3F;
    set_varp(
        engine,
        client,
        "lore_timer_var",
        t | ((halves / 2) << 7) | ((halves % 2) << 6),
    );
}

fn inv<'a>(
    engine: &'a mut Engine,
    client: &HarnessClient,
    name: &str,
) -> &'a mut rs_inv::Inventory {
    let i = id(engine, "inv", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .entry(i)
        .or_insert_with(|| rs_inv::Inventory::new(30))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    inv(engine, client, "inv").set(slot, o, count);
}

fn total(engine: &mut Engine, client: &HarnessClient, which: &str, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    inv(engine, client, which).total(o)
}

/// Slots the beast of burden fills.
fn used(engine: &mut Engine, client: &HarnessClient) -> usize {
    let b = inv(engine, client, "lore_bob");
    (0..b.capacity)
        .filter(|&s| b.get(s as u16).is_some())
        .count()
}

fn is_open(engine: &Engine, client: &HarnessClient, iface: u16) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface)
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn messages(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    for i in 0..ticks {
        if i % 40 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
            let clock = engine.clock;
            if let Some(player) = engine.harness_player_mut(client.pid) {
                player.last_active = clock;
            }
        }
        engine.cycle();
        out.extend(client.packets());
    }
    out
}

/// The player's familiar: (nid, x, z).
fn familiar(engine: &Engine, client: &HarnessClient) -> Option<(Nid, u16, u16)> {
    let uid = varp(engine, client, "follower_uid");
    if uid <= 0 {
        return None;
    }
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.packed() as i32 == uid)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
}

/// Of obj `name` on the floor within 3 tiles of (x, z), level 0: (count, private to someone).
fn on_floor(engine: &Engine, x: u16, z: u16, name: &str) -> (u32, bool) {
    let o = id(engine, "obj", name);
    let (mut count, mut private) = (0, false);
    for tx in x - 3..=x + 3 {
        for tz in z - 3..=z + 3 {
            let Some(zone) = engine.zones.zone(tx, 0, tz) else {
                continue;
            };
            for obj in zone
                .objs
                .iter()
                .filter(|ob| ob.is_at(tx, tz) && ob.id() == o)
            {
                count += obj.count();
                private |= obj.has_receiver();
            }
        }
    }
    (count, private)
}

fn summoner(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_varp(engine, &client, "wolf_var", WOLF_COMPLETE << 1);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[ANIMALLORE] = 99;
    player.stats.levels[ANIMALLORE] = 99;
    player.stats.xp[ANIMALLORE] = XP_99;
    inv(engine, &client, "inv").clear();
    inv(engine, &client, "lore_bob").clear();
    set_varp(engine, &client, "lore_spell_points", 60);
    engine.harness_telejump(client.pid, OPEN.0, 0, OPEN.1);
    settle(engine, &mut client, 3);
    client
}

fn summoned(engine: &mut Engine, client: &mut HarnessClient, pouch: &str) -> Vec<(u16, Vec<u8>)> {
    give(engine, client, 0, pouch, 1);
    let o = id(engine, "obj", pouch);
    client.if_button(7, BACKPACK, 0, o);
    let packets = settle(engine, client, 3);
    assert!(familiar(engine, client).is_some(), "{pouch} summoned");
    packets
}

fn button(engine: &mut Engine, client: &mut HarnessClient, op: u8, name: &str) -> Vec<String> {
    client.if_button(op, com(name), 0xFFFF, TypeId::NULL);
    messages(&settle(engine, client, 3))
}

/// Store on the familiar (its npc op3), then the packets.
fn store(engine: &mut Engine, client: &mut HarnessClient) -> Vec<(u16, Vec<u8>)> {
    let (nid, ..) = familiar(engine, client).unwrap();
    client.op_npc(3, nid);
    settle(engine, client, 4)
}

fn panel_open(engine: &Engine, client: &HarnessClient) -> bool {
    is_open(engine, client, iface("lore_bank")) && is_open(engine, client, iface("lore_bank_side"))
}

/// An op on the side panel's backpack grid (665:0).
fn side_op(engine: &mut Engine, client: &mut HarnessClient, op: u8, slot: u16) -> Vec<String> {
    let o = inv(engine, client, "inv")
        .get(slot)
        .map(|i| i.obj)
        .unwrap_or(TypeId::NULL);
    client.if_button(op, com("lore_bank_side:lore_bob_layer"), slot, o);
    messages(&settle(engine, client, 2))
}

/// An op on the beast of burden's grid (671:27).
fn bob_op(engine: &mut Engine, client: &mut HarnessClient, op: u8, slot: u16) -> Vec<String> {
    let o = inv(engine, client, "lore_bob")
        .get(slot)
        .map(|i| i.obj)
        .unwrap_or(TypeId::NULL);
    client.if_button(op, com("lore_bank:lore_bob_layer"), slot, o);
    messages(&settle(engine, client, 2))
}

fn script_strings(packets: &[(u16, Vec<u8>)], script: i32, component: i32) -> Option<Vec<String>> {
    server::scripts(packets)
        .into_iter()
        .find(|(s, args)| *s == script && args.first() == Some(&Arg::Int(component)))
        .map(|(_, args)| {
            args.into_iter()
                .filter_map(|a| match a {
                    Arg::Str(s) => Some(s),
                    Arg::Int(_) => None,
                })
                .collect()
        })
}

#[test]
fn inv_530_is_saved_and_holds_each_beasts_slots() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let lore_bob = engine.cache.invs.get_by_debugname("lore_bob").unwrap();
        assert_eq!(lore_bob.id.int(), LORE_BOB);
        assert_eq!(lore_bob.scope, InvScope::Perm, "inv 530 is saved");
        let slots = bob_slots();
        assert_eq!(slots.len(), 9, "the 2011 wiki's nine beasts of burden");
        assert_eq!(slots["lore_pack_yak"], 30);
        assert_eq!(slots["lore_war_turtle"], 18);
        assert_eq!(slots["lore_snail"], 3);
    });
}

#[test]
fn store_opens_the_familiar_inventory_with_its_grids_and_ops() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_opener");
        summoned(engine, &mut client, "lore_pack_yak");
        let packets = store(engine, &mut client);
        assert!(panel_open(engine, &client), "671 beside 665");
        // fweGHCP-UzU @68: "Store-1 / Store-5 / Store-10 / Store-All / Store-X / Examine".
        let side = script_strings(&packets, 150, com("lore_bank_side:lore_bob_layer"))
            .expect("clientscript 150 on 665:0");
        assert_eq!(
            &side[..5],
            ["Store-1", "Store-5", "Store-10", "Store-All", "Store-X"]
        );
        // Dp3ZOK9EaCc @206: "...w-1 / ...w-5 / ...w-10 / ...w-All / ...w-X".
        let main = script_strings(&packets, 150, com("lore_bank:lore_bob_layer"))
            .expect("clientscript 150 on 671:27");
        assert_eq!(
            &main[..5],
            [
                "Withdraw-1",
                "Withdraw-5",
                "Withdraw-10",
                "Withdraw-All",
                "Withdraw-X"
            ]
        );
        // The grids: inv 530 six across, five down (Yi6oLl3ufAk @124, @128).
        let grid = server::scripts(&packets)
            .into_iter()
            .find(|(s, a)| {
                *s == 150 && a.first() == Some(&Arg::Int(com("lore_bank:lore_bob_layer")))
            })
            .unwrap()
            .1;
        assert_eq!(grid[1..4], [Arg::Int(LORE_BOB), Arg::Int(6), Arg::Int(5)]);
        assert!(
            server::events(&packets)
                .iter()
                .any(|&(c, from, to, _)| c == com("lore_bank:lore_bob_layer")
                    && from == 0
                    && to == 29),
            "the beast's 30 slots take ops"
        );
        no_script_errors(engine, "store");
    });
}

#[test]
fn interact_asks_chat_or_store_and_store_opens_the_panel() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_interactor");
        summoned(engine, &mut client, "lore_giant_ant");
        let (nid, ..) = familiar(engine, &client).unwrap();
        client.op_npc(1, nid);
        // fweGHCP-UzU @66, HJgNNzK_r7Q @42: "Select an Option" / "Chat" / "Store".
        let t = converse(engine, &mut client, &["Store"], 20);
        assert!(
            t.texts.iter().any(|s| s == "Select an Option"),
            "{:?}",
            t.texts
        );
        assert!(t.texts.iter().any(|s| s == "Chat"), "{:?}", t.texts);
        settle(engine, &mut client, 2);
        assert!(panel_open(engine, &client));
        no_script_errors(engine, "interact");
    });
}

#[test]
fn another_players_familiar_is_not_yours() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut owner = summoner(engine, "bob_owner");
        summoned(engine, &mut owner, "lore_pack_yak");
        let (nid, x, z) = familiar(engine, &owner).unwrap();
        let mut other = engine
            .harness_login_returning("bob_stranger")
            .expect("login");
        engine.harness_telejump(other.pid, x + 1, 0, z + 1);
        settle(engine, &mut other, 2);
        other.op_npc(3, nid);
        let said = messages(&settle(engine, &mut other, 4));
        // lJyvAI0efmA 2011-01-15 @16.
        assert!(
            said.iter().any(|m| m == "This is not your familiar."),
            "{said:?}"
        );
        assert!(!is_open(engine, &other, iface("lore_bank")));
        no_script_errors(engine, "not yours");
    });
}

#[test]
fn store_ops_move_their_amounts_up_to_the_beasts_slots() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_storer");
        // The thorny snail carries 3.
        summoned(engine, &mut client, "lore_snail");
        for slot in 1..7 {
            give(engine, &client, slot, "lobster", 1);
        }
        give(engine, &client, 10, "coins", 1000);
        store(engine, &mut client);
        side_op(engine, &mut client, 1, 1);
        assert_eq!(total(engine, &client, "lore_bob", "lobster"), 1, "Store-1");
        side_op(engine, &mut client, 2, 2);
        assert_eq!(used(engine, &client), 3, "Store-5 fills the snail's 3");
        assert_eq!(total(engine, &client, "inv", "lobster"), 3);
        let said = side_op(engine, &mut client, 4, 5);
        assert!(!said.is_empty(), "a full beast says so");
        assert_eq!(
            total(engine, &client, "inv", "lobster"),
            3,
            "nothing more taken"
        );

        // A stack takes one slot: Store-X on coins with a pack yak.
        button(engine, &mut client, 2, "lore_stats_side:dismiss_button");
        inv(engine, &client, "lore_bob").clear();
        summoned(engine, &mut client, "lore_pack_yak");
        store(engine, &mut client);
        let coins = inv(engine, &client, "inv")
            .get(10)
            .map(|i| i.obj)
            .expect("coins");
        client.if_button(5, com("lore_bank_side:lore_bob_layer"), 10, coins);
        settle(engine, &mut client, 2);
        client.resume_p_countdialog(250);
        settle(engine, &mut client, 2);
        assert_eq!(total(engine, &client, "lore_bob", "coins"), 250, "Store-X");
        assert_eq!(total(engine, &client, "inv", "coins"), 750);
        no_script_errors(engine, "store ops");
    });
}

#[test]
fn a_beast_refuses_untradeable_valuable_and_essence_and_an_abyssal_one_takes_only_essence() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_refused");
        summoned(engine, &mut client, "lore_pack_yak");
        give(engine, &client, 1, "ectophial", 1);
        give(engine, &client, 2, "abyssal_whip", 1);
        give(engine, &client, 3, "blankrune_high", 1);
        give(engine, &client, 4, "lobster", 1);
        store(engine, &mut client);
        for slot in 1..4 {
            let said = side_op(engine, &mut client, 1, slot);
            assert!(!said.is_empty(), "slot {slot} refused with a line");
        }
        assert_eq!(used(engine, &client), 0, "none of the three taken");
        side_op(engine, &mut client, 1, 4);
        assert_eq!(total(engine, &client, "lore_bob", "lobster"), 1);

        // The abyssal titan: 7 unnoted essence, nothing else.
        if_close(engine, &mut client);
        bob_op(engine, &mut client, 1, 0);
        button(engine, &mut client, 2, "lore_stats_side:dismiss_button");
        inv(engine, &client, "lore_bob").clear();
        inv(engine, &client, "inv").clear();
        summoned(engine, &mut client, "lore_abyssal_titan");
        for slot in 0..9 {
            give(engine, &client, slot, "blankrune_high", 1);
        }
        give(engine, &client, 9, "lobster", 1);
        store(engine, &mut client);
        let said = side_op(engine, &mut client, 1, 9);
        assert!(!said.is_empty(), "the titan refuses a lobster");
        side_op(engine, &mut client, 4, 0);
        assert_eq!(
            total(engine, &client, "lore_bob", "blankrune_high"),
            7,
            "Store-All fills the titan's seven"
        );
        let essence = id(engine, "obj", "blankrune_high");
        let slot = (0..28)
            .find(|&s| {
                inv(engine, &client, "inv")
                    .get(s)
                    .is_some_and(|i| i.obj == essence)
            })
            .unwrap();
        let said = side_op(engine, &mut client, 1, slot);
        assert!(!said.is_empty(), "a full titan says so");
        assert_eq!(total(engine, &client, "inv", "blankrune_high"), 2);
        no_script_errors(engine, "refusals");
    });
}

fn if_close(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    client.send(ClientProt::CloseModal, &[]);
    messages(&settle(engine, client, 2))
}

#[test]
fn withdraw_ops_give_items_back_and_an_empty_beast_says_so() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_withdrawer");
        summoned(engine, &mut client, "lore_terrorbird");
        let lobster = id(engine, "obj", "lobster");
        for slot in 0..8 {
            inv(engine, &client, "lore_bob").set(slot, lobster, 1);
        }
        store(engine, &mut client);
        bob_op(engine, &mut client, 1, 0);
        assert_eq!(total(engine, &client, "inv", "lobster"), 1, "Withdraw-1");
        bob_op(engine, &mut client, 2, 1);
        assert_eq!(total(engine, &client, "inv", "lobster"), 6, "Withdraw-5");
        let said = bob_op(engine, &mut client, 4, 6);
        assert_eq!(total(engine, &client, "inv", "lobster"), 8, "Withdraw-All");
        assert_eq!(used(engine, &client), 0);
        assert!(said.iter().any(|m| m == NO_MORE), "{said:?}");
        no_script_errors(engine, "withdraw");
    });
}

#[test]
fn take_bob_takes_what_fits_and_says_when_the_beast_is_empty() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_taker");
        summoned(engine, &mut client, "lore_pack_yak");
        let lobster = id(engine, "obj", "lobster");
        for slot in 0..30 {
            inv(engine, &client, "lore_bob").set(slot, lobster, 1);
        }
        // The orb's Take BoB (747:12): 28 fit, 2 stay, no line (HJgNNzK_r7Q @66-68).
        let said = button(engine, &mut client, 6, "topstat_lore:bob_layer");
        assert_eq!(total(engine, &client, "inv", "lobster"), 28);
        assert_eq!(used(engine, &client), 2);
        assert!(!said.iter().any(|m| m == NO_MORE), "{said:?}");
        // Follower Details' Take BoB (662:67), with room: the rest, and the line.
        inv(engine, &client, "inv").clear();
        let said = button(engine, &mut client, 1, "lore_stats_side:bobdump");
        assert_eq!(total(engine, &client, "inv", "lobster"), 2);
        assert!(said.iter().any(|m| m == NO_MORE), "{said:?}");
        // The panel's Take BoB (671:29), on an empty beast.
        store(engine, &mut client);
        let said = button(engine, &mut client, 1, "lore_bank:bobdump");
        assert!(said.iter().any(|m| m == NO_MORE), "{said:?}");
        // The orb's left-click twin (747:21).
        if_close(engine, &mut client);
        inv(engine, &client, "lore_bob").set(0, lobster, 1);
        button(engine, &mut client, 1, "topstat_lore:bob_op1");
        assert_eq!(total(engine, &client, "inv", "lobster"), 3);
        no_script_errors(engine, "take bob");
    });
}

#[test]
fn closing_the_panel_with_items_stored_gives_the_note() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_noter");
        summoned(engine, &mut client, "lore_terrorbird");
        give(engine, &client, 1, "lobster", 1);
        store(engine, &mut client);
        let said = if_close(engine, &mut client);
        assert!(!said.iter().any(|m| m == NOTE), "nothing stored: {said:?}");
        store(engine, &mut client);
        side_op(engine, &mut client, 1, 1);
        let said = if_close(engine, &mut client);
        // fweGHCP-UzU @70.
        assert!(said.iter().any(|m| m == NOTE), "{said:?}");
        no_script_errors(engine, "note");
    });
}

#[test]
fn dismissing_a_beast_with_items_asks_and_drops_them() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_dismisser");
        summoned(engine, &mut client, "lore_pack_yak");
        let shark = id(engine, "obj", "shark");
        inv(engine, &client, "lore_bob").set(0, shark, 1);
        inv(engine, &client, "lore_bob").set(1, shark, 1);
        client.if_button(
            1,
            com("lore_stats_side:dismiss_button"),
            0xFFFF,
            TypeId::NULL,
        );
        let t = converse(engine, &mut client, &["No."], 20);
        // eXsj-KUd-dE 2010-12-15 @28.
        assert!(
            t.said("Are you sure you want to dismiss your familiar? It will drop the items it is carrying if you do."),
            "{:?}",
            t.texts
        );
        assert!(familiar(engine, &client).is_some());
        assert_eq!(used(engine, &client), 2);

        let (_, x, z) = familiar(engine, &client).unwrap();
        client.if_button(
            1,
            com("lore_stats_side:dismiss_button"),
            0xFFFF,
            TypeId::NULL,
        );
        let t = converse(engine, &mut client, &["Yes."], 20);
        assert!(familiar(engine, &client).is_none());
        assert_eq!(used(engine, &client), 0);
        assert!(t.messages.iter().any(|m| m == DROPPED), "{:?}", t.messages);
        let (count, private) = on_floor(engine, x, z, "shark");
        assert_eq!(count, 2, "on the floor where the yak stood");
        assert!(private, "seen by its owner first");

        // An empty beast asks the plain question (z9Tm36q1Avo, Dec 2011).
        summoned(engine, &mut client, "lore_pack_yak");
        client.if_button(
            1,
            com("lore_stats_side:dismiss_button"),
            0xFFFF,
            TypeId::NULL,
        );
        let t = converse(engine, &mut client, &["Yes."], 20);
        assert!(!t.said("It will drop"), "{:?}", t.texts);
        assert!(familiar(engine, &client).is_none());
        no_script_errors(engine, "dismiss");
    });
}

#[test]
fn a_beasts_items_drop_when_its_time_runs_out() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_expiry");
        summoned(engine, &mut client, "lore_terrorbird");
        let shark = id(engine, "obj", "shark");
        inv(engine, &client, "lore_bob").set(0, shark, 1);
        set_time_left(engine, &client, 1);
        let (_, x, z) = familiar(engine, &client).unwrap();
        let said = messages(&settle(engine, &mut client, 60));
        assert!(familiar(engine, &client).is_none(), "gone");
        // The 2011 wiki's Beast of Burden (17 Apr 2011); soHnQ0hPKt8 2010-12-23 @33.
        assert!(said.iter().any(|m| m == DROPPED), "{said:?}");
        assert_eq!(used(engine, &client), 0);
        assert_eq!(on_floor(engine, x, z, "shark").0, 1);
        no_script_errors(engine, "expiry");
    });
}

#[test]
fn a_death_drops_the_beasts_items() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_mortal");
        summoned(engine, &mut client, "lore_terrorbird");
        let shark = id(engine, "obj", "shark");
        inv(engine, &client, "lore_bob").set(0, shark, 1);
        let (_, x, z) = familiar(engine, &client).unwrap();
        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[queue,player_death]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("death");
        settle(engine, &mut client, 8);
        // 647's death waits at its Items kept screen: confirming it (the close that queues the
        // respawn) is what sends the familiar away and drops what it carried.
        engine
            .run_script_by_name(
                "[queue,death_respawn]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("respawn");
        settle(engine, &mut client, 8);
        assert!(familiar(engine, &client).is_none());
        assert_eq!(used(engine, &client), 0);
        assert_eq!(
            on_floor(engine, x, z, "shark").0,
            1,
            "where the familiar was"
        );
        no_script_errors(engine, "death");
    });
}

#[test]
fn the_banks_button_empties_the_beast_into_the_bank() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_banker");
        engine.harness_open_main(client.pid, iface("bank_v2_main"));
        settle(engine, &mut client, 1);
        let said = button(engine, &mut client, 1, "bank_v2_main:bank_bob_button");
        assert!(
            said.iter()
                .any(|m| m == "You do not have a beast of burden."),
            "{said:?}"
        );
        summoned(engine, &mut client, "lore_pack_yak");
        engine.harness_open_main(client.pid, iface("bank_v2_main"));
        settle(engine, &mut client, 1);
        let said = button(engine, &mut client, 1, "bank_v2_main:bank_bob_button");
        // Void's, unconfirmed (BankDeposit.kt).
        assert!(
            said.iter()
                .any(|m| m == "Your familiar has no items to deposit."),
            "{said:?}"
        );
        let lobster = id(engine, "obj", "lobster");
        inv(engine, &client, "lore_bob").set(0, lobster, 1);
        inv(engine, &client, "lore_bob").set(1, lobster, 1);
        button(engine, &mut client, 1, "bank_v2_main:bank_bob_button");
        assert_eq!(used(engine, &client), 0);
        assert_eq!(total(engine, &client, "bank", "lobster"), 2);
        no_script_errors(engine, "bank");
    });
}

#[test]
fn inv_530_is_sent_at_login_for_items_kept_on_death() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "bob_relogger");
        let packets = summoned(engine, &mut client, "lore_pack_yak");
        assert!(
            server::invs(&packets).iter().any(|i| i.inv == LORE_BOB),
            "sent with the summon"
        );
        let lobster = id(engine, "obj", "lobster");
        inv(engine, &client, "lore_bob").set(0, lobster, 1);
        let packets = settle(engine, &mut client, 2);
        assert!(
            server::inv_changes(&packets)
                .iter()
                .any(|(i, ..)| *i == LORE_BOB)
                || server::invs(&packets).iter().any(|i| i.inv == LORE_BOB),
            "a change goes out"
        );
        // A new session: the client has no inv 530 until the familiar comes back.
        let kept: Vec<(&str, i32)> = ["follower_obj", "lore_npc_head", "lore_timer_var"]
            .iter()
            .map(|n| (*n, varp(engine, &client, n)))
            .collect();
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .logout_requested = true;
        settle(engine, &mut client, 4);
        let mut client = engine
            .harness_login_returning("bob_relogger")
            .expect("login");
        settle(engine, &mut client, 2);
        for (name, value) in &kept {
            set_varp(engine, &client, name, *value);
        }
        inv(engine, &client, "lore_bob").set(0, lobster, 1);
        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[proc,lore_login]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("lore_login");
        let packets = settle(engine, &mut client, 2);
        let sent = server::invs(&packets);
        let bob = sent
            .iter()
            .find(|i| i.inv == LORE_BOB)
            .expect("inv 530 at login");
        assert_eq!(bob.slots[0], Some((lobster.int(), 1)));
        no_script_errors(engine, "login");
    });
}

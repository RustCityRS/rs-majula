//! Bogrog's shard swap: interface 78, "Summoning Pouch Trade-In", at the charged obelisk of Gu'Tanoth.
//!
//! - The menu (Value, Trade, Trade-5, Trade-10, Trade-All, Trade-X), the messages and the window
//!   staying open: the recording https://www.youtube.com/watch?v=TIsfG7Cubms (28 Oct 2010).
//! - Shards per pouch or scroll are cache 786's param 457 (none = 1), scrolls per exchange its
//!   param 599 (none = 1), the slots enums 1182 and 1277 / 1188, the level param 394.

// 647 only: the Summoning scripts live in content/647 alone; content/742 has none.
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::types::ParamValue;
use rs_test::names::{com, iface};
use rs_test::runner;
use rs_test::talk::converse;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const ANIMALLORE: usize = 23;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn enum_obj(engine: &Engine, enum_id: u16, key: i32) -> Option<TypeId> {
    let e = engine.cache.enums.get_by_id(TypeId::new(enum_id)).unwrap();
    match e.values.get(&key) {
        Some(ParamValue::Int(v)) if *v >= 0 => Some(TypeId::from_int(*v)),
        _ => None,
    }
}

/// The grid slot (1-78) whose entry in enum `enum_id` is `wanted`.
fn slot_of(engine: &Engine, enum_id: u16, wanted: TypeId) -> i32 {
    (1..=78)
        .find(|&slot| enum_obj(engine, enum_id, slot) == Some(wanted))
        .unwrap_or_else(|| panic!("enum {enum_id} has no {wanted:?}"))
}

fn backpack<'a>(engine: &'a mut Engine, client: &HarnessClient) -> &'a mut rs_inv::Inventory {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
}

fn held(engine: &mut Engine, client: &HarnessClient, o: TypeId) -> u32 {
    backpack(engine, client).total(o)
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.tick();
        out.extend(client.packets());
    }
    out
}

fn messages(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

fn is_open(engine: &Engine, client: &HarnessClient) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface("interface_78"))
}

/// A player of `level` Summoning beside Bogrog, an empty backpack; clicks op `op` on him.
fn at_bogrog(
    engine: &mut Engine,
    name: &str,
    level: u16,
    op: u8,
) -> (HarnessClient, Vec<(u16, Vec<u8>)>) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[ANIMALLORE] = level;
    player.stats.levels[ANIMALLORE] = level;
    backpack(engine, &client).clear();
    let bogrog = engine.cache.npcs.get_by_debugname("wolf_bogrog_ogre").unwrap().id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
        .find(|(_, id, _)| *id == bogrog)
        .map(|(nid, _, c)| (nid, c.x(), c.z()))
        .expect("Bogrog spawned");
    // He is two tiles square.
    let (bx, bz) = [(x, z - 1), (x - 1, z), (x + 2, z), (x, z + 2)]
        .into_iter()
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside Bogrog");
    engine.harness_telejump(client.pid, bx, 0, bz);
    settle(engine, &mut client, 3);
    client.op_npc(op, nid);
    let packets = settle(engine, &mut client, 6);
    (client, packets)
}

/// Clicks `op` on grid slot `slot` of the layer `layer`, drawing `o`.
fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    layer: &str,
    slot: i32,
    o: TypeId,
) -> Vec<String> {
    client.if_button(op, com(layer), ((slot - 1) * 5 + 2) as u16, o);
    messages(&settle(engine, client, 4))
}

const POUCHES: &str = "interface_78:lore_pouch_layer";
const SCROLLS: &str = "interface_78:lore_scroll_layer";

#[test]
fn swap_takes_pouches_noted_or_not_for_shards() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, packets) = at_bogrog(engine, "bogrog_swap", 99, 4);
        assert!(is_open(engine, &client), "the trade-in window");
        assert!(
            messages(&packets)
                .iter()
                .any(|m| m == "Pick the pouches and scrolls you wish to trade for shards."),
            "{:?}",
            messages(&packets)
        );

        let pouch = obj(engine, "lore_scorpion");
        let note = engine.cache.objs.get_by_id(pouch).unwrap().certlink.unwrap();
        let shards = obj(engine, "lore_spirit_shard");
        let slot = slot_of(engine, 1182, pouch);
        backpack(engine, &client).set(0, pouch, 1);
        backpack(engine, &client).set(1, note, 20);

        let said = click(engine, &mut client, 1, POUCHES, slot, pouch);
        assert_eq!(
            said,
            ["You'll receive 40 shards in exchange for one Spirit scorpion pouch."]
        );
        assert_eq!(held(engine, &client, shards), 0);

        let said = click(engine, &mut client, 2, POUCHES, slot, pouch);
        assert_eq!(said, ["You swapped 1 pouches and received 40 shards."]);
        assert_eq!(held(engine, &client, shards), 40);
        assert_eq!(held(engine, &client, pouch), 0);
        assert!(is_open(engine, &client), "the window stays open");

        let said = click(engine, &mut client, 3, POUCHES, slot, pouch);
        assert_eq!(said, ["You swapped 5 pouches and received 200 shards."]);
        assert_eq!(held(engine, &client, note), 15);

        client.if_button(7, com(POUCHES), ((slot - 1) * 5 + 2) as u16, pouch);
        settle(engine, &mut client, 2);
        client.resume_p_countdialog(2);
        let said = messages(&settle(engine, &mut client, 3));
        assert_eq!(said, ["You swapped 2 pouches and received 80 shards."]);

        let said = click(engine, &mut client, 5, POUCHES, slot, pouch);
        assert_eq!(said, ["You swapped 13 pouches and received 520 shards."]);
        assert_eq!(held(engine, &client, note), 0);
        assert_eq!(held(engine, &client, shards), 840);

        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn scrolls_swap_in_lots_of_the_cache_count() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = at_bogrog(engine, "bogrog_scroll", 99, 4);
        let pouch = obj(engine, "lore_spirit_wolf");
        let slot = slot_of(engine, 1277, pouch);
        let scroll = enum_obj(engine, 1188, slot).unwrap();
        let int_param = |engine: &Engine, id: u16| match engine
            .cache
            .objs
            .get_by_id(scroll)
            .unwrap()
            .params
            .as_ref()
            .and_then(|p| p.get(&TypeId::new(id)))
        {
            Some(ParamValue::Int(v)) if *v > 0 => *v as u32,
            _ => 1,
        };
        let (each, lot) = (int_param(engine, 457), int_param(engine, 599));
        assert_eq!(lot, 3, "Howl goes in threes");
        let shards = obj(engine, "lore_spirit_shard");
        backpack(engine, &client).set(0, scroll, 8);

        click(engine, &mut client, 5, SCROLLS, slot, scroll);
        assert_eq!(held(engine, &client, scroll), 2, "two lots of three");
        assert_eq!(held(engine, &client, shards), 2 * each);

        // Two scrolls are short of a lot.
        click(engine, &mut client, 2, SCROLLS, slot, scroll);
        assert_eq!(held(engine, &client, scroll), 2);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn a_pouch_above_the_level_is_not_taken() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // Spirit scorpion needs 19.
        let (mut client, _) = at_bogrog(engine, "bogrog_low", 18, 4);
        let pouch = obj(engine, "lore_scorpion");
        let slot = slot_of(engine, 1182, pouch);
        backpack(engine, &client).set(0, pouch, 1);
        click(engine, &mut client, 2, POUCHES, slot, pouch);
        assert_eq!(held(engine, &client, pouch), 1);
        let shards = obj(engine, "lore_spirit_shard");
        assert_eq!(held(engine, &client, shards), 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn talking_gives_his_line_then_the_window() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = at_bogrog(engine, "bogrog_talk", 99, 1);
        assert!(!is_open(engine, &client), "he speaks first");
        let talk = converse(engine, &mut client, &[], 100);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        settle(engine, &mut client, 3);
        assert!(is_open(engine, &client), "then the trade-in window");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

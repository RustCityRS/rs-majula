//! Recipe for Disaster: Freeing the Mountain Dwarf. Progress `hundred_dwarf_quest`: 10 started,
//! 60 complete (cache all.quest entry 161); 20 to 50 are our own steps. Dialogue: RuneScape Wiki
//! transcript "Recipe for Disaster/Freeing the Mountain Dwarf"; stages: 2011 wiki oldid 4349550.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world::meet;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// A varp, or a varpbit when `name` is one (hundred_main_quest_var is a varpbit).
fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, v: i32) {
    if let Some(bit) = engine.cache.varpbits.get_by_debugname(name) {
        let (basevar, start) = (bit.basevar, u32::from(bit.start_bit));
        let width = u32::from(bit.end_bit - bit.start_bit) + 1;
        let mask = (((1u64 << width) - 1) as u32) << start;
        let player = engine.harness_player_mut(client.pid).unwrap();
        let old = player.vars.get(basevar).as_int() as u32;
        player.vars.set(
            basevar,
            VarValue::Int(((old & !mask) | ((v as u32) << start)) as i32),
        );
        return;
    }
    let id = ty(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(v));
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    if let Some(bit) = engine.cache.varpbits.get_by_debugname(name) {
        let value = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(bit.basevar)
            .as_int() as u32;
        let width = u32::from(bit.end_bit - bit.start_bit) + 1;
        return ((value >> bit.start_bit) & ((1u64 << width) - 1) as u32) as i32;
    }
    let id = ty(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

/// A player beside the old dwarf of the tunnel, the quest at `stage`.
fn by_the_dwarf(engine: &mut Engine, name: &str, stage: i32, dad: i32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let ids: Vec<TypeId> = ["npc_3401"]
        .iter()
        .filter_map(|n| engine.cache.npcs.get_by_debugname(n).map(|t| t.id))
        .collect();
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| ids.contains(&n.npc.uid.id()))
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("the old dwarf");
    engine.harness_telejump(client.pid, x + 1, 0, z);
    set_var(engine, &client, "hundred_dwarf_quest", stage);
    set_var(engine, &client, "hundred_dwarf_multi_dad", dad);
    engine.tick();
    client.packets();
    (client, nid)
}

#[test]
fn rohak_names_his_price_and_takes_the_gold() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let (mut client, nid) = by_the_dwarf(engine, "rfd1_price", 30, 1);
        give(engine, &client, 0, "coins", 100);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(talk.said("100 gold, no less!"), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "hundred_dwarf_quest"), 40);
        assert_eq!(total(engine, &client, "coins"), 0);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

#[test]
fn the_ingredients_bake_the_cake() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let (mut client, nid) = by_the_dwarf(engine, "rfd1_bake", 40, 1);
        give(engine, &client, 0, "egg", 1);
        give(engine, &client, 1, "pot_flour", 1);
        give(engine, &client, 2, "bucket_milk", 1);
        give(engine, &client, 3, "bowl_water", 1);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(talk.said("as good as my word"), "{:?}", talk.texts);
        assert_eq!(var(engine, &client, "hundred_dwarf_quest"), 50);
        for o in ["egg", "pot_flour", "bucket_milk", "bowl_water"] {
            assert_eq!(total(engine, &client, o), 0, "{o} is handed over");
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before);
    });
}

#[test]
fn a_missing_ingredient_keeps_the_cake_unbaked() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = by_the_dwarf(engine, "rfd1_missing", 40, 1);
        give(engine, &client, 0, "egg", 1);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(
            talk.said("Have you forgotten the ingredients list"),
            "{:?}",
            talk.texts
        );
        assert_eq!(var(engine, &client, "hundred_dwarf_quest"), 40);
        assert_eq!(total(engine, &client, "egg"), 1);
    });
}

#[test]
fn rohak_refuses_the_recipe_before_the_ales() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = by_the_dwarf(engine, "rfd1_refuse", 20, 1);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 40);
        assert!(
            talk.said("I would never give away me special rock cake recipe"),
            "{:?}",
            talk.texts
        );
        assert_eq!(var(engine, &client, "hundred_dwarf_quest"), 20);
    });
}

const COOKING: usize = 7;
const SLAYER: usize = 18;
/// The room of the frozen council, in mapsquare 29_83.
fn in_the_hub(engine: &Engine, client: &HarnessClient) -> bool {
    let (x, z) = at(engine, client.pid);
    x >> 6 == 29 && z >> 6 == 83
}

fn at(engine: &Engine, pid: Pid) -> (u16, u16) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(name).expect(name).id
}

/// Ticks, keeping the connection and the player alive.
fn wait(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn go(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    engine.harness_telejump(client.pid, x, level, z);
    wait(engine, client, 3);
}

fn use_loc(engine: &mut Engine, client: &mut HarnessClient, name: &str, x: u16, z: u16) {
    let id = loc(engine, name);
    client.op_loc(1, x, z, id);
    // The walk from the dwarf round the banquet table to the barrier takes over 12 ticks.
    wait(engine, client, 40);
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    let inv = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28u16)
        .find(|s| inv.get(*s).is_some_and(|i| i.obj == o))
        .unwrap_or_else(|| panic!("no {name} carried"))
}

/// Talks to the nearest spawned npc of that type and answers with `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let nid = approach(engine, client, npc);
    talk_to(client, nid);
    converse(engine, client, choices, 120)
}

/// The first spawned npc of that type, the player moved to where it can be reached.
fn approach(engine: &mut Engine, client: &mut HarnessClient, npc: &str) -> Nid {
    let want = engine.cache.npcs.get_by_debugname(npc).expect(npc).id;
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{npc} is not spawned"));
    meet(engine, client.pid, nid);
    wait(engine, client, 3);
    nid
}

fn enter_the_dining_room(engine: &mut Engine, client: &mut HarnessClient) {
    go(engine, client, (3214, 3221), 0);
    use_loc(engine, client, "hundred_lumbridge_doubledoorl", 3213, 3221);
    assert!(
        in_the_hub(engine, client),
        "in the hall: {:?}",
        at(engine, client.pid)
    );
}

fn leave_the_dining_room(engine: &mut Engine, client: &mut HarnessClient) {
    use_loc(engine, client, "hundred_portal_door3", 1867, 5323);
    assert_eq!(at(engine, client.pid), (3213, 3221), "back in Lumbridge");
}

/// A player with Another Cook's Quest done and nothing else set.
fn guest(engine: &mut Engine, name: &str, main: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    wait(engine, &mut client, 10);
    set_var(engine, &client, "hundred_main_quest_var", main);
    client
}

#[test]
fn the_dining_room_opens_as_before_until_another_cooks_quest_is_done() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = guest(engine, "rfd1_nodoor", 0);
        go(engine, &mut client, (3214, 3221), 0);
        use_loc(
            engine,
            &mut client,
            "hundred_lumbridge_doubledoorl",
            3213,
            3221,
        );
        assert!(!in_the_hub(engine, &client), "{:?}", at(engine, client.pid));
        assert_eq!(var(engine, &client, "hundred_main_quest_var"), 0);
    });
}

#[test]
fn both_dining_room_doors_and_the_kitchens_lead_to_the_council_and_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = guest(engine, "rfd1_doors", 3);
        go(engine, &mut client, (3214, 3222), 0);
        use_loc(
            engine,
            &mut client,
            "hundred_lumbridge_doubledoorr",
            3213,
            3222,
        );
        assert!(in_the_hub(engine, &client), "{:?}", at(engine, client.pid));
        use_loc(engine, &mut client, "hundred_portal_door2", 1867, 5324);
        assert_eq!(at(engine, client.pid), (3213, 3222));
        go(engine, &mut client, (3207, 3216), 0);
        use_loc(engine, &mut client, "hundred_lumbridge_door", 3207, 3217);
        assert!(in_the_hub(engine, &client), "{:?}", at(engine, client.pid));
        assert_eq!(var(engine, &client, "hundred_main_quest_var"), 3);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn freeing_the_mountain_dwarf_plays_from_the_hall_to_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = guest(engine, "rfd1_full", 2);
        let q = "hundred_dwarf_quest";

        // The dwarf in the banquet hall starts it.
        enter_the_dining_room(engine, &mut client);
        assert_eq!(var(engine, &client, "hundred_main_quest_var"), 3);
        let base = loc(engine, "hundred_dwarf_ambassador_base");
        client.op_loc(1, 1862, 5321, base);
        let talked = converse(engine, &mut client, &[], 80);
        assert!(talked.said("How do I protect you"), "{:?}", talked.texts);
        assert_eq!(var(engine, &client, q), 10);
        leave_the_dining_room(engine, &mut client);

        // The barmaid's secret, then four golden ales.
        give(engine, &client, 0, "coins", 400);
        let talked = talk(
            engine,
            &mut client,
            "risingsun_barmaid",
            &[
                "What can you tell me about dwarves and ale?",
                "I could offer you some in return, how about 200 gold?",
            ],
        );
        assert_eq!(var(engine, &client, q), 20, "{:?}", talked.texts);
        for _ in 0..4 {
            talk(
                engine,
                &mut client,
                "risingsun_barmaid",
                &["What ales are you serving?", "One Asgarnian Ale, please."],
            );
        }
        assert_eq!(total(engine, &client, "asgarnian_ale"), 4);
        for _ in 0..4 {
            let (coins, ale) = (
                ty(engine, "obj", "coins"),
                ty(engine, "obj", "asgarnian_ale"),
            );
            let (from, to) = (
                slot_of(engine, &client, "coins"),
                slot_of(engine, &client, "asgarnian_ale"),
            );
            client.if_button_t(BACKPACK, from, coins, BACKPACK, to, ale);
            wait(engine, &mut client, 3);
        }
        assert_eq!(total(engine, &client, "hundred_dwarf_asgarnian_ale"), 4);

        // Rohak in the tunnel.
        let talked = talk(engine, &mut client, "npc_3401", &[]);
        assert!(
            talked.said("never would old Rohak") || talked.said("Never would old Rohak"),
            "{:?}",
            talked.texts
        );
        for _ in 0..4 {
            let nid = approach(engine, &mut client, "npc_3401");
            let ale = ty(engine, "obj", "hundred_dwarf_asgarnian_ale");
            let slot = slot_of(engine, &client, "hundred_dwarf_asgarnian_ale");
            client.op_npc_t(nid, BACKPACK, slot, ale);
            converse(engine, &mut client, &[], 80);
        }
        assert_eq!(var(engine, &client, q), 30);
        assert_eq!(
            var(engine, &client, "hundred_dwarf_multi_dad"),
            1,
            "he is still there"
        );
        let talked = talk(engine, &mut client, "npc_3401", &[]);
        assert!(talked.said("100 gold, no less!"), "{:?}", talked.texts);
        assert_eq!(var(engine, &client, q), 40);
        for (slot, o) in ["egg", "pot_flour", "bucket_milk", "bowl_water"]
            .iter()
            .enumerate()
        {
            give(engine, &client, 10 + slot as u16, o, 1);
        }
        talk(engine, &mut client, "npc_3401", &[]);
        assert_eq!(var(engine, &client, q), 50);

        // The hot cake off the table, in gloves, and the icefiend that cools it.
        let inv = ty(engine, "inv", "worn");
        let gloves = ty(engine, "obj", "leather_gloves");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(9, gloves, 1);
        go(engine, &mut client, (2867, 9874), 0);
        let hot = ty(engine, "obj", "hundred_dwarf_hot_rockcake");
        client.op_obj(3, 2867, 9875, hot);
        wait(engine, &mut client, 8);
        assert_eq!(total(engine, &client, "hundred_dwarf_hot_rockcake"), 1);
        let fiend = approach(engine, &mut client, "icemt_icefiend_multi");
        engine.get_npc_mut(fiend).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        for tick in 0..300 {
            if total(engine, &client, "hundred_dwarf_cool_rockcake") == 1 {
                break;
            }
            if tick % 15 == 0 {
                let player = engine.harness_player_mut(client.pid).unwrap();
                life::set(player, 99 * life::SCALE);
                client.op_npc(2, fiend);
            }
            engine.tick();
            client.packets();
        }
        assert_eq!(
            total(engine, &client, "hundred_dwarf_cool_rockcake"),
            1,
            "the dying breath"
        );

        // Back to the dwarf.
        let xp = |engine: &Engine, client: &HarnessClient| {
            let p = engine.harness_player(client.pid).unwrap();
            (p.stats.xp[SLAYER], p.stats.xp[COOKING])
        };
        enter_the_dining_room(engine, &mut client);
        let before = xp(engine, &client);
        let cool = ty(engine, "obj", "hundred_dwarf_cool_rockcake");
        let slot = slot_of(engine, &client, "hundred_dwarf_cool_rockcake");
        client.op_loc_t(1862, 5321, base, BACKPACK, slot, cool);
        converse(engine, &mut client, &[], 80);
        wait(engine, &mut client, 5);
        assert_eq!(var(engine, &client, q), 60);
        let after = xp(engine, &client);
        assert_eq!((after.0 - before.0, after.1 - before.1), (10_000, 10_000));
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

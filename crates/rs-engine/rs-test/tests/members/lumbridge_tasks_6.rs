//! The first beginner's Tasks of Lumbridge and Draynor (`tasks/scripts/task_lumbridge.rs2`): those
//! done by making or gathering one thing, anywhere ("Mine some tin."; the texts are cache 786's,
//! enum_3483's structs 1520-1571).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_util::Nid;
use rs_test::runner;
use rs_test::talk::task_done;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COOKING: usize = 7;
const WOODCUTTING: usize = 8;
const FISHING: usize = 10;
const FIREMAKING: usize = 11;
const CRAFTING: usize = 12;
const SMITHING: usize = 13;
const MINING: usize = 14;
const XP_99: i32 = 130_344_310;

/// The only Task this game message list completes must be `task` (or none).
fn assert_only(said: &[String], task: Option<&str>) {
    let done: Vec<&str> = said.iter().filter_map(|m| task_done(m)).collect();
    assert_eq!(done, Vec::from_iter(task), "{said:?}");
}

/// task_progress_overall (varpbit 8601: varp 1958 bits 0-11).
fn overall(engine: &Engine, client: &HarnessClient) -> i32 {
    let player = engine.harness_player(client.pid).unwrap();
    player.vars.get(1958).as_int() & 0xFFF
}

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for tick in 0..n {
        if tick % 20 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    let obj = engine.cache.objs.get_by_debugname(name);
    obj.unwrap_or_else(|| panic!("no obj {name}")).id
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    let loc = engine.cache.locs.get_by_debugname(name);
    loc.unwrap_or_else(|| panic!("no loc {name}")).id
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(obj_id(engine, name))
}

/// A new player on a walkable tile beside (x, z), with `items` in the backpack and level 99 in
/// `stats`.
fn beside(
    engine: &mut Engine,
    name: &str,
    (x, z): (u16, u16),
    items: &[(&str, u32)],
    stats: &[usize],
) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let (sx, sz) = (1..=3i16)
        .flat_map(|r| (-r..=r).flat_map(move |dx| (-r..=r).map(move |dz| (dx, dz))))
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside it");
    engine.harness_telejump(client.pid, sx, 0, sz);
    give(engine, &client, items);
    let player = engine.harness_player_mut(client.pid).unwrap();
    for &stat in stats {
        player.stats.levels[stat] = 99;
        player.stats.base_levels[stat] = 99;
        player.stats.xp[stat] = XP_99;
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

/// Puts `items` in the backpack's first slots.
fn give(engine: &mut Engine, client: &HarnessClient, items: &[(&str, u32)]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<_> = items.iter().map(|&(n, c)| (obj_id(engine, n), c)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    let inv = player.invs.get_mut(&inv).unwrap();
    for (slot, (id, count)) in (0u16..).zip(ids) {
        inv.set(slot, id, count);
    }
}

/// Puts the player back on Tutorial Island (before its last stage, 1000).
fn in_tutorial(engine: &mut Engine, client: &HarnessClient) {
    let id = engine.cache.varps.get_by_debugname("tutorial").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(id.g2(), VarValue::Int(990));
}

/// Cycles until the backpack holds `want` of `obj`, and four ticks more.
fn until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    want: u32,
    ticks: usize,
) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        said.extend(tick_said(engine, client, 1));
        if total(engine, client, obj) >= want {
            said.extend(tick_said(engine, client, 4));
            return said;
        }
    }
    panic!("never got {want} {obj}: {said:?}");
}

/// A tin rock of Lumbridge Swamp's south-east mine.
const TIN: (u16, u16) = (3225, 3146);

/// Two more of its tin rocks: a mined one stays empty a while.
const TIN_2: (u16, u16) = (3225, 3150);
const TIN_3: (u16, u16) = (3231, 3147);

/// Takes `ore` from the rock `rock`.
fn mine(
    engine: &mut Engine,
    client: &mut HarnessClient,
    rock: &str,
    (x, z): (u16, u16),
    ore: &str,
    want: u32,
) -> Vec<String> {
    client.op_loc(1, x, z, loc_id(engine, rock));
    until(engine, client, ore, want, 60)
}

#[test]
fn mining_tin_completes_heavy_metal() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let tools = [("bronze_pickaxe", 1)];
        let mut client = beside(engine, "t6_tin", TIN, &tools, &[MINING]);
        let said = mine(engine, &mut client, "rocks_3038", TIN, "tin_ore", 1);
        assert_only(&said, Some("Heavy Metal"));
        assert_eq!(overall(engine, &client), 1);

        // Once: the next ore completes nothing. Nor does one on Tutorial Island.
        engine.harness_telejump(client.pid, TIN_2.0 - 1, 0, TIN_2.1);
        tick_said(engine, &mut client, 2);
        let said = mine(engine, &mut client, "rocks_3038", TIN_2, "tin_ore", 2);
        assert_only(&said, None);
        assert_eq!(overall(engine, &client), 1);

        let mut client = beside(engine, "t6_tin_tut", TIN_3, &tools, &[MINING]);
        in_tutorial(engine, &client);
        let said = mine(engine, &mut client, "rocks_3038", TIN_3, "tin_ore", 1);
        assert_only(&said, None);
        assert_eq!(overall(engine, &client), 0);
    });
}

#[test]
fn mining_essence_completes_so_thats_what_ess_stands_for() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The south-west stone of the mine (m45_75, 13 12; 3x3).
        let at = (2880 + 13, 4800 + 12);
        let tools = [("bronze_pickaxe", 1)];
        let mut client = beside(engine, "t6_ess", (at.0 + 4, at.1 + 1), &tools, &[MINING]);
        client.op_loc(1, at.0, at.1, loc_id(engine, "blankrunestone"));
        let mut said = Vec::new();
        for _ in 0..40 {
            said.extend(tick_said(engine, &mut client, 1));
        }
        let got = total(engine, &client, "blankrune") + total(engine, &client, "blankrune_high");
        assert!(got > 1, "two essence or more: {said:?}");
        assert_only(&said, Some("So That's What Ess Stands For"));
    });
}

#[test]
fn binding_air_runes_completes_air_craft() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // Inside the Air Altar's temple (runecraft.rs).
        let items = [("blankrune", 1), ("blankrune", 1)];
        let mut client = beside(engine, "t6_air", (2841, 4831), &items, &[]);
        client.op_loc(1, 2843, 4833, TypeId::from_int(2478));
        let said = until(engine, &mut client, "airrune", 2, 20);
        assert_only(&said, Some("Air Craft"));
    });
}

/// Smelts one of the furnace's bars, at Lumbridge's (smithing.rs).
fn smelt(
    engine: &mut Engine,
    name: &str,
    ores: &[(&str, u32)],
    pick: &str,
    bar: &str,
) -> Vec<String> {
    let mut client = beside(engine, name, (3226, 3256), ores, &[SMITHING]);
    client.op_loc(2, 3226, 3256, TypeId::from_int(45310));
    let mut said = tick_said(engine, &mut client, 6);
    client.if_button(1, com("skillmulti2010_numbers:com_5"), 0xFFFF, TypeId::NULL);
    said.extend(tick_said(engine, &mut client, 1));
    client.resume_pausebutton(com(pick), 0xFFFF);
    said.extend(until(engine, &mut client, bar, 1, 20));
    said
}

#[test]
fn smelting_bronze_completes_bar_one() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let ores = [("copper_ore", 1), ("tin_ore", 1)];
        let said = smelt(engine, "t6_bar", &ores, "skillmulti2010:a", "bronze_bar");
        assert_only(&said, Some("Bar One"));
    });
}

/// Smiths one `made` from `bar` on Lumbridge's anvil (smithing.rs) with the slot `button`.
fn smith(engine: &mut Engine, name: &str, bar: &str, button: &str, made: &str) -> Vec<String> {
    let items = [("hammer", 1), (bar, 1), (bar, 1), (bar, 1)];
    let mut client = beside(engine, name, (3229, 3254), &items, &[SMITHING]);
    let id = obj_id(engine, bar);
    client.op_loc_t(3229, 3254, TypeId::from_int(12692), BACKPACK, 1, id);
    let mut said = tick_said(engine, &mut client, 6);
    client.if_button(1, com(button), 0xFFFF, TypeId::NULL);
    said.extend(until(engine, &mut client, made, 1, 12));
    said
}

#[test]
fn smithing_bronze_completes_the_dagger_mace_and_helm_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, button, made, task) in [
            ("t6_dagger", "dagger", "dagger", "Cutting Edge Technology"),
            ("t6_mace", "mace", "mace", "Mace Invaders"),
            ("t6_med", "medhelm", "med_helm", "Capital Protection, What?"),
            (
                "t6_full",
                "fullhelm",
                "full_helm",
                "Capital Protection, What?",
            ),
        ] {
            let button = format!("smithing_new:smith_{button}_1");
            let said = smith(
                engine,
                name,
                "bronze_bar",
                &button,
                &format!("bronze_{made}"),
            );
            assert_only(&said, Some(task));
            let said = smith(
                engine,
                &format!("{name}_i"),
                "iron_bar",
                &button,
                &format!("iron_{made}"),
            );
            assert_only(&said, None);
        }
    });
}

/// Fishes at the spawned spot `npc` with `op` until it gives `fish`.
fn fish(
    engine: &mut Engine,
    name: &str,
    npc: &str,
    op: u8,
    items: &[(&str, u32)],
    fish: &str,
) -> Vec<String> {
    let id = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let mut client = beside(engine, name, (x, z), items, &[FISHING]);
    client.op_npc(op, nid);
    until(engine, &mut client, fish, 1, 200)
}

#[test]
fn catching_crayfish_and_sardines_completes_their_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let cage = [("crayfish_cage", 1)];
        let said = fish(
            engine,
            "t6_cray",
            "0_50_50_crayfish",
            1,
            &cage,
            "raw_crayfish",
        );
        assert_only(&said, Some("Aren't They Supposed to be Twins?"));
        // Al Kharid's spots, op 3 (Bait), give sardines and herring.
        let bait = [("fishing_rod", 1), ("fishing_bait", 50)];
        let said = fish(
            engine,
            "t6_sard",
            "0_51_49_saltfish",
            3,
            &bait,
            "raw_sardine",
        );
        assert_only(&said, Some("Did Anyone Bring Any Toast?"));
    });
}

/// Cuts the tree at (x, z) until it has given `log`.
fn chop(engine: &mut Engine, name: &str, tree: &str, at: (u16, u16), log: &str) -> Vec<String> {
    let mut client = beside(engine, name, at, &[("bronze_axe", 1)], &[WOODCUTTING]);
    client.op_loc(1, at.0, at.1, loc_id(engine, tree));
    until(engine, &mut client, log, 1, 60)
}

#[test]
fn a_log_from_a_regular_tree_completes_adventurers_log() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // "Find any regular or dead tree and chop down some logs.": a dead one will do.
        let said = chop(engine, "t6_dead", "deadtree1", (3074, 3357), "logs");
        assert_only(&said, Some("Adventurer's Log"));
    });
}

/// East of Lumbridge Castle, where a fire lights.
const LUMBRIDGE: (u16, u16) = (3240, 3225);

/// Lights `log` at LUMBRIDGE.
fn burn(engine: &mut Engine, name: &str, log: &str) -> (HarnessClient, Vec<String>) {
    // The last fire lit there goes out.
    for _ in 0..300 {
        engine.tick();
    }
    let items = [("tinderbox", 1), (log, 1)];
    let mut client = beside(engine, name, LUMBRIDGE, &items, &[FIREMAKING, COOKING]);
    engine.harness_telejump(client.pid, LUMBRIDGE.0, 0, LUMBRIDGE.1);
    tick_said(engine, &mut client, 2);
    let (tinderbox, logs) = (obj_id(engine, "tinderbox"), obj_id(engine, log));
    client.if_button_t(BACKPACK, 0, tinderbox, BACKPACK, 1, logs);
    let said = tick_said(engine, &mut client, 12);
    assert!(said.iter().any(|m| m.contains("fire catches")), "{said:?}");
    (client, said)
}

#[test]
fn a_regular_log_fire_completes_log_a_rhythm() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, said) = burn(engine, "t6_fire", "logs");
        assert_only(&said, Some("Log-a-rhythm"));
        let (_, said) = burn(engine, "t6_fire_oak", "oak_logs");
        assert_only(&said, None);
    });
}

#[test]
fn a_cooked_crayfish_or_herring_completes_its_task_and_a_burnt_one_does_not() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, raw, task) in [
            (
                "t6_c_cray",
                "raw_crayfish",
                "Shellfish Roasting on an Open Fire",
            ),
            ("t6_c_herr", "raw_herring", "It's Not a Red One"),
        ] {
            let (mut client, _) = burn(engine, name, "logs");
            let cooked = raw.strip_prefix("raw_").unwrap();
            // At a low level, one at a time, until one burns and one cooks.
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[COOKING] = 5;
            player.stats.base_levels[COOKING] = 5;
            player.stats.xp[COOKING] = 4000;
            let (fire, id) = (loc_id(engine, "fire"), obj_id(engine, raw));
            let (mut burnt, mut done) = (0, 0);
            for _ in 0..20 {
                // Each cook's xp must not carry the cook to level 6: that level-up queues the level
                // Tasks, which would then land in this cook's messages.
                engine.harness_player_mut(client.pid).unwrap().stats.xp[COOKING] = 4000;
                give(engine, &client, &[(raw, 1)]);
                let held = total(engine, &client, cooked);
                client.op_loc_t(LUMBRIDGE.0, LUMBRIDGE.1, fire, BACKPACK, 0, id);
                let said = tick_said(engine, &mut client, 6);
                assert_eq!(total(engine, &client, raw), 0, "on the fire: {said:?}");
                if total(engine, &client, cooked) > held {
                    assert_only(&said, (done == 0).then_some(task));
                    done += 1;
                } else {
                    assert_only(&said, None);
                    burnt += 1;
                }
                if burnt > 0 && done > 1 {
                    break;
                }
            }
            assert!(done > 0, "{raw}: {burnt} burnt and none cooked");
        }
    });
}

#[test]
fn baking_bread_and_a_redberry_pie_completes_their_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The Blue Moon Inn's range (cooking.rs).
        for (name, raw, made, task) in [
            ("t6_bread", "bread_dough", "bread", "A Labour of Loaf"),
            (
                "t6_pie",
                "uncooked_redberry_pie",
                "redberry_pie",
                "Berry Tasty",
            ),
        ] {
            let mut client = beside(engine, name, (3229, 3402), &[(raw, 1)], &[COOKING]);
            engine.harness_telejump(client.pid, 3229, 0, 3401);
            tick_said(engine, &mut client, 2);
            let (range, id) = (loc_id(engine, "range_24284"), obj_id(engine, raw));
            client.op_loc_t(3229, 3402, range, BACKPACK, 0, id);
            let said = until(engine, &mut client, made, 1, 12);
            assert_only(&said, Some(task));
        }
    });
}

#[test]
fn leather_boots_and_gloves_complete_their_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // Make-X's order: body, gloves, boots (crafting.rs).
        for (name, pick, made, task) in [
            (
                "t6_gloves",
                "skillmulti2010:b",
                "leather_gloves",
                Some("Handicrafts"),
            ),
            (
                "t6_boots",
                "skillmulti2010:c",
                "leather_boots",
                Some("Made For Walking"),
            ),
            ("t6_body", "skillmulti2010:a", "leather_armour", None),
        ] {
            let items = [("needle", 1), ("thread", 5), ("leather", 1)];
            let mut client = beside(engine, name, LUMBRIDGE, &items, &[CRAFTING]);
            let (needle, leather) = (obj_id(engine, "needle"), obj_id(engine, "leather"));
            client.if_button_t(BACKPACK, 0, needle, BACKPACK, 2, leather);
            tick_said(engine, &mut client, 3);
            client.resume_pausebutton(com(pick), 0xFFFF);
            let said = until(engine, &mut client, made, 1, 12);
            assert_only(&said, task);
        }
    });
}

/// The Tasks this game message list completes, in their names' order.
fn assert_done(said: &[String], tasks: &[&str]) {
    let mut done: Vec<&str> = said.iter().filter_map(|m| task_done(m)).collect();
    done.sort_unstable();
    let mut tasks = tasks.to_vec();
    tasks.sort_unstable();
    assert_eq!(done, tasks, "{said:?}");
}

/// Attack, Defence, Strength, Constitution, Ranged, Prayer and Magic.
const COMBAT: [usize; 7] = [0, 1, 2, 3, 4, 5, 6];
const PRAYER: usize = 5;
const MAGIC: usize = 6;
const ATTACK: usize = 0;
const DEFENCE: usize = 1;

/// A new player by Lumbridge castle.
fn at_lumbridge(
    engine: &mut Engine,
    name: &str,
    items: &[(&str, u32)],
    stats: &[usize],
) -> HarnessClient {
    beside(engine, name, (3222, 3218), items, stats)
}

/// Wears the backpack's `slot`, which holds `obj`.
fn wear(engine: &mut Engine, client: &mut HarnessClient, slot: u16, obj: &str) -> Vec<String> {
    client.if_button(2, BACKPACK, slot, obj_id(engine, obj));
    let said = tick_said(engine, client, 3);
    assert_eq!(total(engine, client, obj), 0, "{obj} is worn: {said:?}");
    said
}

/// The npc `name` nearest the south-west of where `there` holds: its nid and tile.
fn npc(engine: &Engine, name: &str, there: fn(u16, u16) -> bool) -> (Nid, u16, u8, u16) {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .find(|(_, c)| there(c.x(), c.z()))
        .map(|(nid, c)| (nid, c.x(), c.y(), c.z()))
        .unwrap_or_else(|| panic!("no {name} there"))
}

/// Puts the player on an open tile beside the npc at (x, y, z), or across a counter from it.
fn stand_by(engine: &mut Engine, client: &mut HarnessClient, (x, y, z): (u16, u8, u16)) {
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx.into()),
                z.wrapping_add_signed(dz.into()),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a tile beside the npc");
    engine.harness_telejump(client.pid, sx, y, sz);
    tick_said(engine, client, 3);
}

fn wait_for(engine: &mut Engine, client: &mut HarnessClient, interface: u16) {
    for _ in 0..12 {
        tick_said(engine, client, 1);
        let player = engine.harness_player(client.pid).unwrap();
        if player.is_interface_open(interface) {
            return;
        }
    }
    panic!("interface {interface} never opened");
}

#[test]
fn putting_things_on_completes_their_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let cases: [(&str, &[&str]); 12] = [
            ("leather_gloves", &["Handy Dandy"]),
            ("bronze_sword", &["Armed and Dangerous"]),
            (
                "iron_dagger",
                &["Armed and Dangerous", "Not What We Mean By Irony"],
            ),
            ("steel_sword", &["Armed and Dangerous", "Temper, Temper"]),
            ("iron_platebody", &["All's Ferrous in Love and War"]),
            ("iron_full_helm", &["All's Ferrous in Love and War"]),
            ("steel_med_helm", &["Steel Yourself For Combat"]),
            ("bronze_platebody", &[]),
            ("iron_arrow", &["Ammo, Ammo, Ammo"]),
            ("staff_of_air", &["Just Can't Get the Staff"]),
            ("magictraining_wand_beg", &[]),
            (
                "oak_shortbow",
                &["Heart of Oak", "Reach Out and Touch Someone"],
            ),
        ];
        for (i, (obj, tasks)) in cases.into_iter().enumerate() {
            let name = format!("t6_worn{i}");
            let mut client = at_lumbridge(engine, &name, &[(obj, 1)], &COMBAT);
            let said = wear(engine, &mut client, 0, obj);
            assert_done(&said, tasks);
            assert_eq!(overall(engine, &client), tasks.len() as i32, "{obj}");
        }

        let mut client = at_lumbridge(engine, "t6_worn_tut", &[("iron_dagger", 1)], &COMBAT);
        in_tutorial(engine, &client);
        let said = wear(engine, &mut client, 0, "iron_dagger");
        assert_done(&said, &[]);
    });
}

#[test]
fn wielding_the_three_bows_completes_take_a_bow() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let bows = [("crossbow", 1), ("shortbow", 1), ("longbow", 1)];
        let mut client = at_lumbridge(engine, "t6_bows", &bows, &COMBAT);
        let said = wear(engine, &mut client, 0, "crossbow");
        assert_done(&said, &["Reach Out and Touch Someone"]);
        let said = wear(engine, &mut client, 1, "shortbow");
        assert_done(&said, &[]);
        let said = wear(engine, &mut client, 2, "longbow");
        assert_done(&said, &["Take a Bow"]);
    });
}

#[test]
fn burying_bones_completes_i_wonder_if_itll_sprout() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_bury", &[("bones", 1)], &[]);
        client.if_button(1, BACKPACK, 0, obj_id(engine, "bones"));
        let said = tick_said(engine, &mut client, 5);
        assert_only(&said, Some("I Wonder If It'll Sprout"));
    });
}

#[test]
fn recharging_prayer_at_an_altar_completes_prayer_point_power() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (points, task) in [(3, Some("Prayer Point Power")), (99, None)] {
            let name = format!("t6_altar{points}");
            let mut client = at_lumbridge(engine, &name, &[], &[PRAYER]);
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[PRAYER] = points;
            engine.harness_telejump(client.pid, 3243, 0, 3210);
            tick_said(engine, &mut client, 3);
            client.op_loc(1, 3243, 3206, loc_id(engine, "altar_36972"));
            let said = tick_said(engine, &mut client, 10);
            let player = engine.harness_player(client.pid).unwrap();
            assert_eq!(player.stats.levels[PRAYER], 99, "{said:?}");
            assert_only(&said, task);
        }
    });
}

#[test]
fn turning_a_prayer_on_completes_put_your_hands_together_for() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_pray", &[], &[PRAYER]);
        client.if_button(1, com("prayer:prayer_buttons"), 0, TypeId::NULL);
        let said = tick_said(engine, &mut client, 3);
        assert_only(&said, Some("Put Your Hands Together For..."));
    });
}

/// Gives each stat its xp (in tenths) and clicks through the level-up boxes.
fn level_up(engine: &mut Engine, client: &mut HarnessClient, xp: &[(usize, i32)]) -> Vec<String> {
    for &(stat, xp) in xp {
        engine.harness_add_xp(client.pid, stat, xp);
    }
    // The Task waits behind each level's box, as any queued script does.
    let mut said = Vec::new();
    for _ in 0..6 {
        said.extend(tick_said(engine, client, 4));
        engine.harness_close_modal(client.pid);
    }
    said
}

const LEVEL_4: i32 = 2_760;
const LEVEL_5: i32 = 3_880;
const LEVEL_11: i32 = 13_580;
const LEVEL_26: i32 = 87_400;

#[test]
fn levels_complete_their_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // Attack and Defence 5: eight levels, so not yet ten.
        let mut client = at_lumbridge(engine, "t6_lvl1", &[], &[]);
        let said = level_up(
            engine,
            &mut client,
            &[(ATTACK, LEVEL_5), (DEFENCE, LEVEL_4)],
        );
        assert_done(&said, &[]);
        let said = level_up(engine, &mut client, &[(DEFENCE, LEVEL_5 - LEVEL_4)]);
        assert_done(&said, &["First Blood"]);

        let mut client = at_lumbridge(engine, "t6_lvl2", &[], &[]);
        let said = level_up(engine, &mut client, &[(ATTACK, LEVEL_11)]);
        assert_done(&said, &["On the Level"]);
        assert!(
            said.contains(&"Gaining a total of 10 levels has also completed a Task!".to_string()),
            "{said:?}"
        );
        let said = level_up(engine, &mut client, &[(ATTACK, LEVEL_26 - LEVEL_11)]);
        assert_done(&said, &["Quarter Centurion"]);

        let mut client = at_lumbridge(engine, "t6_lvl3", &[], &[]);
        let said = level_up(engine, &mut client, &[(MINING, LEVEL_4)]);
        assert!(
            !said.iter().any(|m| m.contains("'Hack and Smash'")),
            "{said:?}"
        );
        let said = level_up(engine, &mut client, &[(MINING, LEVEL_5 - LEVEL_4)]);
        assert!(
            said.iter().any(|m| m.contains("'Hack and Smash'")),
            "{said:?}"
        );
    });
}

#[test]
fn a_bank_deposit_completes_hang_on_to_something() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_bank", &[("tin_ore", 1)], &[]);
        let booth = TypeId::from_int(36786);
        let mut open = false;
        for (x, z) in [(3208, 3220), (3208, 3222), (3207, 3221), (3209, 3221)] {
            engine.harness_telejump(client.pid, x, 2, z);
            tick_said(engine, &mut client, 2);
            client.op_loc(2, 3208, 3221, booth);
            let said = tick_said(engine, &mut client, 4);
            assert_only(&said, None);
            let player = engine.harness_player(client.pid).unwrap();
            open = player.is_interface_open(762);
            if open {
                break;
            }
        }
        assert!(open, "the bank opened");
        let tin = obj_id(engine, "tin_ore");
        client.if_button(6, com("bank_v2_side:inventory_layer"), 0, tin);
        let said = tick_said(engine, &mut client, 4);
        assert_eq!(total(engine, &client, "tin_ore"), 0, "{said:?}");
        assert_only(&said, Some("Hang on to Something"));
    });
}

#[test]
fn talking_to_a_banker_completes_you_can_bank_on_us() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_banker", &[], &[]);
        engine.harness_telejump(client.pid, 3182, 0, 3436);
        tick_said(engine, &mut client, 3);
        client.op_loc(1, 3181, 3436, TypeId::from_int(782));
        let pin = ["I'd like to check my PIN settings."];
        let talk = rs_test::talk::converse(engine, &mut client, &pin, 40);
        assert_only(&talk.messages, Some("You Can Bank on Us"));
    });
}

#[test]
fn selling_to_a_shop_completes_greasing_the_wheels_of_commerce() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_sell", &[("pot_empty", 1)], &[]);
        let (nid, x, y, z) = npc(engine, "generalshopkeeper1", |_, _| true);
        stand_by(engine, &mut client, (x, y, z));
        client.op_npc(3, nid);
        wait_for(engine, &mut client, 620);
        let pot = obj_id(engine, "pot_empty");
        client.if_button(2, com("shop_template_side:inventory_layer"), 0, pot);
        let said = tick_said(engine, &mut client, 4);
        assert_eq!(total(engine, &client, "pot_empty"), 0, "{said:?}");
        assert_done(&said, &["Greasing the Wheels of Commerce"]);
    });
}

#[test]
fn tanning_a_hide_completes_tan_your_hide() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let items = [("coins", 10), ("cow_hide", 1)];
        let mut client = at_lumbridge(engine, "t6_tan", &items, &[]);
        let (nid, x, y, z) = npc(engine, "ellis_tanner", |_, _| true);
        stand_by(engine, &mut client, (x, y, z));
        client.op_npc(3, nid);
        wait_for(engine, &mut client, 324);
        client.if_button(1, (324 << 16) | 1, u16::MAX, TypeId::NULL);
        let said = tick_said(engine, &mut client, 4);
        assert_eq!(total(engine, &client, "cow_hide"), 0, "{said:?}");
        assert_only(&said, Some("Tan Your Hide"));
    });
}

#[test]
fn enchanting_a_ring_completes_absolutely_enchanting() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let items = [("waterrune", 1), ("cosmicrune", 1), ("sapphire_ring", 1)];
        let mut client = at_lumbridge(engine, "t6_enchant", &items, &[MAGIC]);
        let ring = obj_id(engine, "sapphire_ring");
        client.if_button_t(com("magic:sb3"), u16::MAX, TypeId::NULL, BACKPACK, 2, ring);
        let said = tick_said(engine, &mut client, 5);
        assert_eq!(total(engine, &client, "sapphire_ring"), 0, "{said:?}");
        assert_only(&said, Some("Absolutely Enchanting"));
    });
}

fn in_cow_field(x: u16, z: u16) -> bool {
    (3256..=3265).contains(&x) && (3256..=3297).contains(&z)
}

#[test]
fn casting_at_a_cow_completes_the_spells_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (spell, task) in [
            ("magic:sb0", "Death From Above"),
            ("magic:sb1", "Not So Confusing After All"),
        ] {
            let runes = [
                ("airrune", 100),
                ("mindrune", 100),
                ("waterrune", 100),
                ("earthrune", 100),
                ("bodyrune", 100),
            ];
            let name = if spell == "magic:sb0" {
                "t6_wind"
            } else {
                "t6_conf"
            };
            let mut client = at_lumbridge(engine, name, &runes, &[MAGIC]);
            let (nid, x, _, z) = npc(engine, "cow_12362", in_cow_field);
            engine.harness_telejump(client.pid, x, 0, z);
            tick_said(engine, &mut client, 10);
            client.op_npc_t(nid, com(spell), u16::MAX, TypeId::NULL);
            let said = tick_said(engine, &mut client, 10);
            assert_only(&said, Some(task));
        }
    });
}

#[test]
fn killing_a_cow_completes_bovine_intervention() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_cow", &[], &[0, 1, 2, 3]);
        let (nid, x, _, z) = npc(engine, "cow_12362", in_cow_field);
        engine.harness_telejump(client.pid, x, 0, z);
        tick_said(engine, &mut client, 3);
        client.op_npc(2, nid);
        let mut said = Vec::new();
        for _ in 0..40 {
            if let Some(n) = engine.get_npc_mut(nid) {
                n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] = 1;
            }
            let player = engine.harness_player_mut(client.pid).unwrap();
            rs_test::life::set(player, 99 * rs_test::life::SCALE);
            said.extend(tick_said(engine, &mut client, 1));
        }
        assert_only(&said, Some("Bovine Intervention"));
    });
}

#[test]
fn filling_a_pot_at_the_flour_bin_completes_flour_power() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_flour", &[("pot_empty", 1)], &[]);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(695, VarValue::Int(1));
        engine.harness_telejump(client.pid, 3168, 0, 3306);
        tick_said(engine, &mut client, 3);
        client.op_loc(1, 3166, 3306, TypeId::from_int(36880));
        let said = until(engine, &mut client, "pot_flour", 1, 10);
        assert_only(&said, Some("Flour Power"));
    });
}

/// Trades A's `obj` to B, and says what each was told.
fn trade_away(engine: &mut Engine, names: [&str; 2], obj: &str) -> (Vec<String>, Vec<String>) {
    let mut a = at_lumbridge(engine, names[0], &[(obj, 1)], &[]);
    let mut b = engine
        .harness_login_returning_at(names[1], 3223, 3218)
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    engine.harness_telejump(a.pid, 3222, 0, 3218);
    engine.harness_telejump(b.pid, 3223, 0, 3218);
    let id = obj_id(engine, obj);
    let mut both = |a: &mut HarnessClient, b: &mut HarnessClient, n| {
        let said = tick_said(engine, a, n);
        (
            said,
            HarnessClient::game_messages(&b.packets())
                .into_iter()
                .map(|(_, t)| t)
                .collect::<Vec<_>>(),
        )
    };
    both(&mut a, &mut b, 3);
    a.op_player(4, b.pid);
    both(&mut a, &mut b, 3);
    b.op_player(4, a.pid);
    both(&mut a, &mut b, 3);
    a.if_button(4, com("tradeside:side_layer"), 0, id);
    both(&mut a, &mut b, 1);
    for screen in ["trademain:accept_button", "tradeconfirm:trade2accept"] {
        a.if_button(1, com(screen), u16::MAX, TypeId::NULL);
        b.if_button(1, com(screen), u16::MAX, TypeId::NULL);
        let said = both(&mut a, &mut b, 3);
        if screen == "tradeconfirm:trade2accept" {
            return said;
        }
    }
    unreachable!()
}

#[test]
fn getting_flour_or_a_hatchet_in_a_trade_completes_their_tasks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (names, obj, task) in [
            (["t6_tr_a", "t6_tr_b"], "pot_flour", "Flour Power"),
            (["t6_tr_c", "t6_tr_d"], "iron_axe", "Don't Bury This One"),
        ] {
            let (gave, got) = trade_away(engine, names, obj);
            assert!(gave.iter().any(|m| m == "Accepted trade."), "{gave:?}");
            assert_only(&gave, None);
            assert_only(&got, Some(task));
        }
    });
}

#[test]
fn landing_a_home_teleport_completes_theres_no_place_like_home() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_home", &[], &[]);
        tick_said(engine, &mut client, 20);
        client.if_button(1, com("magic:sb48"), u16::MAX, TypeId::NULL);
        let said = tick_said(engine, &mut client, 30);
        assert_only(&said, Some("There's No Place Like Home"));
        assert_eq!(overall(engine, &client), 1);
        // Again: the Task and the count stay as they are.
        tick_said(engine, &mut client, 20);
        client.if_button(1, com("magic:sb48"), u16::MAX, TypeId::NULL);
        let said = tick_said(engine, &mut client, 30);
        assert_only(&said, None);
        assert_eq!(overall(engine, &client), 1);
    });
}

#[test]
fn four_quest_points_complete_fledgeling_adventurer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_qp", &[], &[]);
        let quest = engine.cache.varps.get_by_debugname("rjquest").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(quest.g2(), VarValue::Int(100));
        player.staff_mod_level = rs_entity::player::StaffModLevel::Maintainer;
        client.client_cheat("~quest_complete2");
        let said = tick_said(engine, &mut client, 6);
        assert_only(&said, Some("Fledgeling Adventurer"));
    });
}

#[test]
fn the_tenth_task_completes_on_your_way() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = at_lumbridge(engine, "t6_ten", &[("leather_gloves", 1)], &[]);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(1958, VarValue::Int(9));
        let said = wear(engine, &mut client, 0, "leather_gloves");
        assert_eq!(
            said,
            [
                "You have completed ten Tasks in the Task System, which is a Task in itself!",
                "You have completed the Task 'Handy Dandy'!",
                "You have now completed 11 Tasks in total."
            ]
        );
        assert_eq!(overall(engine, &client), 11);
    });
}

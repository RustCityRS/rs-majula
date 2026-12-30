//! Wood trees on 2011's five tree patches: seedling to sapling, planting, check
//! health, chopping, the stump and its roots, willow branches and the gardeners.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::{runner, server};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const WOODCUTTING: usize = 8;
const FARMING: usize = 19;
const MAX_XP: i32 = 130_344_310;
const NONE: u16 = 0xFFFF;

const WEEDED: i32 = 3;
const DISEASED: i32 = 64;
const DEAD: i32 = 128;

/// (patch loc, the gardener beside it, a tile near the patch).
type Patch = (&'static str, &'static str, (u16, u16));

const PATCHES: [Patch; 5] = [
    ("farming_tree_patch_1", "alain", (2935, 3437)),
    ("farming_tree_patch_2", "heskel", (3003, 3372)),
    ("farming_tree_patch_3", "farming_gardener_tree_3", (3228, 3458)),
    ("farming_tree_patch_4", "fayeth", (3192, 3230)),
    (
        "farming_tree_patch_5",
        "farming_gardener_tree_gnome",
        (2435, 3414),
    ),
];
const FALADOR: Patch = PATCHES[1];

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .locs
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
}

fn varp(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .varps
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// The south-west tile of a patch, which must be where the map puts it.
fn origin(engine: &mut Engine, at: Patch) -> (u16, u16) {
    let id = loc(engine, at.0);
    for x in at.2.0 - 6..=at.2.0 + 6 {
        for z in at.2.1 - 6..=at.2.1 + 6 {
            if engine
                .zones
                .zone(x, 0, z)
                .and_then(|zone| zone.get_loc(x, z, id))
                .is_some()
            {
                return (x, z);
            }
        }
    }
    panic!("{} is not near {:?}", at.0, at.2);
}

/// Patches 1 to 4 are the bytes of farming_varp_1, the fifth is in farming_varp_16.
fn patch(engine: &Engine, client: &HarnessClient, at: Patch) -> i32 {
    let index = PATCHES.iter().position(|p| p.0 == at.0).unwrap();
    if index == 4 {
        (var(engine, client, "farming_varp_16") >> 11) & 0xff
    } else {
        (var(engine, client, "farming_varp_1") >> (8 * index)) & 0xff
    }
}

fn set_patch(engine: &mut Engine, client: &HarnessClient, at: Patch, value: i32) {
    let index = PATCHES.iter().position(|p| p.0 == at.0).unwrap();
    let (name, shift) = if index == 4 {
        ("farming_varp_16", 11)
    } else {
        ("farming_varp_1", 8 * index)
    };
    let old = var(engine, client, name);
    set_var(
        engine,
        client,
        name,
        (old & !(0xff << shift)) | (value << shift),
    );
}

/// The five-minute cycle it is now; near its end this waits for the next one.
fn cycle() -> i32 {
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let left = 300 - now() % 300;
    if left < 30 {
        std::thread::sleep(std::time::Duration::from_secs(left + 1));
    }
    (now() / 300) as i32
}

/// A level 99 player beside the patch, holding `objs` from slot 0.
fn farmer(
    engine: &mut Engine,
    name: &str,
    at: Patch,
    value: i32,
    objs: &[(&str, u16)],
) -> HarnessClient {
    let now = cycle();
    let (x, z) = origin(engine, at);
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, x - 1, 0, z + 1);
    engine.tick();
    set_var(engine, &client, "farming_growth_cycle", now);
    set_patch(engine, &client, at, value);
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in [WOODCUTTING, FARMING] {
        player.stats.base_levels[stat] = 99;
        player.stats.levels[stat] = 99;
        player.stats.xp[stat] = MAX_XP;
    }
    for (slot, (name, count)) in objs.iter().enumerate() {
        give(engine, &client, slot as u16, name, *count);
    }
    client.packets();
    client
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u16) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, id, count.into());
}

fn count(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> i32 {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    let Some(items) = player.invs.get(&inv) else {
        return 0;
    };
    (0..500)
        .filter_map(|slot| items.get(slot))
        .filter(|item| item.obj == id)
        .map(|item| item.num as i32)
        .sum()
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    count(engine, client, "inv", name)
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<(u16, Vec<u8>)> {
    let mut sent = Vec::new();
    for _ in 0..ticks {
        // A silent client is logged out after 100 ticks.
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        sent.extend(client.packets());
    }
    sent
}

fn op(engine: &mut Engine, client: &mut HarnessClient, op: u8, at: Patch) {
    let (x, z) = origin(engine, at);
    let id = loc(engine, at.0);
    client.op_loc(op, x, z, id);
    run(engine, client, 10);
}

fn use_on(engine: &mut Engine, client: &mut HarnessClient, slot: u16, item: &str, at: Patch) {
    let (x, z) = origin(engine, at);
    let id = loc(engine, at.0);
    let item = obj(engine, item);
    client.op_loc_t(x, z, id, BACKPACK, slot, item);
    run(engine, client, 12);
}

fn use_item(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (slot, item): (u16, &str),
    (on_slot, on): (u16, &str),
) {
    let item = obj(engine, item);
    let on = obj(engine, on);
    client.if_button_t(BACKPACK, slot, item, BACKPACK, on_slot, on);
    run(engine, client, 3);
}

/// `n` growth cycles of `length` five-minute cycles go by, and the patch is looked at.
fn grow(engine: &mut Engine, client: &mut HarnessClient, at: Patch, length: i32, n: i32) {
    let now = cycle();
    set_var(engine, client, "farming_growth_cycle", now - length * n);
    op(engine, client, 2, at);
}

/// "Pay" on the patch's gardener; returns the interface texts shown.
fn pay(engine: &mut Engine, client: &mut HarnessClient, at: Patch) -> Vec<String> {
    let id = engine.cache.npcs.get_by_debugname(at.1).unwrap().id;
    let (nid, coord) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .unwrap_or_else(|| panic!("{} is spawned", at.1));
    engine.harness_telejump(client.pid, coord.x(), 0, coord.z() - 1);
    engine.tick();
    client.packets();
    client.op_npc(3, nid);
    let sent = run(engine, client, 15);
    server::settexts(&sent)
        .into_iter()
        .map(|(_, text)| text)
        .collect()
}

fn case(body: impl FnOnce(&mut Engine) + Send + 'static) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(move |engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        body(engine);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

#[test]
fn a_seed_in_a_filled_pot_grows_into_a_sapling() {
    case(|engine| {
        let items = [
            ("acorn", 1),
            ("plantpot_compost", 1),
            ("gardening_trowel", 1),
            ("watering_can_1", 1),
        ];
        let mut client = farmer(engine, "potter", FALADOR, WEEDED, &items);
        use_item(engine, &mut client, (0, "acorn"), (1, "plantpot_compost"));
        assert_eq!(held(engine, &client, "plantpot_acorn"), 1);
        assert_eq!(held(engine, &client, "acorn"), 0);
        use_item(
            engine,
            &mut client,
            (3, "watering_can_1"),
            (1, "plantpot_acorn"),
        );
        assert_eq!(held(engine, &client, "plantpot_acorn_watered"), 1);
        assert_eq!(held(engine, &client, "watering_can_0"), 1);
        grow(engine, &mut client, FALADOR, 1, 1);
        assert_eq!(held(engine, &client, "plantpot_oak_sapling"), 1);
        assert_eq!(held(engine, &client, "plantpot_acorn_watered"), 0);
    });
}

#[test]
fn a_watered_seedling_grows_in_the_bank() {
    case(|engine| {
        let mut client = farmer(engine, "banker", FALADOR, WEEDED, &[]);
        let bank = engine.cache.invs.get_by_debugname("bank").unwrap().id;
        let seedling = obj(engine, "plantpot_willow_seed_watered");
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&bank).expect("bank").set(0, seedling, 1);
        grow(engine, &mut client, FALADOR, 1, 1);
        assert_eq!(count(engine, &client, "bank", "plantpot_willow_sapling"), 1);
        assert_eq!(
            count(engine, &client, "bank", "plantpot_willow_seed_watered"),
            0
        );
    });
}

#[test]
fn an_oak_is_planted_protected_checked_chopped_and_dug_out() {
    case(|engine| {
        let items = [
            ("plantpot_oak_sapling", 1),
            ("spade", 1),
            ("basket_tomato_5", 1),
            ("bronze_axe", 1),
        ];
        let mut client = farmer(engine, "forester", FALADOR, WEEDED, &items);
        let before = xp(engine, &client, FARMING);
        use_on(engine, &mut client, 0, "plantpot_oak_sapling", FALADOR);
        assert_eq!(patch(engine, &client, FALADOR), 8);
        assert_eq!(held(engine, &client, "plantpot_empty"), 1);
        assert_eq!(xp(engine, &client, FARMING) - before, 140);
        pay(engine, &mut client, FALADOR);
        assert_eq!(held(engine, &client, "basket_tomato_5"), 0);
        let (x, z) = origin(engine, FALADOR);
        engine.harness_telejump(client.pid, x - 1, 0, z + 1);
        engine.tick();
        // Four forty-minute cycles; a paid tree never diseases.
        grow(engine, &mut client, FALADOR, 8, 4);
        assert_eq!(patch(engine, &client, FALADOR), 12);
        let before = xp(engine, &client, FARMING);
        op(engine, &mut client, 1, FALADOR);
        assert_eq!(patch(engine, &client, FALADOR), 13);
        assert_eq!(xp(engine, &client, FARMING) - before, 4673);
        let (x, z) = origin(engine, FALADOR);
        let id = loc(engine, FALADOR.0);
        let before = xp(engine, &client, WOODCUTTING);
        client.op_loc(1, x, z, id);
        for _ in 0..300 {
            run(engine, &mut client, 1);
            if patch(engine, &client, FALADOR) == 14 {
                break;
            }
        }
        assert_eq!(patch(engine, &client, FALADOR), 14, "no stump");
        assert!(held(engine, &client, "oak_logs") > 0);
        assert!(xp(engine, &client, WOODCUTTING) > before);
        op(engine, &mut client, 1, FALADOR);
        assert_eq!(patch(engine, &client, FALADOR), WEEDED);
        assert_eq!(held(engine, &client, "oak_roots"), 1);
    });
}

#[test]
fn secateurs_cure_a_disease_and_a_spade_clears_a_dead_tree() {
    case(|engine| {
        let items = [("secateurs", 1), ("spade", 1)];
        let mut client = farmer(engine, "surgeon", FALADOR, 9 + DISEASED, &items);
        use_on(engine, &mut client, 0, "secateurs", FALADOR);
        assert_eq!(patch(engine, &client, FALADOR), 9);
        let mut sick = false;
        for _ in 0..200 {
            set_patch(engine, &client, FALADOR, 9);
            grow(engine, &mut client, FALADOR, 8, 1);
            if patch(engine, &client, FALADOR) == 10 + DISEASED {
                sick = true;
                break;
            }
            assert_eq!(patch(engine, &client, FALADOR), 10);
        }
        assert!(sick, "no tree diseased in 200 cycles");
        grow(engine, &mut client, FALADOR, 8, 1);
        assert_eq!(patch(engine, &client, FALADOR), 10 + DEAD);
        use_on(engine, &mut client, 1, "spade", FALADOR);
        assert_eq!(patch(engine, &client, FALADOR), WEEDED);
    });
}

#[test]
fn a_grown_willow_sprouts_branches() {
    case(|engine| {
        let mut client = farmer(engine, "pruner", FALADOR, 22, &[("secateurs", 1)]);
        grow(engine, &mut client, FALADOR, 1, 6);
        assert_eq!(patch(engine, &client, FALADOR), 197);
        use_on(engine, &mut client, 0, "secateurs", FALADOR);
        assert_eq!(patch(engine, &client, FALADOR), 196);
        assert_eq!(held(engine, &client, "willow_branch"), 1);
    });
}

#[test]
fn every_patch_takes_a_sapling_and_its_gardener_fells_it_for_200_coins() {
    case(|engine| {
        for (index, at) in PATCHES.into_iter().enumerate() {
            let items = [
                ("plantpot_magic_tree_sapling", 1),
                ("spade", 1),
                ("coins", 1000),
            ];
            let name = ["ta", "fa", "va", "lu", "gn"][index];
            let mut client = farmer(engine, name, at, WEEDED, &items);
            use_on(engine, &mut client, 0, "plantpot_magic_tree_sapling", at);
            assert_eq!(patch(engine, &client, at), 48, "{}", at.0);
            set_patch(engine, &client, at, 61);
            let shown = pay(engine, &mut client, at);
            assert!(
                shown.iter().any(|t| t == "Yes, get rid of the tree."),
                "{}: {shown:?}",
                at.1
            );
            client.resume_pausebutton(com("multi2:multi2a"), NONE);
            run(engine, &mut client, 3);
            assert_eq!(patch(engine, &client, at), WEEDED, "{}", at.0);
            assert_eq!(held(engine, &client, "coins"), 800);
        }
    });
}

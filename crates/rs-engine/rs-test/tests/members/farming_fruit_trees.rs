//! Fruit trees on 2011's five fruit tree patches: planting, the gardeners, check
//! health, picking, regrowth, chopping and the stump.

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
/// A growth stage is 160 minutes.
const STAGE: i32 = 32;

/// (patch loc, the gardener beside it, a tile near the patch).
type Patch = (&'static str, &'static str, (u16, u16));

const PATCHES: [Patch; 5] = [
    (
        "farming_fruit_tree_patch_1",
        "farming_gardener_fruit_1",
        (2475, 3445),
    ),
    ("farming_fruit_tree_patch_2", "gileth", (2489, 3179)),
    ("farming_fruit_tree_patch_3", "garth", (2764, 3212)),
    (
        "farming_fruit_tree_patch_4",
        "farming_gardener_fruit_4",
        (2860, 3433),
    ),
    ("loc_28919", "amaethwr", (2345, 3162)),
];
const CATHERBY: Patch = PATCHES[3];

/// (name, level, planted value, payment, how many, check xp, pick xp).
const TREES: [(&str, u8, i32, &str, u16, i32, i32); 7] = [
    ("apple", 27, 8, "sweetcorn", 9, 11995, 85),
    ("banana", 33, 35, "basket_apple_5", 4, 17505, 105),
    ("orange", 39, 72, "basket_strawberry_5", 3, 24702, 135),
    ("curry", 42, 99, "basket_banana_5", 5, 29069, 150),
    ("pineapple", 51, 136, "watermelon", 10, 46057, 215),
    ("papaya", 57, 163, "pineapple", 10, 61464, 270),
    ("palm", 68, 200, "papaya", 15, 101501, 415),
];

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

/// Patches 1 to 4 are the bytes of farming_varp_2, the fifth is in farming_varp_16.
fn slot_of(at: Patch) -> (&'static str, usize) {
    let index = PATCHES.iter().position(|p| p.0 == at.0).unwrap();
    if index == 4 {
        ("farming_varp_16", 23)
    } else {
        ("farming_varp_2", 8 * index)
    }
}

fn patch(engine: &Engine, client: &HarnessClient, at: Patch) -> i32 {
    let (name, shift) = slot_of(at);
    (var(engine, client, name) >> shift) & 0xff
}

fn set_patch(engine: &mut Engine, client: &HarnessClient, at: Patch, value: i32) {
    let (name, shift) = slot_of(at);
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
fn a_seed_in_a_filled_pot_grows_into_a_fruit_tree_sapling() {
    case(|engine| {
        for (index, (name, ..)) in TREES.into_iter().enumerate() {
            let seed = format!("{name}_tree_seed");
            let pot = format!("plantpot_{name}_seed");
            let items = [
                (seed.as_str(), 1),
                ("plantpot_compost", 1),
                ("gardening_trowel", 1),
                ("watering_can_1", 1),
            ];
            let user = ["pa", "pb", "po", "pc", "pi", "py", "pl"][index];
            let mut client = farmer(engine, user, CATHERBY, WEEDED, &items);
            use_item(engine, &mut client, (0, &seed), (1, "plantpot_compost"));
            assert_eq!(held(engine, &client, &pot), 1, "{name}");
            use_item(engine, &mut client, (3, "watering_can_1"), (1, &pot));
            grow(engine, &mut client, CATHERBY, 1, 1);
            let sapling = format!("plantpot_{name}_sapling");
            assert_eq!(held(engine, &client, &sapling), 1, "{name}");
        }
    });
}

#[test]
fn every_tree_is_planted_paid_for_grown_checked_and_picked() {
    case(|engine| {
        for (index, tree) in TREES.into_iter().enumerate() {
            let (name, _, start, payment, count, check_xp, pick_xp) = tree;
            let produce = [
                "cooking_apple",
                "banana",
                "orange",
                "curry_leaf",
                "pineapple",
                "papaya",
                "coconut",
            ][index];
            let at = PATCHES[index % 5];
            let sapling = format!("plantpot_{name}_sapling");
            // Baskets are one slot each and do not stack.
            let mut items = vec![(sapling.as_str(), 1), ("spade", 1)];
            let noted = format!("cert_{payment}");
            items.push((noted.as_str(), count));
            let user = ["qa", "qb", "qo", "qc", "qi", "qy", "ql"][index];
            let mut client = farmer(engine, user, at, WEEDED, &items);
            let before = xp(engine, &client, FARMING);
            use_on(engine, &mut client, 0, &sapling, at);
            assert_eq!(patch(engine, &client, at), start, "{name}");
            assert!(xp(engine, &client, FARMING) > before, "{name}");
            pay(engine, &mut client, at);
            assert_eq!(held(engine, &client, &noted), 0, "{name}: {payment}");
            let (x, z) = origin(engine, at);
            engine.harness_telejump(client.pid, x - 1, 0, z + 1);
            engine.tick();
            // Six stages; a paid tree never diseases.
            grow(engine, &mut client, at, STAGE, 6);
            assert_eq!(patch(engine, &client, at), start + 26, "{name}");
            let before = xp(engine, &client, FARMING);
            op(engine, &mut client, 1, at);
            assert_eq!(patch(engine, &client, at), start + 12, "{name}");
            assert_eq!(xp(engine, &client, FARMING) - before, check_xp, "{name}");
            let before = xp(engine, &client, FARMING);
            op(engine, &mut client, 1, at);
            assert_eq!(patch(engine, &client, at), start + 11, "{name}");
            assert_eq!(held(engine, &client, produce), 1, "{name}");
            assert_eq!(xp(engine, &client, FARMING) - before, pick_xp, "{name}");
            // The fruit grows back.
            grow(engine, &mut client, at, 9, 1);
            assert_eq!(patch(engine, &client, at), start + 12, "{name}");
        }
    });
}

#[test]
fn a_bare_tree_is_chopped_and_its_stump_dug_out() {
    case(|engine| {
        let items = [("bronze_axe", 1), ("spade", 1)];
        let mut client = farmer(engine, "feller", CATHERBY, 8 + 6, &items);
        op(engine, &mut client, 1, CATHERBY);
        assert_eq!(patch(engine, &client, CATHERBY), 8 + 25);
        op(engine, &mut client, 1, CATHERBY);
        assert_eq!(patch(engine, &client, CATHERBY), WEEDED);
    });
}

#[test]
fn secateurs_cure_a_disease_and_a_spade_clears_a_dead_tree() {
    case(|engine| {
        let items = [("secateurs", 1), ("spade", 1)];
        let mut client = farmer(engine, "surgeon", CATHERBY, 9 + 12, &items);
        use_on(engine, &mut client, 0, "secateurs", CATHERBY);
        assert_eq!(patch(engine, &client, CATHERBY), 9);
        let mut sick = false;
        for _ in 0..200 {
            set_patch(engine, &client, CATHERBY, 9);
            grow(engine, &mut client, CATHERBY, STAGE, 1);
            if patch(engine, &client, CATHERBY) == 10 + 12 {
                sick = true;
                break;
            }
            assert_eq!(patch(engine, &client, CATHERBY), 10);
        }
        assert!(sick, "no fruit tree diseased in 200 stages");
        grow(engine, &mut client, CATHERBY, STAGE, 1);
        assert_eq!(patch(engine, &client, CATHERBY), 10 + 18);
        use_on(engine, &mut client, 1, "spade", CATHERBY);
        assert_eq!(patch(engine, &client, CATHERBY), WEEDED);
    });
}

#[test]
fn every_gardener_fells_a_grown_tree_for_200_coins() {
    case(|engine| {
        for (index, at) in PATCHES.into_iter().enumerate() {
            let user = ["ga", "gb", "gc", "gd", "ge"][index];
            let mut client = farmer(engine, user, at, 8 + 12, &[("coins", 1000)]);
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

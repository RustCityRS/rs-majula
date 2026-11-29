//! Summoning's creation at 2011, once Wolf Whistle is done: the charged obelisks' window
//! (interface 79, "Summoning Pouch Creation" / "Scroll Creation"), every one of the 78 pouches
//! and their scrolls made from the cache's recipes, the obelisks' Renew-points, the cap on
//! pouch xp in a Bonus XP event, and Pikkupstix's shop.
//!
//! - Recipes are cache 786's: the pouches' params 538-543 and 697-708, enums 1182 (pouch slots),
//!   1277 / 1188 (scroll slots), 1185 (levels) and 1186 (the recipe line).
//! - Xp is `lore_familiar`'s (`create_xp`, `scroll_create_xp`), read here from the dbrow file.
//! - Obelisk placements are the cache's maps (`.claude/647-summoning-inventory.md`, generated
//!   tables).

#![cfg(since_647)]

use std::collections::HashMap;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::ParamValue;
use rs_test::names::{com, iface};
use rs_test::runner;
use rs_test::server::{self, Arg};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const ANIMALLORE: usize = 23;
/// `wolf_quest` is bits 1-10 of varp 1178; the cache completes the quest at 110.
const WOLF_COMPLETE: i32 = 110;
/// 99's xp, in tenths.
const XP_99: i32 = 130_344_310;

/// The charged obelisks: cache 786's maps (loc, x, level, z). Nature Grotto's stands on two
/// levels of one square.
const CHARGED: [(&str, u16, u8, u16); 8] = [
    ("wolf_obelisk_druid01", 2209, 0, 5344),
    ("wolf_obelisk_nature01", 3441, 0, 9749),
    ("wolf_obelisk_nature01", 3441, 1, 9749),
    ("wolf_obelisk_ogrish01", 2521, 0, 3055),
    ("wolf_obelisk_desert01", 3295, 0, 9311),
    ("wolf_obelisk_druid_elf_01", 2323, 0, 9629),
    ("wolf_obelisk_druid_jungle_01", 2716, 0, 3211),
    ("wolf_obelisk_druid_fishing_colony_01", 2332, 0, 10009),
];

/// The small obelisks: all 59 of cache 786's placements (loc, x, level, z).
const SMALL: [(&str, u16, u8, u16); 59] = [
    ("ess002_mini_obelisk_light_rock", 3032, 0, 9823),
    ("lore_mini_obelisk_jungle", 2851, 0, 3027),
    ("lore_mini_obelisk_lava", 2848, 0, 3161),
    ("lore_mini_obelisk_tzhaar", 2439, 0, 5138),
    ("lore_mini_obelisk_ice", 2857, 0, 9952),
    ("lore_mini_obelisk_desert", 2516, 0, 3591),
    ("lore_mini_obelisk_desert", 2820, 0, 2967),
    ("lore_mini_obelisk_desert", 2853, 0, 3439),
    ("lore_mini_obelisk_desert", 3301, 0, 3112),
    ("lore_mini_obelisk_desert", 3306, 0, 3244),
    ("lore_mini_obelisk_desert", 3325, 0, 2803),
    ("lore_mini_obelisk_desert", 3333, 0, 3000),
    ("lore_mini_obelisk_desert", 3752, 0, 2968),
    ("lore_mini_obelisk_rocky", 2111, 0, 3917),
    ("lore_mini_obelisk_rocky", 2134, 0, 4884),
    ("lore_mini_obelisk_rocky", 2455, 0, 9917),
    ("lore_mini_obelisk_rocky", 2593, 0, 3423),
    ("lore_mini_obelisk_rocky", 2606, 0, 3854),
    ("lore_mini_obelisk_rocky", 2674, 0, 3640),
    ("lore_mini_obelisk_rocky", 3094, 0, 3221),
    ("lore_mini_obelisk_rocky", 3112, 0, 9956),
    ("lore_mini_obelisk_rocky2", 2415, 0, 3796),
    ("lore_mini_obelisk_rocky2", 2849, 0, 10211),
    ("lore_mini_obelisk_rocky2", 2857, 0, 10168),
    ("lore_mini_obelisk_rocky3", 2786, 0, 9990),
    ("lore_mini_obelisk_rocky4", 1752, 0, 5183),
    ("lore_mini_obelisk_rocky4", 2256, 0, 4711),
    ("lore_mini_obelisk_rocky4", 2567, 0, 9448),
    ("lore_mini_obelisk_rocky4", 2705, 0, 9479),
    ("lore_mini_obelisk_rocky4", 2889, 0, 9787),
    ("lore_mini_obelisk_rocky4", 2931, 0, 9885),
    ("lore_mini_obelisk_rocky5", 3165, 0, 9897),
    ("lore_mini_obelisk_contact", 3279, 0, 9271),
    ("lore_mini_obelisk_mountain", 2891, 0, 3677),
    ("lore_mini_obelisk_swamp", 3660, 0, 3538),
    ("lore_mini_obelisk_grass", 2318, 0, 3805),
    ("lore_mini_obelisk_grass", 2499, 0, 2832),
    ("lore_mini_obelisk_grass", 2778, 0, 2765),
    ("lore_mini_obelisk_grass", 2916, 0, 3520),
    ("lore_mini_obelisk_grass", 3000, 0, 3193),
    ("lore_mini_obelisk_grass", 3452, 0, 3491),
    ("lore_mini_obelisk_light_grass", 2177, 0, 3135),
    ("lore_mini_obelisk_light_grass", 2307, 0, 3197),
    ("lore_mini_obelisk_light_grass", 2458, 0, 3442),
    ("lore_mini_obelisk_light_grass", 2463, 0, 3087),
    ("lore_mini_obelisk_light_grass", 2527, 0, 3360),
    ("lore_mini_obelisk_light_grass", 2533, 0, 3255),
    ("lore_mini_obelisk_light_grass", 2549, 0, 2962),
    ("lore_mini_obelisk_light_grass", 2626, 0, 3155),
    ("lore_mini_obelisk_light_grass", 3128, 0, 3515),
    ("lore_mini_obelisk_wilderness", 2731, 0, 4307),
    ("lore_mini_obelisk_wilderness", 3298, 0, 3922),
    ("lore_mini_obelisk_sos", 1865, 0, 5242),
    ("lore_mini_obelisk_sos", 3298, 0, 4353),
    ("lore_mini_obelisk_morytania", 3479, 0, 3253),
    ("lore_mini_obelisk_dagannoth", 1658, 0, 5259),
    ("lore_mini_obelisk_dagannoth", 1935, 0, 4362),
    ("lore_mini_obelisk_dagannoth", 2490, 0, 10152),
    ("lore_mini_obelisk_fairy", 2405, 0, 4443),
];

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn obj_name(engine: &Engine, obj: TypeId) -> String {
    engine
        .cache
        .objs
        .debugnames
        .iter()
        .find(|(_, id)| **id == obj)
        .map(|(name, _)| name.to_string())
        .unwrap_or_else(|| panic!("obj {obj:?} has a name"))
}

fn obj_param(engine: &Engine, obj: TypeId, param: u16) -> Option<i32> {
    let params = engine.cache.objs.get_by_id(obj).unwrap().params.as_ref();
    match params.and_then(|p| p.get(&TypeId::new(param))) {
        Some(ParamValue::Int(v)) if *v >= 0 => Some(*v),
        _ => None,
    }
}

/// Enum `enum_id`'s int -> obj value at `key`.
fn enum_obj(engine: &Engine, enum_id: u16, key: i32) -> TypeId {
    let e = engine.cache.enums.get_by_id(TypeId::new(enum_id)).unwrap();
    match e.values.get(&key) {
        Some(ParamValue::Int(v)) => TypeId::from_int(*v),
        other => panic!("enum {enum_id}[{key}]: {other:?}"),
    }
}

/// Enum 1186's line for `pouch`: "This pouch requires ...".
fn recipe_line(engine: &Engine, pouch: TypeId) -> String {
    let e = engine.cache.enums.get_by_id(TypeId::new(1186)).unwrap();
    match e.values.get(&(pouch.raw() as i32)) {
        Some(ParamValue::String(s)) => s.to_string(),
        other => panic!("enum 1186[{pouch:?}]: {other:?}"),
    }
}

/// `lore_familiar`'s xp columns by pouch name: (create_xp, scroll_create_xp), tenths.
fn familiar_xp() -> HashMap<String, (i32, i32)> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/647/scripts/skill_animallore/configs/lore_familiar.dbrow"
    );
    let text = std::fs::read_to_string(path).expect("lore_familiar.dbrow");
    let mut rows = HashMap::new();
    let (mut pouch, mut create, mut scroll) = (None::<String>, 0, 0);
    for line in text.lines().chain(std::iter::once("[end]")) {
        if line.starts_with('[') {
            if let Some(p) = pouch.take() {
                rows.insert(p, (create, scroll));
            }
            (create, scroll) = (0, 0);
        } else if let Some(v) = line.strip_prefix("data=pouch,") {
            pouch = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("data=create_xp,") {
            create = v.parse().unwrap();
        } else if let Some(v) = line.strip_prefix("data=scroll_create_xp,") {
            scroll = v.parse().unwrap();
        }
    }
    rows
}

fn backpack<'a>(engine: &'a mut Engine, client: &HarnessClient) -> &'a mut rs_inv::Inventory {
    let inv = id(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    backpack(engine, client).set(slot, o, count);
}

fn held(engine: &mut Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    backpack(engine, client).total(o)
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[ANIMALLORE]
}

fn set_level(engine: &mut Engine, client: &HarnessClient, level: u16, xp: i32) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[ANIMALLORE] = level;
    player.stats.levels[ANIMALLORE] = level;
    player.stats.xp[ANIMALLORE] = xp;
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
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
    for _ in 0..ticks {
        engine.cycle();
        out.extend(client.packets());
    }
    out
}

/// A walkable tile next to a loc of `size` tiles at (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16, size: u16) -> (u16, u16) {
    let mut tiles = Vec::new();
    for i in 0..size {
        tiles.push((x + i, z.wrapping_sub(1)));
        tiles.push((x + i, z + size));
        tiles.push((x.wrapping_sub(1), z + i));
        tiles.push((x + size, z + i));
    }
    tiles
        .into_iter()
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {level}, {z}"))
}

/// Logs in a player who has done Wolf Whistle, at 99 Summoning, an empty backpack.
fn summoner(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_varp(engine, &client, "wolf_var", WOLF_COMPLETE << 1);
    set_level(engine, &client, 99, XP_99);
    backpack(engine, &client).clear();
    client
}

/// Stands beside the charged obelisk `which` (an index of CHARGED).
fn at_obelisk(engine: &mut Engine, client: &mut HarnessClient, which: usize) {
    let (_, x, level, z) = CHARGED[which];
    let (bx, bz) = beside(x, level, z, 2);
    engine.harness_telejump(client.pid, bx, level, bz);
    settle(engine, client, 3);
}

/// Infuse-pouch on the charged obelisk `which`; the packets of the next ticks.
fn infuse_pouch(
    engine: &mut Engine,
    client: &mut HarnessClient,
    which: usize,
) -> Vec<(u16, Vec<u8>)> {
    let (name, x, _, z) = CHARGED[which];
    let loc = id(engine, "loc", name);
    client.op_loc(1, x, z, loc);
    settle(engine, client, 6)
}

/// The grid child the client draws pouch (or scroll) slot `slot` (1-78) as.
fn child(slot: i32) -> u16 {
    ((slot - 1) * 5 + 2) as u16
}

fn pouch_grid() -> i32 {
    com("lore_pouch_creation_combined:lore_pouch_layer")
}

fn scroll_grid() -> i32 {
    com("lore_pouch_creation_combined:lore_scroll_layer")
}

fn creation() -> u16 {
    iface("lore_pouch_creation_combined")
}

/// Clicks `op` on grid slot `slot`, drawing `obj`; the packets of the next ticks.
fn click_slot(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    grid: i32,
    slot: i32,
    obj: TypeId,
) -> Vec<(u16, Vec<u8>)> {
    client.if_button(op, grid, child(slot), obj);
    settle(engine, client, 4)
}

/// Gives exactly `n` pouches' worth of `pouch`'s recipe, from its params.
fn give_recipe(engine: &mut Engine, client: &HarnessClient, pouch: TypeId, n: u32) {
    backpack(engine, client).clear();
    let mut slot = 0;
    for (obj, count) in [(538, 539), (540, 541), (542, 543), (697, 698), (699, 700)] {
        if let (Some(o), Some(c)) = (
            obj_param(engine, pouch, obj),
            obj_param(engine, pouch, count),
        ) {
            let o = TypeId::from_int(o);
            let stackable = engine.cache.objs.get_by_id(o).unwrap().stackable;
            if stackable {
                backpack(engine, client).set(slot, o, c as u32 * n);
                slot += 1;
            } else {
                for _ in 0..(c as u32 * n) {
                    backpack(engine, client).set(slot, o, 1);
                    slot += 1;
                }
            }
        }
    }
}

#[test]
fn pikkupstix_sells_summoning_supplies() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_shopper");
        let keeper = id(engine, "npc", "wolf_druid_piccupstix_2");
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
            .find(|(_, id, _)| *id == keeper)
            .map(|(nid, _, c)| (nid, c.x(), c.z()))
            .expect("Pikkupstix spawned");
        let (bx, bz) = beside(x, 0, z, 1);
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        client.op_npc(3, nid);
        let mut packets = Vec::new();
        for _ in 0..30 {
            packets.extend(settle(engine, &mut client, 1));
            if is_open(engine, &client, iface("shop_template")) {
                packets.extend(settle(engine, &mut client, 1));
                break;
            }
        }
        assert!(is_open(engine, &client, iface("shop_template")), "the shop");
        // The shop's varp (118) names inventory 532, lore_summoning_supplies.
        let shop = id(engine, "inv", "lore_summoning_supplies");
        assert!(
            server::varps(&packets).contains(&(118, shop.raw() as i32)),
            "{:?}",
            server::varps(&packets)
        );
        // 2011's: the 2011 wiki's Pikkupstix (18 May 2011): pouches 5,000, spirit shards
        // 65,000, antlers 10, lizard skulls 10, spirit shard packs 65,000.
        let stock = engine.invs.get(&shop).expect("the shop's stock");
        for (obj, n) in [
            ("lore_pouch", 5000),
            ("lore_spirit_shard", 65000),
            ("lore_antlers", 10),
            ("lore_lizard_skull", 10),
            ("lore_spirit_shard_pack", 65000),
        ] {
            assert_eq!(stock.total(id(engine, "obj", obj)), n, "{obj}");
        }
        no_script_errors(engine, "the shop");
    });
}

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

// 647 only: the Summoning scripts live in content/647 alone; content/742 has none.
#![cfg(all(since_647, before_742))]

use std::collections::HashMap;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::ParamValue;
use rs_test::life;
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

/// The small obelisks: all 58 placements in the 647 maps (loc, x, level, z). Not Draynor's
/// instance copy (l33_76, 2134,4884): build 643's version (OpenRS2 cache 2075) has no small
/// obelisk, 647's version has no public key, and the 2011 wiki lists only Draynor's own.
const SMALL: [(&str, u16, u8, u16); 58] = [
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
    ("lore_mini_obelisk_rocky", 2455, 0, 9917),
    ("lore_mini_obelisk_rocky", 2593, 0, 3423),
    ("lore_mini_obelisk_rocky", 2606, 0, 3854),
    ("lore_mini_obelisk_rocky", 2674, 0, 3640),
    // Draynor, south of the bank, in the ring of boulders: build 645's l48_50 (v58, 2 May
    // 2011; the map #92 restores) has it at 3094,3220. 3094,3221 is where the 25 May 2011
    // rework (build 648 on) moved it; main's map is that rework until #92. The test takes
    // whichever tile the loaded map has it on (`placed`).
    ("lore_mini_obelisk_rocky", 3094, 0, 3220),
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

/// The tile `loc` stands on in the loaded map: the table's, or for Draynor's rocky obelisk
/// either of the two tiles the map revisions put it on (see `SMALL`).
fn placed(engine: &Engine, loc: TypeId, name: &str, x: u16, level: u8, z: u16) -> (u16, u16) {
    let tiles: &[u16] = if (x, z) == (3094, 3220) {
        &[3220, 3221]
    } else {
        &[z]
    };
    tiles
        .iter()
        .copied()
        .find(|&tz| {
            engine
                .zones
                .zone(x, level, tz)
                .is_some_and(|zone| zone.get_loc(x, tz, loc).is_some())
        })
        .map_or_else(
            || panic!("no {name} at {x},{level},{z} in the loaded map"),
            |tz| (x, tz),
        )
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
        "/../../../content/647/scripts/skill_animallore/configs/lore_familiar.dbrow"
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
        engine.tick();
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
    // Some obelisks stand among aggressive monsters (a poisoning one at the Karamja obelisk,
    // 2716,3211, stopped the Infuse-pouch click). Monsters outside the Wilderness leave a
    // player of more than twice their combat level alone (rs-engine phases/npc.rs, hunt
    // check_nottoostrong), so the summoner is a strong one.
    {
        let p = engine.harness_player_mut(client.pid).unwrap();
        for stat in [0, 1, 2, 3, 4, 5, 6] {
            p.stats.base_levels[stat] = 99;
            p.stats.levels[stat] = 99;
        }
        p.combat_level = 126;
    }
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
fn every_charged_obelisk_opens_summoning_pouch_creation() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_creator");
        for (which, obelisk) in CHARGED.iter().enumerate() {
            at_obelisk(engine, &mut client, which);
            let packets = infuse_pouch(engine, &mut client, which);
            assert!(
                is_open(engine, &client, creation()),
                "{obelisk:?}: Summoning Pouch Creation"
            );
            // Clientscript 757 fills 79:16 from enum 1182's slots 1-78, eight to a row; 763
            // fills 79:17.
            let scripts = server::scripts(&packets);
            let pouches = scripts
                .iter()
                .find(|(s, _)| *s == 757)
                .expect("clientscript 757");
            assert!(
                matches!(pouches.1.as_slice(),
                    [Arg::Int(c), Arg::Int(8), Arg::Int(10), Arg::Int(1), Arg::Int(78), ..]
                    if *c == pouch_grid()),
                "{:?}",
                pouches.1
            );
            let ops: Vec<&str> = pouches
                .1
                .iter()
                .filter_map(|a| match a {
                    Arg::Str(s) => Some(s.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(
                ops,
                [
                    "Infuse<col=ff9040>",
                    "Infuse-5<col=ff9040>",
                    "Infuse-10<col=ff9040>",
                    "Infuse-X<col=ff9040>",
                    "Infuse-All<col=ff9040>",
                    "List<col=ff9040>",
                ]
            );
            let scrolls = scripts
                .iter()
                .find(|(s, _)| *s == 763)
                .expect("clientscript 763");
            assert!(
                matches!(scrolls.1.as_slice(),
                    [Arg::Int(c), Arg::Int(8), Arg::Int(10), Arg::Int(1), Arg::Int(78), ..]
                    if *c == scroll_grid()),
                "{:?}",
                scrolls.1
            );
            // The window opens on its pouch side: the scroll side's grid is hidden.
            let hides = server::hides(&packets);
            assert!(hides.contains(&(scroll_grid(), true)), "{hides:?}");
            assert!(hides.contains(&(pouch_grid(), false)), "{hides:?}");
            engine.harness_close_modal(client.pid);
            settle(engine, &mut client, 1);
        }
        no_script_errors(engine, "the obelisks");
    });
}

#[test]
fn a_charged_obelisk_needs_wolf_whistle() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_not_yet");
        set_varp(engine, &client, "wolf_var", 0);
        // Gu'Tanoth's.
        at_obelisk(engine, &mut client, 3);
        let packets = infuse_pouch(engine, &mut client, 3);
        // 2011's: 2EfU5Mrh8Kc 2011-05-24 @306, ldSYrbNZbI8 2010-07-31 @323.
        assert!(
            messages(&packets).iter().any(|m| m
                == "You do not have the required Summoning knowledge to use this obelisk yet."),
            "{:?}",
            messages(&packets)
        );
        assert!(!is_open(engine, &client, creation()));
        no_script_errors(engine, "before the quest");
    });
}

#[test]
fn infuse_makes_one_five_ten_x_or_all() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_quantities");
        let xp_of = familiar_xp();
        let pouch = id(engine, "obj", "lore_dreadfowl");
        // Dreadfowl is slot 2: 8 shards, a gold charm and a raw chicken a pouch.
        give(engine, &client, 0, "lore_pouch", 30);
        give(engine, &client, 1, "lore_spirit_shard", 8 * 30);
        give(engine, &client, 2, "lore_creature_charm", 30);
        for slot in 3..28 {
            give(engine, &client, slot, "raw_chicken", 1);
        }
        at_obelisk(engine, &mut client, 0);
        let per = xp_of["lore_dreadfowl"].0;
        let mut made = 0;
        for (op, n) in [(1u8, 1u32), (2, 5), (3, 10)] {
            infuse_pouch(engine, &mut client, 0);
            let before = xp(engine, &client);
            click_slot(engine, &mut client, op, pouch_grid(), 2, pouch);
            made += n;
            assert_eq!(held(engine, &client, "lore_dreadfowl"), made, "op {op}");
            assert_eq!(held(engine, &client, "raw_chicken"), 25 - made, "op {op}");
            assert_eq!(xp(engine, &client) - before, per * n as i32, "op {op}");
            assert!(!is_open(engine, &client, creation()), "the window closes");
        }
        // Infuse-X asks how many.
        infuse_pouch(engine, &mut client, 0);
        client.if_button(4, pouch_grid(), child(2), pouch);
        settle(engine, &mut client, 2);
        client.resume_p_countdialog(3);
        settle(engine, &mut client, 3);
        made += 3;
        assert_eq!(held(engine, &client, "lore_dreadfowl"), made, "Infuse-X 3");
        // Infuse-All makes what is left: 25 chickens, so 6 more.
        infuse_pouch(engine, &mut client, 0);
        click_slot(engine, &mut client, 5, pouch_grid(), 2, pouch);
        assert_eq!(held(engine, &client, "lore_dreadfowl"), 25, "Infuse-All");
        assert_eq!(held(engine, &client, "raw_chicken"), 0);
        assert_eq!(held(engine, &client, "lore_pouch"), 5);
        assert_eq!(held(engine, &client, "lore_spirit_shard"), 8 * 5);
        assert_eq!(held(engine, &client, "lore_creature_charm"), 5);
        no_script_errors(engine, "infusing");
    });
}

#[test]
fn every_pouch_infuses_from_its_cache_recipe() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_every_pouch");
        let xp_of = familiar_xp();
        at_obelisk(engine, &mut client, 0);
        let mut made = 0;
        for slot in 1..=78 {
            let pouch = enum_obj(engine, 1182, slot);
            let name = obj_name(engine, pouch);
            // The phoenix needs In Pyre Need (param 765), which no one can do yet.
            if name == "lore_phoenix" {
                continue;
            }
            give_recipe(engine, &client, pouch, 1);
            infuse_pouch(engine, &mut client, 0);
            let before = xp(engine, &client);
            click_slot(engine, &mut client, 1, pouch_grid(), slot, pouch);
            let total = backpack(engine, &client).total(pouch);
            assert_eq!(total, 1, "slot {slot} {name}");
            let left = backpack(engine, &client).freespace();
            assert_eq!(left, 27, "slot {slot} {name}: only the pouch is left");
            assert_eq!(
                xp(engine, &client) - before,
                xp_of[&name].0,
                "slot {slot} {name}'s xp"
            );
            made += 1;
        }
        assert_eq!(made, 77);
        no_script_errors(engine, "every pouch");
    });
}

#[test]
fn a_tertiary_may_be_any_of_its_kinds() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_kinds");
        at_obelisk(engine, &mut client, 0);
        // Clientscript 766 (lore_pouch_checker) counts swamp snake hide with snake hide, every
        // size of granite with tiny granite and every waterfall flower with the red one.
        for (pouch, alt) in [
            ("lore_snake", "templetrek_swamp_snake_hide"),
            ("lore_rock_lobster", "enakh_granite_medium"),
            ("lore_praying_mantis", "flowers_waterfall_quest_blue"),
        ] {
            let p = id(engine, "obj", pouch);
            let slot = (1..=78).find(|&s| enum_obj(engine, 1182, s) == p).unwrap();
            give_recipe(engine, &client, p, 1);
            let tertiary = TypeId::from_int(obj_param(engine, p, 697).unwrap());
            let alt_id = id(engine, "obj", alt);
            let backpack = backpack(engine, &client);
            let at = (0..28u16)
                .find(|&s| backpack.has_at(s, tertiary))
                .expect("the tertiary");
            backpack.set(at, alt_id, 1);
            infuse_pouch(engine, &mut client, 0);
            click_slot(engine, &mut client, 1, pouch_grid(), slot, p);
            assert_eq!(held(engine, &client, pouch), 1, "{pouch} from {alt}");
            assert_eq!(held(engine, &client, alt), 0, "{alt} used");
        }
        no_script_errors(engine, "kinds");
    });
}

#[test]
fn list_and_a_missing_ingredient_give_the_recipe() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_lister");
        at_obelisk(engine, &mut client, 0);
        let wolf = id(engine, "obj", "lore_wolf");
        let line = recipe_line(engine, wolf);
        assert_eq!(
            line,
            "This pouch requires 1 set of wolf bones, 1 gold charm and 7 spirit shards."
        );
        // List.
        infuse_pouch(engine, &mut client, 0);
        let packets = click_slot(engine, &mut client, 7, pouch_grid(), 1, wolf);
        assert!(
            messages(&packets).contains(&line),
            "{:?}",
            messages(&packets)
        );
        assert!(
            is_open(engine, &client, creation()),
            "List leaves the window open"
        );
        engine.harness_close_modal(client.pid);
        settle(engine, &mut client, 1);
        // Infuse with no bones: the same line, nothing made.
        give_recipe(engine, &client, wolf, 1);
        let bones = id(engine, "obj", "wolf_bones");
        let backpack = backpack(engine, &client);
        let at = (0..28u16).find(|&s| backpack.has_at(s, bones)).unwrap();
        backpack.delete_slot(at);
        let before = xp(engine, &client);
        infuse_pouch(engine, &mut client, 0);
        let packets = click_slot(engine, &mut client, 1, pouch_grid(), 1, wolf);
        assert!(
            messages(&packets).contains(&line),
            "{:?}",
            messages(&packets)
        );
        assert_eq!(held(engine, &client, "lore_wolf"), 0);
        assert_eq!(held(engine, &client, "lore_pouch"), 1, "kept");
        assert_eq!(xp(engine, &client), before);
        // A level short: nothing made.
        let steel_titan = id(engine, "obj", "lore_steel_titan");
        give_recipe(engine, &client, steel_titan, 1);
        set_level(engine, &client, 98, 120_000_000);
        infuse_pouch(engine, &mut client, 0);
        click_slot(engine, &mut client, 1, pouch_grid(), 78, steel_titan);
        assert_eq!(held(engine, &client, "lore_steel_titan"), 0, "99 needed");
        assert_eq!(held(engine, &client, "lore_pouch"), 1, "kept");
        no_script_errors(engine, "listing");
    });
}

#[test]
fn transform_makes_ten_scrolls_a_pouch() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_scribe");
        let xp_of = familiar_xp();
        at_obelisk(engine, &mut client, 0);
        // Transform Scrolls (79:20) shows the scroll side, Infuse Pouches (79:22) the pouch side.
        infuse_pouch(engine, &mut client, 0);
        client.if_button(
            1,
            com("lore_pouch_creation_combined:com_20"),
            0xFFFF,
            TypeId::NULL,
        );
        let packets = settle(engine, &mut client, 2);
        let hides = server::hides(&packets);
        assert!(hides.contains(&(scroll_grid(), false)), "{hides:?}");
        assert!(hides.contains(&(pouch_grid(), true)), "{hides:?}");
        client.if_button(
            1,
            com("lore_pouch_creation_combined:com_22"),
            0xFFFF,
            TypeId::NULL,
        );
        let packets = settle(engine, &mut client, 2);
        let hides = server::hides(&packets);
        assert!(hides.contains(&(scroll_grid(), true)), "{hides:?}");
        assert!(hides.contains(&(pouch_grid(), false)), "{hides:?}");
        engine.harness_close_modal(client.pid);
        settle(engine, &mut client, 1);

        // Spirit terrorbird, scroll slot 36: Tireless run.
        let pouch = id(engine, "obj", "lore_terrorbird");
        let slot = (1..=78)
            .find(|&s| enum_obj(engine, 1277, s) == pouch)
            .unwrap();
        let scroll = enum_obj(engine, 1188, slot);
        assert_eq!(obj_name(engine, scroll), "lore_tireless_run");
        for s in 0..20 {
            backpack(engine, &client).set(s, pouch, 1);
        }
        let per = xp_of["lore_terrorbird"].1;
        let mut used = 0;
        for (op, n) in [(1u8, 1u32), (2, 5), (3, 10)] {
            infuse_pouch(engine, &mut client, 0);
            let before = xp(engine, &client);
            click_slot(engine, &mut client, op, scroll_grid(), slot, scroll);
            used += n;
            assert_eq!(
                held(engine, &client, "lore_tireless_run"),
                used * 10,
                "op {op}"
            );
            assert_eq!(held(engine, &client, "lore_terrorbird"), 20 - used);
            assert_eq!(xp(engine, &client) - before, per * n as i32, "op {op}");
        }
        infuse_pouch(engine, &mut client, 0);
        client.if_button(4, scroll_grid(), child(slot), scroll);
        settle(engine, &mut client, 2);
        client.resume_p_countdialog(2);
        settle(engine, &mut client, 3);
        assert_eq!(
            held(engine, &client, "lore_tireless_run"),
            180,
            "Transform-X 2"
        );
        infuse_pouch(engine, &mut client, 0);
        click_slot(engine, &mut client, 5, scroll_grid(), slot, scroll);
        assert_eq!(
            held(engine, &client, "lore_tireless_run"),
            200,
            "Transform-All"
        );
        assert_eq!(held(engine, &client, "lore_terrorbird"), 0);
        no_script_errors(engine, "transforming");
    });
}

#[test]
fn every_scroll_transforms_from_its_pouch() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_every_scroll");
        let xp_of = familiar_xp();
        at_obelisk(engine, &mut client, 0);
        for slot in 1..=78 {
            let pouch = enum_obj(engine, 1277, slot);
            let scroll = enum_obj(engine, 1188, slot);
            let name = obj_name(engine, pouch);
            backpack(engine, &client).clear();
            backpack(engine, &client).set(0, pouch, 1);
            infuse_pouch(engine, &mut client, 0);
            let before = xp(engine, &client);
            click_slot(engine, &mut client, 1, scroll_grid(), slot, scroll);
            assert_eq!(
                backpack(engine, &client).total(scroll),
                10,
                "slot {slot} {name}"
            );
            assert_eq!(backpack(engine, &client).total(pouch), 0, "{name}");
            assert_eq!(
                xp(engine, &client) - before,
                xp_of[&name].1,
                "slot {slot} {name}'s xp"
            );
        }
        // Transform with no pouch makes nothing.
        backpack(engine, &client).clear();
        infuse_pouch(engine, &mut client, 0);
        let scroll = enum_obj(engine, 1188, 1);
        click_slot(engine, &mut client, 1, scroll_grid(), 1, scroll);
        assert_eq!(backpack(engine, &client).total(scroll), 0);
        no_script_errors(engine, "every scroll");
    });
}

#[test]
fn bonus_xp_gives_pouches_only_1_1_times() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_bonus");
        let xp_of = familiar_xp();
        // Bonus XP on, its first half hour: 2.7x (clientscript 338).
        set_varp(engine, &client, "doublexp_perm1", 1);
        at_obelisk(engine, &mut client, 0);
        let pouch = id(engine, "obj", "lore_dreadfowl");
        give_recipe(engine, &client, pouch, 1);
        infuse_pouch(engine, &mut client, 0);
        let before = xp(engine, &client);
        click_slot(engine, &mut client, 1, pouch_grid(), 2, pouch);
        assert_eq!(held(engine, &client, "lore_dreadfowl"), 1);
        // 2011's: cache 786's clientscript 338 gives Summoning (stat 23) 1100 whatever the
        // time; the 2011 wiki's "Bonus XP Weekend/March 2011" (28 Mar 2011): making pouches
        // earned 1.1x.
        assert_eq!(
            xp(engine, &client) - before,
            xp_of["lore_dreadfowl"].0 * 1100 / 1000
        );
        set_varp(engine, &client, "doublexp_perm1", 0);
        no_script_errors(engine, "bonus xp");
    });
}

#[test]
fn renew_points_at_every_obelisk() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_renew_all");
        let all = CHARGED
            .iter()
            .map(|&(n, x, l, z)| (n, x, l, z, 2u8, 2u16))
            .chain(SMALL.iter().map(|&(n, x, l, z)| (n, x, l, z, 1u8, 1u16)));
        for (name, x, level, z, op, size) in all {
            let loc = id(engine, "loc", name);
            let (x, z) = placed(engine, loc, name, x, level, z);
            let (bx, bz) = beside(x, level, z, size);
            // Some obelisks stand among aggressive monsters (lore_mini_obelisk_rocky4, in a
            // dungeon at 2705,9479, killed a level-3 player). A strong player at full
            // health keeps the walk round about the obelisks. Constitution's level alone leaves
            // the life points where they were, so they are filled too.
            {
                let p = engine.harness_player_mut(client.pid).unwrap();
                for stat in [0, 1, 2, 3, 5, 6] {
                    p.stats.base_levels[stat] = 99;
                    p.stats.levels[stat] = 99;
                }
                life::set(p, 99 * life::SCALE);
            }
            engine.harness_telejump(client.pid, bx, level, bz);
            settle(engine, &mut client, 2);
            engine.harness_player_mut(client.pid).unwrap().stats.levels[ANIMALLORE] = 10;
            client.op_loc(op, x, z, loc);
            let packets = settle(engine, &mut client, 6);
            // 2011's: 2EfU5Mrh8Kc 2011-05-24 @310, JQZnlZk0KqE 2011-05-24 @468.
            assert!(
                messages(&packets)
                    .iter()
                    .any(|m| m == "You have recharged your Summoning skill points."),
                "{name} at {x},{level},{z}: {:?}",
                messages(&packets)
            );
            assert_eq!(
                engine.harness_player(client.pid).unwrap().stats.levels[ANIMALLORE],
                99,
                "{name} at {x},{level},{z}"
            );
        }
        no_script_errors(engine, "renewing");
    });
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
        // The player's own copy: 2011's shops are per player (scope=temp), so the world has none.
        let stock = engine
            .harness_player(client.pid)
            .and_then(|p| p.invs.get(&shop))
            .or_else(|| engine.invs.get(&shop))
            .expect("the shop's stock");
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

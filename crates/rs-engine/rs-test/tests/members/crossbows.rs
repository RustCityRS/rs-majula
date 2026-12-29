//! 2011's metal crossbows and their bolts can be equipped and used.
//!
//! 647's first port copied 289's ranged params, and 289 had one crossbow and
//! five bolts. The bronze to rune, black and Phoenix crossbows had no
//! category or bonuses, so they fought as fists, and the blurite to runite,
//! black and gem-tipped bolts had no equipment slot. Their values now come
//! from each item's 2011 wiki page (Infobox Bonuses, the revision before
//! 2011-05-23, cited on each obj in `_unpack/all.obj`) at 647, and from
//! 742's cache at 742; the two agree on every value checked here.
//!
//! Which bolts a crossbow fires is the cache's `param_23`, which the client's
//! item tooltips (clientscript 912) read as "Fires up to runite bolts" and
//! "Requires a runite crossbow" (enum_1439, enum_1438).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::ParamValue;
use rs_pack::types::{NpcStat, WearPos};
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};
use std::fs;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COW: u16 = 12362;
const RIGHTHAND: u16 = 3;
const QUIVER: u16 = 13;
const COM_ATTACKANIM: u16 = 54;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn param(engine: &Engine, obj_name: &str, param: &str) -> i32 {
    let id = engine
        .cache
        .params
        .get_by_debugname(param)
        .unwrap_or_else(|| panic!("no param {param}"))
        .id;
    match engine
        .cache
        .objs
        .get_by_debugname(obj_name)
        .unwrap_or_else(|| panic!("no obj {obj_name}"))
        .params
        .as_deref()
        .and_then(|p| p.get(&id))
    {
        Some(ParamValue::Int(v)) => *v,
        None => 0,
        other => panic!("{obj_name} {param} is {other:?}"),
    }
}

fn category(name: &str) -> TypeId {
    let id: u16 = fs::read_to_string(format!(
        "{}/../../../{}/pack/category.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    ))
    .unwrap()
    .lines()
    .find_map(|l| l.strip_suffix(&format!("={name}"))?.parse().ok())
    .unwrap_or_else(|| panic!("{name} is in category.pack"));
    TypeId::new(id)
}

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

fn worn_count(engine: &Engine, client: &HarnessClient, slot: u16) -> i32 {
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    engine
        .harness_player(client.pid)
        .and_then(|p| p.invs.get(&worn))
        .and_then(|w| w.get(slot))
        .map_or(0, |item| item.as_pair().1)
}

/// Logs a player in with every stat at 99, then wields `weapon` and `bolts`
/// (100 of them) from the backpack, as the client does (`IF_BUTTON2`).
fn arm(engine: &mut Engine, weapon: &str, bolts: &str) -> HarnessClient {
    let weapon_id = obj(engine, weapon);
    let bolts_id = obj(engine, bolts);
    engine.harness_reset();
    let _ = engine.script_errors.take();
    let mut client = engine.harness_login_returning(weapon).expect("login");
    engine.tick();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in 0..player.stats.base_levels.len() {
        player.stats.base_levels[stat] = 99;
        player.stats.levels[stat] = 99;
    }
    let backpack = player.invs.get_mut(&inv).expect("backpack");
    backpack.set(0, weapon_id, 1);
    backpack.set(1, bolts_id, 100);
    client.if_button(2, BACKPACK, 0, weapon_id);
    engine.tick();
    client.if_button(2, BACKPACK, 1, bolts_id);
    engine.tick();
    let worn = engine
        .harness_player(client.pid)
        .and_then(|p| p.invs.get(&worn))
        .expect("worn");
    assert!(worn.has_at(RIGHTHAND, weapon_id), "{weapon} is wielded");
    assert!(worn.has_at(QUIVER, bolts_id), "{bolts} are in the quiver");
    client
}

/// A field cow two squares east of the player, kept alive for the fight.
fn cow_in_range(engine: &mut Engine, client: &HarnessClient) -> Nid {
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
        .find(|(_, id, c)| {
            *id == TypeId::new(COW)
                && (3256..3265).contains(&c.x())
                && (3256..3297).contains(&c.z())
        })
        .map(|(nid, _, c)| (nid, c.x(), c.z()))
        .expect("a cow in the Lumbridge field");
    // It stays in range while the player settles, and nothing else picks a fight.
    world::hold(engine, nid);
    world::calm(engine, x, z, 16);
    engine.harness_telejump(client.pid, x - 2, 0, z);
    for _ in 0..10 {
        engine.tick();
    }
    engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 30000;
    nid
}

/// Attacks `nid` for `ticks` ticks and returns the ticks the player's
/// attack anim plays on and the `spotanim_pl` calls made.
fn shoot(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    ticks: i32,
) -> (Vec<i32>, Vec<String>) {
    let attack = varp(engine, client, COM_ATTACKANIM);
    let attack_name = engine
        .cache
        .seqs
        .get_by_id(TypeId::new(attack as u16))
        .map(|s| s.debugname.to_string())
        .unwrap_or_default();
    let is_shot = |s: &String| {
        s.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|part| part == attack.to_string() || part == attack_name)
    };
    set_recording(true);
    forget_calls();
    client.op_npc(2, nid);
    let mut shots = Vec::new();
    let mut launches = Vec::new();
    for tick in 0..ticks {
        engine.tick();
        client.packets();
        if calls_for("anim").iter().any(is_shot) {
            shots.push(tick);
        }
        launches.extend(calls_for("spotanim_pl"));
        forget_calls();
    }
    set_recording(false);
    (shots, launches)
}

fn spotanim(engine: &Engine, name: &str) -> i32 {
    engine
        .cache
        .spotanims
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no spotanim {name}"))
        .id
        .int()
}

// (obj, ranged attack, attack delay in ticks); every crossbow reaches 7.
const CROSSBOWS: &[(&str, i32, i32)] = &[
    // Bronze crossbow rev 523493 ... Rune crossbow rev 550995: aspeed 4,
    // a 6-tick attack (wiki "Attack speed" rev 520055).
    ("xbows_crossbow_bronze", 18, 6),
    ("xbows_crossbow_blurite", 30, 6),
    ("xbows_crossbow_iron", 42, 6),
    ("xbows_crossbow_steel", 54, 6),
    ("trail_black_crossbow", 60, 6),
    ("xbows_crossbow_mithril", 66, 6),
    ("xbows_crossbow_adamantite", 78, 6),
    ("xbows_crossbow_runite", 90, 6),
];

// (obj, ranged strength).
const BOLTS: &[(&str, i32)] = &[
    ("xbows_crossbow_bolts_blurite", 28),
    ("xbows_crossbow_bolts_iron", 46),
    ("xbows_crossbow_bolts_steel", 64),
    ("trail_black_crossbow_bolts", 75),
    ("xbows_crossbow_bolts_mithril", 82),
    ("xbows_crossbow_bolts_adamantite", 100),
    ("xbows_crossbow_bolts_runite", 115),
    ("xbows_crossbow_bolts_blurite_tipped_jade", 30),
    ("xbows_crossbow_bolts_steel_tipped_redtopaz", 66),
    ("xbows_crossbow_bolts_mithril_tipped_sapphire", 83),
    ("xbows_crossbow_bolts_mithril_tipped_emerald", 85),
    ("xbows_crossbow_bolts_adamantite_tipped_ruby", 103),
    ("xbows_crossbow_bolts_adamantite_tipped_diamond", 105),
    ("xbows_crossbow_bolts_runite_tipped_dragonstone", 117),
    ("xbows_crossbow_bolts_runite_tipped_onyx", 120),
    // 289 had 28, 19 and 46; Opal bolts rev 546043, Pearl bolts rev 546781,
    // Barbed bolts rev 520817.
    ("opal_bolt", 14),
    ("pearl_bolt", 48),
    ("barbed_bolt", 12),
];

#[test]
fn the_crossbows_and_bolts_carry_their_2011_stats() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let weapon_crossbow = category("weapon_crossbow");
        let bolts = category("bolts");
        // 289's bolt graphics, spotanims 28 and 27 (see all.spotanim).
        let launch = spotanim(engine, "crossbowbolt_launch");
        let travel = spotanim(engine, "crossbowbolt_travel");
        assert_eq!((launch, travel), (28, 27));
        for (name, attack, ticks) in CROSSBOWS {
            let o = engine.cache.objs.get_by_debugname(name).unwrap();
            assert_eq!(o.category, Some(weapon_crossbow), "{name} category");
            assert_eq!(param(engine, name, "rangeattack"), *attack, "{name}");
            assert_eq!(param(engine, name, "attackrate"), *ticks, "{name}");
            assert_eq!(param(engine, name, "attackrange"), 7, "{name}");
        }
        // Phoenix crossbow rev 547084: +6, no speed given.
        assert_eq!(param(engine, "phoenix_crossbow", "rangeattack"), 6);
        for (name, strength) in BOLTS {
            let o = engine.cache.objs.get_by_debugname(name).unwrap();
            assert_eq!(o.category, Some(bolts), "{name} category");
            assert_eq!(o.wearpos, Some(WearPos::Quiver), "{name} slot");
            assert_eq!(param(engine, name, "rangebonus"), *strength, "{name}");
            assert_eq!(param(engine, name, "proj_launch"), launch, "{name}");
            assert_eq!(param(engine, name, "proj_travel"), travel, "{name}");
        }
    });
}

/// A rune crossbow fires runite bolts at a cow every 6 ticks: each shot
/// takes a bolt from the quiver and shows the bolt's launch graphic, and
/// the cow is hit.
#[test]
fn a_rune_crossbow_fires_runite_bolts_every_six_ticks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = arm(
            engine,
            "xbows_crossbow_runite",
            "xbows_crossbow_bolts_runite",
        );
        let nid = cow_in_range(engine, &client);
        let launch = param(engine, "xbows_crossbow_bolts_runite", "proj_launch");
        let (shots, launches) = shoot(engine, &mut client, nid, 30);
        assert!(shots.len() >= 3, "the player shoots: {shots:?}");
        let gaps: Vec<i32> = shots.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().all(|g| *g == 6), "6 ticks apart: {shots:?}");
        assert!(
            launches
                .iter()
                .any(|l| l.starts_with(&format!("{launch},"))),
            "the bolt's launch graphic {launch} is shown: {launches:?}"
        );
        // Shots after the window may still be in the air; each one fired
        // has left the quiver.
        let left = worn_count(engine, &client, QUIVER);
        assert!(
            left <= 100 - shots.len() as i32,
            "{left} bolts left after {shots:?}"
        );
        let hp = engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize];
        assert!(hp < 30000, "the cow is hit");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

/// 289's own crossbow and bronze bolts fire without a script error. Their
/// launch graphic, 289's crossbowbolt_launch, had no name in this cache, so
/// it packed as -1 and `spotanim_pl` failed before the bolt flew.
#[test]
fn a_crossbow_fires_bronze_bolts_without_errors() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = arm(engine, "crossbow", "bolt");
        let nid = cow_in_range(engine, &client);
        let (shots, launches) = shoot(engine, &mut client, nid, 14);
        assert!(engine.script_errors.take().is_empty(), "no script errors");
        assert!(!shots.is_empty(), "the player shoots: {shots:?}");
        assert!(worn_count(engine, &client, QUIVER) < 100, "a bolt is used");
        let launch = spotanim(engine, "crossbowbolt_launch");
        assert!(
            launches
                .iter()
                .any(|l| l.starts_with(&format!("{launch},"))),
            "the launch graphic {launch} is shown: {launches:?}"
        );
    });
}

/// A bronze crossbow (tier 1) refuses runite bolts (tier 61): no shot, the
/// bolts stay in the quiver.
#[test]
fn a_bronze_crossbow_refuses_runite_bolts() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = arm(
            engine,
            "xbows_crossbow_bronze",
            "xbows_crossbow_bolts_runite",
        );
        let nid = cow_in_range(engine, &client);
        set_recording(true);
        forget_calls();
        client.op_npc(2, nid);
        for _ in 0..8 {
            engine.tick();
            client.packets();
        }
        let mes = calls_for("mes");
        set_recording(false);
        assert!(
            mes.iter().any(|m| m.contains("isn't powerful enough")),
            "refused: {mes:?}"
        );
        assert_eq!(worn_count(engine, &client, QUIVER), 100, "no bolt is used");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

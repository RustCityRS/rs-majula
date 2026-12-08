//! 289's weapon stats that 2011 had otherwise.
//!
//! 647's port copied 289's combat params. Where a weapon's 2011 wiki page
//! (Infobox Bonuses, the revision before 2011-05-23, cited on each obj in
//! `_unpack/all.obj`) and 742's cache (params 0-11, 641 and 14) both give
//! another value, that value is now the weapon's: spears attack every 5 ticks
//! (289: 6), the ogre bow every 8 (289: 7), black claws stab +10 (289: +19).
//! The wiki's "Attack speed" page (rev 520055, 2011-05-21) gives the delay
//! between attacks as 10 - aspeed ticks, and lists spears at 5.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::ParamValue;
use rs_pack::types::NpcStat;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COW: u16 = 12362;
const RIGHTHAND: u16 = 3;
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

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

/// Logs a player in with every stat at 99 and wields `name` from backpack
/// slot 0, as the client does (`IF_BUTTON2`).
fn wield(engine: &mut Engine, name: &str) -> HarnessClient {
    let weapon = obj(engine, name);
    engine.harness_reset();
    let _ = engine.script_errors.take();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in 0..player.stats.base_levels.len() {
        player.stats.base_levels[stat] = 99;
        player.stats.levels[stat] = 99;
    }
    player
        .invs
        .get_mut(&inv)
        .expect("backpack")
        .set(0, weapon, 1);
    client.if_button(2, BACKPACK, 0, weapon);
    engine.cycle();
    assert!(
        engine
            .harness_player(client.pid)
            .and_then(|p| p.invs.get(&worn))
            .is_some_and(|w| w.has_at(RIGHTHAND, weapon)),
        "{name} is wielded"
    );
    client
}

const EXPECTED: &[(&str, &[(&str, i32)])] = &[
    // Rune spear rev 551271: aspeed 5; its poisoned forms too.
    ("rune_spear", &[("attackrate", 5)]),
    ("rune_spear_p", &[("attackrate", 5)]),
    ("tbwt_rune_spear_kp", &[("attackrate", 5)]),
    // Bronze spear rev 523631: stab +5, which 289's (p) lacked.
    ("bronze_spear_p", &[("stabattack", 5), ("attackrate", 5)]),
    // Ogre bow rev 545831: aspeed 2.
    ("ogre_bow", &[("attackrate", 8)]),
    // Black claws rev 521813: stab +10.
    ("black_claws", &[("stabattack", 10)]),
    // Adamant warhammer rev 517936: crush +33.
    ("adamnt_warhammer", &[("crushattack", 33)]),
    // Steel halberd rev 555458: slash and crush defence +2, +3.
    ("steel_halberd", &[("slashdefence", 2), ("crushdefence", 3)]),
];

#[test]
fn the_weapons_carry_their_2011_stats() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, params) in EXPECTED {
            for (p, want) in *params {
                assert_eq!(param(engine, name, p), *want, "{name} {p}");
            }
        }
    });
}

/// A rune spear swings every 5 ticks, not 289's 6: the player attacks a
/// field cow and the ticks between its attack anims are counted.
#[test]
fn the_rune_spear_swings_every_five_ticks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = wield(engine, "rune_spear");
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
        engine.harness_telejump(client.pid, x - 2, 0, z);
        for _ in 0..10 {
            engine.cycle();
        }
        // Alive for the whole fight.
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 30000;
        // The swing is `anim(%com_attackanim)`; a recorded call names its seq
        // by id or debugname. The player's block, when the cow hits back, is
        // another seq.
        let attack = varp(engine, &client, COM_ATTACKANIM);
        let attack_name = engine
            .cache
            .seqs
            .get_by_id(TypeId::new(attack as u16))
            .map(|s| s.debugname.to_string())
            .unwrap_or_default();
        let is_swing = |s: &String| {
            s.split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|part| part == attack.to_string() || part == attack_name)
        };
        set_recording(true);
        forget_calls();
        client.op_npc(2, nid);
        let mut swings = Vec::new();
        for tick in 0..30 {
            engine.cycle();
            client.packets();
            if calls_for("anim").iter().any(is_swing) {
                swings.push(tick);
            }
            forget_calls();
        }
        set_recording(false);
        assert!(swings.len() >= 3, "the player swings: {swings:?}");
        let gaps: Vec<i32> = swings.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().all(|g| *g == 5), "5 ticks apart: {swings:?}");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

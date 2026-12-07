//! 2011's melee weapons fight with their 2011 bonuses and speeds.
//!
//! 647's first port copied 289's combat params, so every melee weapon 289
//! lacked (the abyssal whip, the godswords, the Barrows weapons, ...) hit as a
//! fist: no attack or strength bonus, and the default 4-tick swing. Their
//! bonuses now come from each weapon's 2011 wiki page (Infobox Bonuses, the
//! revision before 2011-05-23, cited on each obj in `_unpack/all.obj`), and
//! their speed from its `aspeed`: the wiki's "Attack speed" page (rev 520055,
//! 2011-05-21) gives the delay between attacks as 10 - aspeed ticks.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::ParamValue;
use rs_pack::types::NpcStat;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COW: u16 = 12362;
const RIGHTHAND: u16 = 3;
const COM_SLASHATTACK: u16 = 46;
const COM_ATTACKANIM: u16 = 54;
const COM_MAXHIT: u16 = 57;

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

/// A few of the batch's weapons, each as its 2011 wiki page gives it:
/// (obj, [(param, value)]).
const EXPECTED: &[(&str, &[(&str, i32)])] = &[
    // Abyssal whip rev 517432: slash +82, str +82, aspeed 6.
    (
        "abyssal_whip",
        &[
            ("slashattack", 82),
            ("strengthbonus", 82),
            ("attackrate", 4),
        ],
    ),
    // Bandos godsword rev 520630: slash +132, crush +80, str +132, prayer +8, aspeed 4.
    (
        "godwars_bandos_completed_godsword",
        &[
            ("slashattack", 132),
            ("crushattack", 80),
            ("strengthbonus", 132),
            ("prayerbonus", 8),
            ("attackrate", 6),
        ],
    ),
    // Granite maul rev 535204: crush +81, str +79, aspeed 3.
    (
        "granite_maul",
        &[
            ("crushattack", 81),
            ("strengthbonus", 79),
            ("attackrate", 7),
        ],
    ),
    // Dharok's greataxe rev 528385 (the "100" obj is the same axe, used).
    (
        "barrows_dharok_weapon_100",
        &[
            ("stabattack", -4),
            ("slashattack", 103),
            ("crushattack", 95),
            ("magicattack", -4),
            ("rangedefence", -1),
            ("strengthbonus", 105),
            ("attackrate", 7),
        ],
    ),
    // White halberd rev 561266, aspeed 3; a halberd reaches two squares
    // (wiki "Halberd" rev 536378).
    (
        "white_halberd",
        &[
            ("stabattack", 19),
            ("slashattack", 25),
            ("strengthbonus", 20),
            ("attackrate", 7),
            ("attackrange", 2),
        ],
    ),
];

#[test]
fn the_2011_melee_weapons_carry_their_wiki_bonuses() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, params) in EXPECTED {
            for (p, want) in *params {
                assert_eq!(param(engine, name, p), *want, "{name} {p}");
            }
        }
    });
}

/// The whip's +82 slash and strength reach the fight: at Attack and Strength
/// 99 on Flick (accurate: +3 Attack), the slash roll is (99 + 8 + 3) *
/// (82 + 64) and the max hit 5 + S / 64 life points with S = (99 + 8) *
/// (82 + 64), as `~player_combat_stat` sums them. A fist's bonuses are 0.
#[test]
fn the_abyssal_whip_hits_with_its_bonuses() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = wield(engine, "abyssal_whip");
        client.if_button(1, com("combat_side:button1"), 0xFFFF, TypeId::NULL);
        engine.cycle();
        assert_eq!(varp(engine, &client, COM_SLASHATTACK), 110 * 146);
        assert_eq!(varp(engine, &client, COM_MAXHIT), (107 * 146 + 320) / 64);
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

/// A granite maul swings every 7 ticks (aspeed 3), not a fist's 4: the
/// player attacks a field cow and the ticks between its attack anims are
/// counted.
#[test]
fn the_granite_maul_swings_every_seven_ticks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = wield(engine, "granite_maul");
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
        assert!(gaps.iter().all(|g| *g == 7), "7 ticks apart: {swings:?}");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

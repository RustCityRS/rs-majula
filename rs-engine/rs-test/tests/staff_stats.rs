//! 2011's staves fight with their 2011 bonuses and speeds.
//!
//! 647's first port copied 289's combat params, so every staff 289 lacked
//! (the Ancient staff, Ahrim's staff, Toktz-mej-tal, the Slayer's staff, ...)
//! hit as a fist: no attack, magic or strength bonus, and the default 4-tick
//! swing. Their bonuses now come from each staff's 2011 wiki page (Infobox
//! Bonuses, the revision before 2011-05-23, cited on each obj in
//! `_unpack/all.obj`), and their speed from its `aspeed`: the wiki's "Attack
//! speed" page (rev 520055, 2011-05-21) gives the delay between attacks as
//! 10 - aspeed ticks. Where that page names the staff and its own page
//! disagrees, 742's cache breaks the tie (the Slayer's staff: 4 ticks).
//! At 742 each staff takes its cache's values; these cases match at both.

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
    // Ancient staff rev 518909.
    (
        "staff_of_zaros",
        &[
            ("crushattack", 40),
            ("magicattack", 15),
            ("strengthbonus", 50),
            ("prayerbonus", -1),
            ("attackrate", 4),
        ],
    ),
    // Ahrim's staff rev 518315: aspeed 4, a 6-tick attack.
    (
        "barrows_ahrim_weapon",
        &[
            ("crushattack", 65),
            ("magicattack", 15),
            ("strengthbonus", 68),
            ("attackrate", 6),
        ],
    ),
    // Toktz-mej-tal rev 558528.
    (
        "tzhaar_staff",
        &[
            ("crushattack", 55),
            ("magicattack", 15),
            ("strengthbonus", 55),
            ("prayerbonus", 5),
            ("attackrate", 6),
        ],
    ),
    // Slayer's staff rev 553965; 4 ticks from the Attack speed page.
    (
        "slayer_staff",
        &[
            ("crushattack", 25),
            ("magicattack", 12),
            ("strengthbonus", 35),
            ("attackrate", 4),
        ],
    ),
];

#[test]
fn the_staves_carry_their_2011_stats() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, params) in EXPECTED {
            for (p, want) in *params {
                assert_eq!(param(engine, name, p), *want, "{name} {p}");
            }
        }
    });
}

/// Ahrim's staff swings every 6 ticks, not the default 4: the player attacks
/// a field cow and the ticks between its attack anims are counted.
#[test]
fn ahrims_staff_swings_every_six_ticks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = wield(engine, "barrows_ahrim_weapon");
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
        assert!(gaps.iter().all(|g| *g == 6), "6 ticks apart: {swings:?}");
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

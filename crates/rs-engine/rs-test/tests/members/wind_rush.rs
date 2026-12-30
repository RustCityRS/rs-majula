//! Wind Rush (spellbook button magic:sb49, enum_729 key 71), the level 1
//! spell of 2011 and the one The Blood Pact has the player autocast: 2 air
//! runes and 2.7 experience (wiki "Wind Rush", revid 561562). Its graphics
//! are cache 786 spotanims 457, 2835 and 2836 and seq 14222.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_protocol::network::game::zone_prot::ZoneProt;
use rs_test::names::com;
use rs_test::{runner, server};
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COW: u16 = 12362;
const MAGIC: usize = 6;
const HITPOINTS: usize = 3;
const AIRRUNE: u16 = 556;
const COM_MAGICATTACK: u16 = 50;
const LASTCASTSPELL: u16 = 108;
/// enum_729's key for Wind Rush (71), with `autocast_set`: `71 << 1 | 1`.
const WIND_RUSH_AUTOCAST: i32 = 143;
/// 2.7 experience, in tenths.
const WIND_RUSH_XP: i32 = 27;
const CAST_ANIM: u16 = 14222;
const CAST_SPOTANIM: u16 = 457;
const PROJECTILE: u16 = 2835;
const IMPACT: u16 = 2836;
/// Cache 786's splash.
const SPLASH: u16 = 85;
/// Level 11 of the Wilderness, as wilderness_pvp.rs uses.
const WILDERNESS: (u16, u16) = (3090, 3600);

/// What the casts of a number of ticks did.
#[derive(Default, Debug)]
struct Calls {
    anim: Vec<String>,
    spotanim_pl: Vec<String>,
    spotanim_npc: Vec<String>,
    npc_hit_by: Vec<String>,
    packets: Vec<(u16, Vec<u8>)>,
}

fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Calls {
    set_recording(true);
    let mut calls = Calls::default();
    for tick in 0..ticks {
        engine.tick();
        calls.packets.extend(client.packets());
        if tick % 4 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        calls.anim.extend(calls_for("anim"));
        calls.spotanim_pl.extend(calls_for("spotanim_pl"));
        calls.spotanim_npc.extend(calls_for("spotanim_npc"));
        calls.npc_hit_by.extend(calls_for("npc_hit_by"));
        forget_calls();
    }
    set_recording(false);
    calls
}

fn starts(calls: &[String], id: u16) -> bool {
    calls.iter().any(|c| c.starts_with(&format!("{id},")))
}

/// Whether `packets` carry a projectile of `spotanim` (see combat_spells.rs).
fn sends_projectile(packets: &[(u16, Vec<u8>)], spotanim: u16) -> bool {
    let id = spotanim.to_be_bytes();
    packets.iter().any(|(op, body)| {
        if *op == ServerProt::UpdateZonePartialEnclosed as u16 {
            (0..body.len()).any(|i| {
                body[i] == ZoneProt::MapProjAnim as u8
                    && body.len() >= i + 1 + 16
                    && body[i + 6..i + 8] == id
            })
        } else {
            *op == ServerProt::MapProjAnim as u16 && body.len() >= 16 && body[5..7] == id
        }
    })
}

fn varp(engine: &Engine, pid: Pid, id: u16) -> i32 {
    engine.harness_player(pid).unwrap().vars.get(id).as_int()
}

fn xp(engine: &Engine, pid: Pid) -> i32 {
    engine.harness_player(pid).unwrap().stats.xp[MAGIC]
}

fn runes(engine: &Engine, pid: Pid) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let backpack = engine.harness_player(pid).unwrap().invs.get(&inv).unwrap();
    (0..backpack.capacity as u16)
        .filter_map(|s| backpack.get(s))
        .filter(|i| i.obj == TypeId::new(AIRRUNE))
        .map(|i| i.num)
        .sum()
}

fn give_runes(engine: &mut Engine, pid: Pid, count: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(pid).unwrap();
    player
        .invs
        .get_mut(&inv)
        .expect("backpack")
        .set(0, TypeId::new(AIRRUNE), count);
}

/// A new level 1 player with `air` air runes, standing two tiles west of a
/// field cow, after the eight ticks 289's single-combat check counts a new
/// player as fighting.
fn caster_by_a_cow(engine: &mut Engine, name: &str, air: u32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let c = n.npc.pathing.coord;
            n.npc.uid.id() == TypeId::new(COW)
                && (3256..3265).contains(&c.x())
                && (3256..3297).contains(&c.z())
        })
        .map(|n| n.npc.uid.nid())
        .expect("a cow in the Lumbridge field");
    if air > 0 {
        give_runes(engine, client.pid, air);
    }
    for _ in 0..10 {
        engine.tick();
    }
    let npc = &mut engine.get_npc_mut(nid).unwrap().npc;
    npc.stats.levels = npc.stats.base_levels;
    npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
    let c = npc.pathing.coord;
    engine.harness_telejump(client.pid, c.x() - 2, 0, c.z());
    engine.tick();
    client.packets();
    forget_calls();
    (client, nid)
}

fn cast(client: &mut HarnessClient, nid: Nid) {
    client.op_npc_t(nid, com("magic:sb49"), u16::MAX, TypeId::NULL);
}

fn autocast_click(engine: &mut Engine, client: &mut HarnessClient) {
    client.if_button(1, com("magic:sb49"), u16::MAX, TypeId::NULL);
    engine.tick();
}

#[test]
fn a_level_1_player_casts_wind_rush() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster_by_a_cow(engine, "rushcaster", 10);
        let level = engine.harness_player(client.pid).unwrap().stats.levels[MAGIC];
        assert_eq!(level, 1, "a new player");
        // An attack roll of nothing: the cast splashes, so the experience is
        // the spell's alone.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(COM_MAGICATTACK, VarValue::Int(-64));
        let before = xp(engine, client.pid);
        cast(&mut client, nid);
        let calls = run(engine, &mut client, 4);
        assert_eq!(runes(engine, client.pid), 8, "2 air runes");
        assert_eq!(xp(engine, client.pid) - before, WIND_RUSH_XP);
        assert!(
            calls.anim.contains(&CAST_ANIM.to_string()),
            "anim: {:?}",
            calls.anim
        );
        assert!(
            starts(&calls.spotanim_pl, CAST_SPOTANIM),
            "cast graphic: {:?}",
            calls.spotanim_pl
        );
        assert!(
            sends_projectile(&calls.packets, PROJECTILE),
            "projectile {PROJECTILE}"
        );
        assert!(
            starts(&calls.spotanim_npc, SPLASH),
            "splash: {:?}",
            calls.spotanim_npc
        );
    });
}

#[test]
fn wind_rush_hits_its_target() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster_by_a_cow(engine, "rushhitter", 10);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(COM_MAGICATTACK, VarValue::Int(100_000_000));
        cast(&mut client, nid);
        let calls = run(engine, &mut client, 8);
        assert!(
            starts(&calls.spotanim_npc, IMPACT),
            "impact: {:?}",
            calls.spotanim_npc
        );
        assert!(!starts(&calls.spotanim_npc, SPLASH), "no splash");
        assert!(!calls.npc_hit_by.is_empty(), "the cow takes the hit");
    });
}

#[test]
fn a_staff_of_air_supplies_wind_rushs_runes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster_by_a_cow(engine, "rushstaff", 10);
        let staff = engine
            .cache
            .objs
            .get_by_debugname("staff_of_air")
            .expect("staff_of_air")
            .id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&worn)
            .expect("worn")
            .set(3, staff, 1);
        let before = xp(engine, client.pid);
        cast(&mut client, nid);
        run(engine, &mut client, 4);
        assert!(xp(engine, client.pid) - before >= WIND_RUSH_XP, "cast");
        assert_eq!(runes(engine, client.pid), 10, "no runes used");
    });
}

#[test]
fn wind_rush_autocasts_until_clicked_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster_by_a_cow(engine, "rushauto", 100);
        autocast_click(engine, &mut client);
        assert_eq!(varp(engine, client.pid, LASTCASTSPELL), WIND_RUSH_AUTOCAST);
        client.op_npc(2, nid);
        let calls = run(engine, &mut client, 20);
        let used = 100 - runes(engine, client.pid);
        assert!(used >= 6, "the player goes on casting: {used} runes used");
        assert!(sends_projectile(&calls.packets, PROJECTILE));
        autocast_click(engine, &mut client);
        assert_eq!(varp(engine, client.pid, LASTCASTSPELL), 0, "cleared");
    });
}

#[test]
fn wind_rush_without_runes_is_refused() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster_by_a_cow(engine, "rushnorunes", 0);
        let before = xp(engine, client.pid);
        cast(&mut client, nid);
        let calls = run(engine, &mut client, 4);
        let said = server::messages(&calls.packets);
        assert!(
            said.iter()
                .any(|m| m.2 == "You do not have enough Air Runes to cast this spell."),
            "{said:?}"
        );
        assert_eq!(xp(engine, client.pid), before);
        assert!(!sends_projectile(&calls.packets, PROJECTILE));
    });
}

#[test]
fn wind_rush_is_cast_on_a_player_in_the_wilderness() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let (x, z) = WILDERNESS;
        let (x, z) = (0..6u16)
            .flat_map(|dx| (0..6u16).map(move |dz| (x + dx, z + dz)))
            .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
            .expect("a walkable tile");
        let mut attacker = engine.harness_login_returning("rush_pker").expect("login");
        let target = engine
            .harness_login_returning("rush_victim")
            .expect("login");
        for pid in [attacker.pid, target.pid] {
            engine.harness_telejump(pid, x, 0, z);
            let player = engine.harness_player_mut(pid).unwrap();
            player.stats.base_levels[HITPOINTS] = 50;
            player.stats.levels[HITPOINTS] = 50;
        }
        give_runes(engine, attacker.pid, 10);
        for _ in 0..10 {
            engine.tick();
        }
        attacker.packets();
        forget_calls();
        let before = xp(engine, attacker.pid);
        attacker.op_player_t(target.pid, com("magic:sb49"), u16::MAX, TypeId::NULL);
        let calls = run(engine, &mut attacker, 6);
        assert_eq!(runes(engine, attacker.pid), 8, "2 air runes");
        assert!(xp(engine, attacker.pid) - before >= WIND_RUSH_XP);
        assert!(
            calls.anim.contains(&CAST_ANIM.to_string()),
            "anim: {:?}",
            calls.anim
        );
        assert!(sends_projectile(&calls.packets, PROJECTILE));
    });
}

/// The Blood Pact's Task 3529, "Prepare to Cast": picking Wind Rush to
/// autocast completes it (mnW-_66CABo, 2011-05-20, @252).
#[test]
fn autocasting_wind_rush_completes_the_blood_pacts_task() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, _) = caster_by_a_cow(engine, "rushtasker", 10);
        let quest = engine
            .cache
            .varps
            .get_by_debugname("lumbcat_base")
            .expect("lumbcat_base")
            .id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(quest.g2(), VarValue::Int(10));
        let task = engine
            .cache
            .varpbits
            .get_by_debugname("task_tut4_prepare_wind_rush")
            .expect("task_tut4_prepare_wind_rush");
        let done =
            |engine: &Engine, pid: Pid| varp(engine, pid, task.basevar) >> task.start_bit & 1;
        assert_eq!(done(engine, client.pid), 0);
        autocast_click(engine, &mut client);
        assert_eq!(done(engine, client.pid), 1);
    });
}

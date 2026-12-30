//! Slayer level requirements and protective gear: an under-level player does no
//! damage to a Slayer monster, and one without its protective item pays for it
//! (May 2011 wiki: Slayer monsters, Banshee, Earmuffs, Dust devil, Face mask).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;

const ATTACK: usize = 0;
const HITPOINTS: usize = 3;
const PRAYER: usize = 5;
const SLAYER: usize = 18;
const SUMMONING: usize = 23;
const NPC_DEFENCE: usize = 1;
const NPC_HITPOINTS: usize = 3;
const LIFE: u16 = 1240;

fn set_level(engine: &mut Engine, pid: Pid, skill: usize, level: u16) {
    let player = engine.harness_player_mut(pid).unwrap();
    player.stats.levels[skill] = level;
    player.stats.base_levels[skill] = level;
    player.stats.xp[skill] = xp_for(level);
}

/// The experience of `level`, stored at 10x: without it the first xp gained
/// recomputes the level back to 1.
fn xp_for(level: u16) -> i32 {
    let points: f64 = (1..level)
        .map(|l| (f64::from(l) + 300.0 * 2f64.powf(f64::from(l) / 7.0)).floor())
        .sum();
    (points / 4.0).floor() as i32 * 10
}

fn level(engine: &Engine, pid: Pid, skill: usize) -> u16 {
    engine.harness_player(pid).unwrap().stats.levels[skill]
}

fn life_points(engine: &Engine, pid: Pid) -> i32 {
    (engine.harness_player(pid).unwrap().vars.get(LIFE).as_int() >> 1) & 0x7FFF
}

fn wear(engine: &mut Engine, pid: Pid, slot: u16, name: &str) {
    let obj: TypeId = engine.cache.objs.get_by_debugname(name).expect(name).id;
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let player = engine.harness_player_mut(pid).unwrap();
    player.invs.get_mut(&worn).unwrap().set(slot, obj, 1);
}

fn npc_hp(engine: &Engine, nid: Nid) -> u16 {
    engine.get_npc(nid).expect("npc alive").npc.stats.levels[NPC_HITPOINTS]
}

/// A strong player with `slayer` levels, full life points, beside a spawned `npc`.
fn hunter(engine: &mut Engine, name: &str, npc: &str, slayer: u16) -> (HarnessClient, Nid) {
    let want = engine.cache.npcs.get_by_debugname(npc).expect(npc).id;
    let (nid, x, y, z, wx, wz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .find_map(|n| {
            let c = n.npc.pathing.coord;
            world::beside(c.y(), c.x(), c.z())
                .map(|(wx, wz)| (n.npc.uid.nid(), c.x(), c.y(), c.z(), wx, wz))
        })
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    world::calm(engine, x, z, 20);
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let pid = client.pid;
    for skill in 0..5 {
        set_level(engine, pid, skill, 99);
    }
    set_level(engine, pid, PRAYER, 99);
    set_level(engine, pid, SLAYER, slayer);
    heal(engine, pid);
    engine.harness_telejump(pid, wx, y, wz);
    // A reset world's clock starts near 0, so `%lastcombat` of 0 reads as
    // "under attack" for the first eight ticks (see combat_fight.rs).
    for _ in 0..10 {
        engine.tick();
        client.packets();
    }
    let target = engine.get_npc_mut(nid).unwrap();
    target.npc.stats.levels[NPC_HITPOINTS] = 250;
    target.npc.stats.base_levels[NPC_HITPOINTS] = 250;
    (client, nid)
}

fn heal(engine: &mut Engine, pid: Pid) {
    let player = engine.harness_player_mut(pid).unwrap();
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

/// `engine.script_errors` is only filled with a database: count instead.
fn script_errors() -> u64 {
    counters::get(&COUNTERS.script_errors)
}

fn fight(engine: &mut Engine, client: &mut HarnessClient, nid: Nid, ticks: u32) {
    client.op_npc(2, nid);
    for _ in 0..ticks {
        engine.tick();
        client.packets();
    }
}

#[test]
fn a_banshee_takes_no_damage_below_15_slayer() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerlow", "slayer_banshee_1", 14);
        wear(engine, client.pid, 0, "slayer_earmuffs");
        let full = npc_hp(engine, nid);
        client.op_npc(2, nid);
        let mut said = Vec::new();
        for _ in 0..40 {
            engine.tick();
            said.extend(HarnessClient::game_messages(&client.packets()));
        }
        assert_eq!(npc_hp(engine, nid), full, "14 Slayer does no damage");
        assert!(
            said.iter()
                .any(|(_, m)| m == "You need a higher Slayer level to know how to wound this monster."),
            "told why: {said:?}"
        );

        set_level(engine, client.pid, SLAYER, 15);
        fight(engine, &mut client, nid, 60);
        assert!(npc_hp(engine, nid) < full, "15 Slayer fights it");
        assert_eq!(level(engine, client.pid, ATTACK), 99, "earmuffs protect");
    });
}

#[test]
fn a_banshee_drains_a_player_without_earmuffs() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerbare", "slayer_banshee_1", 15);
        set_level(engine, client.pid, SUMMONING, 99);
        let errors_before = script_errors();
        let mut lost = 0;
        for tick in 0..90 {
            if tick % 30 == 0 {
                client.op_npc(2, nid);
            }
            let before = life_points(engine, client.pid);
            engine.tick();
            client.packets();
            lost = before - life_points(engine, client.pid);
            if lost > 0 {
                break;
            }
        }
        assert_eq!(script_errors(), errors_before, "a script error");
        assert_eq!(
            lost,
            99,
            "a tenth of 990 Constitution; LP {} Attack {} npc hp {}",
            life_points(engine, client.pid),
            level(engine, client.pid, ATTACK),
            npc_hp(engine, nid)
        );
        assert!(level(engine, client.pid, ATTACK) < 99, "Attack is drained");
        assert!(
            level(engine, client.pid, SUMMONING) < 99,
            "Summoning is drained"
        );
        assert_eq!(level(engine, client.pid, HITPOINTS), 99);
    });
}

#[test]
fn a_dust_devil_shrugs_off_a_player_without_a_face_mask() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerdust", "dust_devil", 65);
        let full = npc_hp(engine, nid);
        let errors_before = script_errors();
        fight(engine, &mut client, nid, 20);
        assert_eq!(npc_hp(engine, nid), full, "no damage without the mask");
        assert!(level(engine, client.pid, PRAYER) < 99, "Prayer is drained");

        assert_eq!(script_errors(), errors_before, "a script error");
        wear(engine, client.pid, 0, "slayer_facemask");
        // Levels set from here do not refresh the drained combat bonuses, so
        // the devil's defence goes and the player keeps swinging.
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NPC_DEFENCE] = 0;
        for tick in 0..300 {
            if tick % 30 == 0 {
                for skill in 0..5 {
                    set_level(engine, client.pid, skill, 99);
                }
                client.op_npc(2, nid);
            }
            heal(engine, client.pid);
            engine.tick();
            client.packets();
            if npc_hp(engine, nid) < full {
                break;
            }
        }
        assert_eq!(script_errors(), errors_before, "a script error");
        assert!(npc_hp(engine, nid) < full, "the mask lets hits land");
    });
}

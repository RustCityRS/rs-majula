//! What Slayer monsters do besides hit (skill_slayer/scripts/slayer_monsters.rs2
//! and slayer_protection.rs2): the attacks that reach from a distance, the
//! abyssal demon's teleports and the nechryael's death spawns.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_pack::types::NpcMode;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use rs_test::runner;
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;

const ATTACK: usize = 0;
const PRAYER: usize = 5;
const SLAYER: usize = 18;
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


fn coord(engine: &Engine, pid: Pid) -> (u16, u16) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn npc_at(engine: &Engine, nid: Nid) -> (u16, u16) {
    let c = engine.get_npc(nid).expect("npc alive").npc.pathing.coord;
    (c.x(), c.z())
}

/// Tiles between the player and the nearest tile of the npc.
fn distance(engine: &Engine, pid: Pid, nid: Nid) -> u16 {
    let size = u16::from(engine.get_npc(nid).unwrap().npc.pathing.size);
    let ((px, pz), (x, z)) = (coord(engine, pid), npc_at(engine, nid));
    let dx = px.abs_diff(px.clamp(x, x + size - 1));
    let dz = pz.abs_diff(pz.clamp(z, z + size - 1));
    dx.max(dz)
}

/// Stands the player three or four tiles from the npc, with nothing between.
fn stand_off(engine: &mut Engine, pid: Pid, nid: Nid) {
    let npc = &engine.get_npc(nid).expect("npc alive").npc;
    let (c, size) = (npc.pathing.coord, i16::from(npc.pathing.size));
    let level = c.y();
    let spot = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .flat_map(|d| [4u16, 3].map(|far| (d, far)))
        .find_map(|((dx, dz), far)| {
            let mut x = c.x().wrapping_add_signed(if dx > 0 { size - 1 } else { 0 });
            let mut z = c.z().wrapping_add_signed(if dz > 0 { size - 1 } else { 0 });
            for _ in 0..far {
                if !rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal) {
                    return None;
                }
                x = x.wrapping_add_signed(i16::from(dx));
                z = z.wrapping_add_signed(i16::from(dz));
            }
            Some((x, z))
        })
        .expect("an open line from the npc");
    engine.harness_telejump(pid, spot.0, level, spot.1);
}

/// Provokes the npc, stands off, and returns what its first hit from there took.
fn hit_from_afar(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    wait: u32,
) -> Option<i32> {
    world::hold(engine, nid);
    let pid = client.pid;
    for round in 0..20 {
        heal(engine, pid);
        client.op_npc(2, nid);
        for _ in 0..3 {
            engine.tick();
            client.packets();
            heal(engine, pid);
        }
        stand_off(engine, pid, nid);
        let stood = npc_at(engine, nid);
        for _ in 0..wait {
            let before = life_points(engine, pid);
            engine.tick();
            client.packets();
            let lost = before - life_points(engine, pid);
            if lost > 0 && distance(engine, pid, nid) > 1 && npc_at(engine, nid) == stood {
                return Some(lost);
            }
        }
        if round % 5 == 4 {
            client.send(ClientProt::NoTimeout, &[]);
        }
    }
    None
}

fn reaches(name: &'static str, npc: &'static str, slayer: u16, most: i32) {
    runner::on_loaded_engine(move |engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, name, npc, slayer);
        let errors_before = script_errors();
        let lost = hit_from_afar(engine, &mut client, nid, 12);
        assert_eq!(script_errors(), errors_before, "a script error");
        let lost = lost.unwrap_or_else(|| panic!("{npc} hits from a distance"));
        assert!(lost <= most, "{npc} took {lost}, at most {most}");
    });
}

#[test]
fn a_banshee_wails_from_a_distance_at_bare_ears() {
    reaches("slayerwail", "slayer_banshee_1", 15, 99);
}

#[test]
fn a_cockatrice_gazes_from_a_distance_without_a_mirror_shield() {
    reaches("slayercock", "slayer_cockatrice", 25, 110);
}

#[test]
fn a_basilisk_gazes_from_a_distance_without_a_mirror_shield() {
    reaches("slayerbasi", "basilisk", 40, 110);
}

#[test]
fn an_infernal_mage_casts_from_a_distance() {
    reaches("slayermage", "slayer_infernal_mage_1", 45, 89);
}

#[test]
fn an_aberrant_spectre_throws_from_a_distance_at_a_nose_peg() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerpeg", "slayer_abberant_spectre_1", 60);
        wear(engine, client.pid, 0, "slayer_nosepeg");
        let errors_before = script_errors();
        let lost = hit_from_afar(engine, &mut client, nid, 12);
        assert_eq!(script_errors(), errors_before, "a script error");
        let lost = lost.expect("the spectre hits from a distance");
        assert!(lost <= 119, "at most 119, took {lost}");
        assert_eq!(level(engine, client.pid, ATTACK), 99, "the peg protects");
    });
}

#[test]
fn an_aberrant_spectre_overwhelms_a_bare_nose() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerstink", "slayer_abberant_spectre_1", 60);
        let errors_before = script_errors();
        let lost = hit_from_afar(engine, &mut client, nid, 12);
        assert_eq!(script_errors(), errors_before, "a script error");
        assert_eq!(lost, Some(160), "160 every hit, from a distance");
        assert!(level(engine, client.pid, ATTACK) < 99, "Attack is drained");
        assert!(level(engine, client.pid, PRAYER) < 99, "Prayer is drained");
    });
}

#[test]
fn an_abyssal_demon_moves_itself_and_its_target() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerabyss", "slayer_abyssal", 85);
        let pid = client.pid;
        let errors_before = script_errors();
        let (mut demon_moved, mut player_moved) = (false, false);
        client.op_npc(2, nid);
        for tick in 0..1500 {
            world::hold(engine, nid);
            heal(engine, pid);
            engine
                .get_npc_mut(nid)
                .expect("the demon")
                .npc
                .stats
                .levels[NPC_HITPOINTS] = 250;
            // Standing still beside it: only a teleport moves either of them.
            let (player, demon) = (coord(engine, pid), npc_at(engine, nid));
            let beside = player.0.abs_diff(demon.0) + player.1.abs_diff(demon.1) == 1;
            engine.tick();
            client.packets();
            if beside {
                let player_now = coord(engine, pid);
                let demon_now = npc_at(engine, nid);
                player_moved |= player_now != player && demon_now == demon;
                demon_moved |= demon_now != demon && player_now == player;
            }
            if demon_moved && player_moved {
                break;
            }
            if tick % 10 == 9 {
                client.op_npc(2, nid);
            }
            if tick % 40 == 39 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert_eq!(script_errors(), errors_before, "a script error");
        assert!(demon_moved, "the demon teleports");
        assert!(player_moved, "the demon teleports its target");
    });
}

fn death_spawns(engine: &Engine, at: (u16, u16)) -> usize {
    let spawn = engine
        .cache
        .npcs
        .get_by_debugname("slayer_nechryael_spawn")
        .expect("the spawn")
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == spawn)
        .filter(|n| {
            let c = n.npc.pathing.coord;
            c.x().abs_diff(at.0) <= 20 && c.z().abs_diff(at.1) <= 20
        })
        .count()
}

#[test]
fn a_nechryael_summons_up_to_two_death_spawns() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayernech", "slayer_nechryael", 80);
        let pid = client.pid;
        let errors_before = script_errors();
        let at = npc_at(engine, nid);
        assert_eq!(death_spawns(engine, at), 0);
        let mut most = 0;
        client.op_npc(2, nid);
        // Under the spawns' 100 ticks, so none has faded and been replaced.
        for tick in 0..400 {
            heal(engine, pid);
            if let Some(demon) = engine.get_npc_mut(nid) {
                demon.npc.stats.levels[NPC_HITPOINTS] = 250;
            }
            engine.tick();
            client.packets();
            most = most.max(death_spawns(engine, at));
            if tick % 10 == 9 {
                client.op_npc(2, nid);
            }
            if tick % 40 == 39 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert_eq!(script_errors(), errors_before, "a script error");
        assert_eq!(most, 2, "death spawns up at once");
        // The nechryael stands down: what hurts now is its spawns.
        let demon = &mut engine.get_npc_mut(nid).expect("the nechryael").npc;
        demon.default_mode = NpcMode::None;
        demon.interaction.target_op = Some(NpcMode::None as u8);
        demon.pathing.clear_waypoints();
        for _ in 0..8 {
            engine.tick();
            client.packets();
        }
        let mut taken = 0;
        for tick in 0..60 {
            heal(engine, pid);
            let (x, z) = coord(engine, pid);
            let level = engine.harness_player(pid).unwrap().pathing.coord.y();
            // Keeps the player from hitting back at the nechryael.
            engine.harness_telejump(pid, x, level, z);
            let before = life_points(engine, pid);
            engine.tick();
            client.packets();
            taken += (before - life_points(engine, pid)).max(0);
            if tick % 40 == 39 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert!(taken > 0, "the death spawns attack");
    });
}

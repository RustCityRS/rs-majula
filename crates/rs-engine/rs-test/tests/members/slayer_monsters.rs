//! What Slayer monsters do besides hit (skill_slayer/scripts/slayer_monsters.rs2
//! and slayer_protection.rs2): the attacks that reach from a distance, the
//! abyssal demon's teleports and the nechryael's death spawns.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use rs_test::runner;
use rs_test::names::com;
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
        // Spawns fade after 100 ticks and are replaced; never more than two at once.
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
    });
}

/// A death spawn's hit is not recoiled, so it cannot hurt the nechryael that summoned it.
/// Told by the ring's own charge, which every recoil counts up.
#[test]
fn a_death_spawns_hit_has_no_recoil() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerring", "slayer_nechryael", 80);
        let pid = client.pid;
        let errors_before = script_errors();
        let varp = |name: &str| engine.cache.varps.debugnames.get(name).unwrap().g2();
        let (retaliate, charge) = (varp("option_nodef"), varp("ring_of_recoil"));
        let player = engine.harness_player_mut(pid).unwrap();
        player.vars.set(retaliate, VarValue::Int(1));
        player.vars.set(charge, VarValue::Int(0));
        // Low enough that nearly every attack on the player lands.
        set_level(engine, pid, DEFENCE, 1);
        set_level(engine, pid, MAGIC, 1);
        summon(engine, &mut client, nid);
        // Only the death spawn is left with the player.
        engine.remove_npc(nid);
        // Ends the player's own attack, and lets the blows already on their way land.
        for _ in 0..8 {
            heal(engine, pid);
            stay(engine, pid);
            engine.tick();
            client.packets();
        }
        wear(engine, pid, 12, "ring_of_recoil");
        let charged = |engine: &Engine| {
            engine
                .harness_player(pid)
                .unwrap()
                .vars
                .get(charge)
                .as_int()
        };
        let before_spawn = charged(engine);
        let mut hits = 0;
        for tick in 0..70 {
            heal(engine, pid);
            let before = life_points(engine, pid);
            engine.tick();
            client.packets();
            hits += i32::from(life_points(engine, pid) < before);
            if tick % 40 == 39 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert!(hits >= 3, "the death spawn hurts the player: {hits} hits");
        assert_eq!(charged(engine), before_spawn, "no recoil from its hits");

        // Counter-proof: another monster's hit does charge the ring.
        let (hand, x, y, z) = {
            let want = engine
                .cache
                .npcs
                .get_by_debugname("slayer_crawling_hand_1")
                .expect("the crawling hand")
                .id;
            engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .filter(|n| n.npc.uid.id() == want)
                .find_map(|n| {
                    let c = n.npc.pathing.coord;
                    world::beside(c.y(), c.x(), c.z())
                        .map(|(x, z)| (n.npc.uid.nid(), x, c.y(), z))
                })
                .expect("a crawling hand to stand beside")
        };
        engine.harness_telejump(pid, x, y, z);
        for _ in 0..3 {
            engine.tick();
            client.packets();
        }
        client.op_npc(2, hand);
        for tick in 0..100 {
            heal(engine, pid);
            if let Some(active) = engine.get_npc_mut(hand) {
                active.npc.stats.levels[NPC_HITPOINTS] = 250;
            }
            engine.tick();
            client.packets();
            if charged(engine) > before_spawn {
                break;
            }
            if tick % 40 == 39 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert!(charged(engine) > before_spawn, "the hand's hit is recoiled");
        assert_eq!(script_errors(), errors_before, "a script error");
    });
}

/// A jump onto its own tile ends whatever the player was doing.
fn stay(engine: &mut Engine, pid: Pid) {
    let (x, z) = coord(engine, pid);
    let level = engine.harness_player(pid).unwrap().pathing.coord.y();
    engine.harness_telejump(pid, x, level, z);
}

const DEFENCE: usize = 1;
const STRENGTH: usize = 2;
const HITPOINTS: usize = 3;
const RANGED: usize = 4;
const MAGIC: usize = 6;
const AGILITY: usize = 16;

/// The levels left by the first attack on a bare player: Attack, Strength, Ranged, Magic,
/// Defence, Prayer and Agility, all from 99.
fn first_drain(name: &'static str, npc: &'static str, slayer: u16, left: [u16; 7]) {
    const SKILLS: [usize; 7] = [ATTACK, STRENGTH, RANGED, MAGIC, DEFENCE, PRAYER, AGILITY];
    runner::on_loaded_engine(move |engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, name, npc, slayer);
        let pid = client.pid;
        let errors_before = script_errors();
        client.op_npc(2, nid);
        for tick in 0..60 {
            for skill in SKILLS {
                set_level(engine, pid, skill, 99);
            }
            heal(engine, pid);
            engine.tick();
            client.packets();
            if level(engine, pid, ATTACK) < 99 {
                break;
            }
            if tick % 10 == 9 {
                client.op_npc(2, nid);
            }
        }
        assert_eq!(script_errors(), errors_before, "a script error");
        assert_eq!(SKILLS.map(|skill| level(engine, pid, skill)), left, "{npc}");
        assert_eq!(level(engine, pid, HITPOINTS), 99);
    });
}

#[test]
fn a_banshees_screech_takes_lost_citys_shares() {
    first_drain("drainban", "slayer_banshee_1", 15, [80, 80, 80, 80, 90, 90, 90]);
}

#[test]
fn a_cockatrices_gaze_takes_lost_citys_shares() {
    first_drain("draincock", "slayer_cockatrice", 25, [60, 60, 60, 60, 80, 80, 80]);
}

#[test]
fn a_basilisks_gaze_takes_lost_citys_shares() {
    first_drain("drainbasil", "basilisk", 40, [40, 40, 40, 40, 70, 70, 70]);
}

#[test]
fn a_spectres_stench_takes_lost_citys_shares() {
    first_drain("drainspec", "slayer_abberant_spectre_1", 60, [20, 20, 20, 20, 60, 60, 60]);
}

#[test]
fn a_mighty_banshee_wails_from_a_distance_at_bare_ears() {
    reaches("mightyban", "smki_new_banshee", 35, 99);
}

#[test]
fn pollnivneachs_spectres_overwhelm_a_bare_nose() {
    for (name, npc) in [
        ("smkispec1", "smki_abberant_spectre_1"),
        ("smkispec2", "smki_abberant_spectre_2"),
        ("smkispec3", "smki_abberant_spectre_3"),
        ("smkispec4", "smki_abberant_spectre_4"),
    ] {
        runner::on_loaded_engine(move |engine| {
            engine.harness_reset();
            let (mut client, nid) = hunter(engine, name, npc, 60);
            let errors_before = script_errors();
            let lost = hit_from_afar(engine, &mut client, nid, 12);
            assert_eq!(script_errors(), errors_before, "a script error");
            assert_eq!(lost, Some(160), "{npc}");
        });
    }
}

#[test]
fn pollnivneachs_copies_need_their_slayer_level() {
    for (name, npc, short, gear) in [
        ("lowmighty", "smki_new_banshee", 34, "slayer_earmuffs"),
        ("lowsmkispec", "smki_abberant_spectre_1", 59, "slayer_nosepeg"),
    ] {
        runner::on_loaded_engine(move |engine| {
            engine.harness_reset();
            let (mut client, nid) = hunter(engine, name, npc, short);
            wear(engine, client.pid, 0, gear);
            let full = engine.get_npc(nid).unwrap().npc.stats.levels[NPC_HITPOINTS];
            client.op_npc(2, nid);
            let mut said = Vec::new();
            for _ in 0..30 {
                engine.tick();
                said.extend(HarnessClient::game_messages(&client.packets()));
                heal(engine, client.pid);
            }
            assert_eq!(
                engine.get_npc(nid).unwrap().npc.stats.levels[NPC_HITPOINTS],
                full,
                "{npc} takes nothing below its level"
            );
            assert!(
                said.iter().any(|(_, m)| m
                    == "You need a higher Slayer level to know how to wound this monster."),
                "told why: {said:?}"
            );
        });
    }
}

/// Protected, the monster has no attack from afar and drains nothing.
fn walks_up(name: &'static str, npc: &'static str, slayer: u16, slot: u16, gear: &'static str) {
    runner::on_loaded_engine(move |engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, name, npc, slayer);
        let pid = client.pid;
        wear(engine, pid, slot, gear);
        let errors_before = script_errors();
        let from_afar = hit_from_afar(engine, &mut client, nid, 6);
        assert_eq!(script_errors(), errors_before, "a script error");
        assert_eq!(from_afar, None, "{npc} does not reach a protected player");
        assert_eq!(level(engine, pid, ATTACK), 99, "nothing drains");
    });
}

#[test]
fn a_protected_player_is_not_reached_from_afar() {
    walks_up("plugged", "slayer_banshee_1", 15, 0, "slayer_earmuffs");
    walks_up("mirrored", "slayer_cockatrice", 25, 5, "slayer_mirror_shield");
    walks_up("mirrored2", "basilisk", 40, 5, "slayer_mirror_shield");
}

/// Lost City's apnpc2: an unprotected player who attacks from afar is gazed at there and then,
/// before reaching the monster.
#[test]
fn attacking_a_cockatrice_bare_draws_its_gaze_at_once() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "apgaze", "slayer_cockatrice", 25);
        let pid = client.pid;
        world::hold(engine, nid);
        stand_off(engine, pid, nid);
        engine.tick();
        client.packets();
        let errors_before = script_errors();
        client.op_npc(2, nid);
        engine.tick();
        client.packets();
        engine.tick();
        client.packets();
        assert_eq!(script_errors(), errors_before, "a script error");
        assert_eq!(level(engine, pid, ATTACK), 60, "gazed at from where they stand");
    });
}

/// Fights the nechryael until a death spawn is up, then returns where.
fn summon(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> (u16, u16) {
    let pid = client.pid;
    let at = npc_at(engine, nid);
    client.op_npc(2, nid);
    for tick in 0..600 {
        heal(engine, pid);
        if let Some(demon) = engine.get_npc_mut(nid) {
            demon.npc.stats.levels[NPC_HITPOINTS] = 250;
        }
        engine.tick();
        client.packets();
        if death_spawns(engine, at) > 0 {
            return at;
        }
        if tick % 10 == 9 {
            client.op_npc(2, nid);
        }
        if tick % 40 == 39 {
            client.send(ClientProt::NoTimeout, &[]);
        }
    }
    panic!("no death spawn");
}

#[test]
fn death_spawns_stay_behind_and_fade_when_their_target_walks_away() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerflee", "slayer_nechryael", 80);
        let pid = client.pid;
        let errors_before = script_errors();
        let at = summon(engine, &mut client, nid);
        let y = engine.harness_player(pid).unwrap().pathing.coord.y();
        engine.harness_telejump(pid, 3222, 0, 3218);
        for _ in 0..2 {
            engine.tick();
            client.packets();
        }
        for tick in 0..120 {
            let before = life_points(engine, pid);
            engine.tick();
            client.packets();
            assert!(life_points(engine, pid) >= before, "nothing follows (level {y})");
            if tick % 40 == 39 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert_eq!(death_spawns(engine, at), 0, "the spawns fade");
        assert_eq!(script_errors(), errors_before, "a script error");
    });
}

#[test]
fn death_spawns_fade_when_their_target_logs_out() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "slayerquit", "slayer_nechryael", 80);
        let pid = client.pid;
        let errors_before = script_errors();
        let at = summon(engine, &mut client, nid);
        // Not in combat for long enough to be let go.
        engine.harness_telejump(pid, 3222, 0, 3218);
        for _ in 0..20 {
            engine.tick();
            client.packets();
        }
        engine.harness_open_side(pid, 182);
        engine.tick();
        client.if_button(1, com("logout:button2"), u16::MAX, TypeId::NULL);
        for tick in 0..120 {
            engine.tick();
            if tick % 40 == 39 {
                assert!(engine.harness_player(pid).is_none(), "logged out");
            }
        }
        assert_eq!(death_spawns(engine, at), 0, "the spawns fade");
        assert_eq!(script_errors(), errors_before, "a script error");
    });
}

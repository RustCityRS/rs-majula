//! Wilderness player-vs-player at 647 (2011 returned it on 1 February 2011).
//!
//! The Wilderness's edge brings the level overlay and the Attack option on other players; the
//! level difference two players may fight at is the Wilderness level, as the client draws it
//! (the appearance's PvP range); outside it an attack is refused with 2011's text; Summoning
//! is left out of the combat level players see in the Wilderness and shown apart ("79+6");
//! and the Wilderness wall is crossed from the south after its warning.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::player::STAT_ANIMALLORE;
use rs_test::names::com;
use rs_test::runner;
use rs_test::server;
use rs_util::Pid;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

/// The surface Wilderness's southern edge: level 1 begins at Z 3520.
const EDGE_Z: u16 = 3520;
/// The Varrock side of the wall, outside the Wilderness.
const OUTSIDE: (u16, u16) = (3090, 3500);
/// Level 11 (Z 3600 is (3600 - 3520) / 8 + 1).
const DEEP: (u16, u16) = (3090, 3600);
/// A wall of 2011 ("wilderness_wall_var1", loc 1440): 3 tiles along, 2 across, on Z 3521-3522.
/// This one has no NPC within 20 tiles: at (2950, 3521) the Chaos Temple's Monks of
/// Zamorak (hunt cowardly) zap a passer-by, and the hit closes the warning.
const WALL: (u16, u16) = (3163, 3521);
const WALL_LOC: i32 = 1440;
/// Stats, as `PlayerStat` indexes them.
const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const STRENGTH: usize = 2;
const HITPOINTS: usize = 3;
const PRAYER: usize = 5;
const SETTLE: usize = 4;

/// A walkable tile at or beside `at`.
fn walkable((x, z): (u16, u16)) -> (u16, u16) {
    (0..6u16)
        .flat_map(|dx| (0..6u16).map(move |dz| (x + dx, z + dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile")
}

fn player_at(engine: &mut Engine, name: &str, at: (u16, u16)) -> HarnessClient {
    let client = engine.harness_login_returning(name).expect("login");
    let (x, z) = walkable(at);
    engine.harness_telejump(client.pid, x, 0, z);
    for _ in 0..SETTLE {
        engine.tick();
    }
    client
}

fn set_stat(engine: &mut Engine, pid: Pid, stat: usize, level: u16) {
    let player = engine.harness_player_mut(pid).unwrap();
    player.stats.base_levels[stat] = level;
    player.stats.levels[stat] = level;
}

/// The combat level, the level with Summoning, and the PvP range the appearance block ends
/// with (a sounds byte follows them).
fn appearance_tail(engine: &Engine, pid: Pid) -> (u8, u8, u8) {
    let block = engine
        .harness_player(pid)
        .unwrap()
        .info
        .last_appearance_info
        .as_ref()
        .expect("an appearance");
    let n = block.len();
    (block[n - 4], block[n - 3], block[n - 2])
}

fn messages(client: &mut HarnessClient) -> Vec<String> {
    server::messages(&client.packets())
        .into_iter()
        .map(|(_, _, text)| text)
        .collect()
}

#[test]
fn the_wilderness_edge_brings_the_overlay_and_the_attack_option() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = player_at(engine, "wildy_edge", OUTSIDE);
        let outside = client.packets();
        assert!(
            !server::player_ops(&outside).contains(&(2, "Attack".into(), 0)),
            "no Attack outside"
        );
        let overlay = com("wilderness_overlay:wilderness_layer") >> 16;
        let (x, z) = walkable(DEEP);
        engine.harness_telejump(client.pid, x, 0, z);
        for _ in 0..SETTLE {
            engine.tick();
        }
        let inside = client.packets();
        assert!(
            server::player_ops(&inside)
                .iter()
                .any(|(op, text, _)| *op == 2 && text == "Attack"),
            "Attack comes with the Wilderness: {:?}",
            server::player_ops(&inside)
        );
        assert!(
            server::subs(&inside)
                .iter()
                .any(|&(sub, _)| i32::from(sub) == overlay),
            "the level overlay (interface 381) opens"
        );
        engine.harness_telejump(client.pid, OUTSIDE.0, 0, OUTSIDE.1);
        for _ in 0..SETTLE {
            engine.tick();
        }
        let left = client.packets();
        assert!(
            server::player_ops(&left)
                .iter()
                .any(|(op, text, _)| *op == 2 && text == "null"),
            "Attack goes when the player leaves: {:?}",
            server::player_ops(&left)
        );
        assert!(
            !server::closes(&left).is_empty(),
            "the overlay closes with it"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn the_pvp_range_is_the_wilderness_level() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let client = player_at(engine, "wildy_range", OUTSIDE);
        assert_eq!(appearance_tail(engine, client.pid).2, 255, "none outside");
        let (x, z) = walkable(DEEP);
        engine.harness_telejump(client.pid, x, 0, z);
        for _ in 0..SETTLE {
            engine.tick();
        }
        let expected = ((z - EDGE_Z) / 8 + 1) as u8;
        assert_eq!(appearance_tail(engine, client.pid).2, expected);
        // 8 tiles further in is one level more.
        let (x, z) = walkable((DEEP.0, DEEP.1 + 8));
        engine.harness_telejump(client.pid, x, 0, z);
        for _ in 0..SETTLE {
            engine.tick();
        }
        assert_eq!(appearance_tail(engine, client.pid).2, expected + 1);
    });
}

/// 2011 wiki, Combat level (rev 526153, 2011-05-18): on a members' world Summoning counts
/// outside the Wilderness, and in it the level is shown without, "79+6" instead of "85".
#[test]
fn summoning_is_shown_apart_in_the_wilderness() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let client = player_at(engine, "wildy_summoner", OUTSIDE);
        for stat in [ATTACK, DEFENCE, STRENGTH, HITPOINTS, PRAYER] {
            set_stat(engine, client.pid, stat, 60);
        }
        set_stat(engine, client.pid, STAT_ANIMALLORE, 80);
        let with = engine
            .harness_player(client.pid)
            .unwrap()
            .get_combat_level();
        engine.harness_player_mut(client.pid).unwrap().combat_level = with;
        // The appearance follows the stats the next tick.
        engine.harness_player_mut(client.pid).unwrap().pvp_built = None;
        for _ in 0..SETTLE {
            engine.tick();
        }
        let (shown, total, range) = appearance_tail(engine, client.pid);
        assert_eq!(
            (shown, total, range),
            (with, with, 255),
            "outside it counts"
        );
        let (x, z) = walkable(DEEP);
        engine.harness_telejump(client.pid, x, 0, z);
        for _ in 0..SETTLE {
            engine.tick();
        }
        let (shown, total, range) = appearance_tail(engine, client.pid);
        assert_eq!(total, with);
        assert!(shown < total, "{shown}+{} in the Wilderness", total - shown);
        assert_ne!(range, 255);
    });
}

/// Two players standing together at `at`, the first with `levels` for its combat stats.
fn pair(engine: &mut Engine, at: (u16, u16), levels: u16) -> (HarnessClient, HarnessClient) {
    engine.harness_reset();
    let attacker = player_at(engine, "pk_attacker", at);
    let target = player_at(engine, "pk_target", at);
    for stat in [ATTACK, STRENGTH, DEFENCE] {
        set_stat(engine, attacker.pid, stat, levels);
    }
    let player = engine.harness_player_mut(attacker.pid).unwrap();
    player.combat_level = player.get_combat_level();
    (attacker, target)
}

fn skulled(engine: &Engine, pid: Pid) -> bool {
    engine.harness_player(pid).unwrap().headicons & 1 != 0
}

#[test]
fn a_player_attacks_another_in_the_wilderness() {
    runner::on_loaded_engine(|engine| {
        let (mut attacker, target) = pair(engine, DEEP, 3);
        attacker.packets();
        attacker.op_player(2, target.pid);
        for _ in 0..8 {
            engine.tick();
        }
        let said = messages(&mut attacker);
        assert!(
            !said
                .iter()
                .any(|m| m.contains("difference") || m.contains("player-vs-player")),
            "{said:?}"
        );
        assert!(
            skulled(engine, attacker.pid),
            "attacking in the Wilderness skulls"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn a_level_difference_over_the_wilderness_level_is_refused() {
    runner::on_loaded_engine(|engine| {
        // Level 1: z 3520-3527. The pair is 50 levels apart.
        let (mut attacker, target) = pair(engine, (3090, 3522), 60);
        attacker.packets();
        attacker.op_player(2, target.pid);
        for _ in 0..8 {
            engine.tick();
        }
        let said = messages(&mut attacker);
        assert!(
            said.iter()
                .any(|m| m == "Your level difference is too great!"),
            "{said:?}"
        );
        assert!(
            said.iter()
                .any(|m| m == "You need to move deeper into the Wilderness."),
            "{said:?}"
        );
        assert!(!skulled(engine, attacker.pid));
    });
}

#[test]
fn nobody_is_attacked_outside_a_player_vs_player_area() {
    runner::on_loaded_engine(|engine| {
        let (mut attacker, target) = pair(engine, OUTSIDE, 3);
        attacker.packets();
        attacker.op_player(2, target.pid);
        for _ in 0..8 {
            engine.tick();
        }
        let said = messages(&mut attacker);
        assert!(
            said.iter()
                .any(|m| m == "You can only attack players in a player-vs-player area."),
            "{said:?}"
        );
        assert!(!skulled(engine, attacker.pid));
    });
}

#[test]
fn the_wall_is_crossed_from_the_south_after_its_warning() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (wx, wz) = WALL;
        let mut client = player_at(engine, "wall_jumper", (wx + 1, wz - 1));
        assert_eq!(
            engine.harness_player(client.pid).unwrap().pathing.coord.z(),
            wz - 1,
            "south of the wall"
        );
        let warning = com("wilderness_warning:enter_button");
        client.packets();
        client.op_loc(1, wx, wz, TypeId::from_int(WALL_LOC));
        for _ in 0..SETTLE {
            engine.tick();
        }
        let packets = client.packets();
        assert!(
            server::subs(&packets)
                .iter()
                .any(|&(sub, _)| i32::from(sub) == warning >> 16),
            "the warning opens"
        );
        assert_eq!(
            engine.harness_player(client.pid).unwrap().pathing.coord.z(),
            wz - 1,
            "not over until Proceed"
        );
        // Cancel stays south of it.
        client.resume_pausebutton(com("wilderness_warning:cancel_button"), 0xFFFF);
        for _ in 0..SETTLE {
            engine.tick();
        }
        assert_eq!(
            engine.harness_player(client.pid).unwrap().pathing.coord.z(),
            wz - 1
        );
        // Proceed jumps it.
        client.op_loc(1, wx, wz, TypeId::from_int(WALL_LOC));
        for _ in 0..SETTLE {
            engine.tick();
        }
        client.resume_pausebutton(warning, 0xFFFF);
        set_recording(true);
        forget_calls();
        for _ in 0..10 {
            engine.tick();
        }
        set_recording(false);
        let anims = calls_for("anim");
        assert!(
            anims.iter().any(|a| a.contains("6132")),
            "the jump animation (seq 6132) plays: {anims:?}"
        );
        assert_eq!(
            engine.harness_player(client.pid).unwrap().pathing.coord.z(),
            wz + 2,
            "over the wall, in the Wilderness"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The staff of light's shield halves a melee hit before it is capped to the life points
/// left, so a hit that is still lethal when halved kills.
#[test]
fn the_staff_of_lights_special_does_not_stop_a_lethal_hit() {
    use rs_pack::cache::VarValue;

    /// The special attack energy varp.
    const SA_ENERGY: u16 = 300;
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut attacker, mut target) = pair(engine, DEEP, 60);
        for stat in [ATTACK, STRENGTH] {
            set_stat(engine, target.pid, stat, 60);
        }
        set_stat(engine, target.pid, HITPOINTS, 10);
        set_stat(engine, attacker.pid, HITPOINTS, 10);
        for pid in [attacker.pid, target.pid] {
            set_stat(engine, pid, DEFENCE, 1);
            let player = engine.harness_player_mut(pid).unwrap();
            // The level follows the experience at the first hit paid, so give each stat
            // the experience (in tenths) of the level set, or the attacker drops to
            // level 1 and the next swing is refused for the level difference.
            for stat in [ATTACK, DEFENCE, STRENGTH, HITPOINTS] {
                player.stats.xp[stat] = match player.stats.base_levels[stat] {
                    60 => 2_737_420,
                    10 => 11_540,
                    _ => 0,
                };
            }
            player.combat_level = player.get_combat_level();
        }
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let staff = engine
            .cache
            .objs
            .get_by_debugname("staff_of_light")
            .unwrap()
            .id;
        let player = engine.harness_player_mut(target.pid).unwrap();
        player.vars.set(SA_ENERGY, VarValue::Int(1000));
        player.invs.get_mut(&worn).expect("worn").set(3, staff, 1);
        target.if_button(1, com("combat_side:sp_attack_button"), 0xFFFF, TypeId::NULL);
        engine.tick();
        let player = engine.harness_player(target.pid).unwrap();
        assert_eq!(player.vars.get(SA_ENERGY).as_int(), 0, "the shield is up");
        // 10 life points left: any roll of 20 or more is still lethal when halved.
        let bit = engine
            .cache
            .varpbits
            .get_by_debugname("life_points")
            .unwrap();
        let (varp, lsb) = (bit.basevar, u32::from(bit.start_bit));
        let mask = (1i32 << (u32::from(bit.end_bit) - lsb + 1)) - 1;
        let vars = &mut engine.harness_player_mut(target.pid).unwrap().vars;
        let rest = vars.get(varp).as_int() & !(mask << lsb);
        vars.set(varp, VarValue::Int(rest | (10 << lsb)));
        let death = engine
            .cache
            .varps
            .get_by_debugname("death")
            .unwrap()
            .id
            .g2();
        attacker.packets();
        attacker.op_player(2, target.pid);
        // The shield lasts 100 ticks.
        let died = (0..90).any(|_| {
            engine.tick();
            let player = engine.harness_player(target.pid).unwrap();
            player.vars.get(death).as_int() != 0
        });
        // The attack itself is accepted: no refusal, and it skulls.
        let said = messages(&mut attacker);
        assert!(
            !said
                .iter()
                .any(|m| m.contains("difference") || m.contains("player-vs-player")),
            "{said:?}"
        );
        assert!(skulled(engine, attacker.pid), "the attack was accepted");
        assert!(died, "{said:?}");
        assert!(engine.script_errors.take().is_empty());
    });
}

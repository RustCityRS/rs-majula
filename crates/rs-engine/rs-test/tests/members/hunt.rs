//! 289's npc hunting at 530 and 647: a Wilderness green dragon attacks a
//! player beside it.
//!
//! The green dragon's hunt is 289's `cowardly` (huntrange 4): a player hunt
//! that does not check whether the player is too strong in the Wilderness.
//! The mode is checked by name: hunt.pack holds the 2011 cache's 397 hunts
//! with 289's names at 289's ids. On 647, 2011's other green dragons (4677-4680)
//! take 289's green dragon config and its fight.
//!
//! 289's duckling hunts its duck (`duck_hunt`):
//! every 11 ticks it looks for a duck_female in sight and takes it as an
//! opnpc3 target.

#![cfg(since_530)]

use rs_engine::Engine;
#[cfg(all(since_647, before_742))]
use rs_engine::harness::HarnessClient;
use rs_entity::InteractionTarget;
use rs_pack::types::NpcMode;
use rs_protocol::network::game::client_prot::ClientProt;
#[cfg(since_647)]
use rs_test::life;
use rs_test::runner;
#[cfg(all(since_647, before_742))]
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
#[cfg(since_647)]
use rs_vm::ops::test::{calls_for, forget_calls};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// `%npc_action_delay` (varn 5): the dragon's attack sets it.
const NPC_ACTION_DELAY: u16 = 5;

/// The npc of type `id` nearest `(x, z)`, within 12 tiles: its slot.
fn nearest(engine: &Engine, id: u16, x: u16, z: u16) -> Option<Nid> {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|a| a.npc.uid.id() == TypeId::new(id) && a.npc.active)
        .map(|a| {
            let c = a.npc.pathing.coord;
            (
                a.npc.uid.nid(),
                (c.x() as i32 - x as i32)
                    .abs()
                    .max((c.z() as i32 - z as i32).abs()),
            )
        })
        .filter(|&(_, d)| d <= 12)
        .min_by_key(|&(_, d)| d)
        .map(|(nid, _)| nid)
}

/// Follows a wandering npc, onto a walkable tile against its west, south, east
/// or north edge: it can stand where a fixed offset from it is a rock or a
/// wall, and then hunts a player it cannot reach.
fn stand_against(engine: &mut Engine, pid: Pid, nid: Nid, size: i32) {
    let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
    let (cx, cz) = (c.x() as i32, c.z() as i32);
    let edge = (0..size)
        .flat_map(|i| {
            [
                (cx - 1, cz + i),
                (cx + i, cz - 1),
                (cx + size, cz + i),
                (cx + i, cz + size),
            ]
        })
        .map(|(x, z)| (x as u16, z as u16))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(pid, edge.0, 0, edge.1);
}

/// Logs a player in two tiles south-west of the map's npc of type `id` near
/// `(x, z)` and advances the engine until that npc targets the player, or 40 ticks pass.
/// Returns whether it targeted the player, and whether its attack ran.
fn stand_beside(engine: &mut Engine, id: u16, x: u16, z: u16) -> (bool, bool) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning("hunted").expect("login");
    // The harness restarts the clock near 0. The hunt and the dragon's script
    // both skip a player in combat within the last 8 ticks (%lastcombat,
    // %lastcombat_pvp), which a fresh clock reads as true: let it pass 8.
    for _ in 0..10 {
        engine.tick();
    }
    let nid = nearest(engine, id, x, z).unwrap_or_else(|| panic!("no npc {id} near {x},{z}"));
    let size = engine
        .cache
        .npcs
        .get_by_id(TypeId::new(id))
        .map_or(1, |t| t.size.max(1)) as i32;
    let (mut targeted, mut attacked) = (false, false);
    for tick in 0..120 {
        // The client's keep-alive: 100 silent ticks would log the player out.
        if tick % 20 == 19 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        if tick % 5 == 0 && !attacked {
            stand_against(engine, client.pid, nid, size);
        }
        engine.tick();
        let npc = &engine.get_npc(nid).unwrap().npc;
        if matches!(npc.interaction.target, Some(InteractionTarget::Player { pid }) if pid == client.pid)
        {
            targeted = true;
        }
        if npc.vars.get(NPC_ACTION_DELAY).as_int() > 0 {
            attacked = true;
        }
        if targeted && attacked {
            break;
        }
    }
    (targeted, attacked)
}

#[test]
fn a_wilderness_green_dragon_hunts_a_player_beside_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mode = engine
            .cache
            .npcs
            .get_by_id(TypeId::new(941))
            .and_then(|t| t.huntmode);
        let cowardly = engine
            .cache
            .hunts
            .get_by_debugname("cowardly")
            .map(|t| t.id);
        assert!(cowardly.is_some(), "hunt.pack names cowardly");
        assert_eq!(mode, cowardly, "green_dragon is cowardly");
        // The map's green dragon (941) at 2982,3618 (map square 46_56).
        let (targeted, attacked) = stand_beside(engine, 941, 2982, 3618);
        assert!(targeted, "the dragon hunted the player");
        assert!(attacked, "and attacked");
    });
}

/// 2011's other green dragons hunt as 289's green dragon does, and fight as
/// it does, breath included: without their own trigger they fell to the
/// default npc attack (`[ai_opplayer2,_]`), melee alone. The player, behind
/// an anti-dragon shield and kept on 990 life points, stands beside the map's
/// green dragon 4679 until it breathes (one attack in four).
#[cfg(since_647)]
#[test]
fn a_remodelled_green_dragon_clone_hunts_and_breathes_fire() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("hunted").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let shield = engine
            .cache
            .objs
            .get_by_debugname("antidragonbreathshield")
            .unwrap()
            .id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&worn)
            .expect("worn")
            .set(5, shield, 1);
        // The map's green dragon 4679 at 2973,3620 (map square 46_56).
        let nid = nearest(engine, 4679, 2973, 3620).expect("green_dragon_4679");
        let size = engine
            .cache
            .npcs
            .get_by_id(TypeId::new(4679))
            .map_or(1, |t| t.size.max(1)) as i32;
        forget_calls();
        let (mut targeted, mut breathed) = (false, false);
        for tick in 0..200 {
            // The client's keep-alive: 100 silent ticks would log the player out.
            if tick % 20 == 19 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            if tick % 5 == 0 {
                stand_against(engine, client.pid, nid, size);
            }
            let player = engine.harness_player_mut(client.pid).unwrap();
            life::set(player, 99 * life::SCALE);
            engine.tick();
            let npc = &engine.get_npc(nid).unwrap().npc;
            if matches!(npc.interaction.target, Some(InteractionTarget::Player { pid }) if pid == client.pid)
            {
                targeted = true;
            }
            if calls_for("spotanim_npc").iter().any(|a| a == "2465,0,0") {
                breathed = true;
                break;
            }
        }
        assert!(targeted, "green_dragon_4679 hunted the player");
        assert!(breathed, "and breathed the remodelled dragons' fire (2465)");
    });
}

/// The map's duckling (2694) at 3142,3273 and duck (2693, 289's duck_female)
/// at 3143,3275, map square 49_51: within the hunt's rate (11 ticks), with a
/// player nearby to watch, the duckling targets the duck with opnpc3.
#[test]
fn a_duckling_hunts_its_duck() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let client = engine
            .harness_login_returning("duckwatcher")
            .expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        let duckling = nearest(engine, 2694, 3142, 3273).expect("duckling 2694");
        let duck = nearest(engine, 2693, 3143, 3275).expect("duck 2693");
        let mut target = None;
        for tick in 0..40 {
            let c = engine.get_npc(duckling).unwrap().npc.pathing.coord;
            if tick % 5 == 0 {
                engine.harness_telejump(client.pid, c.x() - 2, 0, c.z() - 2);
            }
            engine.tick();
            let npc = &engine.get_npc(duckling).unwrap().npc;
            if let Some(InteractionTarget::Npc { nid }) = npc.interaction.target {
                target = Some((nid, npc.interaction.target_op));
                break;
            }
        }
        assert_eq!(
            target,
            Some((duck, Some(NpcMode::OpNpc3 as u8))),
            "the duckling's target"
        );
    });
}

/// Whether npc `nid` turns on the player within `ticks`, the player standing against it.
#[cfg(all(since_647, before_742))]
fn turns_on(engine: &mut Engine, client: &mut HarnessClient, nid: Nid, ticks: usize) -> bool {
    let id = engine.get_npc(nid).unwrap().npc.uid.id();
    let size = engine.cache.npcs.get_by_id(id).unwrap().size.max(1) as i32;
    for tick in 0..ticks {
        if tick % 5 == 0 {
            stand_against(engine, client.pid, nid, size);
        }
        client.send(ClientProt::NoTimeout, &[]);
        life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
        engine.tick();
        let target = engine.get_npc(nid).unwrap().npc.interaction.target;
        if matches!(target, Some(InteractionTarget::Player { pid }) if pid == client.pid) {
            return true;
        }
    }
    false
}

/// 2011 wiki (Hill giant, 2011-05-22): aggressive, "but not in Edgeville dungeon resource dungeon";
/// (Ice troll male and female, 2011-05-18): "Yes, except in the Chaos Tunnels". Also after a fight
/// the player walked away from: an npc that loses its target hunts by its config again.
#[cfg(all(since_647, before_742))]
#[test]
fn some_monsters_are_peaceful_in_one_place_and_stay_so_after_a_fight() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (name, square) in [
            ("giant", (17, 71)),
            ("hill_giant_4689", (17, 71)),
            ("fris_trollm", (49, 85)),
            ("fris_trollf", (49, 85)),
        ] {
            engine.harness_reset();
            let mut client = engine.harness_login_returning("peaceful").expect("login");
            for _ in 0..10 {
                engine.tick();
            }
            let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
            let find = |engine: &Engine, inside: bool| {
                let mut npcs = engine.npc_list.npcs.iter().flatten();
                let npc = npcs.find(|a| {
                    let c = a.npc.pathing.coord;
                    a.npc.active
                        && a.npc.uid.id() == id
                        && c.y() == 0
                        && ((c.x() >> 6, c.z() >> 6) == square) == inside
                });
                npc.unwrap_or_else(|| panic!("{name}, inside: {inside}")).npc.uid.nid()
            };
            // Into the place on the walkable tile farthest from its monsters, as a player comes in:
            // the trigger that makes it peaceful runs the tick after.
            let arrive = |engine: &mut Engine, client: &HarnessClient| {
                let monsters: Vec<(u16, u16)> = engine
                    .npc_list
                    .npcs
                    .iter()
                    .flatten()
                    .map(|a| a.npc.pathing.coord)
                    .filter(|c| c.y() == 0 && (c.x() >> 6, c.z() >> 6) == square)
                    .map(|c| (c.x(), c.z()))
                    .collect();
                let tiles = (0..64u16).flat_map(|dx| (0..64u16).map(move |dz| (dx, dz)));
                let (far, (x, z)) = tiles
                    .map(|(dx, dz)| ((square.0 << 6) + dx, (square.1 << 6) + dz))
                    .filter_map(|(x, z)| world::beside(0, x, z))
                    .filter(|&(x, z)| (x >> 6, z >> 6) == square)
                    .map(|(x, z)| {
                        let near = |&(mx, mz): &(u16, u16)| mx.abs_diff(x).max(mz.abs_diff(z));
                        (monsters.iter().map(near).min().unwrap(), (x, z))
                    })
                    .max()
                    .expect("a walkable tile");
                assert!(far > 4, "{name}: a tile out of its monsters' reach, {far}");
                engine.harness_telejump(client.pid, x, 0, z);
                engine.tick();
                engine.tick();
                let c = engine.harness_player(client.pid).unwrap().pathing.coord;
                assert_eq!((c.x() >> 6, c.z() >> 6), square, "{name}: the player arrived");
            };
            let nid = find(engine, true);
            arrive(engine, &client);
            assert!(!turns_on(engine, &mut client, nid, 30), "{name}: attacks first");

            client.op_npc(2, nid);
            let mut fought = false;
            for _ in 0..20 {
                life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
                engine.tick();
                let target = engine.get_npc(nid).unwrap().npc.interaction.target;
                fought |= matches!(target, Some(InteractionTarget::Player { .. }));
            }
            assert!(fought, "{name}: fights back");

            engine.harness_telejump(client.pid, 3222, 0, 3218);
            for _ in 0..20 {
                engine.tick();
            }
            let target = engine.get_npc(nid).unwrap().npc.interaction.target;
            assert!(target.is_none(), "{name}: lets go of a player who left");
            arrive(engine, &client);
            assert!(
                !turns_on(engine, &mut client, nid, 30),
                "{name}: attacks first after a fight"
            );

            engine.harness_telejump(client.pid, 3222, 0, 3218);
            for _ in 0..20 {
                engine.tick();
            }
            let elsewhere = find(engine, false);
            assert!(turns_on(engine, &mut client, elsewhere, 60), "{name}: attacks elsewhere");
        }
    });
}

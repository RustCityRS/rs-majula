//! An aggressive monster attacks a player who only stands there, from every tile its hunt range
//! covers: under it, beside it and further off. The range counts from the monster's south-west tile.

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::{Engine, with_engine};
use rs_entity::InteractionTarget;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::world;
use rs_util::Nid;

/// `%npc_action_delay`.
const NPC_ACTION_DELAY: u16 = 5;

/// The ticks until npc `nid` turned on the player, who stands still at (`x`, `z`), and until it swung;
/// none for what did not happen in `wait` ticks.
fn attacked_after(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    (x, level, z): (u16, u8, u16),
    wait: u32,
) -> (Option<u32>, Option<u32>) {
    // Away from it first: a fight counts as over 8 ticks after its last blow.
    engine.harness_telejump(client.pid, 3222, 0, 3218);
    for _ in 0..20 {
        engine.tick();
        client.packets();
    }
    client.send(ClientProt::NoTimeout, &[]);
    world::hold(engine, nid);
    // Back where it spawned: it may have followed the player.
    with_engine(engine, |engine| {
        let npc = engine.get_npc_mut(nid).unwrap();
        let spawn = npc.npc.spawn_coord;
        npc.tele(spawn, true);
    });
    engine.tick();
    // Walking there was input: 500 ticks without any would log the player out.
    let clock = engine.clock;
    engine.harness_player_mut(client.pid).unwrap().last_active = clock;
    engine.harness_telejump(client.pid, x, level, z);
    let delay = |engine: &Engine| {
        engine.get_npc(nid).unwrap().npc.vars.get(NPC_ACTION_DELAY).as_int()
    };
    let before = delay(engine);
    let mut turned = None;
    for tick in 1..=wait {
        life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
        engine.tick();
        client.packets();
        let target = engine.get_npc(nid).unwrap().npc.interaction.target;
        let mine = matches!(target, Some(InteractionTarget::Player { pid }) if pid == client.pid);
        if mine {
            turned = turned.or(Some(tick));
            if delay(engine) != before {
                return (turned, Some(tick));
            }
        }
    }
    (turned, None)
}

/// Stands on every open tile within three tiles of up to `most` npcs `name`, one after the other.
/// Every tile within its hunt range of its south-west tile, in sight, makes it turn on
/// the player. It has to swing at one under it or straight beside it: to one at a corner or further off
/// it must step first, and a rock or wall can stop it there.
fn attacks_from_every_tile(name: &'static str, most: usize) {
    runner::on_loaded_engine(move |engine| {
        engine.harness_reset();
        let npc_type = engine.cache.npcs.get_by_debugname(name).expect(name);
        let (id, size) = (npc_type.id, u16::from(npc_type.size.max(1)));
        let hunt_range = npc_type.huntrange;
        let range = u16::from(hunt_range);
        let nids: Vec<Nid> = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|a| a.npc.active && a.npc.uid.id() == id)
            .map(|a| a.npc.uid.nid())
            .take(most)
            .collect();
        assert!(!nids.is_empty(), "{name} is spawned");
        let mut client = engine.harness_login_returning("standsstill").expect("login");
        // One row for each tile, those out of range too, so that a failure shows all of them.
        let (mut rows, mut missed, mut seen) = (Vec::new(), 0, [0; 4]);
        for &nid in &nids {
            let c = engine.get_npc(nid).unwrap().npc.spawn_coord;
            for (dx, dz) in (-2..=3i16).flat_map(|dx| (-2..=3i16).map(move |dz| (dx, dz))) {
                let (x, z) = (c.x().wrapping_add_signed(dx), c.z().wrapping_add_signed(dz));
                let far = x.abs_diff(c.x()).max(z.abs_diff(c.z()));
                let sees = rsmod::has_line_of_sight(c.y(), c.x(), c.z(), x, z, 1, 1, 1, 1, 0);
                if !sees || rsmod::is_flagged(x, z, c.y(), 0x100 | 0x200000) {
                    continue;
                }
                world::calm(engine, c.x(), c.z(), 20);
                engine.get_npc_mut(nid).unwrap().npc.hunt_range = hunt_range;
                let under = (0..size as i16).contains(&dx) && (0..size as i16).contains(&dz);
                let (turned, swung) = attacked_after(engine, &mut client, nid, (x, c.y(), z), 30);
                seen[if under { 0 } else { far as usize }] += 1;
                let edge = |d: i16| d == -1 || d == size as i16;
                let along = |d: i16| (0..size as i16).contains(&d);
                let beside = (edge(dx) && along(dz)) || (edge(dz) && along(dx));
                missed += u32::from(
                    far <= range && (turned.is_none() || ((under || beside) && swung.is_none())),
                );
                rows.push(format!(
                    "{nid:?} {dx},{dz} distance {far}{}: turned {turned:?} swung {swung:?}",
                    if under { " under" } else { "" }
                ));
            }
        }
        assert!(seen[0] > 0 && seen[1] > 0 && seen[2] > 0, "{name}: tiles tried {seen:?}");
        let rows = rows.join(" || ");
        assert_eq!(missed, 0, "{name}, range {range}: tiles in range that failed; {rows}");
    });
}

/// 2011 wiki (Aberrant spectre, mirror revid 517346, 2011-05-21): aggressive "Yes (Slayer Tower)".
#[test]
fn a_slayer_tower_spectre_attacks_a_player_who_stands_near() {
    attacks_from_every_tile("slayer_abberant_spectre_1", 3);
}

/// Lost City's giant (content/291, _unpack/225/all.npc) has the same hunt and range.
#[test]
fn a_hill_giant_attacks_a_player_who_stands_near() {
    attacks_from_every_tile("giant", 3);
}

/// The same page: "No (Pollnivneach Slayer Dungeon)".
#[test]
fn a_pollnivneach_spectre_does_not_attack_first() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let id = engine.cache.npcs.get_by_debugname("smki_abberant_spectre_1").unwrap().id;
        let (nid, c) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|a| a.npc.active && a.npc.uid.id() == id)
            .map(|a| (a.npc.uid.nid(), a.npc.pathing.coord))
            .expect("a spectre in Pollnivneach");
        let mut client = engine.harness_login_returning("standsstill").expect("login");
        let (x, z) = world::beside(c.y(), c.x(), c.z()).expect("an open tile");
        let after = attacked_after(engine, &mut client, nid, (x, c.y(), z), 30);
        assert_eq!(after, (None, None), "it attacks first");
    });
}

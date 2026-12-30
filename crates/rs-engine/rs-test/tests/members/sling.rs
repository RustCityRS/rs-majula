//! The slings throw their stone.
//!
//! Kayle's sling (The Blood Pact) threw nothing, and the Sling could not be
//! fought with at all. The stone is spotanim 2834 and its flight is that of the
//! quest's Kayle (`bloodpact_cultists.rs2`, which gives the sources); the throw
//! is seq 14867 (on `[lumbcat_bow]` in `_unpack/all.obj`).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_pack::types::{NpcMode, NpcStat};
use rs_protocol::network::game::zone_prot::ZoneProt;
use rs_test::names::BACKPACK;
use rs_test::{runner, world};
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

const RIGHTHAND: u16 = 3;
/// `spotanim_2834`, the stone.
const STONE: u16 = 2834;

/// The stone's MAP_PROJANIM to the npc `target` (its index + 1) from one
/// square away, anywhere in the packets: after the source tile come dx, dz,
/// target, spotanim, the two heights, the two delays and the peak.
fn stone_flew(packets: &[(u16, Vec<u8>)], target: i16) -> bool {
    let mut tail = target.to_be_bytes().to_vec();
    tail.extend(STONE.to_be_bytes());
    tail.extend([40, 36]);
    // Leaves at cycle 35, lands after 5 more and 5 for the square.
    tail.extend(35u16.to_be_bytes());
    tail.extend(45u16.to_be_bytes());
    tail.push(15);
    packets.iter().any(|(_, body)| {
        (0..body.len()).any(|i| {
            body[i] == ZoneProt::MapProjAnim as u8
                && body.get(i + 4..i + 4 + tail.len()) == Some(&tail[..])
        })
    })
}

/// Wields `weapon` beside a cow and attacks it.
fn slings(weapon: &'static str) {
    runner::on_loaded_world(crate::MEMBERS, move |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("slinger").expect("login");
        engine.tick();
        let id = |engine: &Engine| engine.cache.objs.get_by_debugname(weapon).unwrap().id;
        let held = id(engine);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in 0..player.stats.base_levels.len() {
            player.stats.base_levels[stat] = 99;
            player.stats.levels[stat] = 99;
        }
        player.invs.get_mut(&inv).expect("backpack").set(0, held, 1);
        client.if_button(2, BACKPACK, 0, held);
        engine.tick();
        let player = engine.harness_player(client.pid).unwrap();
        assert!(
            player.invs[&worn].has_at(RIGHTHAND, held),
            "{weapon} is wielded"
        );

        let cow = engine.cache.npcs.get_by_debugname("cow_12362").unwrap().id;
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
            .find(|(_, id, c)| *id == cow && (3256..3265).contains(&c.x()))
            .map(|(nid, _, c)| (nid, c.x(), c.z()))
            .expect("a cow");
        let npc = &mut engine.get_npc_mut(nid).unwrap().npc;
        npc.default_mode = NpcMode::None;
        npc.interaction.target_op = Some(NpcMode::None as u8);
        npc.pathing.clear_waypoints();
        npc.stats.levels[NpcStat::Hitpoints as usize] = 30000;
        let (px, pz) = world::beside(0, x, z).expect("a tile beside the cow");
        engine.harness_telejump(client.pid, px, 0, pz);
        // The reset puts the clock at 0, and until tick 8 the single-combat
        // check reads a `%lastcombat_pvp` of 0 as "I'm already under attack!".
        for _ in 0..8 {
            engine.tick();
        }
        client.packets();

        set_recording(true);
        forget_calls();
        client.op_npc(2, nid);
        let (mut anims, mut thrown, mut hit) = (Vec::new(), None, None);
        let mut said = Vec::new();
        for tick in 0..12 {
            engine.tick();
            if thrown.is_none() && stone_flew(&client.packets(), nid.raw() as i16 + 1) {
                thrown = Some(tick);
            }
            anims.extend(calls_for("anim"));
            said.extend(calls_for("mes"));
            if hit.is_none() && !calls_for("npc_damage").is_empty() {
                hit = Some(tick);
            }
            forget_calls();
        }
        set_recording(false);
        let throw = engine.cache.seqs.get_by_debugname("seq_14867").unwrap().id;
        let throw = throw.index().to_string();
        assert!(
            anims.contains(&throw),
            "{weapon} throws: {anims:?}, said: {said:?}"
        );
        let thrown = thrown.unwrap_or_else(|| panic!("{weapon}: no stone flew"));
        let hit = hit.unwrap_or_else(|| panic!("{weapon}: the cow is not hit"));
        // 75 cycles after the throw, the hit queue's second or third tick.
        assert!((2..=3).contains(&(hit - thrown)), "{thrown} {hit}");
        let player = engine.harness_player(client.pid).unwrap();
        assert!(
            player.invs[&worn].has_at(RIGHTHAND, held),
            "{weapon} stays in the hand"
        );
    });
}

#[test]
fn kayles_sling_throws_a_stone() {
    slings("lumbcat_bow");
}

#[test]
fn the_sling_throws_a_stone() {
    slings("sling");
}

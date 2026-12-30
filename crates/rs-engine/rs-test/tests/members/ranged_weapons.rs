//! What is shot or thrown is seen: the attack, each missile with its flight,
//! and the hits. The spotanims are the objs' own (`_unpack/all.obj`, where the
//! sources and stand-ins are).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_pack::cache::VarValue;
use rs_pack::types::PlayerStat;
use rs_pack::types::{NpcMode, NpcStat};
use rs_protocol::network::game::zone_prot::ZoneProt;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::{runner, world};
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

const RIGHTHAND: u16 = 3;
const QUIVER: u16 = 13;
/// Roving Elves (quest 90, `%varplayer_402` at 6), which the crystal bows ask
/// for. The quest is not in our content yet.
const ROVING_ELVES: u16 = 402;
const ROVING_ELVES_COMPLETE: i32 = 6;
/// Forgiveness of a Chaos Dwarf, which the hand cannon needs (cache 786: obj ra3_arquebus
/// param_743=160, read by the wear-requirement clientscript 930). `ra3_quest` is bits 0-15 of
/// varp `ra3_base`, and clientscript 2157 calls the quest complete from 90.
const FORGIVENESS_COMPLETE: i32 = 90;

/// A missile leaving for an npc one square away: its spotanim and the client
/// cycles it leaves and lands at.
type Flight = (u16, u16, u16);

/// Whether these packets hold that MAP_PROJANIM to `target` (npc index + 1):
/// after the source tile come dx, dz, target, spotanim, the two heights, the
/// two delays and the peak.
fn flew(packets: &[(u16, Vec<u8>)], target: i16, (spotanim, start, end): Flight) -> bool {
    let mut tail = target.to_be_bytes().to_vec();
    tail.extend(spotanim.to_be_bytes());
    tail.extend([40, 36]);
    tail.extend(start.to_be_bytes());
    tail.extend(end.to_be_bytes());
    tail.push(15);
    packets.iter().any(|(_, body)| {
        (0..body.len()).any(|i| {
            body[i] == ZoneProt::MapProjAnim as u8
                && body.get(i + 4..i + 4 + tail.len()) == Some(&tail[..])
        })
    })
}

/// Wields `weapon` (and `ammo`) beside a cow and attacks it. Wants the attack
/// `anim`, every one of `flights` in one tick and a hit for each; no flights
/// means the shot is refused.
fn shoots(
    weapon: &'static str,
    ammo: Option<&'static str>,
    anim: &'static str,
    flights: &'static [Flight],
) {
    shoots_and_blocks(weapon, ammo, anim, flights, None);
}

/// `shoots`, and with `block` waits for the cow to hit back and wants that
/// animation played.
fn shoots_and_blocks(
    weapon: &'static str,
    ammo: Option<&'static str>,
    anim: &'static str,
    flights: &'static [Flight],
    block: Option<&'static str>,
) {
    runner::on_loaded_world(crate::MEMBERS, move |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("archer").expect("login");
        engine.tick();
        let id = |engine: &Engine, name: &str| {
            engine
                .cache
                .objs
                .get_by_debugname(name)
                .unwrap_or_else(|| panic!("no obj {name}"))
                .id
        };
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let ra3 = engine.cache.varps.get_by_debugname("ra3_base").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in 0..player.stats.base_levels.len() {
            player.stats.base_levels[stat] = 99;
            player.stats.levels[stat] = 99;
        }
        player
            .vars
            .set(ROVING_ELVES, VarValue::Int(ROVING_ELVES_COMPLETE));
        player
            .vars
            .set(ra3.g2(), VarValue::Int(FORGIVENESS_COMPLETE));
        for (slot, name) in [Some(weapon), ammo].into_iter().flatten().enumerate() {
            let held = id(engine, name);
            // ammunition and thrown weapons by the stack
            let count = if slot == 1 || ![XBOW, KARIL, HAND_CANNON, "human_bow"].contains(&anim) {
                100
            } else {
                1
            };
            let player = engine.harness_player_mut(client.pid).unwrap();
            player
                .invs
                .get_mut(&inv)
                .expect("backpack")
                .set(slot as u16, held, count);
            client.if_button(2, BACKPACK, slot as u16, held);
            engine.tick();
        }
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.invs[&worn].has_at(RIGHTHAND, id(engine, weapon)));
        if let Some(ammo) = ammo {
            assert!(player.invs[&worn].has_at(QUIVER, id(engine, ammo)));
        }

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
        let target = nid.raw() as i16 + 1;
        let (mut anims, mut thrown, mut hits) = (Vec::new(), None, 0);
        let mut said = Vec::new();
        for _ in 0..8 {
            engine.tick();
            let packets = client.packets();
            if thrown.is_none() && !flights.is_empty() {
                let seen = flights.iter().filter(|f| flew(&packets, target, **f));
                let seen = seen.count();
                if seen > 0 {
                    thrown = Some(seen);
                }
            }
            anims.extend(calls_for("anim"));
            said.extend(calls_for("mes"));
            if hits == 0 {
                hits = calls_for("npc_damage").len();
            }
            forget_calls();
        }
        if let Some(block) = block {
            let block = engine.cache.seqs.get_by_debugname(block).unwrap().id;
            let block = block.index().to_string();
            for _ in 0..30 {
                if anims.contains(&block) {
                    break;
                }
                engine.tick();
                client.packets();
                anims.extend(calls_for("anim"));
                forget_calls();
            }
            assert!(anims.contains(&block), "{weapon} block: {anims:?}");
        }
        set_recording(false);
        if flights.is_empty() {
            assert_eq!(hits, 0, "{weapon} must not shoot {ammo:?}");
            return;
        }
        let swing = engine.cache.seqs.get_by_debugname(anim).unwrap().id;
        let swing = swing.index().to_string();
        assert!(
            anims.contains(&swing),
            "{weapon} {anim}: {anims:?}, said: {said:?}"
        );
        assert_eq!(
            thrown,
            Some(flights.len()),
            "{weapon} {ammo:?}: {flights:?}"
        );
        assert_eq!(hits, flights.len(), "{weapon} {ammo:?} hits");
        // a chinchompa bursts: it is gone, not lying on the floor
        if anim == "human_chinchompa_attack" {
            let held = id(engine, weapon);
            let player = engine.harness_player(client.pid).unwrap();
            assert!(player.invs[&worn].total(held) < 100);
        }
    });
}

const XBOW: &str = "xbows_human_fire_and_reload";
/// Karil's crossbow has its own shot (https://www.youtube.com/watch?v=U-LbyCd1w6I&t=9s, 2011-08-10).
const KARIL: &str = "seq_2075";
/// So has the hand cannon, and its own block
/// (https://www.youtube.com/watch?v=VqAfNTXwByo&t=136s and t=153s, 2011-09-20).
const HAND_CANNON: &str = "seq_12152";

#[test]
fn a_poisoned_dragon_dart_is_thrown() {
    shoots(
        "dragon_dart__p_11234",
        None,
        "human_stake2",
        &[(1122, 32, 37)],
    );
}

#[test]
fn a_chinchompa_is_thrown_and_used_up() {
    shoots(
        "chinchompa_captured",
        None,
        "human_chinchompa_attack",
        &[(908, 32, 37)],
    );
}

#[test]
fn the_dark_bow_looses_two_arrows() {
    shoots(
        "darkbow",
        Some("dragon_arrow"),
        "human_bow",
        &[(1120, 41, 51), (1120, 41, 57)],
    );
}

#[test]
fn the_crystal_bow_needs_no_arrows() {
    shoots(
        "roving_crystal_bow_new",
        None,
        "human_bow",
        &[(249, 41, 51)],
    );
}

#[test]
fn a_crossbow_shoots_bronze_bolts() {
    shoots("xbows_crossbow_runite", Some("bolt"), XBOW, &[(27, 41, 51)]);
}

#[test]
fn a_crossbow_shoots_runite_bolts() {
    shoots(
        "xbows_crossbow_runite",
        Some("xbows_crossbow_bolts_runite"),
        XBOW,
        &[(27, 41, 51)],
    );
}

#[test]
fn a_crossbow_shoots_silver_bolts() {
    shoots(
        "xbows_crossbow_runite",
        Some("xbows_crossbow_bolts_silver"),
        XBOW,
        &[(27, 41, 51)],
    );
}

#[test]
fn karils_crossbow_shoots_bolt_racks() {
    shoots(
        "barrows_karil_weapon",
        Some("barrows_karil_ammo"),
        KARIL,
        &[(27, 41, 51)],
    );
}

/// The hand cannon fires its own ball (spotanim 2143, model 48589), not a
/// crossbow bolt.
#[test]
fn the_hand_cannon_fires_its_own_shot() {
    shoots_and_blocks(
        "ra3_arquebus",
        Some("ra3_arquebus_shot"),
        HAND_CANNON,
        // The ball leaves in the picture the flame first shows in, 24 cycles in
        // (https://www.youtube.com/watch?v=VqAfNTXwByo&t=136s, 2011-09-20).
        &[(2143, 24, 34)],
        Some("seq_12156"),
    );
}

/// Without Forgiveness of a Chaos Dwarf it stays in the backpack, whatever the levels.
#[test]
fn the_hand_cannon_needs_forgiveness_of_a_chaos_dwarf() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("archer").expect("login");
        engine.tick();
        let cannon = engine
            .cache
            .objs
            .get_by_debugname("ra3_arquebus")
            .unwrap()
            .id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in 0..player.stats.base_levels.len() {
            player.stats.base_levels[stat] = 99;
            player.stats.levels[stat] = 99;
        }
        player.invs.get_mut(&inv).unwrap().set(0, cannon, 1);
        set_recording(true);
        forget_calls();
        client.if_button(2, BACKPACK, 0, cannon);
        engine.tick();
        let said = calls_for("mes");
        set_recording(false);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(!player.invs[&worn].has_at(RIGHTHAND, cannon));
        assert!(
            said.iter()
                .any(|m| m.contains("You need to complete Forgiveness of a Chaos Dwarf first.")),
            "said: {said:?}"
        );
    });
}

/// Ranged 75 and Firemaking 61 to wield it (cache 786 client scripts
/// skill_advance_guide_entry_ranged and _firemaking; wiki mirror "Hand cannon" rev 536512).
#[test]
fn the_hand_cannon_needs_ranged_75_and_firemaking_61() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("archer").expect("login");
        engine.tick();
        let cannon = engine
            .cache
            .objs
            .get_by_debugname("ra3_arquebus")
            .unwrap()
            .id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let ra3 = engine.cache.varps.get_by_debugname("ra3_base").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        player
            .vars
            .set(ra3.g2(), VarValue::Int(FORGIVENESS_COMPLETE));
        player.invs.get_mut(&inv).unwrap().set(0, cannon, 1);
        for (ranged, firemaking, wielded) in [(74, 61, false), (75, 60, false), (75, 61, true)] {
            let player = engine.harness_player_mut(client.pid).unwrap();
            for (stat, level) in [
                (PlayerStat::Ranged, ranged),
                (PlayerStat::Firemaking, firemaking),
            ] {
                player.stats.base_levels[stat as usize] = level;
                player.stats.levels[stat as usize] = level;
            }
            set_recording(true);
            forget_calls();
            client.if_button(2, BACKPACK, 0, cannon);
            engine.tick();
            let said = calls_for("mes");
            set_recording(false);
            let player = engine.harness_player(client.pid).unwrap();
            assert_eq!(
                player.invs[&worn].has_at(RIGHTHAND, cannon),
                wielded,
                "Ranged {ranged}, Firemaking {firemaking}: {said:?}"
            );
            let told = said.iter().any(|m| {
                m.contains("You need to have a Ranged level of 75 and a Firemaking level of 61.")
            });
            assert_eq!(told, !wielded, "said: {said:?}");
        }
    });
}

/// It can blow up with any shot: it is gone, its burst (spotanim 2140, model 48590, the burst
/// with falling pieces of https://www.youtube.com/watch?v=AV0pYEKmbGM&t=130s, 2009-09-20) plays
/// on the player, who loses 10 to 160 life points (mirror rev 536512). The odds are a STAND-IN
/// of one shot in five times the Firemaking level, so level 1 here brings it on soon.
#[test]
fn the_hand_cannon_can_blow_up() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("archer").expect("login");
        engine.tick();
        let obj =
            |engine: &Engine, name: &str| engine.cache.objs.get_by_debugname(name).unwrap().id;
        let cannon = obj(engine, "ra3_arquebus");
        let shot = obj(engine, "ra3_arquebus_shot");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let ra3 = engine.cache.varps.get_by_debugname("ra3_base").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in 0..player.stats.base_levels.len() {
            player.stats.base_levels[stat] = 99;
            player.stats.levels[stat] = 99;
        }
        player
            .vars
            .set(ra3.g2(), VarValue::Int(FORGIVENESS_COMPLETE));
        for (slot, held, count) in [(0, cannon, 1), (1, shot, 200)] {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.invs.get_mut(&inv).unwrap().set(slot, held, count);
            client.if_button(2, BACKPACK, slot, held);
            engine.tick();
        }
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[PlayerStat::Firemaking as usize] = 1;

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
        for _ in 0..8 {
            engine.tick();
        }

        set_recording(true);
        forget_calls();
        client.op_npc(2, nid);
        let (mut burst, mut lost) = (false, 0);
        let full = 99 * life::SCALE;
        for _ in 0..600 {
            life::set(engine.harness_player_mut(client.pid).unwrap(), full);
            engine.tick();
            client.packets();
            burst |= calls_for("spotanim_pl").iter().any(|a| a.contains("2140"));
            forget_calls();
            if !engine.harness_player(client.pid).unwrap().invs[&worn].has_at(RIGHTHAND, cannon) {
                lost = full - life::get(engine, client.pid);
                break;
            }
        }
        set_recording(false);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(
            !player.invs[&worn].has_at(RIGHTHAND, cannon),
            "never blew up"
        );
        assert_eq!(player.invs[&inv].total(cannon), 0, "it is destroyed");
        assert!(burst, "no burst on the player");
        // 10 to 160, and the cow may land a hit of its own in the same tick
        assert!((10..=170).contains(&lost), "lost {lost} life points");
    });
}

#[test]
fn bolt_racks_fit_only_karils_crossbow() {
    shoots(
        "xbows_crossbow_runite",
        Some("barrows_karil_ammo"),
        XBOW,
        &[],
    );
}

/// The hand cannon's ball leaves 17 cycles before a bolt does, and its hit still
/// comes on the tick a bolt's would: in the 2011 recording the hitsplat shows
/// about 1.5 seconds after the flame
/// (https://www.youtube.com/watch?v=VqAfNTXwByo&t=136s, 2011-09-20).
#[test]
fn the_hand_cannon_hits_no_sooner_than_a_crossbow() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut gaps = Vec::new();
        for (weapon, ammo, flight) in [
            ("barrows_karil_weapon", "barrows_karil_ammo", (27, 41, 71)),
            ("ra3_arquebus", "ra3_arquebus_shot", (2143, 24, 54)),
        ] {
            engine.harness_reset();
            let mut client = engine.harness_login_returning("archer").expect("login");
            engine.tick();
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let ra3 = engine.cache.varps.get_by_debugname("ra3_base").unwrap().id;
            let player = engine.harness_player_mut(client.pid).unwrap();
            for stat in 0..player.stats.base_levels.len() {
                player.stats.base_levels[stat] = 99;
                player.stats.levels[stat] = 99;
            }
            player
                .vars
                .set(ra3.g2(), VarValue::Int(FORGIVENESS_COMPLETE));
            for (slot, name) in [weapon, ammo].into_iter().enumerate() {
                let held = engine.cache.objs.get_by_debugname(name).unwrap().id;
                let count = if slot == 1 { 100 } else { 1 };
                let player = engine.harness_player_mut(client.pid).unwrap();
                player
                    .invs
                    .get_mut(&inv)
                    .expect("backpack")
                    .set(slot as u16, held, count);
                client.if_button(2, BACKPACK, slot as u16, held);
                engine.tick();
            }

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
            // five tiles off, so that 17 cycles make a tick's difference
            engine.harness_telejump(client.pid, x - 5, 0, z);
            for _ in 0..8 {
                engine.tick();
            }
            client.packets();

            set_recording(true);
            forget_calls();
            client.op_npc(2, nid);
            let target = nid.raw() as i16 + 1;
            let (mut shot, mut hit) = (None, None);
            for tick in 0..12 {
                engine.tick();
                if shot.is_none() && flew(&client.packets(), target, flight) {
                    shot = Some(tick);
                }
                if hit.is_none() && !calls_for("npc_damage").is_empty() {
                    hit = Some(tick);
                }
                forget_calls();
            }
            set_recording(false);
            let shot = shot.unwrap_or_else(|| panic!("{weapon}: no {flight:?}"));
            gaps.push(hit.expect("a hit") - shot);
        }
        assert_eq!(gaps[1], gaps[0], "ticks to the hit, [bolt, ball]");
    });
}

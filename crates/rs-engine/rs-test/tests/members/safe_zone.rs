//! 2011's Safe Zone update made the Lumbridge, Varrock and Draynor area safe
//! for new players, so Draynor's jail guards, aggressive in 289, no longer
//! attack on their own (wiki Jail guard rev 538581, 2011-05-18,
//! https://wiki.runescape.tylertelis.com/index.php?oldid=538581; a level-low
//! player stands beside two of them at 204s of https://youtu.be/lomRxr68IIo).
//! Lady Keli still orders them to attack after Prince Ali Rescue (same page).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::InteractionTarget;
use rs_pack::cache::VarValue;
use rs_pack::types::HuntModeType;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_util::{Nid, Pid};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const GUARDS: [&str; 4] = [
    "jailguard",
    "jailguard_two_patrol",
    "jailguard_three_patrol",
    "jailguard_four_patrol",
];

/// The npcs of these squares that still hunt players. 2011's pages call the
/// first six aggressive or aggressive to low levels; the others still have
/// 289's hunt, with no second source yet that the update stopped them.
const KNOWN: [&str; 12] = [
    "lesser_demon",      // rev 540590: aggressive
    "giant_rat_8828",    // rev 534166: attacks level 12 and lower
    "giant_rat_8829",    // rev 534166
    "scorpion",          // rev 552545: aggressive
    "draynor_skeleton",  // rev 553641: aggressive
    "mugger",            // rev 544478: aggressive
    "regicide_darkbear", // rev 535746: aggressive
    // Open: the level 2 spider's "No, Yes" (rev 534182), the black bear's
    // "No" (rev 521778), and npcs whose page does not say.
    "giantspider1",
    "1st4h_giantspider1",
    "darkbear",
    "chaosmonk2",
    "nasty_tree",
];

/// Map squares 48..=51 by 49..=54: Lumbridge, Draynor and Varrock.
fn in_area(x: u16, z: u16) -> bool {
    (48 * 64..52 * 64).contains(&x) && (49 * 64..55 * 64).contains(&z)
}

/// The area's spawns that hunt players, and the jail guards: (name, slot).
fn hunters(engine: &Engine) -> Vec<(String, Nid)> {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|a| a.npc.active)
        .filter(|a| {
            let c = a.npc.pathing.coord;
            in_area(c.x(), c.z())
        })
        .filter_map(|a| {
            let name = engine
                .cache
                .npcs
                .get_by_id(a.npc.uid.id())?
                .debugname
                .to_string();
            let hunts = a.npc.hunt_mode.is_some_and(|id| {
                engine
                    .cache
                    .hunts
                    .get_by_id(id)
                    .is_some_and(|h| matches!(h.hunt_type, HuntModeType::Player))
            });
            (hunts || GUARDS.contains(&name.as_str())).then(|| (name, a.npc.uid.nid()))
        })
        .collect()
}

fn targets(engine: &Engine, nid: Nid, pid: Pid) -> bool {
    matches!(
        engine.get_npc(nid).unwrap().npc.interaction.target,
        Some(InteractionTarget::Player { pid: p }) if p == pid
    )
}

/// A new (level 3) player, ten ticks in: the hunt skips a player in combat in
/// the last 8 ticks, which a fresh clock reads as true.
fn new_player(engine: &mut Engine) -> HarnessClient {
    engine.harness_reset();
    let client = engine.harness_login_returning("safe_zone").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    client
}

/// A walkable tile five tiles from the npc that it can see.
fn five_away(engine: &Engine, nid: Nid) -> (u16, u8, u16) {
    let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
    let (x, y, z) = (c.x() as i32, c.y(), c.z() as i32);
    (-5..=5i32)
        .flat_map(|i| [(i, -5), (-5, i), (i, 5), (5, i)])
        .map(|(dx, dz)| ((x + dx) as u16, (z + dz) as u16))
        .find(|&(tx, tz)| {
            !rsmod::is_flagged(tx, tz, y, 0x100 | 0x200000)
                && rsmod::has_line_of_sight(y, x as u16, z as u16, tx, tz, 1, 1, 1, 1, 0)
        })
        .map(|(tx, tz)| (tx, y, tz))
        .unwrap_or_else(|| panic!("no tile in sight five from {x},{z}"))
}

#[test]
fn a_new_player_is_left_alone_around_lumbridge_draynor_and_varrock() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        new_player(engine);
        let all = hunters(engine);
        for name in KNOWN {
            assert!(
                all.iter().any(|(n, _)| n == name),
                "{name} no longer hunts here"
            );
        }
        let tested: Vec<_> = all
            .into_iter()
            .filter(|(n, _)| !KNOWN.contains(&n.as_str()))
            .collect();
        for name in GUARDS {
            assert!(
                tested.iter().any(|(n, _)| n == name),
                "{name} is not spawned"
            );
        }
        let mut attackers = Vec::new();
        for (name, nid) in tested {
            let mut client = new_player(engine);
            let (x, y, z) = five_away(engine, nid);
            engine.harness_telejump(client.pid, x, y, z);
            for tick in 0..50 {
                // The client's keep-alive: 100 silent ticks would log out.
                if tick % 20 == 19 {
                    client.send(ClientProt::NoTimeout, &[]);
                }
                engine.tick();
                if targets(engine, nid, client.pid) {
                    attackers.push(format!("{name} at {x},{z}, tick {tick}"));
                    break;
                }
            }
        }
        assert!(
            attackers.is_empty(),
            "attacked a level 3 player: {attackers:#?}"
        );
    });
}

#[test]
fn lady_keli_still_orders_a_jail_guard_to_attack() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = new_player(engine);
        let quest = *engine
            .cache
            .varps
            .debugnames
            .get("princequest")
            .expect("varp");
        let npcs = &engine.cache.npcs;
        let keli = *npcs.debugnames.get("lady_keli").expect("npc");
        let guard = *npcs.debugnames.get("jailguard").expect("npc");
        let find = |engine: &Engine, id| {
            engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .find(|n| n.npc.uid.id() == id)
                .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
                .expect("spawned")
        };
        let (nid, at) = find(engine, keli);
        let (guard, _) = find(engine, guard);
        engine.harness_telejump(client.pid, at.x(), at.y(), at.z() - 1);
        // ^prince_tied_keli: the quest has been past it.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(quest.g2(), VarValue::Int(50));
        for _ in 0..3 {
            engine.tick();
        }
        client.op_npc(1, nid);
        let attacked = (0..20).any(|_| {
            engine.tick();
            targets(engine, guard, client.pid)
        });
        assert!(attacked, "the guard did not answer Lady Keli");
    });
}

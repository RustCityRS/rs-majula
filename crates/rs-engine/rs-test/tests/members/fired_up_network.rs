//! The All Fired Up activity, southern beacons: beacons 1 to 8 after the quest, their burn-down,
//! keepers, Firemaking XP and the Ring of fire (`quests/quest_firedup`). The XP figures are the
//! RuneScape Wiki's All Fired Up (activity) page's.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use std::sync::Mutex;

use rs_engine::harness::HarnessClient;
use rs_engine::{Engine, with_engine};
use rs_grid::CoordGrid;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

static TURN: Mutex<()> = Mutex::new(());

const FIREMAKING: usize = 11;
/// Beacons 1 to 6, south-west corners.
const BEACONS: [(u16, u16); 6] =
    [(3396, 3464), (3343, 3510), (3278, 3525), (3236, 3527), (3170, 3536), (3087, 3516)];
const ROALD: (u16, u16) = (3222, 3476);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_bits(engine: &mut Engine, client: &HarnessClient, name: &str, from: u32, to: u32, value: i32) {
    let v = id(engine, "varp", name);
    let old = varp(engine, client, name);
    let mask = ((1i64 << (to - from + 1)) - 1) as i32;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !(mask << from)) | (value << from)));
}

/// `firedup_quest`, bits 0-6 of `firedup_1`.
fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

/// The nearest walkable tile within four of (x, z), one that opens onto it when beside it.
fn beside(x: u16, y: u8, z: u16) -> (u16, u16) {
    let free = |x: u16, z: u16| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000);
    let mut best: Option<(u32, (u16, u16))> = None;
    for dx in -4i16..=4 {
        for dz in -4i16..=4 {
            let t = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
            let d = dx.unsigned_abs() as u32 + dz.unsigned_abs() as u32;
            // A wall can stand between two neighbouring tiles (King Roald wanders about his throne
            // room), so a tile beside the npc must open onto it.
            let open = d != 1
                || rsmod::can_travel(y, t.0, t.1, -dx.signum() as i8, -dz.signum() as i8, 1, 0, CollisionType::Normal);
            if d > 0 && open && free(t.0, t.1) && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, t));
            }
        }
    }
    best.map(|(_, t)| t).unwrap_or_else(|| panic!("a walkable tile near {x}, {z}"))
}

/// The npc of that type nearest the player.
fn npc(engine: &Engine, client: &HarnessClient, name: &str) -> Nid {
    let want = id(engine, "npc", name);
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let p = n.npc.pathing.coord;
            p.x().abs_diff(c.x()) as u32 + p.z().abs_diff(c.z()) as u32
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, who: &str, choices: &[&str]) -> Conversation {
    let nid = npc(engine, client, who);
    let c = engine.npc_list.npcs.iter().flatten().find(|n| n.npc.uid.nid() == nid).unwrap().npc.pathing.coord;
    let (x, z) = beside(c.x(), c.y(), c.z());
    engine.harness_telejump(client.pid, x, c.y(), z);
    // Cache 786 spawns Blaze on tiles this map's collision walls off (every neighbour is floor
    // blocked), so he is brought to the player's side when he is not already there.
    if x.abs_diff(c.x()) > 1 || z.abs_diff(c.z()) > 1 {
        let to = [(1i16, 0i16), (0, 1), (-1, 0), (0, -1)]
            .into_iter()
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .find(|&(x, z)| !rsmod::is_flagged(x, z, c.y(), 0x100 | 0x200000))
            .expect("a free tile beside the player");
        with_engine(engine, |engine| {
            engine.get_npc_mut(nid).expect("the npc").tele(CoordGrid::new(to.0, c.y(), to.1), false);
        });
    }
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 600);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "the transcript has {line:?}; {:?} msgs {:?} un {:?}", t.texts, t.messages, t.unanswered);
    }
}

/// Logs in with the quest done, 72 Firemaking, a tinderbox, standing at `at`.
fn login(engine: &mut Engine, name: &str, at: (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_bits(engine, &client, "firedup_1", 0, 6, 90);
    set_bits(engine, &client, "firedup_6", 30, 31, 1);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[FIREMAKING] = 72;
    player.stats.base_levels[FIREMAKING] = 72;
    player.stats.xp[FIREMAKING] = 9_000_000;
    give(engine, &client, 0, "tinderbox", 1);
    let (x, z) = beside(at.0, 0, at.1);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, &mut client, 3);
    client
}

fn state(engine: &Engine, client: &HarnessClient, beacon: u32) -> i32 {
    (varp(engine, client, "firedup_2") >> (3 * (beacon - 1))) & 7
}

fn burning(engine: &mut Engine, client: &HarnessClient, beacon: u32, ticks: i32) {
    let from = 3 * (beacon - 1);
    set_bits(engine, client, "firedup_2", from, from + 2, 2);
    let v = id(engine, "varp", &format!("firedup_burn{beacon}"));
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(ticks));
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[FIREMAKING]
}

/// The obj in `slot` used on the beacon's loc.
fn use_on(engine: &mut Engine, client: &mut HarnessClient, beacon: u32, slot: u16, item: &str) {
    let at = BEACONS[beacon as usize - 1];
    let name = match beacon {
        1 => "loc_38448".to_string(),
        2 => "loc_38449".to_string(),
        n => format!("firedup_multi_{n}"),
    };
    let loc = id(engine, "loc", &name);
    let obj = id(engine, "obj", item);
    client.op_loc_t(at.0, at.1, loc, BACKPACK, slot, obj);
    settle(engine, client, 12);
}

/// Twenty logs and the tinderbox, from beside the beacon.
fn light(engine: &mut Engine, client: &mut HarnessClient, beacon: u32) {
    let (bx, bz) = BEACONS[beacon as usize - 1];
    give(engine, client, 1, "logs", 20);
    // Each 3x3 beacon loc may only be used from some of its sides.
    for (x, z) in [(bx + 1, bz - 1), (bx - 1, bz + 1), (bx + 1, bz + 3), (bx + 3, bz + 1)] {
        if rsmod::is_flagged(x, z, 0, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, x, 0, z);
        settle(engine, client, 3);
        use_on(engine, client, beacon, 1, "logs");
        if state(engine, client, beacon) == 1 {
            break;
        }
    }
    let here = engine.harness_player(client.pid).unwrap().pathing.coord;
    assert_eq!(
        state(engine, client, beacon),
        1,
        "beacon {beacon} is laid; at {}, {}; script errors {:?}",
        here.x(),
        here.z(),
        engine.script_errors.take()
    );
    use_on(engine, client, beacon, 0, "tinderbox");
    assert_eq!(state(engine, client, beacon), 2, "beacon {beacon} burns");
}

#[test]
fn six_beacons_alight_pay_the_xp_and_the_ring() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fun_six", BEACONS[0]);
        let before = xp(engine, &client);
        for beacon in 1..=6 {
            light(engine, &mut client, beacon);
        }
        assert_eq!(xp(engine, &client) - before, 121_373, "12,137.3 XP the first time");
        assert_eq!(varp(engine, &client, "firedup_1") & 0x80, 0x80, "the ring is earned");
        let (x, z) = beside(ROALD.0, 0, ROALD.1);
        engine.harness_telejump(client.pid, x, 0, z);
        settle(engine, &mut client, 3);
        let t = talk(
            engine,
            &mut client,
            "king_roald",
            &["I'd like a few more details, please.", "I don't have anything more to talk about, actually."],
        );
        says(&t, &["For keeping six beacons alight simultaneously, I present you with the Ring of Fire."]);
        assert_eq!(held(engine, &client, "firedup_ring"), 1);
        no_script_errors(engine, "six beacons");
    });
}

#[test]
fn a_beacon_dies_down_takes_five_logs_and_burns_out() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fun_burn", BEACONS[2]);
        burning(engine, &client, 3, 210);
        settle(engine, &mut client, 12);
        assert_eq!(state(engine, &client, 3), 3, "dying");
        give(engine, &client, 1, "logs", 5);
        use_on(engine, &mut client, 3, 1, "logs");
        assert_eq!(held(engine, &client, "logs"), 0);
        assert_eq!(state(engine, &client, 3), 2);
        burning(engine, &client, 3, 10);
        settle(engine, &mut client, 12);
        assert_eq!(state(engine, &client, 3), 0, "burnt out");
        no_script_errors(engine, "burning out");
    });
}

#[test]
fn gjalp_wants_his_emotes_and_waldo_takes_five_logs() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fun_keepers", BEACONS[5]);
        burning(engine, &client, 6, 500);
        burning(engine, &client, 5, 500);
        give(engine, &client, 1, "logs", 5);
        let ask = &["Could you look after this beacon for me?"];
        talk(engine, &mut client, "firedup_tender6", ask);
        assert_eq!(held(engine, &client, "logs"), 5, "Gjalp refuses");
        let t = talk(engine, &mut client, "firedup_tender5", ask);
        says(&t, &["Here are five logs for you"]);
        assert_eq!(held(engine, &client, "logs"), 0);
        no_script_errors(engine, "keepers");
    });
}

#[test]
fn relighting_while_others_burn_pays_the_lighting_only() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fun_again", BEACONS[0]);
        light(engine, &mut client, 1);
        light(engine, &mut client, 2);
        set_bits(engine, &client, "firedup_2", 0, 2, 0);
        let before = xp(engine, &client);
        light(engine, &mut client, 1);
        assert_eq!(xp(engine, &client) - before, 2162);
        no_script_errors(engine, "relighting");
    });
}

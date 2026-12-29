//! All Fired Up at 2011: the 2008 quest, as cache 786 holds it (quest config 29, done at
//! `firedup_quest` = 90). Lines are the RuneScape Wiki transcript's (oldid 33539231); the
//! stages between 5 and 90 are content's own (`quests/quest_firedup`).

// 647 only: the quest's scripts live in content/647 alone.
#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use std::sync::Mutex;

use rs_engine::{Engine, with_engine};
use rs_grid::CoordGrid;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const FIREMAKING: usize = 11;
/// Beacon 1 beside Blaze and beacon 2 beside Fyre: cache 786's maps l53_54 and l52_54.
const BEACON1: (u16, u16) = (3396, 3464);
const BEACON2: (u16, u16) = (3343, 3510);
/// King Roald's throne room spawn (n50_54 22,20).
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
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "firedup_1") & 0x7F
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    set_bits(engine, client, "firedup_1", 0, 6, stage);
}

/// `firedup_loc1`, bits 0-2 of `firedup_2`.
fn loc1(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "firedup_2") & 7
}

fn loc2(engine: &Engine, client: &HarnessClient) -> i32 {
    (varp(engine, client, "firedup_2") >> 3) & 7
}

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

/// The nearest walkable tile within four of (x, z); beacons (3x3, forceapproach south) are
/// approached from the row north of them (forceapproach south bars the south side), so that row is tried first.
fn beside(x: u16, y: u8, z: u16) -> (u16, u16) {
    let free = |x: u16, z: u16| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000);
    if let Some(t) = (0..3u16).map(|d| (x + d, z + 3)).find(|&(x, z)| free(x, z)) {
        if (x, z) == BEACON1 || (x, z) == BEACON2 {
            return t;
        }
    }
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

/// Logs in with Priest in Peril done, 43 Firemaking, a tinderbox and the quest at `stage`,
/// standing at `at`.
fn login(engine: &mut Engine, name: &str, stage: i32, at: (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    let v = id(engine, "varp", "priestperil");
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(v.g2(), VarValue::Int(60));
    player.stats.levels[FIREMAKING] = 43;
    player.stats.base_levels[FIREMAKING] = 43;
    give(engine, &client, 0, "tinderbox", 1);
    let (x, z) = beside(at.0, 0, at.1);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, &mut client, 3);
    client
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

fn op_loc_u(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16), _state: &str, item: &str, ticks: usize) {
    let loc = id(engine, "loc", if at == BEACON1 { "loc_38448" } else { "loc_38449" });
    let obj = id(engine, "obj", item);
    let slot = if item == "tinderbox" { 0 } else { 1 };
    client.op_loc_t(at.0, at.1, loc, BACKPACK, slot, obj);
    for _ in 0..ticks {
        engine.tick();
    }
}

fn firemaking_xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[FIREMAKING]
}

#[test]
fn roald_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_start", 0, ROALD);
        let t = talk(engine, &mut client, "king_roald", &["Oh? Tell me more!", "Accept Quest"]);
        says(&t, &["Talk to the head fire tender, Blaze Sharpeye - he'll explain everything."]);
        assert_eq!(stage(engine, &client), 5);
        no_script_errors(engine, "starting");
    });
}

#[test]
fn blaze_sends_you_to_the_beacon() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_blaze", 5, BEACON1);
        let t = talk(engine, &mut client, "firedup_tender1", &["Okay."]);
        says(&t, &["you need to know how to light a beacon."]);
        assert_eq!(stage(engine, &client), 10);
        no_script_errors(engine, "blaze");
    });
}

#[test]
fn twenty_logs_and_a_tinderbox_light_the_first_beacon() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_light1", 10, BEACON1);
        give(engine, &client, 1, "logs", 20);
        op_loc_u(engine, &mut client, BEACON1, "unlit_beacon", "logs", 6);
        assert_eq!(held(engine, &client, "logs"), 0, "twenty logs go on the beacon");
        assert_eq!(loc1(engine, &client), 1);
        op_loc_u(engine, &mut client, BEACON1, "unlit_beacon_38430", "tinderbox", 6);
        assert_eq!(loc1(engine, &client), 2, "the beacon burns");
        assert_eq!(stage(engine, &client), 20);
        no_script_errors(engine, "lighting");
    });
}

#[test]
fn nineteen_logs_do_nothing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_short", 10, BEACON1);
        give(engine, &client, 1, "logs", 19);
        op_loc_u(engine, &mut client, BEACON1, "unlit_beacon", "logs", 6);
        assert_eq!(held(engine, &client, "logs"), 19);
        assert_eq!(loc1(engine, &client), 0);
        no_script_errors(engine, "short of logs");
    });
}

#[test]
fn blaze_after_the_first_beacon_points_to_fyre() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_next", 20, BEACON1);
        let t = talk(engine, &mut client, "firedup_tender1", &[]);
        says(&t, &["My colleague, Squire Fyre, is tending that beacon."]);
        assert_eq!(stage(engine, &client), 30);
        no_script_errors(engine, "blaze after lighting");
    });
}

#[test]
fn fyre_meets_you_and_the_second_beacon_lights() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_fyre", 30, BEACON2);
        let t = talk(engine, &mut client, "firedup_tender2", &["Okay, thanks."]);
        says(&t, &["Of course I can see it."]);
        assert_eq!(stage(engine, &client), 40);
        give(engine, &client, 1, "logs", 20);
        op_loc_u(engine, &mut client, BEACON2, "unlit_beacon", "logs", 6);
        op_loc_u(engine, &mut client, BEACON2, "unlit_beacon_38430", "tinderbox", 6);
        assert_eq!(loc2(engine, &client), 2);
        assert_eq!(stage(engine, &client), 50);
        no_script_errors(engine, "second beacon");
    });
}

#[test]
fn the_first_beacon_dies_down_and_five_logs_restore_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_topup", 50, BEACON1);
        set_bits(engine, &client, "firedup_2", 0, 2, 2);
        let t = talk(engine, &mut client, "firedup_tender1", &["Oh, alright, then."]);
        says(&t, &["Do you see how the fire has died down?"]);
        assert_eq!(stage(engine, &client), 60);
        assert_eq!(loc1(engine, &client), 3, "the beacon is dying");
        give(engine, &client, 1, "logs", 5);
        op_loc_u(engine, &mut client, BEACON1, "beacon_38432", "logs", 6);
        assert_eq!(held(engine, &client, "logs"), 0);
        assert_eq!(loc1(engine, &client), 2);
        assert_eq!(stage(engine, &client), 70);
        let t = talk(engine, &mut client, "firedup_tender1", &["When's all this to take place?"]);
        says(&t, &["Brilliant work; an incandescent effort."]);
        assert_eq!(stage(engine, &client), 80);
        no_script_errors(engine, "topping up");
    });
}

#[test]
fn roald_pays_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_done", 80, ROALD);
        let xp = firemaking_xp(engine, &client);
        let t = talk(engine, &mut client, "king_roald", &[]);
        says(&t, &["I'm happy to report that the beacon network seems to be working as expected."]);
        settle(engine, &mut client, 6);
        assert_eq!(stage(engine, &client), 90);
        assert_eq!(held(engine, &client, "coins"), 20000);
        assert_eq!(firemaking_xp(engine, &client) - xp, 55000, "5,500 Firemaking xp (tenths)");
        no_script_errors(engine, "reward");
    });
}

#[test]
fn roald_afterwards_tells_of_the_rewards() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "afu_after", 90, ROALD);
        let t = talk(
            engine,
            &mut client,
            "king_roald",
            &["Tell me more about rewards.", "I'd like a few more details, please.", "I don't have anything more to talk about, actually."],
        );
        says(&t, &["I have my eyes and ears.", "Then begone; I am a busy man."]);
        no_script_errors(engine, "post-quest");
    });
}

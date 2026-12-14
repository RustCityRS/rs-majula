//! The Slug Menace, part 1: Sir Tiffy's start, the Commorb v2 and Col. O'Niall's first talks, as
//! the runescape.wiki transcript Transcript:The Slug Menace gives them. The varp `quest_slug2`
//! carries `slug2_main` in its bits 0 to 13 (cache varpbit, 14 is complete).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const STARTED: i32 = 1;
const MET_ONIALL: i32 = 2;
const ASKED_PEOPLE: i32 = 3;
const WANTED_COMPLETE: i32 = 11;
const SEASLUG_COMPLETE: i32 = 12;
const CRAFTING: usize = 12;
const THIEVING: usize = 17;
const SLAYER: usize = 18;
const RUNECRAFT: usize = 20;

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, raw: i32) {
    let v = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(raw));
}

fn main_stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine.cache.varps.get_by_debugname("quest_slug2").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 0x3fff
}

fn carried(engine: &Engine, client: &HarnessClient, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id) as i64
}

fn give(engine: &mut Engine, client: &HarnessClient, obj: &str) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(0, id, 1);
}

fn set_level(engine: &mut Engine, client: &HarnessClient, skill: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[skill] = level;
    player.stats.base_levels[skill] = level;
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

/// A player beside the first spawn of `npc`, with the requirements met or not and the quest at `stage`.
fn visitor(engine: &mut Engine, npc: &str, stage: i32, ready: bool) -> (HarnessClient, u16) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning("slug2_tester").expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    let id = engine.cache.npcs.get_by_debugname(npc).expect("npc").id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord.x(), n.npc.pathing.coord.y(), n.npc.pathing.coord.z()))
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    y,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, y, sz);
    set_var(engine, &client, "quest_wanted", WANTED_COMPLETE);
    set_var(engine, &client, "seaslugquest", if ready { SEASLUG_COMPLETE } else { 0 });
    set_var(engine, &client, "quest_slug2", stage);
    for skill in [CRAFTING, THIEVING, SLAYER, RUNECRAFT] {
        set_level(engine, &client, skill, if ready { 30 } else { 29 });
    }
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn talk(
    engine: &mut Engine,
    npc: &str,
    stage: i32,
    ready: bool,
    choices: &[&str],
) -> (HarnessClient, Conversation) {
    let (mut client, nid) = visitor(engine, npc, stage, ready);
    talk_to(&mut client, nid);
    let t = converse(engine, &mut client, choices, 1500);
    (client, t)
}

#[test]
fn tiffy_starts_the_quest_and_hands_over_the_commorb_v2() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let choices = ["The Slug Menace.", "Accept Quest"];
        let (c, t) = talk(engine, "rd_teleporter_guy", 0, true, &choices);
        assert!(t.said("We're sending you to Ardougne."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), STARTED, "{:?}", t.texts);
        assert_eq!(carried(engine, &c, "slug2_crystal_ball"), 1);
        no_errors(engine);
    });
}

#[test]
fn tiffy_replaces_the_wanted_commorb() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "rd_teleporter_guy", 0, true);
        give(engine, &client, "wanted_crystal_ball");
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["The Slug Menace.", "Accept Quest"], 1500);
        assert_eq!(main_stage(engine, &client), STARTED, "{:?}", t.texts);
        assert_eq!(carried(engine, &client, "wanted_crystal_ball"), 0);
        assert_eq!(carried(engine, &client, "slug2_crystal_ball"), 1);
        no_errors(engine);
    });
}

#[test]
fn tiffy_does_not_start_a_player_short_of_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let choices = ["The Slug Menace.", "Accept Quest"];
        let (c, t) = talk(engine, "rd_teleporter_guy", 0, false, &choices);
        assert_eq!(main_stage(engine, &c), 0, "{:?}", t.texts);
        assert_eq!(carried(engine, &c, "slug2_crystal_ball"), 0);
        no_errors(engine);
    });
}

#[test]
fn tiffy_declined_leaves_the_quest_unstarted() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "rd_teleporter_guy", 0, true, &["The Slug Menace.", "Not Right Now"]);
        assert_eq!(main_stage(engine, &c), 0, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn tiffy_asks_for_a_report_once_started() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "rd_teleporter_guy", STARTED, true, &["The Slug Menace."]);
        assert!(t.said("Greetings, Player. Anything to report?") || t.said("Anything to report?"), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), STARTED);
        no_errors(engine);
    });
}

#[test]
fn oniall_first_talk_moves_to_the_met_stage() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "slug2_oniall", STARTED, true, &["That's enough for now."]);
        assert!(t.said("I see Sir Tiffy still has his fun with the Initiates."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), MET_ONIALL, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn oniall_important_people_moves_to_the_asked_stage() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let choices = ["Who are the important people in Witchaven?", "That's enough for now."];
        let (c, t) = talk(engine, "slug2_oniall", MET_ONIALL, true, &choices);
        assert!(t.said("Firstly go speak to Mayor Hobb."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), ASKED_PEOPLE, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn oniall_tells_the_mission() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "slug2_oniall", ASKED_PEOPLE, true, &["What's the mission?", "That's enough for now."]);
        assert!(t.said("Anything new to report?"), "{:?}", t.texts);
        assert!(t.said("Well, I started to notice something about three weeks ago."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), ASKED_PEOPLE);
        no_errors(engine);
    });
}

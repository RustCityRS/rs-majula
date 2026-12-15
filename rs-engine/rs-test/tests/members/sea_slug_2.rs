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
const SHRINE_TASK: i32 = 4;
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
        & 0xff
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

fn slug2_bits(engine: &Engine, client: &HarnessClient, shift: u32, width: u32) -> i32 {
    let v = engine.cache.varps.get_by_debugname("quest_slug2").unwrap().id;
    let raw = engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int();
    (raw >> shift) & ((1 << width) - 1)
}

/// The three investigation bits (11 to 13) and the Hobb scan (17 and 18), over the main stage.
fn set_progress(engine: &mut Engine, client: &HarnessClient, stage: i32, tracks: i32, scan: i32) {
    set_var(engine, client, "quest_slug2", stage | (tracks << 11) | (scan << 17));
}

fn track(engine: &Engine, client: &HarnessClient) -> i32 {
    slug2_bits(engine, client, 11, 3)
}

fn scan_mayor(engine: &Engine, client: &HarnessClient) -> i32 {
    slug2_bits(engine, client, 17, 2)
}

#[test]
fn hobb_first_talk_sets_his_track_and_the_savant_asks_for_a_scan() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let choices = ["I'm here to relax.", "Nothing at the moment thanks."];
        let (c, t) = talk(engine, "slug2_hobb", ASKED_PEOPLE, true, &choices);
        assert!(t.said("Mayor Eustace Hobb, in fact."), "{:?}", t.texts);
        assert_eq!(track(engine, &c), 0b010, "{:?}", t.texts);
        assert!(t.said("Player, hang on a moment."), "{:?}", t.texts);
        assert_eq!(scan_mayor(engine, &c), 1, "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), ASKED_PEOPLE);
        no_errors(engine);
    });
}

#[test]
fn scanning_the_mayor_gives_the_savants_results() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_hobb", ASKED_PEOPLE, true);
        set_progress(engine, &client, ASKED_PEOPLE, 0b010, 1);
        give(engine, &client, "slug2_crystal_ball");
        let ball = engine.cache.objs.get_by_debugname("slug2_crystal_ball").unwrap().id;
        client.if_button(1, rs_test::names::BACKPACK, 0, ball);
        let t = converse(engine, &mut client, &[], 600);
        assert!(t.said("I'm looking at the scan results now."), "{:?}", t.texts);
        assert!(t.said("I can register two life forms present at his location."), "{:?}", t.texts);
        assert_eq!(scan_mayor(engine, &client), 2, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn maledict_first_talk_sets_his_track() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "slug2_maledict", ASKED_PEOPLE, true, &["That's enough for now."]);
        assert!(t.said("I am Brother Maledict, at your service."), "{:?}", t.texts);
        assert_eq!(track(engine, &c), 0b100, "{:?}", t.texts);
        assert!(t.said("Peace be with you child."), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn maledict_tells_of_the_shrine() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let choices = ["What can you tell me about the shrine?", "That's enough for now."];
        let (_, t) = talk(engine, "slug2_maledict", ASKED_PEOPLE, true, &choices);
        assert!(t.said("Over one hundred and fifty years old in fact."), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn holgart_tells_of_his_boat_and_sets_his_track() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "holgartland", ASKED_PEOPLE, true, &[]);
        assert!(t.said("The Mayor has given it to Jeb Wormwood."), "{:?}", t.texts);
        assert_eq!(track(engine, &c), 0b001, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn jeb_turns_away_a_player_who_has_not_spoken_to_holgart() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, t) = talk(engine, "slug2_jeb", ASKED_PEOPLE, true, &[]);
        assert!(t.said("You are not part of us. Leave us alone."), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn jeb_takes_a_player_who_has_spoken_to_holgart_to_the_platform() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "slug2_jeb", ASKED_PEOPLE, true);
        set_progress(engine, &client, ASKED_PEOPLE, 0b001, 0);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 1500);
        assert!(t.said("Board the boat and we shall depart."), "{:?}", t.texts);
        assert!(t.said("You arrive at the fishing platform."), "{:?}", t.texts);
        let coord = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((coord.x() >> 6, coord.z() >> 6), (43, 51), "{coord:?}");
        no_errors(engine);
    });
}

const NORMAL_VILLAGER: [&str; 5] = [
    "Uh? No... I, Uh, don't feel so good.",
    "Wow, nice shanty.",
    "I think something bad is about to happen.",
    "Have you seen a group of lads around here?",
    "It's nothing stranger. No need to concern yourself.",
];

const GREEN_VILLAGER: [&str; 5] = [
    "So close I can almost hear her.",
    "Soon we will all be together...",
    "You are not with us.",
    "Sunlight...",
    "You know, that seems like less and less of a good idea.",
];

#[test]
fn a_normal_villager_says_one_of_the_sourced_dialogues() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, t) = talk(engine, "slug2_villager3_stage1_multi", ASKED_PEOPLE, true, &[]);
        assert!(NORMAL_VILLAGER.iter().any(|l| t.said(l)), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn a_green_villager_stares_into_space_and_speaks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, t) = talk(engine, "slug2_villager3_stage2_multi", 10, true, &[]);
        assert!(t.said("Their eyes are staring vacantly into space."), "{:?}", t.texts);
        assert!(GREEN_VILLAGER.iter().any(|l| t.said(l)), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn oniall_takes_the_report_and_gives_the_shrine_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "slug2_oniall", ASKED_PEOPLE, true);
        set_progress(engine, &client, ASKED_PEOPLE, 0b111, 2);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["That's enough for now."], 1500);
        assert!(t.said("what have you learned?"), "{:?}", t.texts);
        assert!(t.said("Sounds like this shrine needs a thorough investigation."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &client), SHRINE_TASK, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn oniall_wants_all_three_people_spoken_to_before_the_report() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "slug2_oniall", ASKED_PEOPLE, true);
        set_progress(engine, &client, ASKED_PEOPLE, 0b011, 2);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["That's enough for now."], 1500);
        assert!(!t.said("what have you learned?"), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &client), ASKED_PEOPLE);
        no_errors(engine);
    });
}

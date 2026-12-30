//! The Slug Menace, part 1: Sir Tiffy's start, the Commorb v2 and Col. O'Niall's first talks, as
//! the runescape.wiki transcript Transcript:The Slug Menace gives them. The varp `quest_slug2`
//! carries `slug2_main` in its bits 0 to 13 (cache varpbit, 14 is complete).

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_util::Nid;
use rs_ver::TypeId;
use rs_test::life;
use rs_test::names::com;
use rs_test::runner;
use rs_test::world;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const STARTED: i32 = 1;
const MET_ONIALL: i32 = 2;
const ASKED_PEOPLE: i32 = 3;
const SHRINE_TASK: i32 = 4;
const ENTERED: i32 = 5;
const DOORS_SCANNED: i32 = 6;
const TRANSLATED: i32 = 7;
const TOLD_ONIALL: i32 = 8;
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
fn visitor(engine: &mut Engine, npc: &str, stage: i32, ready: bool) -> (HarnessClient, Nid) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning("slug2_tester").expect("login");
    for _ in 0..10 {
        engine.tick();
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
        engine.tick();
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

// The shrine, the imposing doors, the dead sea slug and Jorral (part 3). The cave tile is 2011's
// mapsquare (36,79); the dungeon's hidden wall is in (42,151).
// The hidden entrance, in the ruin's dungeon; the player stands west of it.
const WALL: (u16, u16) = (42 * 64 + 13, 151 * 64 + 24);
const PASSAGE: (u16, u16) = (36 * 64 + 18, 79 * 64 + 48);
const DOORS: (u16, u16) = (36 * 64 + 44, 79 * 64 + 37);
const BESIDE_DOORS: (u16, u16) = (36 * 64 + 46, 79 * 64 + 36);
const SLUG: (u16, u16) = (36 * 64 + 47, 79 * 64 + 36);

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(name).unwrap_or_else(|| panic!("loc {name}")).id
}

fn jump(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16)) {
    // The section's hobgoblins and giant lobsters would fight a level 3 visitor.
    let hostile: Vec<Nid> = ["hobgoblin_2688", "slug2_giant_lobster"]
        .iter()
        .filter_map(|n| engine.cache.npcs.get_by_debugname(n).map(|t| t.id))
        .flat_map(|id| {
            engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .filter(|n| n.npc.uid.id() == id)
                .map(|n| n.npc.uid.nid())
                .collect::<Vec<_>>()
        })
        .collect();
    for nid in hostile {
        engine.remove_npc(nid);
    }
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    for _ in 0..3 {
        engine.tick();
    }
    life::set(engine.harness_player_mut(client.pid).unwrap(), 99 * life::SCALE);
    client.packets();
}

fn use_loc(engine: &mut Engine, client: &mut HarnessClient, name: &str, at: (u16, u16)) -> rs_test::talk::Conversation {
    let id = loc_id(engine, name);
    client.op_loc(1, at.0, at.1, id);
    let t = converse(engine, client, &[], 40);
    assert!(engine.harness_player(client.pid).is_some(), "player gone: {:?} {:?}", t.messages, t.texts);
    t
}

fn scan(engine: &mut Engine, client: &mut HarnessClient) -> rs_test::talk::Conversation {
    give(engine, client, "slug2_crystal_ball");
    let ball = engine.cache.objs.get_by_debugname("slug2_crystal_ball").unwrap().id;
    client.if_button(1, rs_test::names::BACKPACK, 0, ball);
    let t = converse(engine, client, &[], 40);
    assert!(engine.harness_player(client.pid).is_some(), "player gone: {:?} {:?}", t.messages, t.texts);
    t
}

#[test]
fn pushing_the_wall_before_the_task_finds_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ASKED_PEOPLE, true);
        jump(engine, &mut client, (WALL.0 - 1, WALL.1));
        let t = use_loc(engine, &mut client, "slug2_hidden_entrance", WALL);
        assert!(t.messages.iter().any(|m| m.contains("It looks a bit odd, but not immediately interesting.")), "{:?}", t.messages);
        assert_eq!(slug2_bits(engine, &client, 14, 1), 0);
        assert_eq!(main_stage(engine, &client), ASKED_PEOPLE);
        no_errors(engine);
    });
}

#[test]
fn pushing_the_wall_after_the_task_opens_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", SHRINE_TASK, true);
        jump(engine, &mut client, (WALL.0 - 1, WALL.1));
        let t = use_loc(engine, &mut client, "slug2_hidden_entrance", WALL);
        assert!(t.messages.iter().any(|m| m.contains("The wall creaks open to reveal a hidden entrance!")), "{:?}", t.messages);
        assert_eq!(slug2_bits(engine, &client, 14, 1), 1);
        assert_eq!(main_stage(engine, &client), ENTERED);
        no_errors(engine);
    });
}

#[test]
fn the_open_hidden_entrance_leads_to_the_passage_and_the_savant_asks_for_a_scan() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ENTERED, true);
        set_var(engine, &client, "quest_slug2", ENTERED | (1 << 14));
        jump(engine, &mut client, (WALL.0 - 1, WALL.1));
        let t = use_loc(engine, &mut client, "slug2_hidden_entrance", WALL);
        let coord = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((coord.x(), coord.z()), (PASSAGE.0 + 1, PASSAGE.1), "{coord:?}");
        assert!(t.said("The markings on that door look familiar."), "{:?}", t.texts);
        assert_eq!(slug2_bits(engine, &client, 10, 1), 1);
        no_errors(engine);
    });
}

#[test]
fn the_cave_entrance_leads_back_to_the_ruin_dungeon() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ENTERED, true);
        jump(engine, &mut client, (PASSAGE.0 + 1, PASSAGE.1));
        use_loc(engine, &mut client, "slug2_cave_entrance", PASSAGE);
        let coord = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((coord.x(), coord.z()), (WALL.0 - 1, WALL.1), "{coord:?}");
        no_errors(engine);
    });
}

#[test]
fn opening_the_imposing_doors_burns_for_fifty_life_points() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ENTERED, true);
        jump(engine, &mut client, BESIDE_DOORS);
        let before = life::get(engine, client.pid);
        let t = use_loc(engine, &mut client, "slug2_cave_doors_closed", DOORS);
        assert!(t.messages.iter().any(|m| m.contains("A flash of light springs from the door, burning your hand.")), "{:?}", t.messages);
        assert_eq!(before - life::get(engine, client.pid), 50);
        no_errors(engine);
    });
}

#[test]
fn scanning_far_from_the_doors_asks_to_get_closer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ENTERED, true);
        jump(engine, &mut client, (PASSAGE.0 + 1, PASSAGE.1));
        let t = scan(engine, &mut client);
        assert!(t.messages.iter().any(|m| m.contains("You need to get closer to the doors for the scan to work.")), "{:?}", t.messages);
        assert_eq!(main_stage(engine, &client), ENTERED);
        no_errors(engine);
    });
}

#[test]
fn scanning_the_doors_gives_the_transcription() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ENTERED, true);
        jump(engine, &mut client, BESIDE_DOORS);
        let t = scan(engine, &mut client);
        assert!(t.said("Those glyphs look similar to some ancient Saradomin runes"), "{:?}", t.texts);
        assert!(t.said("The man you need to see is called Jorral."), "{:?}", t.texts);
        assert_eq!(carried(engine, &client, "slug2_transcript"), 1);
        assert_eq!(slug2_bits(engine, &client, 16, 1), 1);
        assert_eq!(main_stage(engine, &client), DOORS_SCANNED);
        no_errors(engine);
    });
}

#[test]
fn taking_the_dead_sea_slug_the_savant_detects_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ENTERED, true);
        jump(engine, &mut client, BESIDE_DOORS);
        let slug = engine.cache.objs.get_by_debugname("slug2_seaslug_young").unwrap().id;
        client.op_obj(3, SLUG.0, SLUG.1, slug);
        let t = converse(engine, &mut client, &[], 600);
        assert_eq!(carried(engine, &client, "slug2_seaslug_young"), 1, "{:?}", t.texts);
        assert!(t.said("I've detected a sea slug on you."), "{:?}", t.texts);
        assert_eq!(slug2_bits(engine, &client, 31, 1), 1);
        no_errors(engine);
    });
}

#[test]
fn jorral_translates_the_transcription() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "makinghistory_jorral", DOORS_SCANNED, true);
        give(engine, &client, "slug2_transcript");
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["Translations"], 2000);
        assert!(t.said("I am the foremost historian in the world."), "{:?}", t.texts);
        assert!(t.said("Mother Mallum"), "{:?}", t.texts);
        assert!(t.said("That was the final piece of the puzzle I needed."), "{:?}", t.texts);
        assert_eq!(carried(engine, &client, "slug2_transcript"), 0);
        assert_eq!(main_stage(engine, &client), TRANSLATED);
        no_errors(engine);
    });
}

#[test]
fn jorral_sends_a_player_without_the_transcription_away() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "makinghistory_jorral", DOORS_SCANNED, true, &["Translations"]);
        assert!(t.said("Well, run along and fetch it then."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), DOORS_SCANNED);
        no_errors(engine);
    });
}

#[test]
fn contacting_the_savant_after_the_doors_talks_of_jorral() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", DOORS_SCANNED, true);
        give(engine, &client, "slug2_crystal_ball");
        let ball = engine.cache.objs.get_by_debugname("slug2_crystal_ball").unwrap().id;
        client.if_button(2, rs_test::names::BACKPACK, 0, ball);
        let t = converse(engine, &mut client, &[], 800);
        assert!(t.said("What did you think of those doors?"), "{:?}", t.texts);
        assert!(t.said("I only hope that Jorral can translate them."), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn contacting_the_savant_after_jorral_repeats_the_history() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", TRANSLATED, true);
        give(engine, &client, "slug2_crystal_ball");
        let ball = engine.cache.objs.get_by_debugname("slug2_crystal_ball").unwrap().id;
        client.if_button(2, rs_test::names::BACKPACK, 0, ball);
        let t = converse(engine, &mut client, &[], 800);
        assert!(t.said("Can you tell me about the Mother Mallum again please?"), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn oniall_hears_of_the_mother_mallum() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "slug2_oniall", TRANSLATED, true, &["That's enough for now."]);
        assert!(t.said("this is worse than we thought."), "{:?}", t.texts);
        assert!(t.said("it might be worth speaking to that priest of Saradomin."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), TOLD_ONIALL, "{:?}", t.texts);
        no_errors(engine);
    });
}

// Part 4: Maledict's pages and the sea slug glue.
const ASKED_PAGES: i32 = 9;
const HAS_FRAGMENTS: i32 = 10;
const HAS_GLUE: i32 = 11;
const DESK: (u16, u16) = (42 * 64 + 20, 51 * 64 + 30);

fn give_at(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, id, 1);
}

/// Fills the backpack with bones, leaving `free` empty slots at the end.
fn leave_free(engine: &mut Engine, client: &HarnessClient, free: usize) {
    for slot in 0..(28 - free) as u16 {
        give_at(engine, client, slot, "bones");
    }
}

fn empty_pack(engine: &mut Engine, client: &HarnessClient) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let inv = engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap();
    inv.clear();
}

#[test]
fn maledict_cutscene_asks_for_the_three_pages() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "slug2_maledict", TOLD_ONIALL, true, &[]);
        assert!(t.said("Welcome to the family, Brother Maledict."), "{:?}", t.texts);
        assert!(t.said("Because the three pages pertaining to the shrine's history have been stolen."), "{:?}", t.texts);
        assert!(t.said("It is imperative that you find them."), "{:?}", t.texts);
        assert!(t.said("Peace be with you."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), ASKED_PAGES, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn maledict_after_the_cutscene_talks_of_family() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "slug2_maledict", ASKED_PAGES, true, &[]);
        assert!(t.said("The joys of family are not to be underestimated child."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), ASKED_PAGES);
        no_errors(engine);
    });
}

#[test]
fn the_desk_is_locked_before_the_pages_are_asked_for() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_maledict", TOLD_ONIALL, true);
        jump(engine, &mut client, (DESK.0, DESK.1 - 1));
        let t = use_loc(engine, &mut client, "slug2_mayors_desk", DESK);
        assert!(t.messages.iter().any(|m| m.contains("The desk appears to be locked.")), "{:?}", t.messages);
        assert_eq!(carried(engine, &client, "slug2_page1"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_desk_gives_page_one_once_and_then_is_empty() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_maledict", ASKED_PAGES, true);
        jump(engine, &mut client, (DESK.0, DESK.1 - 1));
        let t = pick_desk(engine, &mut client);
        assert!(
            t.messages.iter().any(|m| m.contains("You open the locked drawer and find a page of Maledict's holy book.")),
            "{:?}",
            t.messages
        );
        assert_eq!(carried(engine, &client, "slug2_page1"), 1);
        let t = use_loc(engine, &mut client, "slug2_mayors_desk", DESK);
        assert!(t.messages.iter().any(|m| m.contains("The desk is empty.")), "{:?}", t.messages);
        assert_eq!(carried(engine, &client, "slug2_page1"), 1);
        no_errors(engine);
    });
}

#[test]
fn the_desk_gives_nothing_to_a_full_backpack() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_maledict", ASKED_PAGES, true);
        leave_free(engine, &client, 0);
        jump(engine, &mut client, (DESK.0, DESK.1 - 1));
        let t = pick_desk(engine, &mut client);
        assert!(t.messages.iter().any(|m| m.contains("However, you have no inventory space to store it.")), "{:?}", t.messages);
        assert_eq!(carried(engine, &client, "slug2_page1"), 0);
        no_errors(engine);
    });
}

#[test]
fn lovecraft_gives_page_two() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "slug2_lovecraft", ASKED_PAGES, true, &[]);
        assert!(t.said("Sure, here you go."), "{:?}", t.texts);
        assert_eq!(carried(engine, &c, "slug2_page2"), 1, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn oniall_gives_the_three_fragments() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "slug2_oniall", ASKED_PAGES, true, &[]);
        assert!(t.said("Because you seek the last page of Maledict's holy book."), "{:?}", t.texts);
        for frag in ["slug2_page4a", "slug2_page4b", "slug2_page4c"] {
            assert_eq!(carried(engine, &c, frag), 1, "{frag} {:?}", t.texts);
        }
        assert_eq!(main_stage(engine, &c), HAS_FRAGMENTS);
        no_errors(engine);
    });
}

#[test]
fn oniall_wants_three_free_spaces_for_the_fragments() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "slug2_oniall", ASKED_PAGES, true);
        leave_free(engine, &client, 2);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 1500);
        assert!(t.said("Well, you'll need to free up space for three items in your backpack first."), "{:?}", t.texts);
        assert_eq!(carried(engine, &client, "slug2_page4a"), 0);
        assert_eq!(main_stage(engine, &client), ASKED_PAGES);
        no_errors(engine);
    });
}

#[test]
fn swamp_paste_on_a_fragment_is_refused_by_the_savant() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", HAS_FRAGMENTS, true);
        give_at(engine, &client, 0, "swamppaste");
        give_at(engine, &client, 1, "slug2_page4a");
        let paste = engine.cache.objs.get_by_debugname("swamppaste").unwrap().id;
        let frag = engine.cache.objs.get_by_debugname("slug2_page4a").unwrap().id;
        client.if_button_t(rs_test::names::BACKPACK, 0, paste, rs_test::names::BACKPACK, 1, frag);
        let t = converse(engine, &mut client, &[], 800);
        assert!(t.said("Please don't use oil-rich swamp paste on an ancient parchment."), "{:?}", t.texts);
        assert_eq!(carried(engine, &client, "swamppaste"), 1);
        assert_eq!(carried(engine, &client, "slug2_page4a"), 1);
        no_errors(engine);
    });
}

#[test]
fn bailey_without_a_slug_sends_the_player_away() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "bailey", HAS_FRAGMENTS, true);
        empty_pack(engine, &client);
        give_at(engine, &client, 0, "slug2_page4a");
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 1500);
        assert!(t.said("Waaaaah!"), "{:?}", t.texts);
        assert!(t.said("Well, get back to me when you have."), "{:?}", t.texts);
        assert_eq!(carried(engine, &client, "slug2_slug_paste"), 0);
        assert_eq!(main_stage(engine, &client), HAS_FRAGMENTS);
        no_errors(engine);
    });
}

#[test]
fn bailey_makes_the_glue_from_the_dead_slug() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "bailey", HAS_FRAGMENTS, true);
        give_at(engine, &client, 0, "slug2_seaslug_young");
        give_at(engine, &client, 1, "slug2_seaslug_young");
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 2000);
        assert!(t.said("Right, I'll get cooking."), "{:?}", t.texts);
        assert!(t.said("That should do the trick."), "{:?}", t.texts);
        assert_eq!(carried(engine, &client, "slug2_seaslug_young"), 0);
        assert_eq!(carried(engine, &client, "slug2_slug_paste"), 1);
        assert_eq!(main_stage(engine, &client), HAS_GLUE);
        no_errors(engine);
    });
}

#[test]
fn bailey_on_the_platform_after_jorral_warns_of_the_lobsters() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, t) = talk(engine, "bailey", TOLD_ONIALL, true, &[]);
        assert!(t.said("What brings you back out here?"), "{:?}", t.texts);
        assert!(t.said("Those dratted slugs have been joined by giant lobsters!"), "{:?}", t.texts);
        no_errors(engine);
    });
}

// Part 5: the page puzzle (interfaces 460 and 462). The pieces' state is held in the temp varps
// slug2_piece_1 to 3, packed x + 32 y + 1024 rotation + 4096 flipped + 8192 shown (x and y 8 is the
// middle, one step either way is 1), and slug2_piece_sel is the selected piece (1 to 3).
const HAS_PAGE: i32 = 12;
const PIECE_SOLVED: i32 = 8 + 32 * 8 + 8192;

fn pack_piece(x: i32, y: i32, rot: i32, flip: i32) -> i32 {
    x + 32 * y + 1024 * rot + 4096 * flip + 8192
}

fn control(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    client.if_button(
        1,
        com(&format!("slug2_ressembling_torn_paper_controll:{name}")),
        u16::MAX,
        TypeId::NULL,
    );
    for _ in 0..2 {
        engine.tick();
    }
}

fn open_puzzle(engine: &mut Engine) -> HarnessClient {
    let (mut client, _) = visitor(engine, "slug2_oniall", HAS_GLUE, true);
    empty_pack(engine, &client);
    give_at(engine, &client, 0, "slug2_slug_paste");
    give_at(engine, &client, 1, "slug2_page4a");
    give_at(engine, &client, 2, "slug2_page4b");
    give_at(engine, &client, 3, "slug2_page4c");
    let glue = engine.cache.objs.get_by_debugname("slug2_slug_paste").unwrap().id;
    let frag = engine.cache.objs.get_by_debugname("slug2_page4b").unwrap().id;
    client.if_button_t(rs_test::names::BACKPACK, 0, glue, rs_test::names::BACKPACK, 2, frag);
    for _ in 0..4 {
        engine.tick();
    }
    client
}

fn var_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int()
}

#[test]
fn glue_on_a_fragment_opens_the_puzzle_scrambled() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let client = open_puzzle(engine);
        assert_eq!(var_of(engine, &client, "slug2_piece_sel"), 1);
        for p in ["slug2_piece_1", "slug2_piece_2", "slug2_piece_3"] {
            assert_ne!(var_of(engine, &client, p), PIECE_SOLVED, "{p} starts out of place");
            assert_eq!(var_of(engine, &client, p) / 8192, 1, "{p} starts shown");
        }
        assert_eq!(carried(engine, &client, "slug2_slug_paste"), 1);
        assert_eq!(main_stage(engine, &client), HAS_GLUE);
        no_errors(engine);
    });
}

#[test]
fn glue_without_the_glue_stage_opens_nothing() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", HAS_FRAGMENTS, true);
        empty_pack(engine, &client);
        give_at(engine, &client, 0, "slug2_slug_paste");
        give_at(engine, &client, 1, "slug2_page4a");
        let glue = engine.cache.objs.get_by_debugname("slug2_slug_paste").unwrap().id;
        let frag = engine.cache.objs.get_by_debugname("slug2_page4a").unwrap().id;
        client.if_button_t(rs_test::names::BACKPACK, 0, glue, rs_test::names::BACKPACK, 1, frag);
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(var_of(engine, &client, "slug2_piece_sel"), 0);
        no_errors(engine);
    });
}

#[test]
fn moving_a_piece_into_place_joins_the_page() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = open_puzzle(engine);
        // Pieces 1 and 2 in place, piece 3 one step right of its place.
        set_var(engine, &client, "slug2_piece_1", PIECE_SOLVED);
        set_var(engine, &client, "slug2_piece_2", PIECE_SOLVED);
        set_var(engine, &client, "slug2_piece_3", pack_piece(9, 8, 0, 0));
        control(engine, &mut client, "slug2_select3");
        assert_eq!(var_of(engine, &client, "slug2_piece_sel"), 3);
        control(engine, &mut client, "slug2_move_left");
        assert_eq!(var_of(engine, &client, "slug2_piece_3"), PIECE_SOLVED);
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(carried(engine, &client, "slug2_page3"), 1);
        assert_eq!(carried(engine, &client, "slug2_page4a"), 0);
        assert_eq!(carried(engine, &client, "slug2_page4b"), 0);
        assert_eq!(carried(engine, &client, "slug2_page4c"), 0);
        assert_eq!(carried(engine, &client, "slug2_slug_paste"), 0);
        assert_eq!(main_stage(engine, &client), HAS_PAGE);
        no_errors(engine);
    });
}

#[test]
fn rotate_and_flip_turn_the_selected_piece() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = open_puzzle(engine);
        set_var(engine, &client, "slug2_piece_1", pack_piece(3, 4, 0, 0));
        set_var(engine, &client, "slug2_piece_sel", 1);
        control(engine, &mut client, "slug2_rotate_button");
        assert_eq!(var_of(engine, &client, "slug2_piece_1"), pack_piece(3, 4, 1, 0));
        control(engine, &mut client, "slug2_flip_button");
        assert_eq!(var_of(engine, &client, "slug2_piece_1"), pack_piece(3, 4, 1, 1));
        control(engine, &mut client, "slug2_move_up");
        assert_eq!(var_of(engine, &client, "slug2_piece_1"), pack_piece(3, 3, 1, 1));
        control(engine, &mut client, "slug2_hide1");
        assert_eq!(var_of(engine, &client, "slug2_piece_1") / 8192, 0);
        no_errors(engine);
    });
}

#[test]
fn a_piece_out_of_place_leaves_the_stage_and_items() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = open_puzzle(engine);
        set_var(engine, &client, "slug2_piece_1", PIECE_SOLVED);
        set_var(engine, &client, "slug2_piece_2", PIECE_SOLVED);
        // Rotated, so a move into the middle is still not a fit.
        set_var(engine, &client, "slug2_piece_3", pack_piece(9, 8, 2, 0));
        control(engine, &mut client, "slug2_select3");
        control(engine, &mut client, "slug2_move_left");
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(carried(engine, &client, "slug2_page3"), 0);
        assert_eq!(carried(engine, &client, "slug2_page4a"), 1);
        assert_eq!(carried(engine, &client, "slug2_slug_paste"), 1);
        assert_eq!(main_stage(engine, &client), HAS_GLUE);
        no_errors(engine);
    });
}

// Part 6: shaping the five blank runes from the pages and empowering them at the altars.
// Transcript:The Slug Menace, "Crafting the runes". The failure rates have no source, so the
// tests loop until each outcome shows.
const ALL_RUNES: i32 = 13;

fn stack_at(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str, count: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, id, count);
}

/// (page, its iop, the rune it shapes)
const SHAPES: [(&str, u8, &str); 5] = [
    ("slug2_page1", 2, "earth"),
    ("slug2_page1", 3, "air"),
    ("slug2_page2", 2, "fire"),
    ("slug2_page2", 3, "water"),
    ("slug2_page3", 2, "mind"),
];

/// A player at stage 12 with a pack of `page`, the chisel, the Commorb v2 and 60 rune essence.
fn shaper(engine: &mut Engine, page: &str, chisel: bool, orb: bool, essence: &str) -> HarnessClient {
    let (client, _) = visitor(engine, "slug2_oniall", HAS_PAGE, true);
    empty_pack(engine, &client);
    give_at(engine, &client, 0, page);
    if chisel {
        give_at(engine, &client, 1, "chisel");
    }
    if orb {
        give_at(engine, &client, 2, "slug2_crystal_ball");
    }
    if !essence.is_empty() {
        stack_at(engine, &client, 3, essence, 60);
    }
    client
}

fn shape_once(engine: &mut Engine, client: &mut HarnessClient, page: &str, op: u8) -> Vec<String> {
    let id = engine.cache.objs.get_by_debugname(page).unwrap().id;
    client.if_button(op, rs_test::names::BACKPACK, 0, id);
    let t = converse(engine, client, &[], 40);
    t.messages
}

#[test]
fn each_page_shapes_its_blank_rune_and_eats_essence() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (page, op, rune) in SHAPES {
            let blank = format!("slug2_rune_{rune}_blank");
            let mut client = shaper(engine, page, true, true, "blankrune");
            let mut tries = 0;
            let mut said = Vec::new();
            let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
            while carried(engine, &client, &blank) == 0 {
                tries += 1;
                assert!(tries <= 50, "{page} op {op}: no blank {rune} rune in 50 tries: {said:?}");
                said = shape_once(engine, &mut client, page, op);
            }
            assert!(
                said.iter().any(|m| m == "You manage to shape the rune essence into the desired shape."),
                "{said:?}"
            );
            assert_eq!(carried(engine, &client, &blank), 1);
            assert_eq!(carried(engine, &client, "blankrune"), 60 - tries, "one essence per try");
            assert_eq!(carried(engine, &client, page), 1, "the page is kept");
            let gained = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING] - xp;
            assert_eq!(gained, 20, "2 crafting xp for the shaping that worked, none for a failed one");
            assert_eq!(main_stage(engine, &client), HAS_PAGE);
            no_errors(engine);
        }
    });
}

#[test]
fn pure_essence_shapes_too() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = shaper(engine, "slug2_page3", true, true, "blankrune_high");
        let mut tries = 0;
        while carried(engine, &client, "slug2_rune_mind_blank") == 0 {
            tries += 1;
            assert!(tries <= 50);
            shape_once(engine, &mut client, "slug2_page3", 2);
        }
        assert_eq!(carried(engine, &client, "blankrune_high"), 60 - tries);
        no_errors(engine);
    });
}

#[test]
fn a_failed_shaping_breaks_the_essence() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = shaper(engine, "slug2_page3", true, true, "blankrune");
        // `made` counts the successes before the first failure.
        for made in 0..60 {
            let said = shape_once(engine, &mut client, "slug2_page3", 2);
            if said.iter().any(|m| m == "You attempt to craft the stone but fail, destroying the essence.") {
                assert_eq!(carried(engine, &client, "slug2_rune_mind_blank"), made);
                no_errors(engine);
                return;
            }
        }
        panic!("60 shapings never failed");
    });
}

#[test]
fn shaping_needs_essence_chisel_and_commorb() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = shaper(engine, "slug2_page3", true, true, "");
        let said = shape_once(engine, &mut client, "slug2_page3", 2);
        assert!(said.iter().any(|m| m == "You need some rune essence to be able to craft the rune."), "{said:?}");
        for (chisel, orb) in [(false, true), (true, false)] {
            let mut client = shaper(engine, "slug2_page3", chisel, orb, "blankrune");
            for _ in 0..5 {
                shape_once(engine, &mut client, "slug2_page3", 2);
            }
            assert_eq!(carried(engine, &client, "blankrune"), 60, "chisel {chisel} orb {orb}");
            assert_eq!(carried(engine, &client, "slug2_rune_mind_blank"), 0);
        }
        // Before the page is joined the quest is not at the runes.
        let (mut client, _) = visitor(engine, "slug2_oniall", HAS_GLUE, true);
        empty_pack(engine, &client);
        give_at(engine, &client, 0, "slug2_page3");
        give_at(engine, &client, 1, "chisel");
        give_at(engine, &client, 2, "slug2_crystal_ball");
        stack_at(engine, &client, 3, "blankrune", 60);
        for _ in 0..5 {
            shape_once(engine, &mut client, "slug2_page3", 2);
        }
        assert_eq!(carried(engine, &client, "blankrune"), 60);
        no_errors(engine);
    });
}

/// (rune, altar loc, altar x z, a tile inside its temple)
type Altar = (&'static str, &'static str, (u16, u16), (u16, u16));
const ALTARS: [Altar; 5] = [
    ("air", "air_altar", (2843, 4833), (2841, 4830)),
    ("mind", "mind_altar", (2785, 4840), (2793, 4829)),
    ("water", "water_altar", (3483, 4835), (3494, 4832)),
    ("earth", "earth_altar", (2657, 4840), (2657, 4830)),
    ("fire", "altar_2482", (2584, 4837), (2577, 4846)),
];

fn use_on_altar(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    slot: u16,
    altar: (&str, (u16, u16)),
) -> Vec<String> {
    let loc = loc_id(engine, altar.0);
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    client.op_loc_t(altar.1.0, altar.1.1, loc, rs_test::names::BACKPACK, slot, id);
    let mut said = Vec::new();
    for _ in 0..12 {
        engine.tick();
        said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
    }
    said
}

fn at_altar(engine: &mut Engine, client: &HarnessClient, inside: (u16, u16)) {
    engine.harness_telejump(client.pid, inside.0, 0, inside.1);
    for _ in 0..3 {
        engine.tick();
    }
}

#[test]
fn each_blank_rune_is_empowered_at_its_altar() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (rune, altar, at, inside) in ALTARS {
            let blank = format!("slug2_rune_{rune}_blank");
            let done = format!("slug2_rune_{rune}");
            let (mut client, _) = visitor(engine, "slug2_oniall", HAS_PAGE, true);
            empty_pack(engine, &client);
            at_altar(engine, &client, inside);
            let mut said = Vec::new();
            let mut tries = 0;
            let xp = engine.harness_player(client.pid).unwrap().stats.xp[RUNECRAFT];
            while carried(engine, &client, &done) == 0 {
                tries += 1;
                assert!(tries <= 60, "{rune}: never empowered: {said:?}");
                stack_at(engine, &client, 0, &blank, 1);
                said = use_on_altar(engine, &mut client, &blank, 0, (altar, at));
            }
            assert!(said.iter().any(|m| m == &format!("You manage to empower the required {rune} rune.")), "{said:?}");
            assert_eq!(carried(engine, &client, &blank), 0);
            let gained = engine.harness_player(client.pid).unwrap().stats.xp[RUNECRAFT] - xp;
            assert_eq!(gained, 20 * tries, "2 runecrafting xp an attempt");
            assert_eq!(main_stage(engine, &client), HAS_PAGE, "one rune is not all five");
            no_errors(engine);
        }
    });
}

#[test]
fn a_failed_empowering_destroys_the_blank_rune() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, altar, at, inside) = ALTARS[0];
        let (mut client, _) = visitor(engine, "slug2_oniall", HAS_PAGE, true);
        empty_pack(engine, &client);
        at_altar(engine, &client, inside);
        for _ in 0..60 {
            stack_at(engine, &client, 0, "slug2_rune_air_blank", 1);
            let said = use_on_altar(engine, &mut client, "slug2_rune_air_blank", 0, (altar, at));
            if said.iter().any(|m| m == "You attempt to empower the rune but fail, destroying the essence.") {
                assert_eq!(carried(engine, &client, "slug2_rune_air_blank"), 0);
                assert_eq!(carried(engine, &client, "slug2_rune_air"), 0);
                no_errors(engine);
                return;
            }
        }
        panic!("60 empowerings never failed");
    });
}

#[test]
fn a_blank_rune_on_the_wrong_altar_stays_blank() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, altar, at, inside) = ALTARS[1];
        let (mut client, _) = visitor(engine, "slug2_oniall", HAS_PAGE, true);
        empty_pack(engine, &client);
        stack_at(engine, &client, 0, "slug2_rune_air_blank", 1);
        at_altar(engine, &client, inside);
        use_on_altar(engine, &mut client, "slug2_rune_air_blank", 0, (altar, at));
        assert_eq!(carried(engine, &client, "slug2_rune_air_blank"), 1);
        assert_eq!(carried(engine, &client, "slug2_rune_air"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_fifth_empowered_rune_sets_the_last_stage() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, altar, at, inside) = ALTARS[4];
        let (mut client, _) = visitor(engine, "slug2_oniall", HAS_PAGE, true);
        empty_pack(engine, &client);
        for (i, r) in ["air", "mind", "water", "earth"].iter().enumerate() {
            stack_at(engine, &client, i as u16, &format!("slug2_rune_{r}"), 1);
        }
        at_altar(engine, &client, inside);
        let mut tries = 0;
        while carried(engine, &client, "slug2_rune_fire") == 0 {
            tries += 1;
            assert!(tries <= 60, "never empowered");
            stack_at(engine, &client, 4, "slug2_rune_fire_blank", 1);
            use_on_altar(engine, &mut client, "slug2_rune_fire_blank", 4, (altar, at));
        }
        assert_eq!(main_stage(engine, &client), ALL_RUNES);
        no_errors(engine);
    });
}

// Part 7: the empowered runes on the imposing doors, the Slug Prince, the Mother Mallum and Sir
// Tiffy's report (runescape.wiki Transcript:The Slug Menace, "The sealed evil"). The cache's
// `slug2_queen_door` (quest_slug2 bits 24 and 25) is the fight's progress: 0 before, 1 once the
// cutscene has begun, 2 once the Prince is dead.
const RUNE_NAMES: [&str; 5] = ["earth", "air", "fire", "water", "mind"];
const QUEEN_DOOR_SHIFT: u32 = 24;

fn prince(engine: &Engine) -> Option<Nid> {
    let id = engine.cache.npcs.get_by_debugname("slug2_the_slug_prince").unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| n.npc.uid.nid())
}

fn runes_in_pack(engine: &mut Engine, client: &HarnessClient) {
    empty_pack(engine, client);
    for (i, r) in RUNE_NAMES.iter().enumerate() {
        stack_at(engine, client, i as u16, &format!("slug2_rune_{r}"), 1);
    }
}

/// Uses the rune in `slot` on the imposing doors and runs the conversation it starts.
fn rune_on_doors(engine: &mut Engine, client: &mut HarnessClient, slot: u16) -> rs_test::talk::Conversation {
    let loc = loc_id(engine, "slug2_cave_doors_closed");
    let obj = engine.cache.objs.get_by_debugname(&format!("slug2_rune_{}", RUNE_NAMES[slot as usize])).unwrap().id;
    client.op_loc_t(DOORS.0, DOORS.1, loc, rs_test::names::BACKPACK, slot, obj);
    // A quiet rune (no dialogue) would idle through the whole run and log the player out.
    let t = converse(engine, client, &[], if slot < 4 { 30 } else { 400 });
    assert!(engine.harness_player(client.pid).is_some(), "player gone at slot {slot}: {:?} {:?} prince {}", t.messages, t.texts, prince(engine).is_some());
    t
}

#[test]
fn opening_the_doors_with_all_runes_carried_still_burns() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ALL_RUNES, true);
        runes_in_pack(engine, &client);
        jump(engine, &mut client, BESIDE_DOORS);
        let before = life::get(engine, client.pid);
        let t = use_loc(engine, &mut client, "slug2_cave_doors_closed", DOORS);
        assert!(t.messages.iter().any(|m| m.contains("burning your hand")), "{:?}", t.messages);
        assert_eq!(before - life::get(engine, client.pid), 50);
        assert_eq!(main_stage(engine, &client), ALL_RUNES);
        assert!(prince(engine).is_none(), "no Prince from a plain Open");
        no_errors(engine);
    });
}

#[test]
fn the_last_rune_on_the_doors_starts_the_cutscene_and_the_prince_comes() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ALL_RUNES, true);
        runes_in_pack(engine, &client);
        jump(engine, &mut client, BESIDE_DOORS);
        for slot in 0..4u16 {
            let t = rune_on_doors(engine, &mut client, slot);
            assert!(!t.said("Ah, so good of you to finally join us"), "{:?}", t.texts);
            assert!(prince(engine).is_none());
            assert_eq!(slug2_bits(engine, &client, 19 + slot as u32, 1), 1, "rune {slot} used");
        }
        let t = rune_on_doors(engine, &mut client, 4);
        assert!(t.said("Ah, so good of you to finally join us Slug2 Tester."), "{:?}", t.texts);
        assert!(t.said("Behold, the beauteous visage of our beloved Prince."), "{:?}", t.texts);
        assert!(t.said("Sadly for you, this will be the last thing you ever see."), "{:?}", t.texts);
        let nid = prince(engine).expect("the Slug Prince is there");
        let hp = rs_pack::types::NpcStat::Hitpoints as usize;
        // runescape.wiki Slug Prince rev 554027 (2011-05-12): 710 life points.
        assert_eq!(engine.get_npc_mut(nid).unwrap().npc.stats.levels[hp], 710);
        assert_eq!(main_stage(engine, &client), ALL_RUNES);
        assert_eq!(slug2_bits(engine, &client, QUEEN_DOOR_SHIFT, 2), 1);
        for r in RUNE_NAMES {
            assert_eq!(carried(engine, &client, &format!("slug2_rune_{r}")), 0, "{r} rune spent");
        }
        no_errors(engine);
    });
}

#[test]
fn killing_the_prince_plays_the_mother_mallum_and_sends_the_player_to_falador() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ALL_RUNES, true);
        world::ready_to_fight(&mut client);
        runes_in_pack(engine, &client);
        jump(engine, &mut client, BESIDE_DOORS);
        for slot in 0..5u16 {
            rune_on_doors(engine, &mut client, slot);
        }
        let nid = prince(engine).expect("the Prince");
        let hp = rs_pack::types::NpcStat::Hitpoints as usize;
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[hp] = 1;
        let mut said = Vec::new();
        for _ in 0..600 {
            life::set(engine.harness_player_mut(client.pid).unwrap(), 99 * life::SCALE);
            if prince(engine).is_none() {
                break;
            }
            client.op_npc(2, nid);
            let t = converse(engine, &mut client, &[], 4);
            said.extend(t.texts);
        }
        let t = converse(engine, &mut client, &[], 600);
        said.extend(t.texts);
        let said = rs_test::talk::Conversation { texts: said, ..Default::default() };
        assert!(prince(engine).is_none(), "the Prince died");
        assert!(said.said("No! Do you realize what you have done?"), "{:?}", said.texts);
        assert!(said.said("Calm yourself, my child."), "{:?}", said.texts);
        assert!(said.said("Initiating emergency teleport."), "{:?}", said.texts);
        assert!(said.said("I think you'd better talk to Sir Tiffy about this."), "{:?}", said.texts);
        assert_eq!(main_stage(engine, &client), ALL_RUNES);
        assert_eq!(slug2_bits(engine, &client, QUEEN_DOOR_SHIFT, 2), 2);
        let (x, z) = {
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            (c.x(), c.z())
        };
        assert!((2990..=3015).contains(&x) && (3365..=3390).contains(&z), "Falador Park: {x},{z}");
        no_errors(engine);
    });
}

#[test]
fn sir_tiffy_completes_the_quest_after_the_prince() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "rd_teleporter_guy", ALL_RUNES, true);
        // The Prince is dead: the progress the death scene leaves.
        let v = engine.cache.varps.get_by_debugname("quest_slug2").unwrap().id;
        let raw = engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int();
        set_var(engine, &client, "quest_slug2", raw | (2 << QUEEN_DOOR_SHIFT));
        let qp = |engine: &Engine, c: &HarnessClient| {
            let v = engine.cache.varps.get_by_debugname("qp").unwrap().id;
            engine.harness_player(c.pid).unwrap().vars.get(v.g2()).as_int()
        };
        // The harness player's qp varp starts unrecounted: set what the other quests count.
        set_var(engine, &client, "qp", 3);
        let before = qp(engine, &client);
        let xp = |engine: &mut Engine, c: &HarnessClient| {
            let stats = &engine.harness_player(c.pid).unwrap().stats;
            [CRAFTING, RUNECRAFT, THIEVING].map(|skill| stats.xp[skill])
        };
        let xp_before = xp(engine, &client);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["The Slug Menace."], 1500);
        assert!(t.said("Sir Tiffy, it's all gone horribly wrong!"), "{:?}", t.texts);
        assert!(t.said("Well, they tricked me into opening the prison that kept their Queen imprisoned."), "{:?}", t.texts);
        assert!(t.said("Ta ta, old bean."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &client), 14);
        let scroll = t.texts.join(" ");
        for line in [
            "You have completed The Slug Menace",
            "1 Quest Point",
            "3,500 Crafting XP",
            "3,500 Runecrafting XP",
            "3,500 Thieving XP",
            "Promotion to Proselyte.",
        ] {
            assert!(scroll.contains(line), "{line}: {:?}", t.texts);
        }
        assert_eq!(qp(engine, &client) - before, 1, "1 quest point");
        // 3500 each (spec quests/sea_slug_2.toml reward-reward-3), stored in tenths.
        let gained: Vec<_> = xp(engine, &client).iter().zip(xp_before).map(|(a, b)| a - b).collect();
        assert_eq!(gained, [35_000; 3], "crafting, runecrafting, thieving xp");
        no_errors(engine);
    });
}

#[test]
fn sir_tiffy_waits_for_a_report_while_the_prince_lives() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "rd_teleporter_guy", ALL_RUNES, true);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["The Slug Menace."], 1500);
        assert!(t.said("Not yet, sir, but I'm working on it."), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &client), ALL_RUNES);
        no_errors(engine);
    });
}

/// The runes are spent once, so a fight lost to a death or a logout has to be reachable again.
#[test]
fn opening_the_doors_mid_fight_brings_one_prince_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", ALL_RUNES, true);
        let v = engine.cache.varps.get_by_debugname("quest_slug2").unwrap().id;
        let raw = engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int();
        set_var(engine, &client, "quest_slug2", raw | (1 << QUEEN_DOOR_SHIFT));
        jump(engine, &mut client, BESIDE_DOORS);
        assert!(prince(engine).is_none());
        let id = engine.cache.npcs.get_by_debugname("slug2_the_slug_prince").unwrap().id;
        for _ in 0..2 {
            let t = use_loc(engine, &mut client, "slug2_cave_doors_closed", DOORS);
            assert!(!t.messages.iter().any(|m| m.contains("burning your hand")), "{:?}", t.messages);
            let princes = engine.npc_list.npcs.iter().flatten().filter(|n| n.npc.uid.id() == id).count();
            assert_eq!(princes, 1);
            life::set(engine.harness_player_mut(client.pid).unwrap(), 99 * life::SCALE);
        }
        no_errors(engine);
    });
}

/// Searches the Mayor's desk until the lock gives.
fn pick_desk(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    for _ in 0..40 {
        let t = use_loc(engine, client, "slug2_mayors_desk", DESK);
        if !t.messages.iter().any(|m| m == DESK_FAIL) {
            return t;
        }
    }
    panic!("40 picks all failed");
}

const DESK_FAIL: &str = "You try and pick the lock on the drawer but fail.";

#[test]
fn the_desk_lock_can_beat_the_pick() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_maledict", ASKED_PAGES, true);
        jump(engine, &mut client, (DESK.0, DESK.1 - 1));
        for _ in 0..40 {
            let t = use_loc(engine, &mut client, "slug2_mayors_desk", DESK);
            if t.messages.iter().any(|m| m == DESK_FAIL) {
                assert_eq!(carried(engine, &client, "slug2_page1"), 0);
                no_errors(engine);
                return;
            }
            empty_pack(engine, &client);
        }
        panic!("40 picks never failed");
    });
}

#[test]
fn a_chisel_on_rune_essence_breaks_it_into_shards() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, "slug2_oniall", 0, true);
        empty_pack(engine, &client);
        give_at(engine, &client, 0, "blankrune");
        give_at(engine, &client, 1, "chisel");
        let id = |engine: &Engine, name: &str| engine.cache.objs.get_by_debugname(name).unwrap().id;
        let (essence, chisel) = (id(engine, "blankrune"), id(engine, "chisel"));
        client.if_button_t(
            rs_test::names::BACKPACK,
            1,
            chisel,
            rs_test::names::BACKPACK,
            0,
            essence,
        );
        let mut said = Vec::new();
        for _ in 0..3 {
            engine.tick();
            said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(said.iter().any(|m| m == "You break up the rune essence into shards."), "{said:?}");
        assert_eq!(carried(engine, &client, "blankrune"), 0);
        assert_eq!(carried(engine, &client, "rune_shards"), 1);
        assert_eq!(carried(engine, &client, "chisel"), 1);
        no_errors(engine);
    });
}

/// The orb's op `op` clicked from a pack holding only it: the messages and the text shown.
fn orb(engine: &mut Engine, stage: i32, op: u8, in_combat: bool) -> Conversation {
    let (mut client, _) = visitor(engine, "slug2_oniall", stage, true);
    empty_pack(engine, &client);
    give_at(engine, &client, 0, "slug2_crystal_ball");
    if in_combat {
        set_var(engine, &client, "lastcombat", 1_000_000_000);
    }
    let id = engine.cache.objs.get_by_debugname("slug2_crystal_ball").unwrap().id;
    client.if_button(op, rs_test::names::BACKPACK, 0, id);
    converse(engine, &mut client, &[], 60)
}

#[test]
fn scanning_with_nothing_to_scan_says_so() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let t = orb(engine, STARTED, 1, false);
        assert!(t.messages.iter().any(|m| m == "You have nothing to scan for..."), "{:?}", t.messages);
        let t = orb(engine, STARTED, 1, true);
        assert!(t.messages.iter().any(|m| m == "You can't use the orb while you're in combat!"), "{:?}", t.messages);
        no_errors(engine);
    });
}

#[test]
fn contacting_outside_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let t = orb(engine, 0, 2, false);
        assert!(t.messages.iter().any(|m| m == "Your Comm Orb remains dark."), "{:?}", t.messages);
        let t = orb(engine, 14, 2, false);
        assert!(t.said("Nothing thanks Savant. I was just checking if this thing still worked!"), "{:?}", t.texts);
        assert!(t.said("You really shouldn't waste my time like this"), "{:?}", t.texts);
        no_errors(engine);
    });
}

/// View on the quest list's row (questlist_v4:quests) and the journal's first line (qj1).
const QUEST_LIST: i32 = 190 << 16 | 18;
const SLUG_MENACE: i32 = 95;
const JOURNAL_LINE_1: u32 = 275 << 16 | 16;

/// The journal as sent, a line each, and the same with its tags off and its lines joined.
fn journal(engine: &mut Engine, stage: i32, tracks: i32, ready: bool) -> (Vec<String>, String) {
    let (mut client, _) = visitor(engine, "slug2_oniall", stage, ready);
    set_var(engine, &client, "quest_slug2", stage | tracks << 11);
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(SLUG_MENACE);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    let lines: Vec<String> = (0..49)
        .filter_map(|line| texts.iter().find(|(c, _)| *c == JOURNAL_LINE_1 + line))
        .map(|(_, t)| t.clone())
        .collect();
    let mut plain = String::new();
    let mut tag = false;
    for ch in lines.join(" ").chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => plain.push(ch),
            _ => {}
        }
    }
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    (lines, plain)
}

/// Whether the journal line holding `text` is struck through.
fn struck(lines: &[String], text: &str) -> bool {
    lines
        .iter()
        .find(|l| l.contains(text))
        .unwrap_or_else(|| panic!("no line {text}: {lines:?}"))
        .contains("<str>")
}

#[test]
fn the_journal_before_the_quest_lists_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (lines, plain) = journal(engine, 0, 0, false);
        for text in [
            "I can start this quest by speaking to Sir Tiffy Cashien in Falador Park.",
            "Minimum requirements:",
            "Level 30 Crafting.",
            "Level 30 Thieving.",
            "Level 30 Runecrafting.",
            "Level 30 Slayer.",
            "I need to have completed the following quests:",
            "Wanted!",
            "Sea Slug",
        ] {
            assert!(plain.contains(text), "{text}: {plain}");
        }
        assert!(struck(&lines, "Wanted!"));
        assert!(!struck(&lines, "Sea Slug"));
        assert!(!struck(&lines, "Level 30 Crafting."));
        let (lines, _) = journal(engine, 0, 0, true);
        assert!(struck(&lines, "Sea Slug"));
        assert!(struck(&lines, "Level 30 Crafting."));
        no_errors(engine);
    });
}

#[test]
fn the_journal_follows_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_, plain) = journal(engine, STARTED, 0, true);
        assert!(plain.contains("I am to report to Col. O'Niall in Witchaven, East of Ardougne."), "{plain}");
        let (lines, plain) = journal(engine, ASKED_PEOPLE, 1, true);
        assert!(plain.contains("He recommends I speak to the following people:"), "{plain}");
        assert!(struck(&lines, "Holgart."));
        assert!(!struck(&lines, "Brother Maledict."));
        let (_, plain) = journal(engine, DOORS_SCANNED, 7, true);
        assert!(plain.contains("Savant has given me a transcript of the glyphs"), "{plain}");
        let (lines, plain) = journal(engine, TRANSLATED, 7, true);
        assert!(plain.contains("Savant has revealed that the Mother Mallum is behind that strange door."), "{plain}");
        assert!(!struck(&lines, "Savant has revealed"));
        let (_, plain) = journal(engine, HAS_FRAGMENTS, 7, true);
        assert!(plain.contains("I wonder if swamp paste can stick it back together?"), "{plain}");
        let (_, plain) = journal(engine, 14, 7, true);
        assert!(plain.contains("QUEST COMPLETE!"), "{plain}");
        no_errors(engine);
    });
}

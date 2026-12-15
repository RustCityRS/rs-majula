//! Grim Tales at 647 (`quests/quest_grim`): Sylas's start, his brush-off before the player has
//! the requirements, and his talk once the quest is done. Cache 786 has the quest
//! (`grim_quest`, varpbit bits 0-7 of `grim_main`: 0, 1 and 60) and Sylas in n45_52; the
//! requirements and the transcript are the 2011 wiki's quest page (revid 535624, 2011-05-21)
//! and the quest's transcript page.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_engine::counters::{self, COUNTERS};
use rs_test::life;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// `^grim_not_started`, `^grim_started`, `^grim_complete`.
const NOT_STARTED: i32 = 0;
const STARTED: i32 = 1;
const COMPLETE: i32 = 60;

/// Witch's House's `^ball_complete`.
const BALL_COMPLETE: i32 = 7;

const FARMING: usize = 19;
const HERBLORE: usize = 15;
const THIEVING: usize = 17;
const AGILITY: usize = 16;
const WOODCUTTING: usize = 8;

fn varp_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp_id(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp_id(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// `grim_quest`: bits 0-7 of `grim_main`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "grim_main") & 0xFF
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let rest = varp(engine, client, "grim_main") & !0xFF;
    set_varp(engine, client, "grim_main", rest | value);
}

fn set_levels(engine: &mut Engine, client: &HarnessClient, levels: [(usize, i32); 5]) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (skill, level) in levels {
        player.stats.levels[skill] = level as u16;
        player.stats.base_levels[skill] = level as u16;
    }
}

/// The five levels the quest asks for, `short` below one of them.
fn requirements(engine: &mut Engine, client: &HarnessClient, short: Option<usize>) {
    let mut levels = [
        (FARMING, 45),
        (HERBLORE, 52),
        (THIEVING, 58),
        (AGILITY, 59),
        (WOODCUTTING, 71),
    ];
    if let Some(skill) = short {
        for l in levels.iter_mut().filter(|l| l.0 == skill) {
            l.1 -= 1;
        }
    }
    set_levels(engine, client, levels);
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    client
}

/// Talks to Sylas, taking `choices`.
fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    talk_for(engine, client, choices, 300)
}

/// As [`talk`], for at most `ticks`: a talk with nothing to say must not idle the player out.
fn talk_for(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
    ticks: usize,
) -> Conversation {
    let want = engine
        .cache
        .npcs
        .get_by_debugname("grim_sylas")
        .expect("no npc grim_sylas")
        .id;
    let (nid, x, z, size) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
                i16::from(n.npc.pathing.size),
            )
        })
        .next()
        .expect("Sylas is spawned");
    let at = [(size, 0i16), (-1, 0), (0, size), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside Sylas");
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, ticks);
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "script errors: {errors:?}; {:?}", talk.texts);
    assert!(
        engine.harness_player(client.pid).is_some(),
        "the player was gone after {:?} {:?}",
        talk.texts,
        talk.messages
    );
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "the transcript has {line:?}; {:?}", t.texts);
    }
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

/// Before the requirements, Sylas has no time; the stage stays 0, whichever requirement is
/// short.
#[test]
fn sylas_brushes_off_a_player_short_of_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_short");
        set_varp(engine, &client, "ballquest", BALL_COMPLETE);
        for short in [FARMING, HERBLORE, THIEVING, AGILITY, WOODCUTTING] {
            requirements(engine, &client, Some(short));
            let t = talk(engine, &mut client, &[]);
            says(
                &t,
                &["Can't talk! Things to collect, magic beans to plant!"],
            );
            assert!(!t.said("Beans, my friend"), "no start: {:?}", t.texts);
            assert_eq!(stage(engine, &client), NOT_STARTED, "short {short}");
        }
        // Every level, but Witch's House not done.
        requirements(engine, &client, None);
        set_varp(engine, &client, "ballquest", BALL_COMPLETE - 1);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &["Can't talk! Things to collect, magic beans to plant!"],
        );
        assert_eq!(stage(engine, &client), NOT_STARTED, "Witch's House not done");
        no_errors(engine);
    });
}

/// With every requirement, Sylas offers the beans and the quest starts; the menu he gives
/// afterwards loops until "I should be off, I think.".
#[test]
fn sylas_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_start");
        set_varp(engine, &client, "ballquest", BALL_COMPLETE);
        requirements(engine, &client, None);
        let t = talk(
            engine,
            &mut client,
            &[
                "What do you need the feather for?",
                "How do I find Grimgnash again?",
                "What's the other item I need to find?",
                "Do you have any weird items in your collection?",
                "I should be off, I think.",
            ],
        );
        says(
            &t,
            &[
                "Sylas is the name.",
                "Beans, my friend! Beans!",
                "I want a griffin feather.",
                "It is for my collection of magical items and trinkets",
                "he can be found in his nest, atop White Wolf Mountain.",
                "I know of a dwarf named Rupert the Beard",
                "horn-less Unicorn!",
                "Best of luck then, my friend.",
            ],
        );
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// After the quest Sylas thanks the player for the golden goblin.
#[test]
fn sylas_after_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_done");
        set_stage(engine, &client, COMPLETE);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Good to see you again.",
                "Thank you for finding the golden goblin for me.",
            ],
        );
        assert_eq!(stage(engine, &client), COMPLETE);
        no_errors(engine);
    });
}

// ---- Part 2: Grimgnash and the feather ----

fn grim_obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = grim_obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .expect("the player is still on")
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn give_feather(engine: &mut Engine, client: &HarnessClient) {
    let o = grim_obj(engine, "grim_griffin_feather");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(0, o, 1);
}

/// Full life points: 647 takes hits off `%life_points`, and a run of pecks must not kill the
/// player.
fn full_life(engine: &mut Engine, client: &HarnessClient) {
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.stats.levels[3] = 99;
    p.stats.base_levels[3] = 99;
    life::set(p, 99 * life::SCALE);
}

/// Talks to the first spawned npc named `name`, standing beside it.
fn talk_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let want = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id;
    let (nid, x, z, size) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
                i16::from(n.npc.pathing.size),
            )
        })
        .next()
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let at = [(size, 0i16), (-1, 0), (0, size), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    settle(engine, client, 3);
    let faults = counters::get(&COUNTERS.script_errors);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "script errors: {errors:?}; {:?}", talk.texts);
    let faults = counters::get(&COUNTERS.script_errors) - faults;
    let player = engine.harness_player(client.pid).expect("the player is on");
    let open: Vec<u16> = (0..1000u16).filter(|i| player.is_interface_open(*i)).collect();
    assert!(
        talk.unanswered.is_some() || open.is_empty() || talk.texts.len() > 7,
        "{faults} script errors; player {:?} npc at {:?} size {size} stood {:?}; open interfaces {open:?} after {:?} {:?} packets {:?}",
        (player.pathing.coord.x(), player.pathing.coord.z()),
        (x, z),
        at,
        talk.texts,
        talk.messages,
        talk.packets.iter().rev().take(14).map(|(o, p)| (*o, p.len())).collect::<Vec<_>>()
    );
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

const STORY: [&str; 7] = [
    "I heard you were a great and mighty Griffin!",
    "There once was a graveyard filled with undead.",
    "There lived a skeleton named Skullrot.",
    "Skullrot was insane!",
    "Skullrot hungrily grabbed the gnome's hair.",
    "Started to strangle the poor gnome.",
    "He saw a big axe leaning on the wall.",
];

/// A wrong answer in the story costs 100-200 life points and the story is not told.
#[test]
fn grimgnash_pecks_a_wrong_answer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_peck");
        set_stage(engine, &client, STARTED);
        full_life(engine, &client);
        let before = life::get(engine, client.pid);
        let t = talk_npc(
            engine,
            &mut client,
            "grim_grimgnash",
            &["I have come for your magic feather!"],
        );
        says(&t, &["Grimgnash's feather? Human come to steal feather?"]);
        let lost = before - life::get(engine, client.pid);
        assert!((100..=200).contains(&lost), "the peck took {lost}");
        assert_eq!(varp(engine, &client, "grim_second") >> 20 & 1, 0);
        no_errors(engine);
    });
}

/// The right story puts Grimgnash to sleep, a feather comes off the pile and Sylas takes it.
#[test]
fn the_story_puts_grimgnash_to_sleep_and_sylas_takes_the_feather() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_story");
        set_stage(engine, &client, STARTED);
        full_life(engine, &client);
        let before = life::get(engine, client.pid);
        let t = talk_npc(engine, &mut client, "grim_grimgnash", &STORY);
        says(
            &t,
            &[
                "Grimgnash like stories!",
                "Yes, insane! Grimgnash like that word!",
                "Zzzzzz.....zzzz.....zzz...",
                "It looks like that did the trick.",
            ],
        );
        assert_eq!(life::get(engine, client.pid), before, "no peck");
        assert_eq!(varp(engine, &client, "grim_second") >> 20 & 1, 1, "asleep");

        // The pile is next to his nest, at (2864,3510).
        engine.harness_telejump(client.pid, 2864, 0, 3509);
        settle(engine, &mut client, 3);
        let pile = engine.cache.locs.get_by_debugname("grim_feather_pile").unwrap().id;
        client.op_loc(1, 2864, 3510, pile);
        let t = converse(engine, &mut client, &[], 40);
        says(&t, &["You quickly take a feather while Grimgnash is sleeping."]);
        assert_eq!(held(engine, &client, "grim_griffin_feather"), 1);

        let t = talk(engine, &mut client, &["I should be off, I think."]);
        says(
            &t,
            &[
                "I have Grimgnash's feather for you.",
                "Ah! Good work. Let me take that from you then.",
            ],
        );
        assert_eq!(held(engine, &client, "grim_griffin_feather"), 0);
        assert_eq!(varp(engine, &client, "grim_second") >> 22 & 1, 1, "given");
        no_errors(engine);
    });
}

/// A player with no feather to give gets no hand-over.
#[test]
fn sylas_wants_the_feather_only_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_once");
        set_stage(engine, &client, STARTED);
        give_feather(engine, &client);
        let t = talk(engine, &mut client, &["I should be off, I think."]);
        says(&t, &["Ah! Good work."]);
        give_feather(engine, &client);
        let t = talk_for(engine, &mut client, &["I should be off, I think."], 40);
        assert!(!t.said("Ah! Good work."), "{:?}", t.texts);
        assert_eq!(held(engine, &client, "grim_griffin_feather"), 1);
        no_errors(engine);
    });
}

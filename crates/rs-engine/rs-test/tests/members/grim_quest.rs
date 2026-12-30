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
use crate::client_packet;
use client_packet::ClientPacket;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_util::Nid;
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
        engine.tick();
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
    talk_npc_on(engine, client, name, choices, 0)
}

/// As [`talk_npc`], on height level `level`.
fn talk_npc_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
    level: u8,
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
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    // The npc stands still for the talk: a wander step walks the player after it and ends the talk.
    for active in engine.npc_list.npcs.iter_mut().flatten().filter(|n| n.npc.uid.nid() == nid) {
        active.npc.default_mode = rs_pack::types::NpcMode::None;
        active.npc.interaction.target_op = Some(rs_pack::types::NpcMode::None as u8);
        active.npc.wander_range = 0;
    }
    rs_test::world::calm(engine, x, z, 12);
    engine.harness_telejump(client.pid, at.0, level, at.1);
    settle(engine, client, 3);
    let faults = counters::get(&COUNTERS.script_errors);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "script errors: {errors:?}; {:?}", talk.texts);
    let faults = counters::get(&COUNTERS.script_errors) - faults;
    let player = engine.harness_player(client.pid).unwrap_or_else(|| {
        panic!("the player was gone: npc at {:?}, stood {at:?}, after {:?} {:?}", (x, z), talk.texts, talk.messages)
    });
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

// ---- Part 3: Rupert's tower and Miazrqa ----

fn bits(engine: &Engine, client: &HarnessClient, name: &str, lo: u32, n: u32) -> i32 {
    (varp(engine, client, name) >> lo) & ((1 << n) - 1)
}

fn set_bits(engine: &mut Engine, client: &HarnessClient, name: &str, lo: u32, n: u32, v: i32) {
    let mask = ((1 << n) - 1) << lo;
    let rest = varp(engine, client, name) & !mask;
    set_varp(engine, client, name, rest | (v << lo));
}

/// `grim_dwarfquest`: bits 14-18 of `grim_main`.
fn dwarfquest(engine: &Engine, client: &HarnessClient) -> i32 {
    bits(engine, client, "grim_main", 14, 5)
}

fn set_dwarfquest(engine: &mut Engine, client: &HarnessClient, v: i32) {
    set_bits(engine, client, "grim_main", 14, 5, v);
}

/// `grim_beard_climb`: bits 8-10 of `grim_second`.
fn beard(engine: &Engine, client: &HarnessClient) -> i32 {
    bits(engine, client, "grim_second", 8, 3)
}

fn pos(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn click_loc(engine: &mut Engine, client: &mut HarnessClient, op: u8, at: (u16, u8, u16), loc: &str, choices: &[&str]) -> Conversation {
    let id = engine.cache.locs.get_by_debugname(loc).unwrap_or_else(|| panic!("no loc {loc}")).id;
    client.op_loc(op, at.0, at.2, id);
    let t = converse(engine, client, choices, 120);
    settle(engine, client, 8);
    no_errors(engine);
    t
}

/// A click that opens no dialogue: a few ticks, so the idle logout does not take the player.
fn click_quick(engine: &mut Engine, client: &mut HarnessClient, op: u8, at: (u16, u8, u16), loc: &str) {
    let id = engine.cache.locs.get_by_debugname(loc).unwrap_or_else(|| panic!("no loc {loc}")).id;
    client.op_loc(op, at.0, at.2, id);
    let mut said: Vec<String> = Vec::new();
    for _ in 0..12 {
        engine.tick();
        said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
    }
    eprintln!("click {loc} op {op} at {at:?}: now {:?} said {said:?}", pos(engine, client));
    no_errors(engine);
}

fn stand(engine: &mut Engine, client: &mut HarnessClient, x: u16, level: u8, z: u16) {
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// W: the crumbling wall at the back of the courtyard needs 58 Thieving.
#[test]
fn the_crumbling_wall_needs_58_thieving() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_wall");
        set_stage(engine, &client, STARTED);
        requirements(engine, &client, Some(THIEVING));
        stand(engine, &mut client, 2972, 0, 3462);
        click_quick(engine, &mut client, 1, (2971, 0, 3462), "grim_watchtower_courtyard_wall_jump");
        assert_eq!(pos(engine, &client), (2972, 0, 3462), "57 Thieving stays outside");
        requirements(engine, &client, None);
        click_quick(engine, &mut client, 1, (2971, 0, 3462), "grim_watchtower_courtyard_wall_jump");
        assert_eq!(pos(engine, &client), (2970, 0, 3462), "58 Thieving climbs over");
    });
}

/// T: the first talk into the drain pipe.
#[test]
fn the_drain_pipe_talks_first() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_pipe1");
        set_stage(engine, &client, STARTED);
        stand(engine, &mut client, 2966, 0, 3464);
        let t = click_loc(engine, &mut client, 1, (2966, 0, 3465), "grim_watchtower_03_pipe", &[]);
        says(
            &t,
            &[
                "I say! Where on Gielinor did that voice come from?",
                "Rupert the Beard. At your service, old fruit.",
                "Hey, what's that noise over there? Is someone there?",
                "You need to find a way up to speak to me privately, old boot!",
                "Right! Let me have a think, then!",
            ],
        );
        assert_eq!(bits(engine, &client, "grim_main", 19, 1), 1, "dwarfspoken");
        assert_eq!(dwarfquest(engine, &client), 1);
    });
}

/// T: the second talk, the climb-up branch and "Is there anything up there that can help?"
/// puts the beard out; the climb takes 59 Agility (W).
#[test]
fn the_drain_pipe_lets_down_the_beard_and_the_player_climbs_it() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_pipe2");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 1);
        set_bits(engine, &client, "grim_main", 19, 1, 1);
        requirements(engine, &client, Some(AGILITY));
        stand(engine, &mut client, 2966, 0, 3464);
        let path = ["I could try and climb up.", "Is there anything up there that can help?"];
        let t = click_loc(engine, &mut client, 1, (2966, 0, 3465), "grim_watchtower_03_pipe", &path);
        says(
            &t,
            &[
                "Jolly good show, old bean! What do you suggest?",
                "Rupert, Rupert, let down your beard!",
                "Ah ha ha! Excellent idea, old tomato! Here it comes then!",
            ],
        );
        assert_eq!(beard(engine, &client), 2, "beard out");
        assert_eq!(pos(engine, &client).1, 0, "58 Agility stays below");

        requirements(engine, &client, None);
        stand(engine, &mut client, 2966, 0, 3464);
        let t = click_loc(engine, &mut client, 1, (2966, 0, 3465), "grim_watchtower_03_pipe", &[]);
        says(&t, &["Hello? Rupert?", "Climb up to speak to me!", "Up my beard of course!"]);
        stand(engine, &mut client, 2968, 0, 3463);
        click_quick(engine, &mut client, 1, (2968, 0, 3464), "grim_watchtower_beard_bottom_multi");
        assert_eq!(pos(engine, &client).1, 2, "the top of the tower");
    });
}

/// W: climbing the beard takes 59 Agility, as does climbing back down.
#[test]
fn the_beard_climb_needs_59_agility_both_ways() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_beard");
        set_stage(engine, &client, STARTED);
        set_bits(engine, &client, "grim_second", 8, 3, 2);
        requirements(engine, &client, Some(AGILITY));
        stand(engine, &mut client, 2968, 0, 3463);
        click_quick(engine, &mut client, 1, (2968, 0, 3464), "grim_watchtower_beard_bottom_multi");
        assert_eq!(pos(engine, &client).1, 0, "58 Agility stays below");
        requirements(engine, &client, None);
        click_quick(engine, &mut client, 1, (2968, 0, 3464), "grim_watchtower_beard_bottom_multi");
        assert_eq!(pos(engine, &client).1, 2, "59 Agility climbs up");
        assert_eq!(bits(engine, &client, "grim_second", 11, 1), 1, "Rupert is there to talk to");
        requirements(engine, &client, Some(AGILITY));
        stand(engine, &mut client, 2968, 2, 3468);
        click_quick(engine, &mut client, 3, (2968, 2, 3467), "grim_watchtower_south_window_multi");
        assert_eq!(pos(engine, &client).1, 2, "58 Agility stays up");
        requirements(engine, &client, None);
        click_quick(engine, &mut client, 3, (2968, 2, 3467), "grim_watchtower_south_window_multi");
        assert_eq!(pos(engine, &client).1, 0, "59 Agility climbs down");
    });
}

/// T: Rupert in the tower, then his "Ahh, you're back".
#[test]
fn rupert_explains_in_the_tower_and_asks_after_the_princess() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_rupert");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 1);
        set_bits(engine, &client, "grim_main", 19, 1, 1);
        set_bits(engine, &client, "grim_second", 8, 3, 2);
        set_bits(engine, &client, "grim_second", 11, 1, 1);
        let t = talk_npc_on(engine, &mut client, "grim_rupert_intower", &[], 2);
        says(
            &t,
            &[
                "Aha! You made it. Well done, old sausage!",
                "this is her evil second-cousin, twice-removed.",
                "Winkin recently disappeared whilst delivering ogleroots",
                "Ok, let me go and talk to her for you, then.",
                "Excellent! Good show, old spice! Off you go then.",
            ],
        );
        assert_eq!(bits(engine, &client, "grim_main", 28, 1), 1, "dwarfinformed");
        assert_eq!(dwarfquest(engine, &client), 2);
        let t = talk_npc_on(engine, &mut client, "grim_rupert_intower", &[], 2);
        says(
            &t,
            &[
                "Ahh, you're back. Have you spoken to the princess yet, old mushroom?",
                "Oh, no I haven't had a chance yet. I'll be back when I have.",
                "Right you are then, old chestnut.",
            ],
        );
    });
}

/// T: "Reporting to Rupert".
#[test]
fn rupert_hears_the_princess_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_report");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 4);
        set_bits(engine, &client, "grim_main", 20, 1, 1);
        set_bits(engine, &client, "grim_second", 8, 3, 2);
        set_bits(engine, &client, "grim_second", 11, 1, 1);
        let t = talk_npc_on(engine, &mut client, "grim_rupert_intower", &[], 2);
        says(
            &t,
            &[
                "How did it go with the old princess down there?",
                "I have to find a gold pendant of hers",
                "I'll wait here for you.",
            ],
        );
        assert_eq!(dwarfquest(engine, &client), 5);
    });
}

/// T: Miazrqa's four variants, by how far the player is with Rupert.
#[test]
fn miazrqa_talks_by_how_far_the_player_is() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_miaz");
        set_stage(engine, &client, STARTED);
        let t = talk_npc(engine, &mut client, "grim_miazrqa", &[]);
        says(&t, &["I am a princess and I will be spoken to like one."]);

        let mut client = login(engine, "grim_miaz1");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 1);
        set_bits(engine, &client, "grim_main", 19, 1, 1);
        let t = talk_npc(engine, &mut client, "grim_miazrqa", &[]);
        says(&t, &["Was that you making all that noise back there?", "stay away from my dwar"]);

        let mut client = login(engine, "grim_miaz2b");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 2);
        set_bits(engine, &client, "grim_main", 19, 1, 1);
        set_bits(engine, &client, "grim_main", 28, 1, 1);
        let t = talk_npc(engine, &mut client, "grim_miazrqa", &[]);
        says(&t, &["Please make it quick, I am waiting for someone.", "No! Now please leave."]);
    });
}

/// T: inside the tower the princess asks for her second cousin, sets the pendant task and gives
/// the key; a wrong guess ends it.
#[test]
fn miazrqa_sets_the_pendant_task_and_gives_the_key() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_miaz2");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 3);
        set_bits(engine, &client, "grim_main", 19, 1, 1);
        set_bits(engine, &client, "grim_main", 28, 1, 1);
        let t = talk_npc(engine, &mut client, "grim_miazrqa", &["Your first-cousin, once removed?"]);
        says(&t, &["My name is Princess Miazrqa.", "No. You shouldn't guess answers like that."]);
        assert_eq!(dwarfquest(engine, &client), 3, "a wrong guess ends it");

        set_bits(engine, &client, "grim_main", 9, 5, 1);
        let all = [
            "Your second-cousin, twice removed?",
            "I need a key for the house.",
            "I should be off, I think.",
        ];
        let t = talk_npc(engine, &mut client, "grim_miazrqa", &all);
        says(
            &t,
            &[
                "keeps a piano in her basement",
                "If you are able to find the pendant for me, I will let your dwarf friend go.",
                "You may have one of my spare keys.",
                "Very well. Good luck with finding my pendant.",
            ],
        );
        assert_eq!(dwarfquest(engine, &client), 4);
        assert_eq!(bits(engine, &client, "grim_main", 20, 1), 1, "listentoreason");
        assert_eq!(held(engine, &client, "witches_doorkey"), 1);
    });
}

/// T: "if the above dialogue is terminated prematurely", she asks to repeat the last bit.
#[test]
fn miazrqa_repeats_after_a_cut_short_talk() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_miaz3");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 4);
        let t = talk_npc(engine, &mut client, "grim_miazrqa", &["I should be off, I think."]);
        says(
            &t,
            &[
                "Please can you repeat that last bit?",
                "I see. How ghastly. Let me continue.",
                "Very well. Good luck with finding my pendant.",
            ],
        );
        assert_eq!(bits(engine, &client, "grim_main", 20, 1), 1, "listentoreason");
    });
}

/// The journal opened from the quest list's row 125 (`questlist_grim`): the quest's name and, with
/// no sourced line for any stage, no text.
#[test]
fn the_journal_opens_with_no_text() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_journal");
        for state in [NOT_STARTED, STARTED, COMPLETE] {
            set_stage(engine, &client, state);
            client.if_button(
                1,
                rs_test::names::com("questlist_v4:quests"),
                125u16,
                TypeId::NULL,
            );
            let mut texts = Vec::new();
            for _ in 0..3 {
                engine.tick();
                texts.extend(
                    rs_test::talk::settexts(&client.packets())
                        .into_iter()
                        .map(|(_, t)| t),
                );
            }
            engine.harness_close_modal(client.pid);
            texts.retain(|t| !t.is_empty());
            assert_eq!(texts, ["<col=800000>Grim Tales"], "stage {state}");
        }
        no_errors(engine);
    });
}

// ---- Part 4: the witch's house basement and the shrinking potion ----

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: i32) {
    let o = grim_obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count as u32);
}

/// The basement's music stand, the piano, and the witch's mouse hole on the ground floor
/// (maps l45_154 and l45_54).
const STAND: (u16, u8, u16) = (2900, 0, 9875);
const PIANO: (u16, u8, u16) = (2907, 0, 9870);
const MOUSE_HOLE: (u16, u8, u16) = (2903, 0, 3466);

fn key(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    client.if_button(1, com(&format!("grim_piano:{name}")), u16::MAX, TypeId::NULL);
    settle(engine, client, 2);
    no_errors(engine);
}

/// W: the music stand's sheet; taking it empties the stand (the cache's `grim_show_musicsheet`).
#[test]
fn the_music_stand_gives_the_sheet_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_stand");
        set_stage(engine, &client, STARTED);
        stand(engine, &mut client, 2900, 0, 9874);
        click_quick(engine, &mut client, 1, STAND, "grim_music_stand_multi");
        assert_eq!(held(engine, &client, "grim_musicsheet"), 1, "the sheet");
        assert_eq!(bits(engine, &client, "grim_second", 7, 1), 1, "found");
        assert_eq!(bits(engine, &client, "grim_second", 26, 1), 1, "the stand is empty");
    });
}

/// W: the notes are E F E D C with the right hand (upper) then A E G A with the left (lower); the
/// compartment gives the recipe, the to-do list and shrunk ogleroot.
#[test]
fn the_piano_opens_on_the_right_notes_and_gives_the_compartment() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_piano");
        set_stage(engine, &client, STARTED);
        stand(engine, &mut client, 2907, 0, 9871);
        click_quick(engine, &mut client, 1, PIANO, "grim_grandpiano");
        settle(engine, &mut client, 3);
        // A wrong key: nothing opens.
        key(engine, &mut client, "ue");
        assert_eq!(bits(engine, &client, "grim_main", 21, 6), 1, "the first note was taken");
        key(engine, &mut client, "uc");
        assert_eq!(bits(engine, &client, "grim_main", 21, 6), 0, "a wrong note starts again");
        for k in ["ue", "uf", "ue", "ud", "uc", "la", "le", "lg", "la"] {
            key(engine, &mut client, k);
        }
        assert_eq!(bits(engine, &client, "grim_main", 21, 6), 9, "nine notes were played");
        client.if_button(1, com("grim_piano:opencompartment"), u16::MAX, TypeId::NULL);
        settle(engine, &mut client, 2);
        assert_eq!(bits(engine, &client, "grim_main", 27, 1), 1, "the compartment is open");
        client.if_button(1, com("grim_piano:searchcompartment"), u16::MAX, TypeId::NULL);
        settle(engine, &mut client, 2);
        assert_eq!(held(engine, &client, "grim_shrink_recipe"), 1);
        assert_eq!(held(engine, &client, "grim_witch_todolist"), 1);
        assert_eq!(held(engine, &client, "grim_turnip"), 2);
        no_errors(engine);
    });
}

/// W: a wrong note starts the tune again.
#[test]
fn a_wrong_note_does_not_open_the_compartment() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_piano2");
        set_stage(engine, &client, STARTED);
        stand(engine, &mut client, 2907, 0, 9871);
        click_quick(engine, &mut client, 1, PIANO, "grim_grandpiano");
        settle(engine, &mut client, 3);
        for k in ["ue", "uf", "ud", "ud", "uc", "la", "le", "lg", "la"] {
            key(engine, &mut client, k);
        }
        client.if_button(1, com("grim_piano:opencompartment"), u16::MAX, TypeId::NULL);
        settle(engine, &mut client, 2);
        assert_eq!(bits(engine, &client, "grim_main", 27, 1), 0, "still shut");
    });
}

/// W: ogleroot on a vial of tarromin makes the potion; drunk beside the witch's mouse hole it
/// shrinks the player (`grim_small`) into the hole.
#[test]
fn the_shrinking_potion_is_made_and_drunk_at_the_mouse_hole() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_potion");
        set_stage(engine, &client, STARTED);
        requirements(engine, &client, None);
        give(engine, &client, 0, "grim_turnip", 2);
        give(engine, &client, 1, "tarrominvial", 1);
        settle(engine, &mut client, 1);
        let turnip = grim_obj(engine, "grim_turnip");
        let vial = grim_obj(engine, "tarrominvial");
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[HERBLORE];
        client.if_button_t(BACKPACK, 0, turnip, BACKPACK, 1, vial);
        settle(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "grim_shrinking_potion"), 1, "the potion");
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[HERBLORE] - xp;
        assert_eq!(gained, 60, "6 Herblore experience");
        assert_eq!(held(engine, &client, "grim_turnip"), 1, "one ogleroot used");

        // Away from the hole it does nothing.
        stand(engine, &mut client, 2900, 0, 3470);
        let potion = grim_obj(engine, "grim_shrinking_potion");
        let slot = (0..28u16).find(|s| {
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().has_at(*s, potion)
        });
        let slot = slot.expect("the potion's slot");
        client.if_button(1, BACKPACK, slot, potion);
        settle(engine, &mut client, 3);
        assert_eq!(bits(engine, &client, "grim_second", 12, 1), 0, "not small away from the hole");

        stand(engine, &mut client, 2902, 0, 3467);
        client.if_button(1, BACKPACK, slot, potion);
        settle(engine, &mut client, 6);
        assert_eq!(bits(engine, &client, "grim_second", 12, 1), 1, "small");
        let (x, _, z) = pos(engine, &client);
        assert!((2240..2304).contains(&x) && (5504..5568).contains(&z), "in the mouse hole: {:?}", pos(engine, &client));
        let _ = MOUSE_HOLE;
        no_errors(engine);
    });
}

const HOLE_BASE: (u16, u16) = (2240, 5504);

/// The pendant lies on a high ledge in the mouse hole; taking it sets `grim_have_pendant`.
#[test]
fn the_pendant_is_taken_from_the_mouse_hole() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_pend");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 4);
        let at = (HOLE_BASE.0 + 39, 3, HOLE_BASE.1 + 51);
        // A mouse's blow would turn the player from the rock.
        world::calm(engine, at.0, at.2, 64);
        stand(engine, &mut client, at.0, 3, at.2 - 1);
        click_quick(engine, &mut client, 1, at, "grim_pendant_multi");
        assert_eq!(held(engine, &client, "grim_pendant"), 1, "the pendant");
        // A second click gives nothing more.
        click_quick(engine, &mut client, 1, at, "grim_pendant_multi");
        assert_eq!(held(engine, &client, "grim_pendant"), 1, "only one pendant");
        no_errors(engine);
    });
}

/// A nail in the hole's wall climbs up a level, and its twin climbs down.
#[test]
fn the_nails_climb_up_and_down() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_nail");
        set_stage(engine, &client, STARTED);
        let up = (HOLE_BASE.0 + 42, 0, HOLE_BASE.1 + 39);
        world::calm(engine, up.0, up.2, 64);
        stand(engine, &mut client, up.0 - 1, 0, up.2);
        click_quick(engine, &mut client, 1, up, "grim_mouse_hole_wall_climb_up");
        assert_eq!(pos(engine, &client).1, 1, "climbed up a level");
        let down = (up.0, 1, up.2);
        click_quick(engine, &mut client, 1, down, "grim_mouse_hole_wall_climb_down");
        assert_eq!(pos(engine, &client).1, 0, "climbed back down");
    });
}

/// T "Returning the pendant": Miazrqa takes it, Rupert is freed (stage 6), and he gives his helmet.
#[test]
fn the_pendant_frees_rupert_who_gives_his_helmet() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_free");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 5);
        give(engine, &client, 0, "grim_pendant", 1);
        settle(engine, &mut client, 1);
        let t = talk_npc(engine, &mut client, "grim_miazrqa", &[]);
        says(
            &t,
            &[
                "I found your pendant, Princess Miazrqa!",
                "Thank you brave adventurer. I will release the dwarf now.",
                "Aha! Sweet freedom!",
            ],
        );
        assert_eq!(held(engine, &client, "grim_pendant"), 0, "she took it");
        assert_eq!(dwarfquest(engine, &client), 6);

        let t = talk_npc_on(engine, &mut client, "grim_rupert_intower", &[], 2);
        says(&t, &["Please could I have the helmet?", "Here you go, old pumpkin."]);
        assert_eq!(held(engine, &client, "grim_helmet"), 1, "the helmet");
        assert_eq!(bits(engine, &client, "grim_second", 23, 1), 1, "given_helmet");
        assert_eq!(dwarfquest(engine, &client), 7);
        no_errors(engine);
    });
}

/// T "Investigation": Miazrqa then Rupert, once the helmet is given.
#[test]
fn the_investigation_talks_go_miazrqa_then_rupert() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_inv");
        set_stage(engine, &client, STARTED);
        set_dwarfquest(engine, &client, 7);
        set_bits(engine, &client, "grim_second", 23, 1, 1);
        // Set since the pendant was handed over: without it Rupert has no Talk-to.
        set_bits(engine, &client, "grim_second", 11, 1, 1);
        let t = talk_npc(engine, &mut client, "grim_miazrqa", &[]);
        says(&t, &["I found out what your cousin is up to.", "You may tell him that I will help in any way that I can."]);
        assert_eq!(dwarfquest(engine, &client), 8);
        let t = talk_npc_on(engine, &mut client, "grim_rupert_intower", &[], 2);
        says(&t, &["I told Miazrqa about what the witch was doing", "And to you, my friend. And to you."]);
        assert_eq!(dwarfquest(engine, &client), 9);
        no_errors(engine);
    });
}

// ---- part 6: Sylas's beans and the beanstalk ----

/// The earth mound's loc (l45_53, 0 41 32) and the tile beside it.
const MOUND: (u16, u8, u16) = (2921, 0, 3424);

/// `grim_stalk_state`: bits 14-17 of `grim_second`.
fn stalk(engine: &Engine, client: &HarnessClient) -> i32 {
    bits(engine, client, "grim_second", 14, 4)
}

/// Uses the item in backpack `slot` on the mound's multiloc.
fn use_on_stalk(engine: &mut Engine, client: &mut HarnessClient, slot: u16, item: &str) {
    let id = engine.cache.locs.get_by_debugname("grim_beanstalk_multi").unwrap().id;
    let obj = grim_obj(engine, item);
    client.op_loc_t(MOUND.0, MOUND.2, id, BACKPACK, slot, obj);
    settle(engine, client, 10);
    no_errors(engine);
}

/// T "Spilling the beans": with feather given and the helmet in hand Sylas takes it, tells the
/// legend and gives the beans.
#[test]
fn sylas_takes_the_helmet_and_gives_the_beans() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_beans");
        set_stage(engine, &client, STARTED);
        set_bits(engine, &client, "grim_second", 22, 1, 1);
        set_bits(engine, &client, "grim_second", 23, 1, 1);
        set_dwarfquest(engine, &client, 9);
        give(engine, &client, 0, "grim_helmet", 1);
        settle(engine, &mut client, 1);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "I managed to get Rupert's helmet for you.",
                "Actually, the beans are almost worthless.",
                "A golden goblin?",
                "Oh, well done! You do pay attention! Good luck!",
                "Thanks...I think I'm going to need it.",
            ],
        );
        assert_eq!(held(engine, &client, "grim_helmet"), 0, "Sylas took the helmet");
        assert_eq!(held(engine, &client, "grim_beans"), 1, "the beans");

        // After planting.
        set_bits(engine, &client, "grim_second", 14, 4, 2);
        let t = talk(engine, &mut client, &[]);
        says(&t, &["I've grown the beans into a huge stalk, as you asked.", "I think a big giant has it at the top of the stalk."]);
        no_errors(engine);
    });
}

/// W: beans in the earth mound with a seed dibber, then water; the signpost reads.
#[test]
fn the_beans_are_planted_and_watered_into_a_stalk() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_plant");
        set_stage(engine, &client, STARTED);
        requirements(engine, &client, None);
        stand(engine, &mut client, 2918, 0, 3424);
        assert_eq!(stalk(engine, &client), 0);
        let t = click_loc(engine, &mut client, 1, (2920, 0, 3424), "grim_signpost", &[]);
        says(&t, &["This earth mound has been magically prepared. Please keep off. Farming strictly prohibited. You have been warned!"]);

        // No dibber: nothing happens.
        give(engine, &client, 1, "grim_beans", 1);
        give(engine, &client, 2, "watering_can_8", 1);
        settle(engine, &mut client, 1);
        use_on_stalk(engine, &mut client, 1, "grim_beans");
        assert_eq!(stalk(engine, &client), 0, "no dibber, no planting");
        give(engine, &client, 0, "dibber", 1);
        settle(engine, &mut client, 1);
        use_on_stalk(engine, &mut client, 1, "grim_beans");
        assert_eq!(stalk(engine, &client), 1, "planted");
        assert_eq!(held(engine, &client, "grim_beans"), 0);
        use_on_stalk(engine, &mut client, 2, "watering_can_8");
        assert_eq!(stalk(engine, &client), 2, "watered into a stalk");
        assert_eq!(held(engine, &client, "watering_can_7"), 1, "the can lost a dose");

        // 59 Agility to climb: 58 stays below.
        requirements(engine, &client, Some(AGILITY));
        click_quick(engine, &mut client, 1, MOUND, "grim_beanstalk_multi");
        assert_eq!(pos(engine, &client).1, 0, "58 Agility stays below");
        assert!(pos(engine, &client).0 > 2900, "still at the mound");
        requirements(engine, &client, None);
        click_quick(engine, &mut client, 1, MOUND, "grim_beanstalk_multi");
        let (x, _, z) = pos(engine, &client);
        assert!((2112..2176).contains(&x) && (5504..5568).contains(&z), "in the clouds: {:?}", pos(engine, &client));
    });
}

/// W: a shrinking potion on the stalk, then any hatchet fells it.
#[test]
fn the_stalk_is_shrunk_and_chopped_down() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_chop");
        set_stage(engine, &client, STARTED);
        requirements(engine, &client, None);
        stand(engine, &mut client, 2918, 0, 3424);
        set_bits(engine, &client, "grim_second", 14, 4, 2);
        give(engine, &client, 0, "grim_shrinking_potion", 1);
        settle(engine, &mut client, 1);
        // T: Sylas takes the goblin first, so the stalk cannot be shrunk before that.
        set_dwarfquest(engine, &client, 10);
        use_on_stalk(engine, &mut client, 0, "grim_shrinking_potion");
        assert_eq!(stalk(engine, &client), 2);
        set_dwarfquest(engine, &client, 11);
        // Not yet shrunk: the hatchet does nothing.
        give(engine, &client, 1, "bronze_axe", 1);
        click_quick(engine, &mut client, 3, MOUND, "grim_beanstalk_multi");
        assert_eq!(stalk(engine, &client), 2);
        use_on_stalk(engine, &mut client, 0, "grim_shrinking_potion");
        assert_eq!(stalk(engine, &client), 3, "shrunk");
        assert_eq!(held(engine, &client, "grim_shrinking_potion"), 0);
        assert_eq!(held(engine, &client, "vial_empty"), 1);
        click_quick(engine, &mut client, 3, MOUND, "grim_beanstalk_multi");
        settle(engine, &mut client, 8);
        assert_eq!(stalk(engine, &client), 4, "felled");
        assert_eq!(bits(engine, &client, "grim_main", 8, 1), 1, "grim_stalk_cut");
        no_errors(engine);
    });
}

// ---- part 7: Glod, the golden goblin and the reward ----

/// W: the fight is in the clouds above the stalk; Glod (1600 life points on his 2011 page) drops
/// two big bones, uncut gems, a watering can and the golden goblin.
#[test]
fn glod_is_fought_and_drops_the_golden_goblin() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_glod");
        set_stage(engine, &client, STARTED);
        requirements(engine, &client, None);
        full_life(engine, &client);
        set_dwarfquest(engine, &client, 10);
        set_bits(engine, &client, "grim_second", 14, 4, 2);
        stand(engine, &mut client, 2918, 0, 3424);
        click_quick(engine, &mut client, 1, MOUND, "grim_beanstalk_multi");
        settle(engine, &mut client, 3);
        let (px, level, pz) = pos(engine, &client);
        assert_eq!(level, 3, "the cloud land is level 3, where the stalk's top stands");
        assert!(!rsmod::is_flagged(px, pz, level, 0x100 | 0x200000), "a walkable tile");
        assert!((2112..2176).contains(&px) && (5504..5568).contains(&pz), "in the clouds");
        let want = engine.cache.npcs.get_by_debugname("grim_glod").expect("no npc grim_glod").id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("Glod appears");
        let n = engine.get_npc(nid).unwrap();
        assert_eq!(n.npc.stats.levels[NpcStat::Hitpoints as usize], 1600, "W: 1600 life points");
        let mut died_at = None;
        for tick in 0..300 {
            full_life(engine, &client);
            let Some(n) = engine.get_npc_mut(nid) else { break };
            let stats = &mut n.npc.stats.levels;
            stats[NpcStat::Hitpoints as usize] = stats[NpcStat::Hitpoints as usize].min(1);
            stats[NpcStat::Defence as usize] = 1;
            died_at = Some((n.npc.pathing.coord.x(), n.npc.pathing.coord.z()));
            if tick % 8 == 0 {
                let mut p = ClientPacket::new();
                p.p1_alt2(0).p2_alt3(nid.int());
                client.send(ClientProt::OpNpc2, &p.finish());
            }
            engine.tick();
            client.packets();
            if bits(engine, &client, "grim_second", 18, 1) == 1 {
                break;
            }
        }
        assert_eq!(bits(engine, &client, "grim_second", 18, 1), 1, "grim_giant_dead");
        settle(engine, &mut client, 6);
        let (x, z) = died_at.expect("Glod stood somewhere");
        let goblin = grim_obj(engine, "grim_golden_goblin");
        client.op_obj(3, x, z, goblin);
        settle(engine, &mut client, 12);
        assert_eq!(held(engine, &client, "grim_golden_goblin"), 1, "picked up at {x},{z} from {px},{level},{pz}");
        no_errors(engine);
    });
}

/// W: "Climb-down" from the top of the stalk.
#[test]
fn the_stalk_is_climbed_down() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_down");
        set_stage(engine, &client, STARTED);
        requirements(engine, &client, None);
        set_bits(engine, &client, "grim_second", 14, 4, 2);
        set_dwarfquest(engine, &client, 11);
        stand(engine, &mut client, 2918, 0, 3424);
        click_quick(engine, &mut client, 1, MOUND, "grim_beanstalk_multi");
        settle(engine, &mut client, 3);
        let glod = engine.cache.npcs.get_by_debugname("grim_glod").unwrap().id;
        assert!(!engine.npc_list.npcs.iter().flatten().any(|n| n.npc.uid.id() == glod), "no second Glod");
        // The stalk's top, l33_86 local 27,14 on level 3.
        let top = engine.cache.locs.get_by_debugname("grim_beanstalk_top_top").unwrap().id;
        client.op_loc(1, 2139, 5518, top);
        settle(engine, &mut client, 14);
        let (px, _, pz) = pos(engine, &client);
        assert_eq!((px, pz), (2918, 3424), "back beside the mound");
        no_errors(engine);
    });
}

/// T "Victory": Sylas takes the goblin, reminds the player, and after the stalk is chopped gives
/// the reward.
#[test]
fn sylas_takes_the_golden_goblin_and_gives_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_win");
        set_stage(engine, &client, STARTED);
        requirements(engine, &client, None);
        set_bits(engine, &client, "grim_second", 22, 1, 1);
        set_bits(engine, &client, "grim_second", 23, 1, 1);
        set_bits(engine, &client, "grim_second", 18, 1, 1);
        set_bits(engine, &client, "grim_second", 14, 4, 2);
        set_dwarfquest(engine, &client, 10);
        give(engine, &client, 0, "grim_golden_goblin", 1);
        settle(engine, &mut client, 1);
        let t = talk(engine, &mut client, &[]);
        says(&t, &["Sylas! I found the golden goblin!", "First, let me take that goblin from you."]);
        assert_eq!(held(engine, &client, "grim_golden_goblin"), 0);
        assert_eq!(dwarfquest(engine, &client), 11);
        let t = talk(engine, &mut client, &[]);
        says(&t, &["Can you remind me what I am doing now?", "Do you have amnesia?"]);
        assert_eq!(stage(engine, &client), STARTED);

        set_bits(engine, &client, "grim_second", 14, 4, 4);
        set_bits(engine, &client, "grim_main", 8, 1, 1);
        let qp = varp(engine, &client, "qp");
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING];
        let t = talk(engine, &mut client, &[]);
        says(&t, &["Have you cut down the stalk?", "It is actually a particularly strong hair-tonic."]);
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), COMPLETE);
        assert_eq!(varp(engine, &client, "qp"), qp + 1);
        assert!(engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING] > xp);
        no_errors(engine);
    });
}

/// `npc_action_delay` in varn.pack: the tick an npc may strike again.
const NPC_ACTION_DELAY: u16 = 5;

/// Keeps a player who does nothing for a while logged in and at full life.
fn stay(engine: &mut Engine, client: &mut HarnessClient) {
    full_life(engine, client);
    let clock = engine.clock;
    engine.harness_player_mut(client.pid).unwrap().last_active = clock;
    client.send(ClientProt::NoTimeout, &[]);
}

/// Climbs to Glod and gives his nid.
fn climb_to_glod(engine: &mut Engine, client: &mut HarnessClient) -> Nid {
    stand(engine, client, 2918, 0, 3424);
    click_quick(engine, client, 1, MOUND, "grim_beanstalk_multi");
    settle(engine, client, 3);
    let want = engine.cache.npcs.get_by_debugname("grim_glod").expect("no npc grim_glod").id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .expect("Glod appears")
}

fn glod_player(engine: &mut Engine, name: &str) -> HarnessClient {
    let client = login(engine, name);
    set_stage(engine, &client, STARTED);
    requirements(engine, &client, None);
    full_life(engine, &client);
    set_dwarfquest(engine, &client, 10);
    set_bits(engine, &client, "grim_second", 14, 4, 2);
    client
}

/// W (2011-05-21): Glod heals himself and drains up to 50 Prayer points at a time.
#[test]
fn glod_heals_himself_and_drains_prayer() {
    const PRAYER: usize = 5;
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = glod_player(engine, "grim_taunt");
        let nid = climb_to_glod(engine, &mut client);
        let (mut healed, mut drained) = (false, false);
        let mut said = Vec::new();
        // He is there for 500 ticks. A blow each tick, so that every special comes in that time.
        // Beside him in the open: the rocks between him and the stalk hold him up (W's safe spots).
        for tick in 0..450 {
            if tick % 10 == 0 {
                let &(x, z) = world::around(engine, nid).first().expect("an open tile by Glod");
                engine.harness_telejump(client.pid, x, 3, z);
            }
            stay(engine, &mut client);
            let p = engine.harness_player_mut(client.pid).unwrap();
            p.stats.levels[PRAYER] = 99;
            p.stats.base_levels[PRAYER] = 99;
            let glod = &mut engine.get_npc_mut(nid).expect("Glod").npc;
            glod.stats.levels[NpcStat::Hitpoints as usize] = 700;
            glod.vars.set(NPC_ACTION_DELAY, VarValue::Int(0));
            engine.tick();
            said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
            healed |= engine.get_npc(nid).expect("Glod").npc.stats.levels[NpcStat::Hitpoints as usize] > 750;
            let left = engine.harness_player(client.pid).expect("on").stats.levels[PRAYER];
            drained |= left < 99;
            assert!(left >= 49, "no more than 50 at once: {left}");
            if healed && drained && said.iter().any(|t| t.contains("lose concentration")) {
                break;
            }
        }
        assert!(healed, "Glod heals");
        assert!(drained, "Prayer is drained: {said:?}");
        assert!(said.iter().any(|t| t.contains("lose concentration")), "{said:?}");
        no_errors(engine);
    });
}

/// W: Glod's Attack and Strength rise if the player leaves and returns.
#[test]
fn glod_is_stronger_when_the_player_returns() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = glod_player(engine, "grim_return");
        let nid = climb_to_glod(engine, &mut client);
        let read = |engine: &Engine| {
            let l = &engine.get_npc(nid).expect("Glod").npc.stats.levels;
            (l[NpcStat::Attack as usize], l[NpcStat::Strength as usize])
        };
        let first = read(engine);
        full_life(engine, &client);
        climb_to_glod(engine, &mut client);
        let again = read(engine);
        assert!(again.0 > first.0 && again.1 > first.1, "{first:?} then {again:?}");
        no_errors(engine);
    });
}

/// W "Mouse" (2011-02-09): 700 life points, aggressive.
#[test]
fn the_giant_mice_have_700_life_points_and_attack() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_mice");
        set_stage(engine, &client, STARTED);
        full_life(engine, &client);
        let want = engine.cache.npcs.get_by_debugname("grim_giant_mouse").expect("mouse").id;
        let (nid, at, lp) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.y() == 0)
            .map(|n| {
                let n = &n.npc;
                (n.uid.nid(), n.pathing.coord, n.stats.levels[NpcStat::Hitpoints as usize])
            })
            .expect("a mouse is spawned");
        assert_eq!(lp, 700);
        // Two tiles from its four by four, on whichever side is open.
        let (x, z) = [(5i16, 1i16), (-2, 1), (1, 5), (1, -2)]
            .map(|(dx, dz)| (at.x().wrapping_add_signed(dx), at.z().wrapping_add_signed(dz)))
            .into_iter()
            .find(|&(x, z)| {
                !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000)
                    && rsmod::has_line_of_sight(0, at.x(), at.z(), x, z, 4, 4, 1, 1, 0)
            })
            .expect("an open tile by the mouse");
        engine.harness_telejump(client.pid, x, 0, z);
        // Its blows, and nobody else's: the player does not strike back.
        set_varp(engine, &client, "option_nodef", 1);
        let mut hurt = false;
        for _ in 0..300 {
            stay(engine, &mut client);
            let start = life::get(engine, client.pid);
            // It strikes as often as it can, so a run of misses does not matter.
            engine.get_npc_mut(nid).expect("the mouse").npc.vars.set(NPC_ACTION_DELAY, VarValue::Int(0));
            engine.tick();
            client.packets();
            hurt |= life::get(engine, client.pid) < start;
            if hurt {
                break;
            }
        }
        assert!(hurt, "a mouse attacks");
        no_errors(engine);
    });
}

/// W: the grates and the way in both lead out, at the player's own size.
#[test]
fn the_mouse_hole_is_left_by_the_entrance_or_a_grate() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_exit");
        set_stage(engine, &client, STARTED);
        // The way in opens to the east, the grate to the west.
        for (x, z, from, loc) in [(35, 24, 36, "grim_mouse_hole_mid"), (43, 47, 42, "grim_mouse_grate_mid")] {
            full_life(engine, &client);
            world::calm(engine, HOLE_BASE.0 + x, HOLE_BASE.1 + z, 32);
            set_bits(engine, &client, "grim_second", 12, 1, 1);
            let at = (HOLE_BASE.0 + x, 0, HOLE_BASE.1 + z);
            stand(engine, &mut client, HOLE_BASE.0 + from, 0, at.2);
            click_quick(engine, &mut client, 1, at, loc);
            assert_eq!(bits(engine, &client, "grim_second", 12, 1), 0, "{loc}: tall again");
            let (px, _, pz) = pos(engine, &client);
            assert!((2880..2944).contains(&px) && (3456..3520).contains(&pz), "{loc}: {px},{pz}");
        }
    });
}

/// W "Magic beans": "You will need to get another bag of beans from Sylas".
#[test]
fn sylas_gives_lost_beans_again() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_rebean");
        set_stage(engine, &client, STARTED);
        set_bits(engine, &client, "grim_second", 22, 1, 1);
        set_bits(engine, &client, "grim_second", 23, 1, 1);
        set_dwarfquest(engine, &client, 10);
        talk_for(engine, &mut client, &[], 20);
        assert_eq!(held(engine, &client, "grim_beans"), 1, "beans again");
        talk_for(engine, &mut client, &[], 20);
        assert_eq!(held(engine, &client, "grim_beans"), 1, "once");
    });
}

/// The piano gives whichever of the recipe and the list is missing.
#[test]
fn the_piano_replaces_one_lost_paper() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_repaper");
        set_stage(engine, &client, STARTED);
        give(engine, &client, 0, "grim_witch_todolist", 1);
        stand(engine, &mut client, 2907, 0, 9871);
        click_quick(engine, &mut client, 1, PIANO, "grim_grandpiano");
        settle(engine, &mut client, 3);
        for k in ["ue", "uf", "ue", "ud", "uc", "la", "le", "lg", "la"] {
            key(engine, &mut client, k);
        }
        for button in ["grim_piano:opencompartment", "grim_piano:searchcompartment"] {
            client.if_button(1, com(button), u16::MAX, TypeId::NULL);
            settle(engine, &mut client, 2);
        }
        assert_eq!(held(engine, &client, "grim_shrink_recipe"), 1, "the recipe again");
        assert_eq!(held(engine, &client, "grim_witch_todolist"), 1, "one list");
    });
}

/// W "Music sheet": destroyed, another is found in the basement. The destroy box has 2011's line.
#[test]
fn a_destroyed_music_sheet_is_back_on_the_stand() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "grim_resheet");
        set_stage(engine, &client, STARTED);
        set_bits(engine, &client, "grim_second", 26, 1, 1);
        give(engine, &client, 0, "grim_musicsheet", 1);
        settle(engine, &mut client, 1);
        let sheet = grim_obj(engine, "grim_musicsheet");
        // The backpack's button 8 is the obj's fifth op, Destroy.
        client.if_button(8, BACKPACK, 0, sheet);
        let mut shown = false;
        for _ in 0..4 {
            engine.tick();
            shown |= client.packets().iter().any(|(_, d)| {
                String::from_utf8_lossy(d).contains("another sheet of music in the witch's basement")
            });
        }
        assert!(shown, "the destroy box's line");
        client.resume_pausebutton(com("confirm_destroy:destroy_yes"), 0xFFFF);
        settle(engine, &mut client, 4);
        assert_eq!(held(engine, &client, "grim_musicsheet"), 0, "destroyed");
        assert_eq!(bits(engine, &client, "grim_second", 26, 1), 0, "back on the stand");
        no_errors(engine);
    });
}

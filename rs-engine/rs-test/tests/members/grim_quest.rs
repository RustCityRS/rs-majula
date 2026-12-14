//! Grim Tales at 647 (`quests/quest_grim`): Sylas's start, his brush-off before the player has
//! the requirements, and his talk once the quest is done. Cache 786 has the quest
//! (`grim_quest`, varpbit bits 0-7 of `grim_main`: 0, 1 and 60) and Sylas in n45_52; the
//! requirements and the transcript are the 2011 wiki's quest page (revid 535624, 2011-05-21)
//! and the quest's transcript page.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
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

/// maps/n45_52.jm2: `0 32 51: grim_sylas`.
const SYLAS: (u16, u16) = (2912, 3379);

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
        player.stats.levels[skill] = level as u8;
        player.stats.base_levels[skill] = level as u8;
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
    let want = engine
        .cache
        .npcs
        .get_by_debugname("grim_sylas")
        .expect("no npc grim_sylas")
        .id;
    let (nid, x, z) = engine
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
            )
        })
        .next()
        .expect("Sylas is spawned");
    assert_eq!((x, z), SYLAS, "Sylas stands where n45_52 puts him");
    let at = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside Sylas");
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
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
                "Ah, Player! Good to see you again.",
                "Thank you for finding the golden goblin for me.",
            ],
        );
        assert_eq!(stage(engine, &client), COMPLETE);
        no_errors(engine);
    });
}

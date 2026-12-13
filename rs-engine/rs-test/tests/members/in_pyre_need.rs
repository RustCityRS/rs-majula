//! In Pyre Need at 2011: quest config 87 (`phoenix_quest_var` 10 to 30), row 146 of the quest
//! list. The priest's lines are the wiki transcript's (oldid 8454380); the rewards are the spec's
//! (1 quest point, 14,400 Firemaking, 12,500 Fletching, 11,556 Crafting xp, 5 phoenix quills).
//! The lair is run by the #testscript labels in quest_in_pyre_need/scripts/pyre_tests.rs2.

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};

static TURN: Mutex<()> = Mutex::new(());

const FLETCHING: usize = 9;
const FIREMAKING: usize = 11;
const CRAFTING: usize = 12;
/// The priest: n35_56 (52, 42), the cave's mouth.
const PRIEST: (u16, u16) = (2292, 3626);

fn varbit_stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine.cache.varps.get_by_debugname("phoenix_main_var").unwrap().id;
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int() & 0x1F
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = engine.cache.varps.get_by_debugname("phoenix_main_var").unwrap().id;
    let old = engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !0x1F) | stage));
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as i32
}

fn login(engine: &mut Engine, name: &str, levels: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    client.packets();
    if levels {
        for stat in [FIREMAKING, CRAFTING, FLETCHING] {
            engine.harness_add_xp(client.pid, stat, 1_700_000);
        }
    }
    if levels {
        // The level-up boxes are read and closed before the priest is spoken to.
        for _ in 0..3 {
            engine.cycle();
        }
        let _ = converse(engine, &mut client, &[], 100);
    }
    engine.harness_telejump(client.pid, PRIEST.0, 0, PRIEST.1 + 1);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    client
}

fn priest(engine: &Engine) -> u16 {
    let want = engine.cache.npcs.get_by_debugname("phoenix_guthix_priest").unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .expect("the priest is spawned")
}

#[test]
fn priest_starts_the_quest_and_hands_over_the_tools() {
    let _t = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pyre_a", true);
        let nid = priest(engine);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Yes, I will help.",
                "Could you tell me about the phoenix's rebirth ritual?",
                "Yes, please give me the tools I need.",
                "No more questions.",
            ],
            600,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("It is the roost of the legendary firebird, the phoenix!"), "{:?} {:?}", talk.texts, talk.unanswered);
        assert!(talk.said("You should now have all the tools you need for the ritual."));
        assert_eq!(varbit_stage(engine, &client), 10);
        for tool in ["secateurs", "knife", "tinderbox"] {
            assert_eq!(held(engine, &client, tool), 1, "{tool}");
        }
    });
}

#[test]
fn priest_will_not_start_it_below_the_levels() {
    let _t = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pyre_b", false);
        let nid = priest(engine);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Yes, I will help."], 600);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(varbit_stage(engine, &client), 0);
    });
}

#[test]
fn priest_ends_it_with_the_reward() {
    let _t = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "pyre_c", true);
        set_stage(engine, &client, 20);
        let before: Vec<i32> = [FIREMAKING, FLETCHING, CRAFTING]
            .iter()
            .map(|&s| engine.harness_player(client.pid).unwrap().stats.xp[s])
            .collect();
        let nid = priest(engine);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 600);
        assert!(talk.said("Here is your reward!"), "{:?} {:?}", talk.texts, talk.unanswered);
        for _ in 0..5 {
            engine.cycle();
        }
        client.packets();
        assert_eq!(varbit_stage(engine, &client), 30);
        // The quills are the reborn phoenix's gift, given before the priest ends it.
        assert_eq!(held(engine, &client, "lore_phoenix_pinion"), 0);
        let after: Vec<i32> = [FIREMAKING, FLETCHING, CRAFTING]
            .iter()
            .map(|&s| engine.harness_player(client.pid).unwrap().stats.xp[s])
            .collect();
        assert_eq!(after[0] - before[0], 144_000);
        assert_eq!(after[1] - before[1], 125_000);
        assert_eq!(after[2] - before[2], 115_560);
    });
}

#[test]
fn the_lair_runs_from_the_cave_mouth_to_the_reborn_phoenix() {
    let _t = runner::take_turn(&TURN);
    let passed = runner::on_loaded_engine(|engine| {
        let labels = runner::discover_labels(
            &runner::content_dir().join("scripts"),
            Some("test_pyre_lair"),
        );
        assert_eq!(labels.len(), 2, "{labels:?}");
        let results: Vec<_> = labels.iter().map(|l| runner::run_label(engine, l)).collect();
        runner::report(&results)
    });
    assert!(passed, "a lair label failed; see the report above");
}

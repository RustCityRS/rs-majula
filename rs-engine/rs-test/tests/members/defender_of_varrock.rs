//! Defender of Varrock at 647 (`quests/quest_defender`, `areas/area_varrock/scripts/captain_rovin.rs2`).
//!
//! Sources: cache 786 (zemo_main 10 = started, 250 = complete; struct 655's requirements,
//! 2 quest points); rs-majula-spec 647/quests/defender_of_varrock.toml (rewards); dialogue from
//! the RS3 wiki transcript (Wayback 2025-08-20), not a dated 2011 source. The stages between 10
//! and 250 are this build's own.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());
const QUEST_INTRO: u16 = 178;
const DEFENCE: usize = 1;
const SMITHING: usize = 13;
const MINING: usize = 14;
const AGILITY: usize = 16;
const HUNTER: usize = 21;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("varp.pack names {name}"))
        .id
        .g2()
}

/// A player beside Captain Rovin with the requirements met (`ready`) and zemo_main at `stage`.
fn visit(engine: &mut Engine, ready: bool, stage: i32) -> HarnessClient {
    let id = engine.cache.npcs.get_by_debugname("captain_rovin").unwrap().id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .expect("Rovin is spawned");
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning("defender").expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    engine.harness_telejump(client.pid, x + 1, y, z);
    let vars: Vec<(u16, i32)> = [
        ("zemo_base1", stage),
        ("squire", 7),
        ("demonstart", 3),
        ("crestquest", 11),
        ("ikov", 80),
        ("phoenixgang", 7),
        ("runemysteries", 6),
    ]
    .iter()
    .map(|&(n, v)| (varp(engine, n), v))
    .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (id, v) in vars {
        player.vars.set(id, VarValue::Int(v));
    }
    if ready {
        for s in [AGILITY, HUNTER] {
            player.stats.levels[s] = 51;
            player.stats.base_levels[s] = 51;
        }
        player.stats.levels[SMITHING] = 54;
        player.stats.base_levels[SMITHING] = 54;
        player.stats.levels[MINING] = 59;
        player.stats.base_levels[MINING] = 59;
    }
    for _ in 0..3 {
        engine.cycle();
        client.packets();
    }
    talk_to(&mut client, nid);
    client
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = varp(engine, "zemo_base1");
    engine.harness_player(client.pid).unwrap().vars.get(v).as_int() & 0xFF
}

#[test]
fn rovin_refuses_a_player_below_the_skill_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visit(engine, false, 0);
        let talk = converse(engine, &mut client, &["Just exploring"], 200);
        assert!(talk.said("Well go and do it somewhere else!"), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn rovin_opens_the_quest_window_for_a_qualified_player() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visit(engine, true, 0);
        let talk = converse(engine, &mut client, &["Just exploring", "Ooh, good"], 300);
        assert!(talk.said("HARTWIN, GET UP HERE!"), "{:?}", talk.texts);
        assert!(
            engine.harness_player(client.pid).unwrap().is_interface_open(QUEST_INTRO),
            "{:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 0, "not started until Accept");
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn rovin_at_each_stage_talks_without_script_errors() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        for (at, line) in [
            (10, "Are you ready to get going"),
            (20, "Haven't you two made it"),
            (30, "what news from your scouting mission"),
            (40, "Have you spoken to that dwarf yet?"),
            (70, "Any progress on finding the descendant"),
        ] {
            let mut client = visit(engine, true, at);
            let talk = converse(engine, &mut client, &["No"], 300);
            assert!(
                talk.texts.iter().any(|t| t.to_lowercase().contains(&line.to_lowercase())),
                "stage {at}: {:?}",
                talk.texts
            );
            assert!(engine.script_errors.take().is_empty(), "stage {at}");
        }
    });
}

#[test]
fn rovin_completes_the_quest_with_2011_rewards() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = visit(engine, true, 200);
        let before = engine.harness_player(client.pid).unwrap().stats.xp;
        converse(engine, &mut client, &[], 400);
        assert_eq!(stage(engine, &client), 250);
        let after = engine.harness_player(client.pid).unwrap().stats.xp;
        for (s, xp) in [(HUNTER, 150_000), (SMITHING, 100_000), (MINING, 100_000), (DEFENCE, 100_000), (AGILITY, 20_000)] {
            assert_eq!(after[s] - before[s], xp, "skill {s}");
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

//! The Great Brain Robbery at 647 (rs-majula-spec 647/quests/brain_quest.toml): Brother Tranquility's
//! pitch on Mos Le'Harmless takes the player to Harmony Island and starts the quest.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = engine.cache.varps.get_by_debugname(name).expect(name).id;
    engine.harness_player(client.pid).unwrap().vars.get(id.g2()).as_int()
}

#[test]
fn brain_quest_pitch_starts_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let tranq = engine.cache.npcs.get_by_debugname("brain_tranquility").expect("npc").id;
        let quest = engine.cache.varps.get_by_debugname("brain_quest_var").expect("varp").id;
        engine.harness_reset();
        let mut client = engine.harness_login_returning("brain_2011").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(quest.g2(), VarValue::Int(0));
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == tranq)
            .map(|n| n.npc.uid.nid())
            .expect("Brother Tranquility is spawned on Mos Le'Harmless");
        engine.harness_telejump(client.pid, 3679, 0, 2978);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Well you've found one...",
                "Undead pirates? Why didn't you say so earlier?",
                "Okay, let's go!",
            ],
            400,
        );
        assert!(
            talk.said("Shhh! That's all part of the problem... and we can't talk here."),
            "{:?}",
            talk.texts
        );
        assert_eq!(varp(engine, &client, "brain_quest_var"), 10, "started: {:?}", talk.texts);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors_before, "script errors");
    });
}

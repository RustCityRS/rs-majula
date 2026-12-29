//! A Rum Deal at 647 (2008 quest, cache 786's quest config rum_deal, varp 600 `rum_deal_quest`):
//! Pirate Pete's start sends the player to the island and begins the quest; the quest's varps
//! are saved. Lines are the wiki transcript's (rs-majula-spec 647/quests/rum_deal.toml).

#![cfg(all(since_647, before_742))]

use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::varp::VarPlayerScope;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

#[test]
fn rum_deal_varps_are_saved_and_named() {
    runner::on_loaded_engine(|engine| {
        for name in ["rum_deal_quest", "deal_var"] {
            let varp = engine
                .cache
                .varps
                .get_by_debugname(name)
                .unwrap_or_else(|| panic!("no varp {name}"));
            assert_eq!(varp.scope, VarPlayerScope::Perm, "{name} is lost at logout");
        }
    });
}

#[test]
fn pete_starts_the_quest_and_ships_the_player_to_the_island() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let pete = engine.cache.npcs.get_by_debugname("deal_pete").expect("npc deal_pete").id;
        let quest = engine.cache.varps.get_by_debugname("rum_deal_quest").expect("varp").id;
        let errors = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("rum_deal").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        let (nid, x, y, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == pete)
            .map(|n| {
                let c = n.npc.pathing.coord;
                (n.npc.uid.nid(), c.x(), c.y(), c.z())
            })
            .expect("Pirate Pete is spawned");
        engine.harness_telejump(client.pid, x + 1, y, z);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Yes! Your uncorroborated sob story has touched my heart. When do we set off?",
                "Of course, I fear no demon!",
                "Nonsense! Keep the money! I will dispose of this evil half-brother of yours and leave you what little money is left to feed your family.",
            ],
            400,
        );
        assert!(talk.said("Good news Cap'n! I found us a hero down by the docks!"), "{:?}", talk.texts);
        let stage = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(quest.g2())
            .as_int();
        assert!(stage >= 1, "the quest began: {stage}");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "script errors");
    });
}

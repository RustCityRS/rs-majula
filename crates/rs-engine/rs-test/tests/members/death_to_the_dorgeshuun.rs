//! Death to the Dorgeshuun at 647: Mistag's start gate (The Lost Tribe done, 23 Thieving and
//! 23 Agility), and the stage the quest starts at. %dttd_base is the cache's varp 794; the quest's
//! stage (`dttd_main`) is its bits 0-10. Spec: rs-majula-spec 647/quests/death_to_the_dorgeshuun.toml.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const AGILITY: usize = 16;
const THIEVING: usize = 17;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let base = varp(engine, "dttd_base");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(base)
        .as_int()
        & 0x7ff
}

/// Mistag's nid, after moving the player beside him.
fn to_mistag(engine: &mut Engine, client: &HarnessClient) -> Nid {
    let mistag = engine
        .cache
        .npcs
        .get_by_debugname("lost_tribe_mistag")
        .expect("Mistag")
        .id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == mistag)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .expect("Mistag is spawned");
    engine.harness_telejump(client.pid, x, y, z.wrapping_sub(1));
    for _ in 0..3 {
        engine.tick();
    }
    nid
}

#[test]
fn death_to_the_dorgeshuun_starts_at_mistag_after_the_lost_tribe() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let lost_tribe = varp(engine, "lost_tribe");
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("dttd_2011").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            for stat in [AGILITY, THIEVING] {
                player.stats.base_levels[stat] = 23;
                player.stats.levels[stat] = 23;
            }
        }

        // Without The Lost Tribe, Mistag has no favour to ask.
        let nid = to_mistag(engine, &client);
        client.packets();
        talk_to(&mut client, nid);
        let _ = converse(engine, &mut client, &[], 200);
        assert_eq!(stage(engine, &client), 0, "not started before the Lost Tribe");

        // With it done, Mistag asks, and 'Accept Quest' starts the quest.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(lost_tribe, VarValue::Int(11));
        let nid = to_mistag(engine, &client);
        client.packets();
        talk_to(&mut client, nid);
        let start = converse(engine, &mut client, &["Accept Quest"], 400);
        assert!(
            start.said("It is good to see you again! The Dorgeshuun Council would like to ask a favour of you, if you are interested."),
            "{:?}",
            start.texts
        );
        assert!(stage(engine, &client) >= 1, "started: {:?}", start.texts);
    });
}

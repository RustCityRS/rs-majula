//! The Observatory Quest, talked through as the client does. Spec:
//! rs-majula-spec 647/quests/observatory_quest.toml. Rewards (2011 wiki,
//! revision of 2011-03-13): 2 quest points, 2,250 Crafting xp (the crafting
//! lamp is post-2011, so the xp is paid directly), an uncut sapphire and a
//! reward for the constellation seen.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;

/// A player beside the named npc, with the quest at `stage`, `lock` as the
/// itkeepgatelock varp and `objs` (name, count) carried.
fn visitor(
    engine: &mut Engine,
    npc: &str,
    stage: i32,
    lock: i32,
    objs: &[(&str, u32)],
) -> (HarnessClient, u16) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("observatory_helper")
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    let id = engine.cache.npcs.get_by_debugname(npc).expect("npc").id;
    let (nid, x, z, level) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
                n.npc.pathing.coord.level(),
            )
        })
        .expect("npc is spawned");
    engine.harness_telejump(client.pid, x + 1, level, z);
    let quest = engine.cache.varps.get_by_debugname("itgronigen").unwrap().id;
    let gate = engine
        .cache
        .varps
        .get_by_debugname("itkeepgatelock")
        .unwrap()
        .id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<(TypeId, u32)> = objs
        .iter()
        .map(|(o, n)| (engine.cache.objs.get_by_debugname(o).unwrap().id, *n))
        .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(quest.g2(), VarValue::Int(stage));
    player.vars.set(gate.g2(), VarValue::Int(lock));
    let backpack = player.invs.get_mut(&inv).unwrap();
    let mut slot = 0u16;
    for (id, n) in ids {
        for _ in 0..n {
            backpack.set(slot, id, 1);
            slot += 1;
        }
    }
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("itgronigen").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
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

#[test]
fn observatory_quest_professor_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "observatory_professor_multi", 0, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "I'd like to have a look through that telescope.",
                "Sounds interesting, what can I do for you?",
            ],
            90,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(stage(engine, &client), 1, "quest started: {:?}", talk.texts);
    });
}

#[test]
fn observatory_quest_professor_takes_three_planks() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) =
            visitor(engine, "observatory_professor_multi", 1, 0, &[("woodplank", 3)]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert_eq!(stage(engine, &client), 2, "{:?}", talk.texts);
        assert_eq!(carried(engine, &client, "woodplank"), 0, "planks handed over");
    });
}

#[test]
fn observatory_quest_professor_takes_the_lens_and_the_mould() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "observatory_professor_multi",
            5,
            0,
            &[("lens", 1), ("lens_mould", 1)],
        );
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 60);
        assert_eq!(stage(engine, &client), 6, "{:?}", talk.texts);
        assert_eq!(carried(engine, &client, "lens"), 0);
        assert_eq!(carried(engine, &client, "lens_mould"), 0);
    });
}

#[test]
fn observatory_quest_correct_constellation_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // itkeepgatelock: scopelooked (bit 14) and starsign 3 (bits 3-6).
        let lock = (1 << 14) | (3 << 3);
        let (mut client, nid) = visitor(engine, "observatory_professor_multi2", 6, lock, &[]);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Talk about the Observatory Quest.", "Aquarius"],
            120,
        );
        assert!(talk.said("That's exactly it!"), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 7, "quest complete");
        assert_eq!(carried(engine, &client, "uncut_sapphire"), 1);
        assert_eq!(carried(engine, &client, "waterrune"), 30);
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING] - xp;
        assert_eq!(gained, 22500, "2,250 Crafting xp (tenths)");
    });
}

#[test]
fn observatory_quest_wrong_constellation_does_not_complete() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let lock = (1 << 14) | (3 << 3);
        let (mut client, nid) = visitor(engine, "observatory_professor_multi2", 6, lock, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Talk about the Observatory Quest.", "Capricorn"],
            120,
        );
        assert!(
            talk.said("I'm afraid not. Have another look. Remember, you can check the star charts on the walls for reference."),
            "{:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 6);
    });
}

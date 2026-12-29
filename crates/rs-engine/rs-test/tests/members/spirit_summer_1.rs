//! Spirit of Summer (2011), part 1: the start. The spirit of a little girl stands at the
//! Wilderness wall north-east of Varrock (cache 786, quest list row struct_651: start
//! 0_50_54_57_63; needs 19 Summoning, 26 Farming, 35 Prayer, 40 Construction and The Restless
//! Ghost). Her "...with..." and the two yes/no prompts (wiki transcript, oldid 10803848) take
//! the player to the spirit realm, and quest varpbit sum1_quest goes 0 to 5.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;

/// npc sum1_ghost_summer_outside_wilderness_multi.
const GHOST: u16 = 13482;
/// sum1_var1 (varp 1271) holds sum1_quest in bits 0-6.
const SUM1_VAR1: u16 = 1271;
const PRIESTSTART: u16 = 107;
const START: (u16, u16) = (3257, 3519);
const SPIRIT_OVERLAY: u16 = 775;

fn ghost(engine: &Engine) -> Nid {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == TypeId::new(GHOST))
        .map(|n| n.npc.uid.nid())
        .expect("the spirit stands at the Wilderness wall")
}

fn player(engine: &mut Engine, levels: [i32; 4], priest: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning("summerfan").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    engine.harness_telejump(client.pid, START.0, 0, START.1 - 1);
    let p = engine.harness_player_mut(client.pid).unwrap();
    // animallore (Summoning) 23, farming 19, prayer 5, construction 22.
    for (stat, level) in [23usize, 19, 5, 22].into_iter().zip(levels) {
        p.stats.base_levels[stat] = level as u16;
        p.stats.levels[stat] = level as u16;
    }
    p.vars.set(PRIESTSTART, VarValue::Int(priest));
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

fn quest(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().vars.get(SUM1_VAR1).as_int() & 0x7f
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Still at the wall: the player walks to the spirit, but is not taken anywhere.
fn near_start(engine: &Engine, client: &HarnessClient) {
    let (x, z) = at(engine, client);
    assert!(x.abs_diff(START.0) <= 8 && z.abs_diff(START.1) <= 8, "at {x},{z}");
}

#[test]
fn the_spirit_takes_a_player_with_the_requirements_into_the_spirit_realm() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, [19, 26, 35, 40], 5);
        let nid = ghost(engine);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Yes.", "Yes."], 120);
        assert!(talk.unanswered.is_none(), "{:?} {:?}", talk.unanswered, talk.texts);
        assert!(talk.said("...with..."), "{:?}", talk.texts);
        assert!(
            talk.said("It looks like she wants you to go with her. Do you want to go?"),
            "{:?}",
            talk.texts
        );
        assert!(
            talk.said("allow it to drag you away?"),
            "{:?}",
            talk.texts
        );
        // The overlay goes up two ticks after the teleport.
        for _ in 0..6 {
            engine.tick();
        }
        assert_eq!(quest(engine, &client), 5);
        let (x, z) = at(engine, &client);
        // Spirit realm: the cache's spirit village, regions 44..46 by 66..68 (z from 4224).
        assert!(z >= 4224 && (2816..3008).contains(&x), "at {x},{z}");
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SPIRIT_OVERLAY),
            "the spirit overlay; open subs {:?}",
            engine.harness_player(client.pid).unwrap().subs.open
        );
    });
}

#[test]
fn declining_the_first_prompt_leaves_the_quest_unstarted() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, [19, 26, 35, 40], 5);
        let nid = ghost(engine);
        talk_to(&mut client, nid);
        converse(engine, &mut client, &["No."], 60);
        assert_eq!(quest(engine, &client), 0);
        near_start(engine, &client);
    });
}

#[test]
fn the_spirit_refuses_a_player_without_the_requirements() {
    runner::on_loaded_engine(|engine| {
        // Each requirement missing in turn: a level short, or the Restless Ghost undone.
        for (levels, priest) in [
            ([18, 26, 35, 40], 5),
            ([19, 25, 35, 40], 5),
            ([19, 26, 34, 40], 5),
            ([19, 26, 35, 39], 5),
            ([19, 26, 35, 40], 4),
        ] {
            let mut client = player(engine, levels, priest);
            let nid = ghost(engine);
            talk_to(&mut client, nid);
            converse(engine, &mut client, &["Yes.", "Yes."], 60);
            assert_eq!(quest(engine, &client), 0, "{levels:?} {priest}");
            near_start(engine, &client);
        }
    });
}

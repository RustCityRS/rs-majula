//! Big Chompy Bird Hunting at 647 (`quests/quest_chompybird`): 289's quest on the 2011 cache.
//!
//! Sources: the 289 scripts and configs (content/289/scripts/quests/quest_chompybird); the 2011
//! wiki, Big Chompy Bird Hunting (rev 521563): 2 quest points, 262 Fletching, 1,470 Cooking and
//! 735 Ranged experience.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const RANGED: usize = 4;
const COOKING: usize = 7;
const FLETCHING: usize = 9;
/// ^chompybird_started, ^chompybird_chompy_cooked and ^chompybird_complete (quest_chompybird.constant, quest.constant).
const STARTED: i32 = 5;
const COOKED: i32 = 60;
const COMPLETE: i32 = 65;
/// Beside Rantz's spawn (n41_46 "0 6 37: thchomp_rantz_multi") and a swamp toad's (n39_46 "0 27 33: toad").
const RANTZ_SIDE: (u16, u16) = (2631, 2981);
const TOAD_SIDE: (u16, u16) = (2524, 2977);

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = ty(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = ty(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) -> TypeId {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
    o
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..n {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors: Vec<String> = engine
        .script_errors
        .take()
        .into_iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn login(engine: &mut Engine, name: &str, stage: i32, (x, z): (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    ticks(engine, &mut client, 10);
    set_varp(engine, &client, "chompybird", stage);
    engine.harness_telejump(client.pid, x, 0, z);
    ticks(engine, &mut client, 3);
    client
}

fn find_npc(engine: &Engine, name: &str) -> Nid {
    let want = ty(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("no {name} spawned"))
}

/// The spawned npc of that name nearest the given tile.
fn find_npc_near(engine: &Engine, name: &str, at: (u16, u16)) -> Nid {
    let want = ty(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let c = n.npc.pathing.coord;
            (i32::from(c.x()) - i32::from(at.0)).abs() + (i32::from(c.z()) - i32::from(at.1)).abs()
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("no {name} spawned"))
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    choices: &[&str],
) -> Conversation {
    talk_to(client, nid);
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?} {:?}", t.unanswered, t.texts);
    t
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

/// Agreeing to make Rantz's stabbers starts the quest.
#[test]
fn rantz_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chompy_start", 0, RANTZ_SIDE);
        let rantz = find_npc(engine, "thchomp_rantz_multi");
        let t = talk(engine, &mut client, rantz, &["Ok, I'll make you some"]);
        assert!(
            t.said("Good you creature, you need sticksies"),
            "{:?}",
            t.texts
        );
        assert_eq!(varp(engine, &client, "chompybird"), STARTED);
        no_script_errors(engine, "start");
    });
}

/// A filled ogre bellows on a swamp toad gives a bloated toad and uses up one load.
#[test]
fn bellows_bloat_a_swamp_toad() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chompy_toad", STARTED, TOAD_SIDE);
        let bellows = give(engine, &client, 0, "filled_ogre_bellow3");
        let toad = find_npc_near(engine, "toad", TOAD_SIDE);
        client.op_npc_t(toad, BACKPACK, 0, bellows);
        let said = ticks(engine, &mut client, 12);
        assert_eq!(total(engine, &client, "bloated_toad"), 1, "{said:?}");
        assert_eq!(total(engine, &client, "filled_ogre_bellow2"), 1, "{said:?}");
        assert!(
            said.iter()
                .any(|t| t == "You manage to catch the toad and inflate it with the swamp gas."),
            "{said:?}"
        );
        no_script_errors(engine, "bellows");
    });
}

/// Handing Rantz the seasoned chompy finishes the quest: 2 quest points and the three rewards.
#[test]
fn the_cooked_chompy_finishes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chompy_done", COOKED, RANTZ_SIDE);
        give(engine, &client, 0, "cooked_s_chompy");
        give(engine, &client, 1, "ogre_bow");
        let qp = varp(engine, &client, "qp");
        let (fletching, cooking, ranged) = (
            xp(engine, &client, FLETCHING),
            xp(engine, &client, COOKING),
            xp(engine, &client, RANGED),
        );
        let rantz = find_npc(engine, "thchomp_rantz_multi");
        let t = talk(engine, &mut client, rantz, &[]);
        ticks(engine, &mut client, 6);
        assert!(t.said("Tank's very much for da chompy"), "{:?}", t.texts);
        assert_eq!(varp(engine, &client, "chompybird"), COMPLETE);
        assert_eq!(total(engine, &client, "cooked_s_chompy"), 0);
        assert_eq!(varp(engine, &client, "qp") - qp, 2, "2 quest points");
        assert_eq!(
            xp(engine, &client, FLETCHING) - fletching,
            2620,
            "262 Fletching xp"
        );
        assert_eq!(
            xp(engine, &client, COOKING) - cooking,
            14700,
            "1,470 Cooking xp"
        );
        assert_eq!(xp(engine, &client, RANGED) - ranged, 7350, "735 Ranged xp");
        no_script_errors(engine, "hand-in");
    });
}

/// After the quest the ogre bow's third option reads out the kill count.
#[test]
fn the_ogre_bow_counts_kills_after_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chompy_bow", COMPLETE, RANTZ_SIDE);
        set_varp(engine, &client, "chompybird_kills", 7);
        let bow = give(engine, &client, 0, "ogre_bow");
        client.if_button(3, BACKPACK, 0, bow);
        let said = ticks(engine, &mut client, 4);
        assert!(
            said.iter()
                .any(|t| t == "You've scratched up a total of 7 chompy bird kills so far!"),
            "{said:?}"
        );
        no_script_errors(engine, "bow");
    });
}

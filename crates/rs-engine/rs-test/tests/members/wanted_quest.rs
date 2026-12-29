//! Wanted!, talked through as the client does. The stage numbers between 1 and 11 are this
//! quest's own order (the cache pins only 0, 1 and 11), so each test sets the stage the varp
//! `quest_wanted` carries (`wanted_main` is its bits 0 to 10, `wanted_contacted_savant` bit 13,
//! `wanted_daquarius_hint` bits 14 and 15, `wanted_zammy_mage_hint` bits 16 and 17) and checks
//! the lines the transcript (runescape.wiki Transcript:Wanted!) gives.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use rs_util::Nid;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const STARTED: i32 = 1;
const CRISIS: i32 = 3;
const SAVANT: i32 = 7;
const CANIFIS: i32 = 8;
const COMPLETE: i32 = 11;
const CONTACTED: i32 = 1 << 13;
const DAQUARIUS_SHIFT: i32 = 14;
const MAGE_SHIFT: i32 = 16;

fn set_quest(engine: &mut Engine, client: &HarnessClient, raw: i32) {
    let v = engine.cache.varps.get_by_debugname("quest_wanted").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(raw));
}

fn set_quest2(engine: &mut Engine, client: &HarnessClient, raw: i32) {
    let v = engine.cache.varps.get_by_debugname("quest_wanted2").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(raw));
}

fn quest(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine.cache.varps.get_by_debugname("quest_wanted").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn main_stage(engine: &Engine, client: &HarnessClient) -> i32 {
    quest(engine, client) & 0x7ff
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

fn give(engine: &mut Engine, client: &HarnessClient, obj: &str, count: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    let backpack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for slot in 0..count {
        backpack.set(slot as u16, id, 1);
    }
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

/// A player beside the first spawn of `npc`, the quest varp at `raw`.
fn visitor(engine: &mut Engine, npc: &str, raw: i32) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning("wanted_tester").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let id = engine.cache.npcs.get_by_debugname(npc).expect("npc").id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord.x(), n.npc.pathing.coord.y(), n.npc.pathing.coord.z()))
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    y,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .expect("a walkable tile beside the npc");
    if npc == "lord_daquarius" {
        // The dungeon's aggressive Black Knights would interrupt the talk with a fight.
        let aggressive = engine.cache.npcs.get_by_debugname("aggressive_black_knight").unwrap().id;
        let near: Vec<Nid> = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| n.npc.uid.id() == aggressive)
            .map(|n| n.npc.uid.nid())
            .collect();
        for knight in near {
            engine.remove_npc(knight);
        }
    }
    engine.harness_telejump(client.pid, sx, y, sz);
    set_quest(engine, &client, raw);
    if npc == "npc_2260" {
        // The Varrock spawn is a multinpc on varplayer_492 (cache): 0 hides the mage, 1 to 4 show him.
        let v = engine.cache.varps.get_by_debugname("varplayer_492").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(v.g2(), VarValue::Int(4));
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn talk(engine: &mut Engine, npc: &str, raw: i32, objs: &[(&str, u32)], choices: &[&str]) -> (HarnessClient, Conversation) {
    let (mut client, nid) = visitor(engine, npc, raw);
    for (o, n) in objs {
        give(engine, &client, o, *n);
    }
    talk_to(&mut client, nid);
    let t = converse(engine, &mut client, choices, 1500);
    let _ = settexts;
    (client, t)
}

#[test]
fn daquarius_ignores_a_player_not_on_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (_c, t) = talk(engine, "lord_daquarius", 0, &[], &[]);
        assert!(t.said("Lord Daquarius is not interested in talking to you."), "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn daquarius_first_meeting_sets_the_hint() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "lord_daquarius", SAVANT, &[], &[]);
        assert!(t.said("What want you, with the Lord of the Kinshra? Speak!"), "{:?}", t.texts);
        assert_eq!((quest(engine, &c) >> DAQUARIUS_SHIFT) & 3, 1, "{:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn mage_takes_twenty_essence_and_sends_the_player_to_canifis() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let raw = SAVANT | CONTACTED | (1 << MAGE_SHIFT);
        let (c, t) = talk(engine, "npc_2260", raw, &[("blankrune", 20)], &["Solus Dellagar"]);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert_eq!(carried(engine, &c, "blankrune"), 0, "20 essence taken");
        assert_eq!(main_stage(engine, &c), CANIFIS);
        assert_eq!((quest(engine, &c) >> MAGE_SHIFT) & 3, 2);
        no_errors(engine);
    });
}

#[test]
fn mage_keeps_the_quest_while_the_essence_is_short() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let raw = SAVANT | CONTACTED | (1 << MAGE_SHIFT);
        let (c, _t) = talk(engine, "npc_2260", raw, &[("blankrune", 5)], &["Solus Dellagar"]);
        assert_eq!(carried(engine, &c, "blankrune"), 5);
        assert_eq!(main_stage(engine, &c), SAVANT);
        no_errors(engine);
    });
}

#[test]
fn amik_offers_the_quest_talk_in_the_crisis() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "sir_amik_varze", CRISIS, &[], &["Speak about the Wanted! quest.", "Sure"]);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert!(main_stage(engine, &c) >= CRISIS);
        no_errors(engine);
    });
}

#[test]
fn tiffy_after_the_quest_speaks_without_error() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "rd_teleporter_guy", COMPLETE, &[], &[]);
        assert!(t.said("Jolly good show on that Solus business"), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &c), COMPLETE);
        no_errors(engine);
    });
}

#[test]
fn tiffy_asks_for_the_quest_when_started() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (c, t) = talk(engine, "rd_teleporter_guy", STARTED, &[], &["Ask about the Wanted! quest"]);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert!(main_stage(engine, &c) >= STARTED);
        no_errors(engine);
    });
}

const SCANNED1: i32 = 10;
/// `wanted_mission19complete`, bit 23 of `quest_wanted2`.
const SOLUS_DEFEATED: i32 = 1 << 23;

#[test]
fn amik_takes_the_hat_and_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "sir_amik_varze", SCANNED1);
        set_quest2(engine, &client, SOLUS_DEFEATED);
        give(engine, &client, "wanted_solus_trophy", 1);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["Speak about the Wanted! quest."], 400);
        assert!(t.said("Well hand it over then, and let's see it!"), "{:?}", t.texts);
        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(carried(engine, &client, "wanted_solus_trophy"), 0, "hat handed over");
        assert_eq!(main_stage(engine, &client), COMPLETE);
        no_errors(engine);
    });
}

#[test]
fn amik_refuses_the_promotion_without_the_hat() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "sir_amik_varze", SCANNED1);
        set_quest2(engine, &client, SOLUS_DEFEATED);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["Speak about the Wanted! quest."], 400);
        assert!(t.said("if you have no proof of your encounter"), "{:?}", t.texts);
        assert_eq!(main_stage(engine, &client), SCANNED1);
        no_errors(engine);
    });
}

#[test]
fn tiffy_sends_the_player_to_amik_once_solus_is_defeated() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, "rd_teleporter_guy", SCANNED1);
        set_quest2(engine, &client, SOLUS_DEFEATED);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["Ask about the Wanted! quest"], 400);
        assert!(t.said("I brought Solus in for capture!"), "{:?}", t.texts);
        no_errors(engine);
    });
}

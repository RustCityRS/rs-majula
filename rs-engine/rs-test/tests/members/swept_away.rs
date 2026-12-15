//! Swept Away at 647 (`quests/quest_swept_away`), part 1: Maggie's offer and the start. Her lines
//! are the runescape.wiki transcript's; the quest window is 2011's (`general/scripts/quest_intro.rs2`,
//! cache struct_659); the stage values are cache 786's quest config (5 started, 50 complete).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const QUEST_INTRO: u16 = 178;
const STARTYES: u16 = 73;
const STARTNO: u16 = 74;

fn swept1(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine.cache.varps.get_by_debugname("swept1").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// `swept_quest`: bits 0-5 of varp swept1.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    swept1(engine, client) & 63
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = engine.cache.varps.get_by_debugname("swept1").unwrap().id;
    let now = swept1(engine, client);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((now & !63) | stage));
}

fn broom(engine: &Engine, client: &HarnessClient) -> i32 {
    let o = engine
        .cache
        .objs
        .get_by_debugname("swept_broom")
        .unwrap()
        .id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

/// A fresh player beside Maggie, talked through `choices`.
fn talk_maggie(
    engine: &mut Engine,
    name: &str,
    stage_now: i32,
    choices: &[&str],
) -> (HarnessClient, Conversation) {
    talk_npc(engine, name, "swept_maggie", stage_now, 0, choices)
}

/// `bits` of varp swept1 above the stage (puzzle bits), shifted already.
fn set_bits(engine: &mut Engine, client: &HarnessClient, mask: i32, value: i32) {
    let v = engine.cache.varps.get_by_debugname("swept1").unwrap().id;
    let now = swept1(engine, client);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((now & !mask) | value));
}

/// `swept_puzzle1`: bits 8-10 of varp swept1.
fn puzzle1(engine: &Engine, client: &HarnessClient) -> i32 {
    (swept1(engine, client) >> 8) & 7
}

fn set_puzzle1(engine: &mut Engine, client: &HarnessClient, v: i32) {
    set_bits(engine, client, 7 << 8, v << 8);
}

fn count(engine: &Engine, client: &HarnessClient, obj: &str) -> i32 {
    let o = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

/// A fresh player beside the npc `npc`, at stage `stage_now` with puzzle1 `p1`, talked through `choices`.
fn talk_npc(
    engine: &mut Engine,
    name: &str,
    npc: &str,
    stage_now: i32,
    p1: i32,
    choices: &[&str],
) -> (HarnessClient, Conversation) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    let id = engine
        .cache
        .npcs
        .get_by_debugname(npc)
        .unwrap()
        .id;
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
        .expect("Maggie is spawned");
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a tile beside Maggie");
    engine.harness_telejump(client.pid, sx, y, sz);
    set_stage(engine, &client, stage_now);
    set_puzzle1(engine, &client, p1);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    talk_to(&mut client, nid);
    let talk = converse(engine, &mut client, choices, 120);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    (client, talk)
}

fn press(engine: &mut Engine, client: &mut HarnessClient, c: u16) {
    client.if_button(
        1,
        (i32::from(QUEST_INTRO) << 16) | i32::from(c),
        0xFFFF,
        TypeId::NULL,
    );
    engine.cycle();
    engine.cycle();
    client.packets();
}

fn window_open(engine: &Engine, client: &HarnessClient) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(QUEST_INTRO)
}

/// Accepting in the window starts the quest at 5 and Maggie gives her broom on "Sure".
#[test]
fn maggie_offers_the_quest_and_hands_over_the_broom() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let (mut client, talk) = talk_maggie(
            engine,
            "swept_start",
            0,
            &["So, about those oxen.", "Is there any way I could help?"],
        );
        assert!(
            talk.said("Yes, poor ol' Babe, cha."),
            "Maggie's oxen line: {:?}",
            talk.texts
        );
        assert!(window_open(engine, &client), "the quest window opens");
        assert_eq!(stage(engine, &client), 0, "not started before Yes");
        press(engine, &mut client, STARTYES);
        let more = converse(engine, &mut client, &["Sure, I can do that for you."], 120);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        assert!(
            more.said("So it happens, I have a broom right here!"),
            "{:?}",
            more.texts
        );
        assert!(more.said("Here's my broom then, cha."), "{:?}", more.texts);
        assert_eq!(stage(engine, &client), 5, "Swept Away started");
        assert_eq!(broom(engine, &client), 1, "the broom is handed over");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// "Not right now" leaves the quest at 0 with no broom.
#[test]
fn declining_the_window_leaves_the_quest_unstarted() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _talk) = talk_maggie(
            engine,
            "swept_decline",
            0,
            &["So, about those oxen.", "Is there any way I could help?"],
        );
        assert!(window_open(engine, &client));
        press(engine, &mut client, STARTNO);
        let more = converse(engine, &mut client, &[], 60);
        assert!(more.said("Thanks, cha."), "{:?}", more.texts);
        assert_eq!(stage(engine, &client), 0);
        assert_eq!(broom(engine, &client), 0);
    });
}

/// Stage 5, Hetty's swept branch: she sends the player to the cellar and puzzle1 becomes 1.
#[test]
fn hetty_sends_the_player_to_the_cellar() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let (client, talk) = talk_npc(
            engine,
            "swept_hetty1",
            "hetty",
            5,
            0,
            &["Maggie sent me to ask for your help in enchanting her broom."],
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(!talk.texts.is_empty());
        assert_eq!(puzzle1(engine, &client), 1, "{:?}", talk.texts);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// Gus's deal: puzzle1 becomes 2 and the three labels are handed over.
#[test]
fn gus_deal_gives_the_labels() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let (client, talk) = talk_npc(
            engine,
            "swept_gus1",
            "swept_gus",
            5,
            1,
            &["It's a deal"],
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(puzzle1(engine, &client), 2, "{:?}", talk.texts);
        for l in [
            "swept_hetty_label_newts",
            "swept_hetty_label_toads",
            "swept_hetty_label_newts_and_toads",
        ] {
            assert_eq!(count(engine, &client, l), 1, "{l}");
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// Correct labels (layout A: both, newts, toads) with a draw made: Gus says Hurray, puzzle1 becomes 3.
#[test]
fn gus_accepts_correct_labels() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        // crate1=3 (bits 16-17), crate2=1 (18-19), crate3=2 (20-21); drawn crate 1 (bits 6-7), newt (bit 22 = 0).
        let bits = (3 << 16) | (1 << 18) | (2 << 20) | (1 << 6);
        let mask = (3 << 16) | (3 << 18) | (3 << 20) | (3 << 6) | (1 << 22);
        let (client, talk) = talk_npc_with(engine, "swept_gus2", 5, 2, mask, bits);
        assert_eq!(puzzle1(engine, &client), 3, "{:?}", talk.texts);
        assert!(talk.said("Hurray"), "{:?}", talk.texts);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// Wrong labels offer Gus's reset; "Yes, please." clears them and puzzle1 stays 2.
#[test]
fn gus_resets_wrong_labels() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let bits = (1 << 16) | (2 << 18) | (3 << 20) | (1 << 6);
        let mask = (3 << 16) | (3 << 18) | (3 << 20) | (3 << 6) | (1 << 22);
        let (client, talk) = talk_npc_with(engine, "swept_gus3", 5, 2, mask, bits);
        assert!(talk.said("new labels"), "{:?}", talk.texts);
        assert_eq!(puzzle1(engine, &client), 2);
        assert_eq!((swept1(engine, &client) >> 16) & 63, 0, "labels cleared");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

fn talk_npc_with(
    engine: &mut Engine,
    name: &str,
    stage_now: i32,
    p1: i32,
    mask: i32,
    bits: i32,
) -> (HarnessClient, Conversation) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    let id = engine
        .cache
        .npcs
        .get_by_debugname("swept_gus")
        .unwrap()
        .id;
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
        .expect("Gus is spawned");
    engine.harness_telejump(client.pid, x + 1, y, z);
    set_stage(engine, &client, stage_now);
    set_puzzle1(engine, &client, p1);
    set_bits(engine, &client, mask, bits);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    talk_to(&mut client, nid);
    let talk = converse(engine, &mut client, &["Yes, please."], 120);
    (client, talk)
}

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
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    let id = engine
        .cache
        .npcs
        .get_by_debugname("swept_maggie")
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

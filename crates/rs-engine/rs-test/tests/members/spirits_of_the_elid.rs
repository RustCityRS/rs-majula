//! Spirits of the Elid at 2011 (quest config 46, `elidquest` = varp 616 `elid_main` bits 0-6, done
//! at 60). Lines are the wiki transcript's (revid 9602144) and the 2011 quest page's (revid
//! 554958); the stage values between 10 and 60 are content's own (`quests/quest_elid`).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// Nardah's mayor (53_45 at 50,32), Ghaslor (49,53), the plinth (34,50), and the genie's den
/// (52_145 at 43,40).
const MAYOR: (u16, u16) = (3442, 2912);
const GHASLOR: (u16, u16) = (3441, 2933);
const PLINTH: (u16, u16) = (3426, 2930);
const GENIE: (u16, u16) = (3371, 9320);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int()
}

/// `elidquest`: bits 0-6 of `elid_main`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "elid_main") & 0x7F
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "elid_main");
    let old = varp(engine, client, "elid_main");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !0x7F) | stage));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

/// A walkable tile beside (x, z) on level 0.
fn beside(x: u16, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in with the quest at `stage`, standing beside `spot`.
fn login(engine: &mut Engine, name: &str, stage: i32, spot: (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    let (x, z) = beside(spot.0, spot.1);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, &mut client, 3);
    client
}

/// The npc of that type nearest the player.
fn npc(engine: &Engine, client: &HarnessClient, name: &str) -> Nid {
    let want = id(engine, "npc", name);
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let p = n.npc.pathing.coord;
            p.x().abs_diff(c.x()) as u32 + p.z().abs_diff(c.z()) as u32
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, who: &str, choices: &[&str]) -> Conversation {
    let nid = npc(engine, client, who);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "the transcript shows {line:?}; {:?}", t.texts);
    }
}

fn clean(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "script errors: {errors:?}");
}

#[test]
fn awusah_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "elid_start", 0, MAYOR);
        let t = talk(
            engine,
            &mut client,
            "elid_mayor",
            &[
                "I am an adventurer in search of quests.",
                "Any idea how you got this curse?",
                "Ok I will have a look around and see what I can do.",
            ],
        );
        says(
            &t,
            &[
                "what brings you to our little town?",
                "Our town seems to have come under a curse, and we are desperate to get it removed.",
                "Well we think it was because we were negligent in our duty to protect a priest of Saradomin.",
                "Good luck to you.",
            ],
        );
        assert_eq!(stage(engine, &client), 10, "the quest has started");
        clean(engine);
    });
}

#[test]
fn awusah_repeats_the_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "elid_repeat", 10, MAYOR);
        let t = talk(engine, &mut client, "elid_mayor", &["What was I meant to do again?"]);
        says(
            &t,
            &[
                "have you made any progress in uncovering the reasons for our curse yet?",
                "Look around this town, see if you can uncover any information to why we were cursed and how the curse might be lifted.",
            ],
        );
        assert_eq!(stage(engine, &client), 10);
        clean(engine);
    });
}

#[test]
fn ghaslor_hands_over_the_ballad() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "elid_ballad", 10, GHASLOR);
        let t = talk(
            engine,
            &mut client,
            "elid_ghaslor",
            &[
                "I'm trying to find out the cause of this town's curse.",
                "River spirits, what are they?",
            ],
        );
        says(
            &t,
            &[
                "Oh that's something which no one but the gods and the river spirits seems to know.",
                "Aha here it is, the ballad of Jareesh. This tells of a previous quest to try and find the spirits.",
            ],
        );
        assert_eq!(held(engine, &client, "elid_ballad"), 1, "the scroll");
        assert_eq!(stage(engine, &client), 20, "ballad given");
        clean(engine);
    });
}

#[test]
fn the_genie_makes_his_offer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "elid_deal", 40, GENIE);
        let t = talk(
            engine,
            &mut client,
            "elid_genie",
            &[
                "I'm after a statue that was thrown down here.",
                "Maybe I can make a deal for it?",
                "Ok I agree to the deal.",
            ],
        );
        says(
            &t,
            &[
                "How about I give you the statue in exchange for the sole of the major of Nardah?",
            ],
        );
        assert_eq!(stage(engine, &client), 50, "deal made");
        clean(engine);
    });
}

#[test]
fn the_genie_trades_the_statuette_for_the_sole() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "elid_trade", 50, GENIE);
        give(engine, &client, 0, "elid_sole", 1);
        let t = talk(engine, &mut client, "elid_genie", &["Yes I have it here."]);
        says(&t, &["Ah excellent, here, take the statuette."]);
        assert_eq!(held(engine, &client, "elid_statuette"), 1);
        assert_eq!(held(engine, &client, "elid_sole"), 0);
        assert_eq!(stage(engine, &client), 55);
        clean(engine);
    });
}

#[test]
fn the_statuette_on_its_plinth_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "elid_done", 55, PLINTH);
        give(engine, &client, 0, "elid_statuette", 1);
        let qp = varp(engine, &client, "qp");
        let statuette = id(engine, "obj", "elid_statuette");
        let plinth = id(engine, "loc", "elid_statuette_multiloc");
        client.op_loc_t(PLINTH.0, PLINTH.1, plinth, BACKPACK, 0, statuette);
        for _ in 0..30 {
            engine.tick();
        }
        client.packets();
        assert_eq!(stage(engine, &client), 60, "quest complete");
        assert_eq!(varp(engine, &client, "qp") - qp, 2, "2 quest points");
        assert_eq!(held(engine, &client, "elid_statuette"), 0, "placed");
        clean(engine);
    });
}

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
        engine.tick();
    }
    let id = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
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
        engine.tick();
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
    engine.tick();
    engine.tick();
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
        assert_eq!(stage(engine, &client), 20, "visiting the witches");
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
            &["Talk about Swept Away."],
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
        let (client, talk) = talk_npc(engine, "swept_gus1", "swept_gus", 5, 1, &["It's a deal"]);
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
        engine.tick();
    }
    let id = engine.cache.npcs.get_by_debugname("swept_gus").unwrap().id;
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
        engine.tick();
    }
    client.packets();
    talk_to(&mut client, nid);
    let talk = converse(engine, &mut client, &["Yes, please."], 120);
    (client, talk)
}

// ---- part 3: Betty's basement. The basement is map square 50_70 (x 3200, z 4480 origin).

/// Chambers a-g are 3 bits each of varp swept2 from bit 11.
fn chamber_shift(c: usize) -> i32 {
    11 + 3 * c as i32
}

fn swept2_id(engine: &Engine) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname("swept2")
        .unwrap()
        .id
        .g2()
}

fn chambers(engine: &Engine, client: &HarnessClient) -> [i32; 7] {
    let v = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(swept2_id(engine))
        .as_int();
    std::array::from_fn(|c| (v >> chamber_shift(c)) & 7)
}

fn set_chambers(engine: &mut Engine, client: &HarnessClient, layout: [i32; 7]) {
    let id = swept2_id(engine);
    let player = engine.harness_player_mut(client.pid).unwrap();
    let mut v = player.vars.get(id).as_int();
    for (c, n) in layout.into_iter().enumerate() {
        v = (v & !(7 << chamber_shift(c))) | (n << chamber_shift(c));
    }
    player.vars.set(id, VarValue::Int(v));
}

/// Bit 4 of swept2: `swept_puzzle2`.
fn puzzle2(engine: &Engine, client: &HarnessClient) -> i32 {
    (engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(swept2_id(engine))
        .as_int()
        >> 4)
        & 1
}

/// The pens' clicking areas (l50_70): chamber a-g, loc name and tile.
const PENS: [(&str, u16, u16); 7] = [
    ("holding", 3230, 4522),
    ("bat", 3221, 4512),
    ("raven", 3230, 4512),
    ("rat", 3239, 4512),
    ("snail", 3221, 4503),
    ("spider", 3230, 4503),
    ("reptile", 3239, 4503),
];

fn click_pen(engine: &mut Engine, client: &mut HarnessClient, chamber: usize) {
    let (name, x, z) = PENS[chamber];
    let loc = engine
        .cache
        .locs
        .get_by_debugname(&format!("swept_bettys_basement_{name}_pen_clicking_area"))
        .unwrap()
        .id;
    engine.harness_telejump(client.pid, x + 1, 0, z);
    for _ in 0..2 {
        engine.tick();
    }
    client.packets();
    client.op_loc(1, x, z, loc);
    for _ in 0..4 {
        engine.tick();
    }
    client.packets();
}

fn basement_player(engine: &mut Engine, name: &str, layout: [i32; 7]) -> HarnessClient {
    engine.harness_reset();
    let client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    set_stage(engine, &client, 5);
    set_chambers(engine, &client, layout);
    for _ in 0..3 {
        engine.tick();
    }
    client
}

// The start arrangement: a empty, b bat, c blackbird, d reptile, e snail, f rat, g spider.
const START: [i32; 7] = [0, 1, 2, 3, 5, 6, 4];
const SOLVED: [i32; 7] = [0, 1, 2, 6, 5, 4, 3];

/// The six moves of the solution carry each creature one chamber at a time; the chest then gives the wand
/// and Betty enchants the broom.
#[test]
fn basement_puzzle_solves_and_gives_the_wand() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = basement_player(engine, "swept_p2a", START);
        // (from, to): bird c-a, rat f-c, spider g-f, reptile d-g, rat c-d, bird a-c.
        for (from, to) in [(2, 0), (5, 2), (6, 5), (3, 6), (2, 3), (0, 2)] {
            click_pen(engine, &mut client, from);
            click_pen(engine, &mut client, to);
        }
        assert_eq!(chambers(engine, &client), SOLVED);
        assert_eq!(puzzle2(engine, &client), 1);

        let chest = engine
            .cache
            .locs
            .get_by_debugname("swept_betty_chest")
            .unwrap()
            .id;
        engine.harness_telejump(client.pid, 3221, 0, 4525);
        for _ in 0..2 {
            engine.tick();
        }
        client.op_loc(1, 3220, 4525, chest);
        for _ in 0..4 {
            engine.tick();
        }
        client.op_loc(2, 3220, 4525, chest);
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(count(engine, &client, "swept_wand"), 1);

        // Betty enchants the broom for the wand.
        let id = engine.cache.npcs.get_by_debugname("betty").unwrap().id;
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
            .expect("Betty is spawned");
        engine.harness_telejump(client.pid, x + 1, y, z);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 120);
        assert!(talk.said("enchant that broom"), "{:?}", talk.texts);
        assert_eq!(count(engine, &client, "swept_wand"), 0);
        assert_eq!((swept1(engine, &client) >> 27) & 1, 1, "enchanted");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "{:?}", engine.script_errors.take());
    });
}

/// A creature goes only to its own chamber or an empty one beside it: the bird from c cannot go to the far g.
#[test]
fn basement_refuses_a_far_chamber() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = basement_player(engine, "swept_p2b", START);
        click_pen(engine, &mut client, 2); // pick up the bird
        assert_eq!(count(engine, &client, "swept_puzzle2_blackbird"), 1);
        click_pen(engine, &mut client, 0); // a is empty and beside c
        assert_eq!(chambers(engine, &client)[0], 2);
        assert_eq!(count(engine, &client, "swept_puzzle2_blackbird"), 0);

        // the bat in b is not beside a far empty chamber: carry it and try g (occupied) - refused.
        click_pen(engine, &mut client, 1);
        assert_eq!(count(engine, &client, "swept_puzzle2_bat"), 1);
        click_pen(engine, &mut client, 6);
        assert_eq!(
            count(engine, &client, "swept_puzzle2_bat"),
            1,
            "still carried"
        );
        assert_eq!(chambers(engine, &client)[6], 4, "g keeps its spider");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

// ---- the sand pattern, the cauldron and the finish.

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

/// Clicks a loc and lets the walk and the script's delays run.
fn click_loc(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16, name: &str) {
    let loc = engine.cache.locs.get_by_debugname(name).unwrap().id;
    client.packets();
    client.op_loc(1, x, z, loc);
    // Long enough for a walk around the sand pattern.
    for _ in 0..40 {
        engine.tick();
    }
}

/// A line, the part of it clicked, and that part's tile in square 51_70.
type Segment = (u16, char, u16, u16);

/// Sweeps `lines` in the player's clearing, whose corner is `base`. The segments block
/// the way, so each list is in an order, and at parts, the player can walk to.
fn sweep(engine: &mut Engine, client: &mut HarnessClient, base: (u16, u16), lines: &[Segment]) {
    for (i, &(line, part, x, z)) in lines.iter().enumerate() {
        let name = format!("swept_aggies_puzzle_ground_decor{line:02}{part}");
        click_loc(engine, client, base.0 + x, base.1 + z, &name);
        if i < 3 {
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            let said = HarnessClient::game_messages(&client.packets());
            assert_eq!(
                (swept1(engine, client) >> 13) & 7,
                i as i32 + 1,
                "line {line} at {:?}, player at {:?}, corner {base:?}, {said:?}",
                (base.0 + x, base.1 + z),
                (c.x(), c.z()),
            );
        }
    }
}

/// `swept_puzzle3`: bit 11 of swept1.
fn puzzle3(engine: &Engine, client: &HarnessClient) -> i32 {
    (swept1(engine, client) >> 11) & 1
}

/// Talks Aggie into the clearing and returns the region's corner (the player arrives on 26, 34).
fn enter_clearing(engine: &mut Engine, name: &str) -> (HarnessClient, (u16, u16)) {
    let (client, talk) = talk_npc(
        engine,
        name,
        "aggie",
        20,
        0,
        &["Talk about Swept Away.", "Yes, I'm ready to go now."],
    );
    assert!(talk.said("16 lines"), "{:?}", talk.texts);
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    let base = (c.x() - 26, c.z() - 34);
    (client, base)
}

/// Both answers solve the pattern; four wrong lines lay it again.
#[test]
fn sand_pattern_solves_either_way() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);

        let (mut client, base) = enter_clearing(engine, "swept_sand1");
        let lines = [
            (3, 'c', 28, 33),
            (8, 'b', 29, 32),
            (14, 'a', 35, 31),
            (9, 'c', 34, 32),
        ];
        sweep(engine, &mut client, base, &lines);
        assert_eq!(puzzle3(engine, &client), 1, "lines 3, 8, 9, 14");

        let (mut client, base) = enter_clearing(engine, "swept_sand2");
        let wrong = [
            (1, 'b', 31, 35),
            (2, 'b', 35, 35),
            (3, 'a', 29, 34),
            (4, 'a', 30, 34),
        ];
        sweep(engine, &mut client, base, &wrong);
        assert_eq!(puzzle3(engine, &client), 0, "a wrong four");
        let lines = [
            (1, 'b', 31, 35),
            (5, 'a', 33, 34),
            (16, 'c', 32, 29),
            (12, 'a', 31, 31),
        ];
        sweep(engine, &mut client, base, &lines);
        assert_eq!(puzzle3(engine, &client), 1, "lines 1, 5, 12, 16");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors, "{:?}", engine.script_errors.take());
    });
}

/// Stirring at 30 moves on, telling Maggie completes the quest, and a bowl fills with goulash.
#[test]
fn stir_finish_and_goulash() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let mut client = engine.harness_login_returning("swept_stir").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        engine.harness_telejump(client.pid, 3105, 0, 3216);
        set_stage(engine, &client, 30);
        give(engine, &client, 0, "swept_broom");
        for _ in 0..3 {
            engine.tick();
        }
        click_loc(engine, &mut client, 3106, 3216, "swept_cauldron");
        let talk = converse(engine, &mut client, &[], 60);
        assert!(talk.said("that should do it"), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 31, "stirred");

        let (client, talk) = talk_maggie(
            engine,
            "swept_finish",
            31,
            &["I've stirred the cauldron for you."],
        );
        assert_eq!(stage(engine, &client), 50, "{:?}", talk.texts);

        let mut client = engine.harness_login_returning("swept_bowl").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        set_stage(engine, &client, 50);
        give(engine, &client, 1, "bowl_empty");
        engine.harness_telejump(client.pid, 3105, 0, 3216);
        for _ in 0..3 {
            engine.tick();
        }
        click_loc(engine, &mut client, 3106, 3216, "swept_cauldron");
        assert_eq!(count(engine, &client, "swept_bowl"), 1);
        assert_eq!(stage(engine, &client), 51);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

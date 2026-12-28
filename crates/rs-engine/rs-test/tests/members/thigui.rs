//! Buyers and Cellars (647's thigui), talked through as the client does: Darren Lightfinger
//! (npc 11273, the Lumbridge cellar at 4662,5903) gives the quest and takes the chalice. The
//! lines are the RuneScape Wiki's transcript (oldid 36077417), the flow the 2011 wiki's (revid
//! 524112, 2011-04-18); see content/647/scripts/quests/quest_thigui.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_io::Packet;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const DARREN: u16 = 11273;
/// interface 178, quest_intro, its Yes button (startyes_layer).
const QUEST_INTRO: u16 = 178;
const START_YES: i32 = (178 << 16) | 73;
/// The training dummy (l72_92.jm2 57,15) and Urhney's display case (l50_49.jm2 3,15).
const DUMMY: (u16, u16) = (4665, 5903);
const CASE: (u16, u16) = (3203, 3151);
const THIEVING: usize = 17;

/// OPLOC1, or the dummy's OPLOC3, which the harness's `op_loc` does not write.
fn loc_op(engine: &mut Engine, client: &mut HarnessClient, op: u8, (x, z): (u16, u16), name: &str) {
    let loc = engine.cache.locs.get_by_debugname(name).unwrap().id;
    match op {
        3 => {
            // 647's OPLOC3 as the engine reads it (oploc3.rs).
            let mut buf = Packet::new(7);
            buf.p2_alt2(x);
            buf.p1_alt3(0);
            buf.p2_alt1(z);
            buf.p2(loc.g2());
            client.send(ClientProt::OpLoc3, &buf.data[..buf.pos]);
        }
        _ => client.op_loc(op, x, z, loc),
    }
}

fn set_thieving(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[THIEVING] = level;
    player.stats.base_levels[THIEVING] = level;
    // Level 5 is 388 experience, held in tenths; the next gain reads the level from it.
    player.stats.xp[THIEVING] = 3_880;
}

/// A player beside Father Urhney.
fn swamp(engine: &mut Engine, quest: i32, humble: i32, objs: &[&str]) -> (HarnessClient, Nid) {
    let urhney = engine
        .cache
        .npcs
        .get_by_debugname("father_urhney")
        .unwrap()
        .id;
    beside(engine, urhney, quest, humble, objs)
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (base, lo, hi) = (bit.basevar, bit.start_bit, bit.end_bit);
    let vars = &mut engine.harness_player_mut(client.pid).unwrap().vars;
    let width = u32::from(hi - lo) + 1;
    let mask = (((1u64 << width) - 1) as u32) << lo;
    let old = vars.get(base).as_int() as u32;
    let new = (old & !mask) | (((value as u32) << lo) & mask);
    vars.set(base, VarValue::Int(new as i32));
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let value = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(bit.basevar)
        .as_int() as u32;
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    ((value >> bit.start_bit) & ((1u64 << width) - 1) as u32) as i32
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

/// A player beside Darren.
fn visitor(engine: &mut Engine, quest: i32, humble: i32, objs: &[&str]) -> (HarnessClient, Nid) {
    beside(engine, TypeId::new(DARREN), quest, humble, objs)
}

/// A player beside the npc of type `npc` with the quest at `quest` and `humble`, carrying `objs`.
fn beside(
    engine: &mut Engine,
    npc: TypeId,
    quest: i32,
    humble: i32,
    objs: &[&str],
) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("thigui_rook")
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == npc)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("the npc is spawned");
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    0,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, 0, sz);
    set_var(engine, &client, "thigui_quest", quest);
    set_var(engine, &client, "thigui_humble", humble);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<TypeId> = objs
        .iter()
        .map(|o| engine.cache.objs.get_by_debugname(o).unwrap().id)
        .collect();
    let backpack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, id) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, 1);
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

#[test]
fn darren_gives_the_quest_and_the_chalice_is_in_the_case() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Don't let me stop you.",
                "And what is it you need done by your new members?",
            ],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO),
            "the quest overview window"
        );
        assert_eq!(var(engine, &client, "thigui_quest"), 0, "not before Yes");
        client.if_button(1, START_YES, 0xFFFF, TypeId::NULL);
        let accepted = converse(engine, &mut client, &[], 80);
        assert!(accepted.said("Oh, very well."), "{:?}", accepted.texts);
        assert!(talk.said("Here's what we need: money!"), "{:?}", talk.texts);
        assert!(
            accepted.said("Right, I want you to pick the pocket of that dummy"),
            "{:?}",
            accepted.texts
        );
        assert_eq!(var(engine, &client, "thigui_quest"), 5, "started");
        assert_eq!(var(engine, &client, "thigui_humble"), 1, "accepted");
        assert_eq!(
            var(engine, &client, "thigui_chaliceheld"),
            1,
            "the chalice is in the case"
        );
    });
}

#[test]
fn darren_takes_the_chalice_and_pays_three_pamphlets() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 5, 25, &["thigui_chalice"]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["I'd like to talk about the caper I'm doing for you."],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("Fantastic work! I knew I had chosen wisely"),
            "{:?}",
            talk.texts
        );
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(var(engine, &client, "thigui_quest"), 10, "complete");
        assert_eq!(var(engine, &client, "thigui_humble"), 30, "the list's end");
        assert_eq!(
            carried(engine, &client, "thigui_chalice"),
            0,
            "chalice given"
        );
        assert_eq!(carried(engine, &client, "thigui_pamphlet"), 3, "pamphlets");
    });
}

#[test]
fn the_trapdoor_arrivals_are_walkable() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|_engine| {
        // thigui_surface_arrive 0_50_51_23_5 and thigui_cellar_arrive 0_72_92_56_3.
        for (x, z) in [(3223u16, 3269u16), (4664, 5891)] {
            let open: Vec<(u16, u16)> = (x - 6..=x + 6)
                .flat_map(|a| (z - 6..=z + 6).map(move |b| (a, b)))
                .filter(|&(a, b)| !rsmod::is_flagged(a, b, 0, 0x100 | 0x200000))
                .collect();
            assert!(
                !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000),
                "arrival {x},{z} is blocked; open nearby: {open:?}"
            );
        }
    });
}

#[test]
fn the_dummy_teaches_darrens_lines_in_order() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = visitor(engine, 5, 1, &[]);
        // Below Thieving 5 nothing is said and the step stays.
        loc_op(engine, &mut client, 3, DUMMY, "thigui_dummy_mk1");
        let early = converse(engine, &mut client, &[], 20);
        assert!(!early.said("very nicely done"), "{:?}", early.texts);
        assert_eq!(var(engine, &client, "thigui_humble"), 1);

        set_thieving(engine, &client, 5);
        loc_op(engine, &mut client, 3, DUMMY, "thigui_dummy_mk1");
        let first = converse(engine, &mut client, &["What can you teach me?"], 40);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(
            first.said("That was very nicely done"),
            "{:?} {:?} {:?} at {},{} xp {} level {} humble {}",
            first.texts,
            early.messages,
            first.messages,
            player.pathing.coord.x(),
            player.pathing.coord.z(),
            player.stats.xp[THIEVING],
            player.stats.levels[THIEVING],
            var(engine, &client, "thigui_humble")
        );
        assert_eq!(var(engine, &client, "thigui_humble"), 3, "picked");

        for line in [
            "loose fingers, tight wrists",
            "Calm but quick it",
            "eye of the kyatt",
            "Handkerchief on, handkerchief off",
            "Oom-pah-pah!",
            "Once more with feeling!",
            "Excellent! Have a word with me again",
        ] {
            loc_op(engine, &mut client, 3, DUMMY, "thigui_dummy_mk1");
            let talk = converse(engine, &mut client, &[], 30);
            assert!(talk.said(line), "{line}: {:?}", talk.texts);
        }
        assert_eq!(var(engine, &client, "thigui_humble"), 5, "word");
    });
}

#[test]
fn urhneys_menu_returns_until_bye() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = swamp(engine, 5, 10, &[]);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Nice chalice.", "Can I have a look at it?", "Bye, then."],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("I think not."), "{:?}", talk.texts);
        assert!(talk.said("Mumble mumble mumble!"), "{:?}", talk.texts);
        assert!(!talk.said("Fire! Fire!"), "no fire, no option");
        assert_eq!(var(engine, &client, "thigui_humble"), 15, "looked");

        client.op_npc(3, nid);
        let pocket = converse(engine, &mut client, &[], 20);
        assert!(
            pocket
                .messages
                .iter()
                .any(|m| m.starts_with("For an old man, he's very alert.")),
            "{:?}",
            pocket.messages
        );
    });
}

#[test]
fn the_key_opens_the_case() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = swamp(engine, 5, 22, &["thigui_chalice_key"]);
        set_var(engine, &client, "thigui_chaliceheld", 1);
        engine.tick();
        loc_op(engine, &mut client, 1, CASE, "thigui_case_multi");
        let talk = converse(engine, &mut client, &[], 30);
        assert!(
            talk.said("You quietly unlock the display case"),
            "{:?}",
            talk.texts
        );
        assert_eq!(carried(engine, &client, "thigui_chalice"), 1);
        assert_eq!(var(engine, &client, "thigui_humble"), 25, "chalice");
    });
}

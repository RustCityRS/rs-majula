//! The Chosen Commander at 2011, part 1: Undak's request to Walton's arrest (cache 786's quest
//! config 114, `chosen_quest` 10 to 110). Lines are Transcript:The Chosen Commander, oldid 7000070
//! (runescape.wiki, 2012-12-31); the stage values between 10 and 110 are content's own
//! (`quests/quest_chosen`).

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const STARTED: i32 = 10;
const QUESTIONING: i32 = 11;
const FOODS_KNOWN: i32 = 12;
const VENDORS_ASKED: i32 = 14;
const ARRESTED: i32 = 20;
const ZANIK_TOLD: i32 = 30;
const ZANIK_FLED: i32 = 40;
const SEARCHING: i32 = 41;
const ZANIK_RETURNED: i32 = 44;
const BANISHED: i32 = 50;
const HAM_TASK: i32 = 60;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// `chosen_quest` is bits 0-7 of varp `chosen_base`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "chosen_base");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 0xFF
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "chosen_base");
    let old = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !0xFF) | stage));
}

/// Sets a varpbit by name: this quest's npcs are multinpcs that show by these.
fn set_bit(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let (base, start, end) = {
        let b = engine
            .cache
            .varpbits
            .get_by_debugname(name)
            .unwrap_or_else(|| panic!("no varpbit {name}"));
        (b.basevar, i32::from(b.start_bit), i32::from(b.end_bit))
    };
    let mask = ((1i32 << (end - start + 1)) - 1) << start;
    let key = TypeId::new(base).g2();
    let old = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(key)
        .as_int();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(key, VarValue::Int((old & !mask) | ((value << start) & mask)));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    // Where the multinpcs stand for that stage.
    let (zanik, undak) = match stage {
        ARRESTED | ZANIK_TOLD => (1, 0),
        ZANIK_FLED | SEARCHING => (2, 2),
        ZANIK_RETURNED => (3, 2),
        BANISHED | HAM_TASK => (0, 2),
        _ => (0, 0),
    };
    set_bit(engine, &client, "chosen_zanik_location", zanik);
    set_bit(engine, &client, "chosen_undak_location", undak);
    client
}

/// Talks to the first spawned npc of that name, from a walkable tile beside it.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", npc);
    let (nid, x, level, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    // Walls can stand between an npc and a free neighbour tile: the first one that gets a talk wins.
    let mut last = None;
    for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
        let (bx, bz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(bx, bz, level, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, bx, level, bz);
        settle(engine, client, 2);
        talk_to(client, nid);
        let t = converse(engine, client, choices, 60);
        if !t.texts.is_empty() {
            last = Some(t);
            break;
        }
    }
    let t = last.unwrap_or_else(|| panic!("no tile beside {npc} reaches it"));
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

fn no_script_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn undak_asks_for_help_and_the_quest_starts() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_start", 0);
        let t = talk(
            engine,
            &mut client,
            "chosen_undak_0",
            &["Can I help", "Yes.", "That's horrible", "Let's go"],
        );
        assert!(
            t.said("do you know how we Dorgeshuun raise our children?"),
            "{:?}",
            t.texts
        );
        assert!(
            t.said("accompany me to the nursery?"),
            "{:?}",
            t.texts
        );
        assert!(
            t.said("The nursery is at the top of the nearby stairs."),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), STARTED);
        no_script_errors(engine);
    });
}

#[test]
fn declining_leaves_the_quest_unstarted() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_decline", 0);
        talk(
            engine,
            &mut client,
            "chosen_undak_0",
            &["Can I help", "Yes.", "Okay. What", "Not now"],
        );
        assert_eq!(stage(engine, &client), 0);
        no_script_errors(engine);
    });
}

#[test]
fn torzek_and_the_children_name_the_foods() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_children", STARTED);
        let t = talk(
            engine,
            &mut client,
            "chosen_torzek",
            &["Have they eaten", "What did they have"],
        );
        assert!(
            t.said("Each of them had two different things."),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), QUESTIONING);
        let a = talk(engine, &mut client, "chosen_sick_child_1", &["What food"]);
        assert!(
            a.said("green gloop soup and the *cough* frogspawn gumbo"),
            "{:?}",
            a.texts
        );
        let d = talk(engine, &mut client, "chosen_sick_child_2", &["What food"]);
        assert!(
            d.said("I had the frogburger and... oooh... the green gloop soup."),
            "{:?}",
            d.texts
        );
        let g = talk(engine, &mut client, "chosen_sick_child_3", &["What food"]);
        assert!(
            g.said("I had the frogburger and the frogspawn gumbo."),
            "{:?}",
            g.texts
        );
        let u = talk(
            engine,
            &mut client,
            "chosen_undak_0",
            &["I've worked out"],
        );
        assert!(
            u.said("We need to work out which foods are poisoned."),
            "{:?}",
            u.texts
        );
        assert!(
            u.said("Good. I hope you are right about which ones."),
            "{:?}",
            u.texts
        );
        assert_eq!(stage(engine, &client), FOODS_KNOWN);
        no_script_errors(engine);
    });
}

#[test]
fn the_vendors_and_the_accusation() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_vendors", FOODS_KNOWN);
        let m = talk(
            engine,
            &mut client,
            "dorgesh_market_male2",
            &["Which merchants"],
        );
        assert!(m.said("Yuir and Walton."), "{:?}", m.texts);
        let t = talk(
            engine,
            &mut client,
            "dorgesh_market_male1",
            &["Which merchants"],
        );
        assert!(t.said("Walton and Xenia."), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), VENDORS_ASKED);
        let w = talk(
            engine,
            &mut client,
            "chosen_merchant_1",
            &["This is the one", "Yes, I'm sure", "How could you"],
        );
        assert!(
            w.said("you are under arrest for the suspected poisoning"),
            "{:?}",
            w.texts
        );
        assert!(
            w.said("These goblins will poison our society with their godless ways!"),
            "{:?}",
            w.texts
        );
        assert_eq!(stage(engine, &client), ARRESTED);
        no_script_errors(engine);
    });
}

#[test]
fn zanik_returns_the_council_meets_and_she_runs() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_hero", ARRESTED);
        let t = talk(
            engine,
            &mut client,
            "chosen_zanik_20",
            &[
                "I was so worried",
                "You've been gone for months",
                "Yes! What happened",
                "Let's go",
                "Zanik and I brought him down",
                "What would happen",
                "You should hand him over",
                "She means well",
            ],
        );
        assert!(t.said("I'm back! Did you miss me?"), "{:?}", t.texts);
        assert!(
            t.said("does not practice the death penalty"),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), ZANIK_FLED);
        no_script_errors(engine);
    });
}

#[test]
fn undak_sends_the_player_after_zanik() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_search", ZANIK_FLED);
        let t = talk(
            engine,
            &mut client,
            "chosen_undak_40",
            &["Where should I look", "I'll start looking now"],
        );
        assert!(t.said("Zanik has got away from us"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), SEARCHING);
        no_script_errors(engine);
    });
}

#[test]
fn zanik_in_the_cave_comes_back_and_is_banished() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_cave", SEARCHING);
        let t = talk(
            engine,
            &mut client,
            "chosen_zanik_40",
            &[
                "Sit down next to Zanik",
                "(Say nothing",
                "(Say nothing",
                "Yes, and you did the right thing",
                "What did you wish",
                "Someday, we'll build that world",
            ],
        );
        assert!(t.said("What happened,"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), ZANIK_RETURNED);
        let b = talk(
            engine,
            &mut client,
            "chosen_zanik_44",
            &["I have nothing to say", "Goodbye, Zanik"],
        );
        assert!(b.said("this is goodbye"), "{:?}", b.texts);
        assert_eq!(stage(engine, &client), BANISHED);
        no_script_errors(engine);
    });
}

#[test]
fn undak_gives_the_ham_robes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_robes", BANISHED);
        let t = talk(
            engine,
            &mut client,
            "chosen_undak_40",
            &["What is this task", "I'll do it"],
        );
        assert!(t.said("set of H.A.M. robes"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), HAM_TASK);
        no_script_errors(engine);
    });
}

#[test]
fn undak_says_nothing_while_the_vendors_are_asked() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_quiet", STARTED);
        // Leaves the player on a tile that reaches Undak.
        let t = talk(engine, &mut client, "chosen_undak_0", &[]);
        assert!(t.said("The nursery is at the top"), "{:?}", t.texts);
        let want = id(engine, "npc", "chosen_undak_0");
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("Undak is spawned");
        for at in [FOODS_KNOWN, VENDORS_ASKED] {
            set_stage(engine, &client, at);
            talk_to(&mut client, nid);
            let t = converse(engine, &mut client, &[], 20);
            assert!(t.texts.is_empty(), "{:?}", t.texts);
            assert_eq!(stage(engine, &client), at);
        }
        no_script_errors(engine);
    });
}

/// No journal wording has a source: the quest's row opens the scroll with its name and no line.
#[test]
fn the_journal_shows_the_name_and_no_text() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "chosen_journal", STARTED);
        client.if_button(1, com("questlist_v4:quests"), 152, TypeId::NULL);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.tick();
            texts.extend(settexts(&client.packets()));
        }
        assert!(
            texts.iter().any(|(_, t)| t.contains("The Chosen Commander")),
            "{texts:?}"
        );
        let first = com("questjournal_scroll:qj1") as u32;
        let lines: Vec<_> = texts
            .iter()
            .filter(|(c, t)| (first..first + 300).contains(c) && !t.is_empty())
            .collect();
        assert!(lines.is_empty(), "{lines:?}");
        no_script_errors(engine);
    });
}

//! Quiet Before the Swarm at 2011, part 1: the quest list row, the requirement gate, Sir Tiffy's
//! start in Falador Park and the Void Knight Outpost's three greeters (Matthias, Tyr, Korasi).
//!
//! Lines are the runescape.wiki transcript's ("Transcript:Quiet Before the Swarm"); the stage
//! values 5, 10 and 90 are cache 786's (quest config 177, `masterquestvarpbit=vkq1_quest,5,90`;
//! the npc multis list 10).

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const STRENGTH: usize = 2;
/// Falador Park, beside Sir Tiffy's spawn (n46_52).
const PARK: (u16, u16) = (2997, 3373);
/// The Outpost's landing (region 41_41).
const OUTPOST: (u16, u16) = (2681, 2664);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// `vkq1_quest`: bits 0-7 of `vkq1_varp1`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "vkq1_varp1") & 0xFF
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let old = varp(engine, client, "vkq1_varp1");
    set_varp(engine, client, "vkq1_varp1", (old & !0xFF) | stage);
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

/// Logs in standing at `at`, with the requirements met (Imp Catcher done, Wanted! done, 42
/// Strength, 35 Attack) unless `met` is false.
fn login(engine: &mut Engine, name: &str, at: (u16, u16), stage: i32, met: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    if met {
        set_varp(engine, &client, "imp", 2);
        let old = varp(engine, &client, "quest_wanted");
        set_varp(engine, &client, "quest_wanted", (old & !0x7FF) | 11);
    }
    {
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[STRENGTH] = if met { 42 } else { 41 };
        player.stats.base_levels[ATTACK] = 35;
    }
    set_stage(engine, &client, stage);
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    settle(engine, &mut client, 3);
    client
}

fn npc(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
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
        .unwrap_or_else(|| panic!("{name} is spawned"))
        .npc
        .uid
        .nid()
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, who: &str, choices: &[&str]) -> Conversation {
    let nid = npc(engine, client, who);
    talk_to(client, nid);
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "2011 shows {line:?}; {:?} (chat {:?})", t.texts, t.messages);
    }
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

#[test]
fn tiffy_offers_and_starts() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_starter", PARK, 0, true);
        let t = talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights.", "Accept Quest"]);
        says(
            &t,
            &[
                "Do you have any new jobs for me?",
                "Spiffing! You are eager, aren't you? As a matter of fact, I do have a small assignment for you.",
                "What do I have to do?",
                "So, I have to exterminate some cockroaches?",
                "That seems pretty unlikely, but it shouldn't take too long to verify.",
                "That's the spirit! When you get to the outpost, speak to Commodore Matthias.",
                "Yes, sir!",
            ],
        );
        assert_eq!(stage(engine, &client), 5, "Quiet Before the Swarm started");
        no_script_errors(engine, "the start");
    });
}

#[test]
fn tiffy_not_right_now_leaves_it_unstarted() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_decliner", PARK, 0, true);
        let t = talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights.", "Not Right Now"]);
        says(
            &t,
            &[
                "Hmm, I don't really have time to do that right now. Maybe some other time.",
                "What ho, if that's how you feel.",
            ],
        );
        assert_eq!(stage(engine, &client), 0);
        no_script_errors(engine, "the decline");
    });
}

#[test]
fn requirement_refused_when_strength_is_below_42() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_weak", PARK, 0, false);
        let t = talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights."]);
        assert!(!t.said("That's the spirit!"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 0, "the gate holds");
        no_script_errors(engine, "the gate");
    });
}

#[test]
fn tiffy_again_sends_the_player_to_the_outpost() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_again", PARK, 5, true);
        let t = talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights."]);
        says(
            &t,
            &[
                "Find out anything at the Void Knight Outpost?",
                "Err, not yet. I haven't exactly spoken to anyone.",
                "Time is of the essence!",
            ],
        );
        assert_eq!(stage(engine, &client), 5);
        no_script_errors(engine, "the reminder");
    });
}

#[test]
fn matthias_sends_the_player_to_tyr() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_matthias", OUTPOST, 5, true);
        let t = talk(engine, &mut client, "vkq1_matthias_multi", &[]);
        says(
            &t,
            &[
                "Hi, are you Commodore Matthias?",
                "I am.",
                "I've been sent here by Sir Tiffy of the Temple Knights.",
                "Speak to my second in command, Captain Tyr.",
            ],
        );
        assert_eq!(stage(engine, &client), 10);
        let t = talk(engine, &mut client, "vkq1_matthias_multi", &[]);
        says(&t, &["Commodore, I...", "don't bother me unless you've run it by Captain Tyr first."]);
        no_script_errors(engine, "Matthias");
    });
}

#[test]
fn tyr_and_korasi_point_to_matthias() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_greeters", OUTPOST, 5, true);
        let t = talk(engine, &mut client, "vkq1_tyr_multi", &[]);
        says(
            &t,
            &[
                "Hello, I'm looking for Commodore Matthias. Could you point him out to me?",
                "Sure! He's in the building behind me; the man with the white hair.",
            ],
        );
        let t = talk(engine, &mut client, "vkq1_korasi_vkpost_multi", &[]);
        says(
            &t,
            &[
                "Hello, I'm looking for Commodore Matthias. Could you point him out to me?",
                "Certainly. He's to the east of here in the command hut.",
            ],
        );
        assert_eq!(stage(engine, &client), 5);
        no_script_errors(engine, "the greeters");
    });
}

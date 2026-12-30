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
use rs_pack::types::NpcMode;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_vm::subject::ScriptSubject;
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
        engine.tick();
    }
    client.packets();
}

/// Logs in standing at `at`, with the requirements met (Imp Catcher done, Wanted! done, 42
/// Strength, 35 Attack), or with 41 Strength if `met` is false.
fn login(engine: &mut Engine, name: &str, at: (u16, u16), stage: i32, met: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_varp(engine, &client, "imp", 2);
    let old = varp(engine, &client, "quest_wanted");
    set_varp(engine, &client, "quest_wanted", (old & !0x7FF) | 11);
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
        .unwrap_or_else(|| panic!("{name} is spawned"))
        .npc
        .uid
        .nid()
}

fn talk_once(engine: &mut Engine, client: &mut HarnessClient, who: &str, choices: &[&str]) -> Conversation {
    let nid = npc(engine, client, who);
    talk_to(client, nid);
    converse(engine, client, choices, 400)
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, who: &str, choices: &[&str]) -> Conversation {
    let nid = npc(engine, client, who);
    talk_to(client, nid);
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

/// The map build a teleport waits on, then the rest of the talk.
fn after_load(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str], max: usize) -> Conversation {
    client.send(ClientProt::MapBuildComplete, &[]);
    let t = converse(engine, client, choices, max);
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

// ---- Part 2: the nine interviews and the accusation --------------------------------------
// Lines are the transcript's ("Interviewing ...", "Confronting ...", "Talking to ... again after
// figuring out Jessika"). No source found: the stage values 12, 15, 17, 20 and 25 (the cache's
// multis list them) and which usualsus bit belongs to whom (the wiki's list order).

const THANKS: &str = "That's all, thanks.";
const CONFRONT: &str = "Confront about misdeeds.";
const CONFRONT_JESSIKA: &str = "Confront about a crime.";

/// The nine residents, in `vkq1_usualsus1..9` order.
const NINE: [&str; 9] = [
    "vkq1_us_ami_multi",
    "vkq1_us_bernard_multi",
    "vkq1_us_diana_multi",
    "vkq1_us_mikhal_multi",
    "vkq1_jessika_vkpost_multi",
    "vkq1_us_mikhal_gf_multi",
    "vkq1_us_terry_mum_multi",
    "vkq1_us_sam_multi",
    "vkq1_us_terry_multi",
];

/// Moves the player beside `who`.
fn go(engine: &mut Engine, client: &mut HarnessClient, who: &str) {
    let want = id(engine, "npc", who);
    let at = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .unwrap_or_else(|| panic!("{who} is spawned"))
        .npc
        .pathing
        .coord;
    engine.harness_telejump(client.pid, at.x(), 0, at.z() + 1);
    settle(engine, client, 3);
}

fn talk_at(engine: &mut Engine, client: &mut HarnessClient, who: &str, choices: &[&str]) -> Conversation {
    // The residents wander, so close up on where `who` has got to.
    let nid = npc(engine, client, who);
    {
        let n = &mut engine.get_npc_mut(nid).expect("the resident").npc;
        n.default_mode = NpcMode::None;
        n.interaction.target_op = Some(NpcMode::None as u8);
        n.pathing.clear_waypoints();
    }
    settle(engine, client, 2);
    go(engine, client, who);
    let mut t = talk_once(engine, client, who, choices);
    // Another resident may stand on the tile south of it: try the other sides.
    for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, -1)] {
        if !(t.texts.is_empty() && t.messages.iter().any(|m| m.contains("reach"))) {
            break;
        }
        assert!(engine.harness_player(client.pid).is_some(), "the player is still logged in");
        let at = engine.get_npc(nid).expect("the resident").npc.pathing.coord;
        engine.harness_telejump(client.pid, (at.x() as i32 + dx) as u16, 0, (at.z() as i32 + dz) as u16);
        settle(engine, client, 3);
        t = talk_once(engine, client, who, choices);
    }
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    // Let it wander again, so it is not left standing in another resident's way.
    let n = &mut engine.get_npc_mut(nid).expect("the resident").npc;
    n.default_mode = NpcMode::Wander;
    n.interaction.target_op = Some(NpcMode::Wander as u8);
    t
}

/// The nine interview bits (bits 8-16 of `vkq1_varp1`).
fn flags(engine: &Engine, client: &HarnessClient) -> i32 {
    (varp(engine, client, "vkq1_varp1") >> 8) & 0x1FF
}

#[test]
fn tyr_gives_the_investigation() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_tyr_first", OUTPOST, 10, true);
        let t = talk_at(engine, &mut client, "vkq1_tyr_multi", &[]);
        says(
            &t,
            &[
                "Captain Tyr?",
                "That's me. How can I help you?",
                "I'd recommend talking to the people on this half of the island first.",
                "I think there are 9 people you should talk to, and we'll see how far we get.",
            ],
        );
        assert_eq!(stage(engine, &client), 12);
        let t = talk_at(engine, &mut client, "vkq1_tyr_multi", &[]);
        says(&t, &["Making progress with your investigation?", "Keep at it."]);
        assert_eq!(stage(engine, &client), 12);
        no_script_errors(engine, "Tyr's first talk");
    });
}

#[test]
fn nine_interviews_flag_each_and_finish_the_round() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_nine", OUTPOST, 12, true);
        for (i, who) in NINE.iter().enumerate() {
            assert_eq!(flags(engine, &client) & (1 << i), 0, "{who} not yet interviewed");
            talk_at(engine, &mut client, who, &[THANKS]);
            assert_ne!(flags(engine, &client) & (1 << i), 0, "{who} is flagged");
            let want = if i < 8 { 12 } else { 15 };
            assert_eq!(stage(engine, &client), want, "after {who}");
        }
        assert_eq!(flags(engine, &client), 0x1FF);
        no_script_errors(engine, "the interviews");
    });
}

#[test]
fn interview_lines() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_lines", OUTPOST, 12, true);
        let t = talk_at(engine, &mut client, "vkq1_us_mikhal_multi", &["Why are you so busy?", THANKS]);
        says(&t, &["Does stealing someone's girlfriend count?", "I'm working extra hours and training more"]);
        let t = talk_at(engine, &mut client, "vkq1_jessika_vkpost_multi", &["What is your research about?", THANKS]);
        says(&t, &["I'm studying pests and the portals they create."]);
        let t = talk_at(engine, &mut client, "vkq1_us_sam_multi", &["Ask about escaped pest.", THANKS]);
        says(&t, &["I don't have any cake!", "I'm going to put that down as a 'no', then."]);
        let t = talk_at(engine, &mut client, "vkq1_us_terry_mum_multi", &["Couldn't your son have broken the vase?", THANKS]);
        says(&t, &["My boy would never lie to me."]);
        let t = talk_at(engine, &mut client, "vkq1_us_bernard_multi", &["What do you think she's up to?", THANKS]);
        says(&t, &["Pests should be destroyed, it's as simple as that."]);
        no_script_errors(engine, "the interview lines");
    });
}

#[test]
fn tyr_summary_opens_the_accusation() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_summary", OUTPOST, 15, true);
        let t = talk_at(engine, &mut client, "vkq1_tyr_multi", &[]);
        says(
            &t,
            &[
                "I've spoken to everyone, I think.",
                "Very thoroughly done.",
                "If you think you have a candidate, confront that person to see what they say.",
            ],
        );
        assert_eq!(stage(engine, &client), 17);
        assert_ne!(varp(engine, &client, "vkq1_varp1") & (1 << 17), 0, "Tyr's bit");
        let t = talk_at(engine, &mut client, "vkq1_tyr_multi", &[]);
        says(&t, &["Have you confronted anyone about releasing a pest?", "Err, no. Not yet."]);
        assert_eq!(stage(engine, &client), 17);
        no_script_errors(engine, "Tyr's summary");
    });
}

#[test]
fn wrong_accusations_leave_the_stage() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_wrong", OUTPOST, 17, true);
        let t = talk_at(engine, &mut client, "vkq1_us_ami_multi", &[CONFRONT, "You stole money from Diana."]);
        says(&t, &["I believe you've done something wrong.", "Omygosh! You won't tell her, will you?"]);
        let t = talk_at(engine, &mut client, "vkq1_us_terry_multi", &[CONFRONT, "You broke Mrs Gord's vase."]);
        says(&t, &["No, I did not!", "It was an accident!"]);
        let t = talk_at(engine, &mut client, "vkq1_us_sam_multi", &["Confront about a misdeeds.", "You let a pest escape to the mainland."]);
        says(&t, &["Pests steal cakes! Stop the pests!"]);
        let t = talk_at(
            engine,
            &mut client,
            "vkq1_jessika_vkpost_multi",
            &[CONFRONT_JESSIKA, "You have broken Mrs Gord's vase."],
        );
        says(&t, &["No, I didn't. I haven't been to Mrs Gord's in weeks."]);
        assert_eq!(stage(engine, &client), 17, "wrong guesses loop");
        no_script_errors(engine, "the wrong accusations");
    });
}

#[test]
fn accusing_jessika_of_the_pest_advances_and_tyr_sends_the_player_on() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_jessika", OUTPOST, 17, true);
        let t = talk_at(
            engine,
            &mut client,
            "vkq1_jessika_vkpost_multi",
            &[CONFRONT_JESSIKA, "You let a pest escape to the mainland."],
        );
        says(
            &t,
            &[
                "No! No. I didn't. You have no proof!",
                "I think I'll present my findings to Captain Tyr and see what he thinks.",
            ],
        );
        assert_eq!(stage(engine, &client), 20);
        let t = talk_at(engine, &mut client, "vkq1_jessika_vkpost_multi", &[]);
        says(&t, &["I'm afraid I'm going to have to report you to Captain Tyr.", "But I didn't do anything wrong!"]);
        let t = talk_at(engine, &mut client, "vkq1_tyr_multi", &[]);
        says(
            &t,
            &[
                "I confronted Jessika about releasing a pest.",
                "You must report this to the Commodore.",
            ],
        );
        assert_eq!(stage(engine, &client), 25);
        let t = talk_at(engine, &mut client, "vkq1_tyr_multi", &[]);
        says(&t, &["I'm about to go into the field."]);
        no_script_errors(engine, "the accusation");
    });
}

#[test]
fn residents_talk_again_after_jessika() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_after", OUTPOST, 20, true);
        let cases = [
            ("vkq1_us_ami_multi", "She forgave me and we had a long talk about everything."),
            ("vkq1_us_bernard_multi", "You caused quite a stir with all your questions."),
            ("vkq1_us_diana_multi", "I'd like to thank you for getting my sister to talk to me."),
            ("vkq1_us_mikhal_multi", "We're engaged!"),
            ("vkq1_us_mikhal_gf_multi", "He proposed!"),
            ("vkq1_us_terry_mum_multi", "I can't believe my son"),
            ("vkq1_us_sam_multi", "I don't have any-"),
            ("vkq1_us_terry_multi", "I've been grounded for the rest of my life because of you!"),
        ];
        for (who, line) in cases {
            let t = talk_at(engine, &mut client, who, &[]);
            says(&t, &[line]);
        }
        assert_eq!(stage(engine, &client), 20);
        no_script_errors(engine, "after Jessika");
    });
}

// Part 3: the report to Commodore Matthias, Jessika's mind and the arrest. Stage 35 is the
// cache's vkq1_jessika_arrested multis' (they show from 35); the slot order is the shuffle in
// vkq1_mind.rs2 (no source found for it).

/// The slider's slot centres inside the copied region: (7 + 2 * column, 2 + 2 * row).
fn slot_offset(slot: u16) -> (u16, u16) {
    (7 + 2 * (slot % 3), 2 + 2 * (slot / 3))
}

/// The slide npc standing on `slot` of the region whose origin is (`ox`, `oz`).
fn slide_at(engine: &Engine, ox: u16, oz: u16, slot: u16) -> Option<(Nid, u16, u16)> {
    let (dx, dz) = slot_offset(slot);
    engine.npc_list.npcs.iter().flatten().find_map(|n| {
        let c = n.npc.pathing.coord;
        (c.x() == ox + dx && c.z() == oz + dz).then(|| (n.npc.uid.nid(), c.x(), c.z()))
    })
}

fn enter_mind(engine: &mut Engine, name: &str) -> (HarnessClient, u16, u16, u8) {
    let mut client = login(engine, name, OUTPOST, 25, true);
    let t = talk_at(engine, &mut client, "vkq1_matthias_multi", &["Yes."]);
    says(
        &t,
        &[
            "Commodore, I think I've made a breakthrough",
            "are you willing to enter Jessika's mind",
            "I'll do it.",
            "Drink the potion and focus on the memories",
        ],
    );
    client.send(ClientProt::MapBuildComplete, &[]);
    settle(engine, &mut client, 10);
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    // The player lands at (4, 4) of the copied region.
    (client, c.x() - 4, c.z() - 4, c.y())
}

#[test]
fn matthias_refuses_without_consent() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_mind_no", OUTPOST, 25, true);
        go(engine, &mut client, "vkq1_matthias_multi");
        let nid = npc(engine, &client, "vkq1_matthias_multi");
        world::meet(engine, client.pid, nid);
        settle(engine, &mut client, 3);
        let before = engine.harness_player(client.pid).unwrap().pathing.coord;
        let t = talk_once(engine, &mut client, "vkq1_matthias_multi", &["No."]);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        says(&t, &["That's unfortunate. I will not proceed with this line of enquiry"]);
        assert_eq!(stage(engine, &client), 25);
        let after = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((before.x(), before.z()), (after.x(), after.z()));
        no_script_errors(engine, "the refusal");
    });
}

#[test]
fn drinking_the_potion_enters_the_mind_and_unscrambling_it_arrests_jessika() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, ox, oz, level) = enter_mind(engine, "vkq1_mind_yes");
        assert!(ox.abs_diff(OUTPOST.0) > 100 || oz.abs_diff(OUTPOST.1) > 100, "the mind is a region of its own");
        assert_eq!(stage(engine, &client), 25);
        assert!(slide_at(engine, ox, oz, 2).is_some(), "a block waits on slot 2");
        assert!(slide_at(engine, ox, oz, 1).is_none(), "slot 1 is the empty one");
        // A block that is not beside the empty slot does not move.
        let (nid, x, z) = slide_at(engine, ox, oz, 6).unwrap();
        engine.harness_telejump(client.pid, x - 1, level, z);
        settle(engine, &mut client, 2);
        client.op_npc(1, nid);
        settle(engine, &mut client, 6);
        assert!(slide_at(engine, ox, oz, 6).is_some(), "slot 6 is not beside the hole");
        // The wiki's solution, one block into the empty slot at a time.
        let mut hole = 1u16;
        for slot in [2u16, 5, 8, 7, 6, 3, 0, 1, 4] {
            let (nid, x, z) = slide_at(engine, ox, oz, slot).unwrap_or_else(|| panic!("a block on slot {slot} (hole {hole})"));
            // Stand beside the block: another block may fill the west tile, so try the other sides.
            let mut seen = None;
            let mut diag = String::new();
            for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, 1), (0, -1)] {
                engine.harness_telejump(client.pid, (x as i32 + dx) as u16, level, (z as i32 + dz) as u16);
                settle(engine, &mut client, 2);
                diag = {
                    let p = engine.harness_player(client.pid).unwrap();
                    format!("delayed {} in build area {} player {:?} npc {x},{z} nid {nid}", p.state.delayed, p.build_area.npcs.contains(nid), p.pathing.coord)
                };
                client.op_npc(1, nid);
                seen = Some(converse(engine, &mut client, &[], 8));
                // The last slide solves it, and the mind is torn down at once.
                if slot == 4 || slide_at(engine, ox, oz, hole).is_some() {
                    break;
                }
            }
            assert!(slot == 4 || slide_at(engine, ox, oz, hole).is_some(), "the block on slot {slot} slid into slot {hole}; errors {:?}; chat {:?}; {diag}", engine.script_errors.take(), seen.map(|c| c.messages));
            hole = slot;
        }
        // The cutscene waits on the map rebuild back to the Outpost: the client confirms it.
        for _ in 0..60 {
            converse(engine, &mut client, &[], 15);
            if engine.harness_player(client.pid).is_none() || stage(engine, &client) == 35 {
                break;
            }
            client.send(ClientProt::MapBuildComplete, &[]);
        }
        assert_eq!(stage(engine, &client), 35);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(c.x().abs_diff(OUTPOST.0) < 20 && c.z().abs_diff(OUTPOST.1) < 20, "back at the Outpost");
        no_script_errors(engine, "the mind");
    });
}

// Part 4 of the build, "Plan of Action" and Tiffy's report. Stages 40 and 45 are inferred from the
// cache multis (the Outpost's knights show through 40 and are gone from 45; no source states them).

#[test]
fn matthias_holds_the_plan_of_action_then_answers_questions() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_plan", OUTPOST, 35, true);
        let t = talk_at(
            engine,
            &mut client,
            "vkq1_matthias_multi",
            &[
                "Why can't I go in the landing party with you?",
                "What's the Valluta that was mentioned?",
                "How do you plan on tracking the pest?",
                "I don't have any more questions.",
            ],
        );
        says(
            &t,
            &[
                "Our worst nightmare is upon us",
                "It will be no easy feat, but I think the best course",
                "Perhaps we should use Jessika to track it, sir.",
                "It is because of her actions we are in this mess.",
                "Sir, what about the Valluta?",
                "Do you believe every fairy tale you've ever heard?",
                "Seek balance, everyone.",
                "I was hoping you'd speak to me.",
                "Could I ask you some questions?",
                "We still have a lot of preparation to do before we leave.",
                "Oh, that old wives' tale.",
                "pests leave signs of their presence",
                "Report to Sir Tiffy and then meet us at Port Sarim.",
            ],
        );
        assert_eq!(stage(engine, &client), 40);
        no_script_errors(engine, "the plan of action");
    });
}

#[test]
fn the_knights_talk_of_the_landing_party_and_tiffy_hears_the_report() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_after_plan", OUTPOST, 40, true);
        let cases = [
            ("vkq1_tyr_multi", "I'll relish the chance to prove myself to the Commodore."),
            ("vkq1_us_diana_multi", "I have a bad feeling about this."),
            ("vkq1_us_bernard_multi", "I look forward to it."),
            ("vkq1_us_sam_multi", "I must stop them getting my cake!"),
            ("vkq1_us_mikhal_gf_multi", "I hope Mikhal's okay."),
            ("vkq1_us_mikhal_multi", "It looks like all my hard work has paid off."),
            ("vkq1_us_terry_multi", "I'm so jealous."),
            ("vkq1_us_ami_multi", "I was selected!"),
            ("vkq1_us_terry_mum_multi", "My husband must be turning in his grave."),
            ("vkq1_korasi_vkpost_multi", "I'm thrilled the Commodore thinks I'm ready"),
            ("vkq1_arrested_squire_multi", "No, no one can see the prisoner."),
        ];
        for (who, line) in cases {
            let t = talk_at(engine, &mut client, who, &[]);
            says(&t, &[line]);
        }
        let t = talk_at(engine, &mut client, "vkq1_jessika_arrested_vkpost_multi", &[]);
        says(&t, &["I'm sorry, you can't go in there", "Is that you"]);
        assert_eq!(stage(engine, &client), 40);

        engine.harness_telejump(client.pid, PARK.0, 0, PARK.1);
        settle(engine, &mut client, 3);
        let t = talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights."]);
        says(
            &t,
            &[
                "Sir, I've completed my investigation at the Void Knight Outpost.",
                "Ah, reporting back about the pest sightings?",
                "And he shall have it! Let's go meet that ship",
            ],
        );
        // The player is sent to Port Sarim and the scene plays once the map is built.
        let t = after_load(engine, &mut client, &[], 120);
        says(
            &t,
            &[
                "Korasi! What's wrong? Where is everyone else?",
                "Did you see what happened, lad?",
                "She just appeared out of nowhere.",
                "No ship has arrived with a contingent of Void Knights?",
                "I've seen no Void Knight ships today.",
                "Uuuuuugh, where am I? What happened?",
                "Something is afoot.",
                "I'm here, Sir Tiffy. What's going on?",
                "Send in Lady Table.",
                "I'll send her now.",
                "Lady Table, please escort Commander Korasi to HQ, quickly.",
                "Yes, Sir Tiffy.",
            ],
        );
        assert_eq!(stage(engine, &client), 47);
        // And back to Falador Park.
        let t = after_load(engine, &mut client, &[], 12);
        let _ = t;
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(c.x().abs_diff(PARK.0) <= 3 && c.z().abs_diff(PARK.1) <= 3, "back at the park: {c:?}");
        no_script_errors(engine, "Tiffy's report");
    });
}

fn give_obj(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str) {
    let obj = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let invid = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&invid).unwrap().set(slot, obj, 1);
}

fn far_from_park(engine: &Engine, client: &HarnessClient) -> bool {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    c.x().abs_diff(PARK.0) > 64 || c.z().abs_diff(PARK.1) > 64
}

#[test]
fn tiffy_takes_an_empty_handed_player_to_hq() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_hq", PARK, 47, true);
        let t = talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights."]);
        says(
            &t,
            &[
                "Korasi arrived safely at Temple Knight HQ.",
                "Can I see her? We need to find out what happened.",
                "Since you're not carrying anything, we can go right now.",
            ],
        );
        let t = after_load(engine, &mut client, &[], 12);
        let _ = t;
        assert!(far_from_park(engine, &client), "in the HQ copy");
        let t = talk(engine, &mut client, "vkq1_sirtiffy", &[]);
        says(&t, &["We need to determine what happened. She knows you, so she will be more open with you."]);
        no_script_errors(engine, "the way to HQ");
    });
}

#[test]
fn tiffy_wants_everything_banked() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (inv, name) in [("inv", "logs"), ("worn", "bronze_sword")] {
            let mut client = login(engine, &format!("vkq1_hq_{inv}"), PARK, 47, true);
            give_obj(engine, &client, inv, 3, name);
            let t = talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights."]);
            says(&t, &["I can't let you in until you've put everything you're carrying in your bank, old boy."]);
            assert!(!far_from_park(engine, &client));
            assert_eq!(stage(engine, &client), 47);
        }
        no_script_errors(engine, "the bank check");
    });
}

/// Korasi's talk at HQ and the bridge dream it leads to.
fn at_hq_korasi(engine: &mut Engine, name: &str, choices: &[&str]) -> (HarnessClient, Conversation) {
    let mut client = login(engine, name, PARK, 47, true);
    talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights."]);
    after_load(engine, &mut client, &[], 12);
    let nid = npc(engine, &client, "vkq1_korasi_tkhq");
    talk_to(&mut client, nid);
    let t = converse(engine, &mut client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    (client, t)
}

#[test]
fn korasi_will_not_go_into_her_mind_until_asked_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (client, t) = at_hq_korasi(engine, "vkq1_korasi_no", &["No."]);
        says(
            &t,
            &[
                "Korasi, what happened?",
                "I don't remember. We set sail from the Outpost and then...",
                "How did you end up on the docks?",
                "Those memories are locked away",
                "Are you ready to go",
                "No, not right now. I'll come back in a bit.",
                "Very well.",
            ],
        );
        assert_eq!(stage(engine, &client), 47);
        no_script_errors(engine, "declining the potion");
    });
}

#[test]
fn korasi_sends_the_player_over_the_bridge() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, t) = at_hq_korasi(engine, "vkq1_korasi_yes", &["Yes."]);
        says(&t, &["Yes, let's do it.", "Great!"]);
        assert_eq!(stage(engine, &client), 50);
        client.send(ClientProt::MapBuildComplete, &[]);
        settle(engine, &mut client, 10);
        assert!(far_from_park(engine, &client), "in the bridge copy");
        no_script_errors(engine, "entering Korasi's mind");
    });
}

#[test]
fn tyr_cannot_speak_while_the_pest_is_loose() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for stage in [45, 47, 50] {
            let mut client = login(engine, &format!("vkq1_tyr_{stage}"), OUTPOST, stage, true);
            let t = talk_at(engine, &mut client, "vkq1_tyr_multi", &[]);
            says(&t, &["A huge pest insurgence is happening and I must lead the knights!"]);
        }
        no_script_errors(engine, "Tyr");
    });
}

// ---- Part 3: the bridge of Korasi's mind -------------------------------------------------
// Lines and menu headers are the transcript's and the 2010-06-24 recording's
// (https://youtu.be/3qmFYt5o7QY). No source found: stage 55 and the tiles the player stands on.

/// The region copy's south-west corner, from the arrival tile (16, 9) in it.
fn into_the_bridge(engine: &mut Engine, name: &str) -> (HarnessClient, (u16, u16)) {
    let (mut client, _) = at_hq_korasi(engine, name, &["Yes."]);
    client.send(ClientProt::MapBuildComplete, &[]);
    settle(engine, &mut client, 10);
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (client, (c.x() - 16, c.z() - 9))
}

/// `vkq1_bridge_total`: bits 15-18 of `vkq1_varp_temp2`.
fn toll(engine: &Engine, client: &HarnessClient) -> i32 {
    (varp(engine, client, "vkq1_varp_temp2") >> 15) & 0xF
}

/// Talks to the toll booth at the start (east) end, or its mirror at the other.
fn booth(
    engine: &mut Engine,
    client: &mut HarnessClient,
    origin: (u16, u16),
    far_end: bool,
    choices: &[&str],
) -> Conversation {
    let (name, x) = if far_end { ("vkq1_bridge_tollbooth_mirror", 5) } else { ("vkq1_bridge_tollbooth", 13) };
    let loc = engine.cache.locs.get_by_debugname(name).expect("the booth").id;
    settle(engine, client, 3);
    let at = |engine: &Engine, client: &HarnessClient| {
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        (c.x() as i32 - origin.0 as i32, c.z() as i32 - origin.1 as i32)
    };
    let before = at(engine, client);
    client.op_loc(1, origin.0 + x, origin.1 + 9, loc);
    let t = converse(engine, client, choices, 400);
    let after = at(engine, client);
    assert!(!t.texts.is_empty(), "no answer from {name}: player {before:?} then {after:?}, errors {:?}", engine.script_errors.take());
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

#[test]
fn the_bridge_puzzle_solves_in_five_crossings() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, origin) = into_the_bridge(engine, "vkq1_bridge_solve");
        let t = talk(engine, &mut client, "vkq1_bridge_b_start_multi", &[]);
        says(&t, &["You must speak to the crossing guardian."]);
        let t = booth(engine, &mut client, origin, false, &["What do I need to do?", "Could you be less cryptic?"]);
        says(&t, &["Erm, hello?", "Greetings.", "No two brains are alike.", "go over fifteen", "Two memories may cross"]);

        let t = talk(engine, &mut client, "vkq1_bridge_b_start_multi", &["I'll cross with you."]);
        says(&t, &["My weight in memories is two."]);
        assert_eq!(toll(engine, &client), 2);
        booth(engine, &mut client, origin, true, &["Send someone over the bridge.", "Yourself"]);
        assert_eq!(toll(engine, &client), 3);
        let t = talk(engine, &mut client, "vkq1_bridge_c_start_multi", &["You cross with Diana."]);
        says(&t, &["My weight in memories is five."]);
        assert_eq!(toll(engine, &client), 11);
        booth(engine, &mut client, origin, false, &["Send someone over the bridge.", "Bernard"]);
        assert_eq!(toll(engine, &client), 13);
        assert_eq!(stage(engine, &client), 50);
        let t = talk(engine, &mut client, "vkq1_bridge_b_start_multi", &["I'll cross with you."]);
        says(&t, &["You have successfully gotten everyone across the bridge."]);
        assert_eq!(toll(engine, &client), 15);
        assert_eq!(stage(engine, &client), 55);
        no_script_errors(engine, "the bridge");
    });
}

#[test]
fn the_bridge_starts_over_above_fifteen_or_on_request() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, origin) = into_the_bridge(engine, "vkq1_bridge_reset");
        booth(engine, &mut client, origin, false, &["What do I need to do?", "Could you be less cryptic?"]);
        talk(engine, &mut client, "vkq1_bridge_d_start_multi", &["I'll cross with you."]);
        assert_eq!(toll(engine, &client), 8);
        booth(engine, &mut client, origin, true, &["Send someone over the bridge.", "Yourself"]);
        talk(engine, &mut client, "vkq1_bridge_c_start_multi", &["I'll cross with you."]);
        booth(engine, &mut client, origin, true, &["Send someone over the bridge.", "Yourself"]);
        assert_eq!(toll(engine, &client), 15);
        let t = talk(engine, &mut client, "vkq1_bridge_b_start_multi", &["I'll cross with you."]);
        says(&t, &["You have placed too great a toll on Korasi's memory and must start over."]);
        assert_eq!(toll(engine, &client), 0);

        talk(engine, &mut client, "vkq1_bridge_b_start_multi", &["I'll cross with you."]);
        assert_eq!(toll(engine, &client), 2);
        let t = booth(engine, &mut client, origin, true, &["I want to reset the memory."]);
        says(&t, &["Very well..."]);
        assert_eq!(toll(engine, &client), 0);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x(), c.z()), (origin.0 + 16, origin.1 + 9), "back at the start end");
        no_script_errors(engine, "the reset");
    });
}

// ---- Part 4: the riddle, the memory fights and the finish --------------------------------
// Lines are the transcript's ("The Second Puzzle" to "Finishing off"), the riddle's answer and the
// rewards the 2011 wiki's. No source found: stages 60, 65, 70 and 75 and the tiles.

/// Korasi's talk at HQ with the player already at `stage`, into that memory.
fn into_memory(engine: &mut Engine, name: &str, stage: i32) -> (HarnessClient, (u16, u16)) {
    let mut client = login(engine, name, PARK, 47, true);
    talk(engine, &mut client, "rd_teleporter_guy", &["Void Knights."]);
    after_load(engine, &mut client, &[], 12);
    set_stage(engine, &client, stage);
    let nid = npc(engine, &client, "vkq1_korasi_tkhq");
    talk_to(&mut client, nid);
    converse(engine, &mut client, &["Yes."], 40);
    client.send(ClientProt::MapBuildComplete, &[]);
    converse(engine, &mut client, &[], 20);
    settle(engine, &mut client, 5);
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    assert!(far_from_park(engine, &client), "in the memory: {c:?}");
    (client, (c.x(), c.z()))
}

/// Knight `n`'s "Assign" option. `from` is the riddle's arrival tile, (8, 20) in the region.
fn assign(engine: &mut Engine, client: &mut HarnessClient, from: (u16, u16), n: u16, choices: &[&str]) {
    let name = format!("vkq1_ghost_hint_{n}");
    let loc = engine.cache.locs.get_by_debugname(&name).expect("the knight").id;
    settle(engine, client, 2);
    client.op_loc(2, from.0 - 8 + 5 + n, from.1 - 20 + 19, loc);
    let t = converse(engine, client, choices, 100);
    assert!(t.unanswered.is_none(), "knight {n} {choices:?}: {:?} after {:?}", t.unanswered, t.texts);
    no_script_errors(engine, &format!("knight {n} {choices:?}"));
}

#[test]
fn the_riddle_solved_opens_the_attack_on_the_ship() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, from) = into_memory(engine, "vkq1_riddle", 55);
        let loc = engine.cache.locs.get_by_debugname("vkq1_ghost_hint_5").unwrap().id;
        client.op_loc(1, from.0 - 8 + 10, from.1 - 1, loc);
        let t = converse(engine, &mut client, &["Hear what they're assigned to.", "Nothing"], 100);
        says(&t, &[
            "The Commodore was thinking about Jessika. He didn't see the shark or the seagull and he wasn't in the hold.",
            "I am Ami. I was standing nowhere, thinking about nothing. I saw nothing.",
        ]);
        // Commodore, Korasi, Diana, Bernard, Ami.
        let answer = [
            ("Helm", "Jessika", "Clouds"),
            ("Hold", "Promotion", "Pest"),
            ("Main deck", "Fighting", "Seagull"),
            ("Crow's nest", "Lunch", "Seaweed"),
            ("Rigging", "Sister", "Shark"),
        ];
        for (n, (place, think, saw)) in answer.into_iter().enumerate() {
            let n = n as u16 + 1;
            assign(engine, &mut client, from, n, &["Ship position", place]);
            assign(engine, &mut client, from, n, &["Thinking", think]);
            assert_eq!(stage(engine, &client), 55, "one fact short");
            assign(engine, &mut client, from, n, &["Saw", saw]);
        }
        assert_eq!(stage(engine, &client), 60, "the riddle is solved");
        no_script_errors(engine, "the riddle");
    });
}

fn run(engine: &mut Engine, pid: Pid, script: &str) {
    let uid = engine.harness_player(pid).unwrap().uid;
    engine
        .run_script_by_name(script, Some(ScriptSubject::Player(uid)), None, Some(true), Some(true), None)
        .unwrap_or_else(|e| panic!("{script}: {e:?}"));
}

/// Attacks the nearest `name` until the stage reaches `to`.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str, to: i32) {
    for _ in 0..40 {
        if stage(engine, client) >= to {
            return;
        }
        set_varp(engine, client, "varplayer_1240", 990 << 1);
        let want = id(engine, "npc", name);
        if engine.npc_list.npcs.iter().flatten().any(|n| n.npc.uid.id() == want) {
            let nid = npc(engine, client, name);
            client.op_npc(2, nid);
        }
        settle(engine, client, 10);
    }
    panic!("{name} never died: stage {}", stage(engine, client));
}

#[test]
fn the_player_cannot_die_in_korasis_memory() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, from) = into_memory(engine, "vkq1_undying", 60);
        set_varp(engine, &client, "varplayer_1240", 0);
        let pid = client.pid;
        run(engine, pid, "[queue,player_death]");
        settle(engine, &mut client, 10);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(c.x().abs_diff(from.0) < 16 && c.z().abs_diff(from.1) < 16, "still aboard: {c:?}");
        assert_eq!(varp(engine, &client, "varplayer_1240") >> 1 & 0x7FFF, 100, "life points back");
        no_script_errors(engine, "dying in a memory");
    });
}

#[test]
fn the_fights_and_the_debrief() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, from) = into_memory(engine, "vkq1_fights", 60);
        engine.harness_player_mut(client.pid).unwrap().stats.levels[STRENGTH] = 99;
        engine.harness_player_mut(client.pid).unwrap().stats.levels[ATTACK] = 99;
        world::ready_to_fight(&mut client);
        kill(engine, &mut client, "vkq1_pest_torcher_korasis", 65);
        settle(engine, &mut client, 10);
        let ladder = engine.cache.locs.get_by_debugname("vkq1_combat_ship_ladder").unwrap().id;
        // Arrival (9, 10) in the region, the ladder at (11, 10).
        client.op_loc(1, from.0 + 2, from.1, ladder);
        let t = converse(engine, &mut client, &[], 40);
        says(&t, &["Commodore, they're all dead! Commodore?"]);
        kill(engine, &mut client, "vkq1_pest_shifter_korasis", 70);
        // The scene at the helm, then HQ and the debrief.
        let t = converse(engine, &mut client, &[], 200);
        let u = after_load(engine, &mut client, &[], 200);
        let mut texts = t.texts.clone();
        texts.extend(u.texts.clone());
        for line in ["Korasi! Get away. Get to shore, NOW!", "Everyone's dead.", "Korasi, you will stay here and recover."] {
            assert!(texts.iter().any(|s| s.replace("<br>", " ").contains(line)), "{line:?}: {texts:?}");
        }
        assert_eq!(stage(engine, &client), 75);
        let t = talk(engine, &mut client, "vkq1_korasi_tkhq", &[]);
        says(&t, &["How are you doing, Korasi?", "I'll be okay. Please speak to Tyr soon"]);
        no_script_errors(engine, "the fights");
    });
}

#[test]
fn telling_tyr_completes_the_quest_and_pays_the_rewards() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "vkq1_finisher", OUTPOST, 75, true);
        let (attack, strength) = {
            let p = engine.harness_player(client.pid).unwrap();
            (p.stats.xp[ATTACK], p.stats.xp[STRENGTH])
        };
        let t = talk_at(engine, &mut client, "vkq1_tyr_multi", &[]);
        says(&t, &["Tyr, I must speak with you.", "I'd like to thank you for all the help you have shown the Void Knights."]);
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 90);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.stats.xp[ATTACK] - attack, 40_000);
        assert_eq!(p.stats.xp[STRENGTH] - strength, 49_000);
        let seal = engine.cache.objs.get_by_debugname("pest_seal_8").unwrap().id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let held = p.invs.get(&inv).unwrap().total(seal);
        assert_eq!(held, 1, "the void seal");
        for (who, line) in [
            ("vkq1_us_mikhal_gf_multi", "He's dead! He's dead! My Mikhal is dead!"),
            ("vkq1_us_terry_mum_multi", "I heard about the landing party. All those young people"),
            ("vkq1_us_terry_multi", "I heard about the landing party. All my friends"),
        ] {
            engine.harness_close_modal(client.pid);
            let t = talk_at(engine, &mut client, who, &[]);
            says(&t, &[line]);
        }
        no_script_errors(engine, "the finish");
    });
}

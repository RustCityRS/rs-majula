//! Hunt for Red Raktuber at 647, part 1 (`quests/quest_red_raktuber`): Larry's start in the
//! zoo's straitjacket, the footprint at Witchaven, the Chief Zookeeper and the release. Stage
//! numbers follow the cache's multinpc and multiloc ranges on `peng_rak_quest`.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const THIEVING: usize = 17;
const HUNTER: usize = 21;
const CONSTRUCTION: usize = 22;

/// `peng_rak_quest` stages: Larry shown (1), started, footprint inspected, Larry released.
const SHOWN: i32 = 1;
const STARTED: i32 = 10;
const FOUND: i32 = 15;
const RELEASED: i32 = 25;
/// Part 2: suited at the iceberg, interrogation done, reported to Larry (our picks inside the
/// cache's multinpc ranges on `peng_rak_quest`).
const SUITED: i32 = 30;
const INTERROGATED: i32 = 35;
const REPORTED: i32 = 40;

const COLD_WAR_COMPLETE: i32 = 135;
const SEA_SLUG_COMPLETE: i32 = 12;

const FOOTPRINT: (u16, u16) = (2704, 3274);

fn varp_id(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .varps
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp_id(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp_id(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// A varbit stored in the low byte of its varp (`peng_quest` and `peng_rak_quest`: bits 0-7).
fn set_low_byte(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let old = var(engine, client, name);
    set_var(engine, client, name, (old & !0xff) | value);
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "peng_rak_main") & 0xff
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, stage: i32, ready: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_low_byte(engine, &client, "peng_rak_main", stage);
    if ready {
        set_low_byte(engine, &client, "peng_var", COLD_WAR_COMPLETE);
        set_var(engine, &client, "seaslugquest", SEA_SLUG_COMPLETE);
        let p = engine.harness_player_mut(client.pid).unwrap();
        for (skill, level) in [(THIEVING, 38), (CONSTRUCTION, 45), (HUNTER, 45)] {
            p.stats.levels[skill] = level;
            p.stats.base_levels[skill] = level;
        }
    }
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn npc_nid(engine: &Engine, name: &str) -> (rs_util::Nid, u16, u16) {
    let want = *engine.cache.npcs.debugnames.get(name).unwrap();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn walkable(x: u16, z: u16, level: u8) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// Walkable tiles within two of (x, z), nearest first.
fn near(x: u16, z: u16) -> Vec<(u16, u16)> {
    near_at(x, z, 0)
}

fn near_at(x: u16, z: u16, level: u8) -> Vec<(u16, u16)> {
    let mut tiles: Vec<(i16, i16)> = Vec::new();
    for dx in -2i16..=2 {
        for dz in -2i16..=2 {
            if dx != 0 || dz != 0 {
                tiles.push((dx, dz));
            }
        }
    }
    tiles.sort_by_key(|&(dx, dz)| dx.abs().max(dz.abs()));
    tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(ax, az)| walkable(ax, az, level))
        .collect()
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) -> Conversation {
    talk_at(engine, client, npc, 0, choices)
}

fn talk_at(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    level: u8,
    choices: &[&str],
) -> Conversation {
    let (nid, x, z) = npc_nid(engine, npc);
    let tiles = near_at(x, z, level);
    assert!(!tiles.is_empty(), "a tile near {npc}");
    let mut seen: Vec<String> = Vec::new();
    for (ax, az) in tiles {
        engine.harness_telejump(client.pid, ax, level, az);
        settle(engine, client, 8);
        talk_to(client, nid);
        let mut first: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.tick();
            let packets = client.packets();
            first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
            seen.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| format!("({ax},{az}) {m}")),
            );
            if first.iter().any(|t| !t.contains("Ballad")) {
                break;
            }
        }
        first.retain(|t| !t.contains("Ballad"));
        if !first.is_empty() {
            let mut out = converse(engine, client, choices, 400);
            first.extend(out.texts);
            out.texts = first;
            return out;
        }
    }
    panic!("{npc} at ({x},{z}) was never reached: {seen:?} {:?}", engine.script_errors.take());
}

fn inspect(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let loc = *engine.cache.locs.debugnames.get("peng_rak_multi_footprint_front").unwrap();
    let mut seen: Vec<String> = Vec::new();
    for (ax, az) in near(FOOTPRINT.0, FOOTPRINT.1) {
        engine.harness_telejump(client.pid, ax, 0, az);
        settle(engine, client, 8);
        let mut p = ClientPacket::new();
        p.p2_alt1(FOOTPRINT.1 as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(FOOTPRINT.0 as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        let mut out = Conversation::default();
        for _ in 0..12 {
            engine.tick();
            let packets = client.packets();
            out.texts
                .extend(settexts(&packets).into_iter().map(|(_, t)| t));
            seen.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| format!("({ax},{az}) {m}")),
            );
            if out.texts.iter().any(|t| !t.contains("Ballad")) {
                break;
            }
        }
        out.texts.retain(|t| !t.contains("Ballad"));
        if !out.texts.is_empty() {
            let more = converse(engine, client, &[], 300);
            out.texts.extend(more.texts);
            out.messages.extend(more.messages);
            return out;
        }
    }
    panic!("the footprint was never reached: {seen:?} {:?}", engine.script_errors.take());
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "later wiki has {line:?}; got {:?}", t.texts);
    }
}

#[test]
fn larry_wants_the_requirements_met() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_req", SHOWN, false);
        let t = talk(
            engine,
            &mut client,
            "peng_rak_multi_larry_zoo",
            &["Accept Quest"],
        );
        says(&t, &["The other zookeepers put me in this jacket"]);
        assert_eq!(stage(engine, &client), SHOWN, "not started without the requirements");
        no_errors(engine);
    });
}

#[test]
fn larry_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_start", SHOWN, true);
        let t = talk(
            engine,
            &mut client,
            "peng_rak_multi_larry_zoo",
            &["Accept Quest"],
        );
        says(
            &t,
            &[
                "Okay, I'll help you.",
                "I was at the coast of Witchaven.",
                "WAIT! Before you go, can you scratch my nose?",
            ],
        );
        assert_eq!(stage(engine, &client), STARTED);
        let t = talk(engine, &mut client, "peng_rak_multi_larry_zoo", &[]);
        says(&t, &["Go to Witchaven and prove I'm not crazy!"]);
        no_errors(engine);
    });
}

#[test]
fn the_footprint_gives_hunter_experience() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_print", STARTED, true);
        let before = engine.harness_player(client.pid).unwrap().stats.xp[HUNTER];
        let t = inspect(engine, &mut client);
        says(&t, &["This is a massive footprint!", "I better go tell Larry"]);
        let after = engine.harness_player(client.pid).unwrap().stats.xp[HUNTER];
        assert_eq!(after - before, 3000, "300 Hunter experience");
        assert_eq!(stage(engine, &client), FOUND);
        let t = inspect(engine, &mut client);
        says(&t, &["I need to tell Larry what I've found here."]);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[HUNTER],
            after,
            "no second reward"
        );
        no_errors(engine);
    });
}

#[test]
fn the_zookeeper_releases_larry() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_free", FOUND, true);
        let t = talk(engine, &mut client, "peng_rak_multi_zoo_keeper", &[]);
        says(&t, &["Can I help you,"]);
        let t = talk(engine, &mut client, "peng_rak_multi_larry_zoo", &[]);
        says(
            &t,
            &[
                "I've seen a footprint!",
                "Don't make me put you back in the monkey cage, Larry.",
                "You're free to go, Larry.",
                "Feed him to the penguins, for all I care.",
            ],
        );
        assert_eq!(stage(engine, &client), RELEASED);
        no_errors(engine);
    });
}

// ---- Part 2: the penguin suit, the iceberg and the interrogation ----

const LARRY_ICE: &str = "peng_rak_multi_larry_ice";
const INTERROGATOR: &str = "peng_rak_penguin_interrogator";
/// The lair's crate (a multiloc on `peng_rak_interro_table`) and the captured penguin's chair
/// (a multiloc on `peng_rak_hat`), from maps l41_162.
const CRATE: (&str, u16, u16) = ("peng_rak_multi_interro_table", 2647, 10380);
const CHAIR: (&str, u16, u16) = ("peng_rak_multi_interrogation_chair", 2646, 10382);

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    *engine
        .cache
        .objs
        .debugnames
        .get(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
}

fn inv_mut<'a>(
    engine: &'a mut Engine,
    client: &HarnessClient,
    name: &str,
) -> &'a mut rs_inv::Inventory {
    let inv = *engine.cache.invs.debugnames.get(name).unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .entry(inv)
        .or_insert_with(|| rs_inv::Inventory::new(30))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj_id(engine, name);
    inv_mut(engine, client, "inv").set(slot, o, 1);
}

fn held(engine: &mut Engine, client: &HarnessClient, which: &str, name: &str) -> u32 {
    let o = obj_id(engine, name);
    inv_mut(engine, client, which).total(o)
}

fn bit(engine: &Engine, client: &HarnessClient, name: &str, lo: u32, hi: u32) -> i32 {
    (var(engine, client, name) >> lo) & ((1 << (hi - lo + 1)) - 1)
}

fn suited(engine: &Engine, client: &HarnessClient) -> bool {
    bit(engine, client, "peng_var2", 0, 0) == 1
}

fn hat(engine: &Engine, client: &HarnessClient) -> i32 {
    bit(engine, client, "peng_rak_main", 10, 12)
}

fn table(engine: &Engine, client: &HarnessClient) -> i32 {
    bit(engine, client, "peng_rak_main", 9, 9)
}

/// Clicks a placed loc (op 1) from a walkable tile next to it, and plays the chat that follows.
fn click_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (name, x, z): (&str, u16, u16),
    level: u8,
) -> Conversation {
    let loc = *engine.cache.locs.debugnames.get(name).unwrap();
    let mut seen: Vec<String> = Vec::new();
    for (ax, az) in near_at(x, z, level) {
        engine.harness_telejump(client.pid, ax, level, az);
        settle(engine, client, 8);
        client.op_loc(1, x, z, loc);
        let mut out = Conversation::default();
        for _ in 0..12 {
            engine.tick();
            let packets = client.packets();
            out.texts
                .extend(settexts(&packets).into_iter().map(|(_, t)| t));
            let messages = HarnessClient::game_messages(&packets);
            seen.extend(messages.iter().map(|(_, m)| format!("({ax},{az}) {m}")));
            out.messages.extend(messages.into_iter().map(|(_, m)| m));
            if out.texts.iter().any(|t| !t.contains("Ballad")) || !out.messages.is_empty() {
                break;
            }
        }
        out.texts.retain(|t| !t.contains("Ballad"));
        if !out.texts.is_empty() || !out.messages.is_empty() {
            let more = converse(engine, client, &[], 300);
            out.texts.extend(more.texts);
            out.messages.extend(more.messages);
            return out;
        }
    }
    panic!("{name} was never reached: {seen:?} {:?}", engine.script_errors.take());
}

/// The player at the iceberg with Larry's lines said and the suit chosen.
fn suit_up(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    give(engine, client, 0, "peng_suit_wound");
    talk_at(engine, client, LARRY_ICE, 1, &["Alright, I guess so."])
}

const S1: &str = "My captain trusted me to deliver the message.";
const S2: &str = "My captain found a greater leader.";
const S3: &str = "He will bring unity by destroying the humans.";
const S4: &str = "Nothing can stop him.";

#[test]
fn larry_puts_the_player_in_the_penguin_suit() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_suit", RELEASED, true);
        let t = suit_up(engine, &mut client);
        says(
            &t,
            &[
                "Let's begin our espionage. I hope you brought your penguin suit with you?",
                "Of course I did.",
                "Shouldn't we find out what they're planning to do with it, before we learn how to stop it?",
                "Now, are you ready to be a penguin?",
                "Penguin time!",
            ],
        );
        assert!(
            t.messages
                .iter()
                .any(|m| m.contains("You shrink and Larry puts you in the penguin suit.")),
            "the suit goes on: {:?}",
            t.messages
        );
        assert!(suited(engine, &client), "transmogrified into the penguin suit");
        assert_eq!(stage(engine, &client), SUITED);
        assert!((1..=4).contains(&hat(engine, &client)), "a captured penguin's hat is chosen");
        assert_eq!(table(engine, &client), 1, "the crate holds the prisoner's things");
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(&t, &["Ready to begin spying on the penguins?"]);
        no_errors(engine);
    });
}

#[test]
fn larry_wants_the_suit_brought_and_the_cape_off() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_nosuit", RELEASED, true);
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(
            &t,
            &[
                "Umm, I didn't bring it with me.",
                "Well, you'd better go retrieve it then, shouldn't you?",
            ],
        );
        assert!(!suited(engine, &client));
        assert_eq!(stage(engine, &client), RELEASED);

        give(engine, &client, 0, "peng_suit_wound");
        let cape = obj_id(engine, "red_cape");
        inv_mut(engine, &client, "worn").set(1, cape, 1);
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &["Alright, I guess so."]);
        says(&t, &["You can't wear a cape inside the suit, it might get caught."]);
        assert!(!suited(engine, &client), "no suit over a cape");
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &["No."]);
        says(&t, &["No."]);
        no_errors(engine);
    });
}

#[test]
fn the_crate_is_evidence_before_the_interrogation() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_crate1", SUITED, true);
        set_var(engine, &client, "peng_rak_main", SUITED | 1 << 9 | 2 << 10);
        let t = click_loc(engine, &mut client, CRATE, 0);
        says(&t, &["Stay away from there. That's evidence!"]);
        assert_eq!(held(engine, &client, "inv", "peng_rak_conch"), 0);
        no_errors(engine);
    });
}

#[test]
fn wrong_answers_wear_the_prisoner_down_and_reset() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_wrong", SUITED, true);
        set_var(engine, &client, "peng_rak_main", SUITED | 1 << 9 | 3 << 10);
        let mut choices: Vec<&str> = vec!["Yes, I am."];
        for _ in 0..6 {
            choices.push(S1);
            choices.push("That doesn't sound like trust.");
        }
        let t = talk(engine, &mut client, INTERROGATOR, &choices);
        says(
            &t,
            &[
                "Where have you been, trainee?",
                "I am teaching you the art of interrogation.",
                "Hmm, that didn't seem to have much effect on him. Try a different tact.",
                "Be careful, trainee. I think you may be pushing him too far.",
                "I will never tell you anything! NEVER!",
                "That's enough, trainee. You've worked him into a state.",
            ],
        );
        assert_eq!(bit(engine, &client, "peng_rak_temp2", 5, 7), 0, "the count starts again");
        assert_eq!(stage(engine, &client), SUITED);
        no_errors(engine);
    });
}

#[test]
fn the_interrogation_gives_the_dance_and_the_crate_gives_the_catch() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_inter", RELEASED, true);
        suit_up(engine, &mut client);
        assert_eq!(stage(engine, &client), SUITED);
        let t = talk(
            engine,
            &mut client,
            INTERROGATOR,
            &[
                "Yes, I am.",
                S1,
                "Your captain must trust you a great deal.",
                S2,
                "What leader could possibly be greater than the Pescaling?",
                "The sea may control your Captain, but he controls your life.",
                S3,
                "Why not unite all penguins to The Sea, first?",
                "He's only demonstrating his impatience.",
                S4,
                "If he comes to rescue you, he'll be captured.",
                "'Our sacrifice'? Only you appear",
            ],
        );
        says(
            &t,
            &[
                "Good show. Now, let's begin.",
                "Comrade, I'd like to hear your side of the story.",
                "Hmm, you're getting somewhere. But you need to shake his confidence more!",
                "Good, good. You're making progress. Keep pressing him.",
                "Keep going, he's very close to breaking.",
                "He's nearly broken! One more push",
                "Enough! I can't take it anymore.",
                "You must call him with the horn of the sea. Then you must dance the dance of the sea.",
                "Dance with a",
                "Then groove with a",
                "Finish with a",
                "Now I know how to call the submarine; I better note it down.",
                "Don't disturb the prisoner's belongings on the crate there.",
            ],
        );
        assert_eq!(stage(engine, &client), INTERROGATED);
        for name in ["peng_emote_1", "peng_emote_2", "peng_emote_3"] {
            let code = match name {
                "peng_emote_1" => bit(engine, &client, "peng_var", 16, 19),
                "peng_emote_2" => bit(engine, &client, "peng_var", 20, 23),
                _ => bit(engine, &client, "peng_var", 24, 27),
            };
            assert!((1..=8).contains(&code), "{name} is one of the eight emotes");
        }

        let t = talk(engine, &mut client, INTERROGATOR, &[]);
        says(&t, &["Move along, nothing to see here."]);

        let t = click_loc(engine, &mut client, CRATE, 0);
        says(&t, &["The KGP seems busy with the prisoner. I think I can risk it."]);
        assert!(
            t.messages
                .iter()
                .any(|m| m.contains("You steal a conch shell and various sealife from the table.")),
            "{:?}",
            t.messages
        );
        for item in [
            "peng_rak_conch",
            "peng_rak_hat_pufferfish",
            "peng_rak_hat_octopus",
            "peng_rak_hat_monkfish",
            "peng_rak_hat_stingray",
        ] {
            assert_eq!(held(engine, &client, "inv", item), 1, "{item}");
        }
        assert_eq!(table(engine, &client), 0, "the crate is empty");

        let t = click_loc(engine, &mut client, CHAIR, 0);
        says(&t, &["What's the dance I need to do to enter the submarine, shipmate?"]);

        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(
            &t,
            &[
                "I finished interrogating the penguin.",
                "Now you just need to find out how to sabotage the sub",
                "Try speaking to penguins around the base.",
            ],
        );
        assert_eq!(stage(engine, &client), REPORTED);
        no_errors(engine);
    });
}

// Part 3: the guard's lullaby and the war room. Stages 45 to 75 sit inside the cache's multinpc
// ranges on `peng_rak_quest` (the asleep guard starts at 60); the numbers themselves have no
// dated source.
const ASKED: i32 = 45;
const QUESTIONED: i32 = 50;
const LYRICS: i32 = 55;
const ASLEEP: i32 = 60;
const DOORS_OPEN: i32 = 65;
const PROVEN: i32 = 70;
const THROWN_OUT: i32 = 75;

const PING: &str = "peng_ping";
const GUARD: &str = "peng_multi_kgp_booth";
const BUTTON: (&str, u16, u16) = ("peng_base_door_button", 2653, 10411);
const BLAST_DOOR: (&str, u16, u16) = ("peng_base_blast_door", 2656, 10409);
const BADEN: &str = "peng_rak_multi_dwarf3";

/// The six word slots (1 to 5 in the menu order) in `peng_rak_temp`, from bit 11, three bits each.
fn set_words(engine: &mut Engine, client: &HarnessClient, words: [i32; 6]) {
    let mut v = var(engine, client, "peng_rak_temp");
    for (i, w) in words.iter().enumerate() {
        let shift = 11 + 3 * i as u32;
        v = (v & !(7 << shift)) | (w << shift);
    }
    set_var(engine, client, "peng_rak_temp", v);
}

fn word(engine: &Engine, client: &HarnessClient, slot: u32) -> i32 {
    bit(engine, client, "peng_rak_temp", 11 + 3 * (slot - 1), 13 + 3 * (slot - 1))
}

fn player_at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Pushes or opens a loc from a tile next to it, until the stage or the position changes.
fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (name, x, z): (&str, u16, u16),
    from: Option<(u16, u16)>,
) -> Conversation {
    let loc = *engine.cache.locs.debugnames.get(name).unwrap();
    let mut out = Conversation::default();
    let tiles = match from {
        Some(t) => vec![t],
        None => near_at(x, z, 0),
    };
    for (ax, az) in tiles {
        engine.harness_telejump(client.pid, ax, 0, az);
        settle(engine, client, 8);
        let before = (stage(engine, client), player_at(engine, client));
        client.op_loc(1, x, z, loc);
        for _ in 0..10 {
            engine.tick();
            let packets = client.packets();
            out.texts
                .extend(settexts(&packets).into_iter().map(|(_, t)| t));
            out.messages.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| m),
            );
        }
        // Under the engine's 100 ticks of silence, or a door nobody answers logs the player out.
        let more = converse(engine, client, &[], 40);
        out.texts.extend(more.texts);
        out.messages.extend(more.messages);
        if before != (stage(engine, client), player_at(engine, client)) || !out.messages.is_empty() {
            break;
        }
    }
    out
}

/// The player in the penguin suit (the transmog bit on `peng_var2`).
fn suit_up_in_lair(engine: &mut Engine, client: &HarnessClient) {
    let v = var(engine, client, "peng_var2");
    set_var(engine, client, "peng_var2", v | 1);
}

const SAMPLE: [i32; 6] = [4, 5, 1, 3, 4, 2];

#[test]
fn ping_and_pong_tell_of_the_dwarves_and_suggest_a_lullaby() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_ping", REPORTED, true);
        let t = talk(engine, &mut client, PING, &[]);
        says(
            &t,
            &[
                "Dude, it's great to see you again.",
                "But people have been saying weird stuff about sandwiches lately.",
                "They had big beards, but we didn't see them long. They took them to the War Room.",
                "He'd only let you through if he was unconscious, like asleep.",
                "That'd make him fall asleep for sure.",
            ],
        );
        assert_eq!(stage(engine, &client), ASKED);
        let t = talk(engine, &mut client, PING, &[]);
        says(&t, &["Yo, man, have you talked to the guard?"]);
        assert_eq!(stage(engine, &client), ASKED);
        no_errors(engine);
    });
}

#[test]
fn the_guard_says_what_makes_him_sleepy() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_guard", REPORTED, true);
        let t = talk(engine, &mut client, GUARD, &[]);
        says(&t, &["No one gets through the doors. Those are my orders."]);
        set_low_byte(engine, &client, "peng_rak_main", ASKED);
        let t = talk(engine, &mut client, GUARD, &[]);
        says(
            &t,
            &[
                "Not really. I find it stimulating, getting to yell at people.",
                "I drink some warm cocoa, kiss my chicklings goodnight and wrap my feathers in a green blanket.",
                "have nightmares the next night about bears coming at",
            ],
        );
        assert_eq!(stage(engine, &client), QUESTIONED);
        let t = talk(engine, &mut client, GUARD, &[]);
        says(&t, &["What makes you sleepy, again?", "playfully running around on the coast"]);
        assert_eq!(stage(engine, &client), QUESTIONED);
        no_errors(engine);
    });
}

#[test]
fn the_lyrics_are_chosen_word_by_word() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_lyrics", QUESTIONED, true);
        let t = talk(
            engine,
            &mut client,
            PING,
            &[
                "Chicklings",
                "Squirrels",
                "Blue",
                "Bears",
                "Kiss",
                "Sharks",
                "No, I want to tweak",
                "Claws",
                "Sharks",
                "Warm",
                "Claws",
                "Coffee",
                "Bears",
                "Yes, that sounds great!",
            ],
        );
        says(
            &t,
            &[
                "We'll read our song to you and then you can fill in the blank spots with the words you got from the guard.",
                "will come circling, watching your fall,",
                "Those are all the words we need. Let's rock out!",
                "How'd that sound, dude? Are you happy with it?",
                "We're right behind you, dude. Lead the way and we'll be your back-up.",
            ],
        );
        assert_eq!(
            [1, 2, 3, 4, 5, 6].map(|s| word(engine, &client, s)),
            [1, 2, 3, 1, 1, 3],
            "the last pass of the words"
        );
        assert_eq!(stage(engine, &client), LYRICS);
        let t = talk(engine, &mut client, PING, &["Work on the words."]);
        says(&t, &["Do you want to sing the song to the guard now or do you want to work on the words some more?"]);
        no_errors(engine);
    });
}

#[test]
fn larry_wants_the_lead_followed_up() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_larry3", ASKED, true);
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(
            &t,
            &[
                "I spoke to Ping and Pong. I think I may have a lead on who's building the submarine.",
                "Well, you better follow it up!",
            ],
        );
        set_low_byte(engine, &client, "peng_rak_main", ASLEEP);
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(
            &t,
            &[
                "How are things going inside the base?",
                "They helped me put the guard at the door asleep, though, so now I can go see what's going on in the War Room.",
            ],
        );
        no_errors(engine);
    });
}

#[test]
fn singing_the_sample_lullaby_puts_the_guard_to_sleep() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_sing", LYRICS, true);
        set_words(engine, &client, SAMPLE);
        let t = talk(engine, &mut client, GUARD, &["I want to sing you a song."]);
        says(
            &t,
            &[
                "What do you want?",
                "And a one, and a two, and a three.",
                "Rockhopper peeenguin, on the ice crop,",
                "Chicklings will come circling, watching your fall,",
                "And down will come penguin, Squirrels and all.",
                "Rockhopper peeenguin, in the Blue sea.",
                "Bears are approaching, they want you for tea,",
                "a Kiss on the nose.",
                "you are way cooler than Sharks ever could be.",
                "Z Z Z",
                "He's asleep! Yes, we did it! Looks like he'll be out for hours.",
                "Still, I better hurry and get into the War Room.",
                "Z z z z",
            ],
        );
        assert_eq!(stage(engine, &client), ASLEEP);
        no_errors(engine);
    });
}

#[test]
fn a_song_against_the_guards_dreams_wakes_him() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_racket", LYRICS, true);
        set_words(engine, &client, [1, 2, 4, 5, 1, 4]);
        let t = talk(engine, &mut client, GUARD, &["I want to sing you a song."]);
        says(
            &t,
            &[
                "Claws will come circling, watching your fall,",
                "Alright, that's enough racket.",
                "I'm tired of hearing this. It'll give me nightmares!",
                "We'd better give it a rest, boys.",
            ],
        );
        assert!(!t.said("Z Z Z"), "he stays awake");
        assert_eq!(stage(engine, &client), LYRICS);
        no_errors(engine);
    });
}

#[test]
fn the_button_opens_the_blast_doors() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_doors", LYRICS, true);
        let t = use_loc(engine, &mut client, BLAST_DOOR, Some((2656, 10410)));
        assert!(
            t.messages.iter().any(|m| m.contains("Nothing interesting happens.")),
            "shut: {:?}",
            t.messages
        );
        set_low_byte(engine, &client, "peng_rak_main", ASLEEP);
        use_loc(engine, &mut client, BUTTON, None);
        assert_eq!(stage(engine, &client), DOORS_OPEN);
        use_loc(engine, &mut client, BLAST_DOOR, Some((2656, 10408)));
        assert_eq!(player_at(engine, &client).1, 10410, "through the doors");
        no_errors(engine);
    });
}

#[test]
fn the_dwarves_want_proof_and_explain_themselves_out_of_the_suit() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_dwarf", DOORS_OPEN, true);
        suit_up_in_lair(engine, &client);
        let t = talk(engine, &mut client, BADEN, &["No"]);
        says(
            &t,
            &[
                "I don't understand, what are you doing here?",
                "Haven't you been listening? I don't have anything to say to you, penguin!",
                "But I'm not a penguin! I'm a spy. I need to speak to you.",
                "Ha ha. Like I'm going to fall for that one. If you're a spy, prove it.",
                "If I get out of the suit now, when I leave this room, I'll be kicked off of the Iceberg.",
                "I am a spy...but I don't want to prove it right now.",
            ],
        );
        assert!(suited(engine, &client), "still in the suit");
        assert_eq!(stage(engine, &client), DOORS_OPEN);
        let t = talk(engine, &mut client, BADEN, &["Yes"]);
        says(
            &t,
            &[
                "Okay, here goes nothing.",
                "See! I am a spy. I built this penguin suit and this guy, Larry, shrinks me with magic so I can fit inside.",
                "We created a submarine.",
                "So it was you! That submarine is terrorising the coasts and is threatening to destroy major ports!",
                "If you brought us one of those penguin suits for each of us, then we can discuss training you.",
                "I'll need to speak to Larry first, I don't know if he can cast his spell far enough for you to get in the suit.",
            ],
        );
        assert!(
            t.messages.iter().any(|m| m.contains("The spell wears off as you climb out of the suit")),
            "{:?}",
            t.messages
        );
        assert!(!suited(engine, &client), "out of the suit");
        assert_eq!(stage(engine, &client), PROVEN);
        let t = talk(engine, &mut client, BADEN, &[]);
        says(
            &t,
            &[
                "Well then, have you brought us anything worthwhile?",
                "I haven't spoken to Larry yet.",
            ],
        );
        no_errors(engine);
    });
}

#[test]
fn leaving_the_war_room_throws_the_player_out_to_larry() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_thrown", PROVEN, true);
        let t = use_loc(engine, &mut client, BLAST_DOOR, Some((2656, 10410)));
        says(
            &t,
            &[
                "There has been a breach! Red alert!",
                "Urrrrrgh!",
            ],
        );
        assert!(
            t.messages.iter().any(|m| m.contains("The KGP thinks you are a threat.")),
            "{:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), THROWN_OUT);
        let (x, z) = player_at(engine, &client);
        assert!(x.abs_diff(2660) < 6 && z.abs_diff(3990) < 6, "back at the iceberg: ({x},{z})");
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(
            &t,
            &[
                "I found out who made the submarine. The penguins have kidnapped some dwarves and forced them to design and build the submarine.",
                "Fascinating. The penguins are getting more aggressive and resourceful.",
                "Just take the eight silk, four wooden planks, a needle and thread to the dwarves.",
            ],
        );
        no_errors(engine);
    });
}

// Part 4: Noodle and the id card, the filing room's telegram, Larry. 80, 85, 90, 95 and 100 are
// unsourced stage numbers inside the cache's multinpc ranges (Noodle 85-120, Yanille 100-125).
const PRACTISED: i32 = 80;
const SUB_ASKED: i32 = 85;
const NOODLE_ID: i32 = 90;
const TELEGRAM_TAKEN: i32 = 95;
const TELEGRAM_SHOWN: i32 = 100;

const NOODLE: &str = "peng_rak_multi_noodle";
const AGENT: &str = "peng_rak_telegram_guard";
const FILING_DOOR: (&str, u16, u16) = ("peng_base_door_telegram", 2662, 10383);
const SORTING_TABLE: (&str, u16, u16) = ("peng_rak_sorting_table", 2676, 10378);
const AT_TABLE: (u16, u16) = (2676, 10379);

#[test]
fn larry_wants_the_submarine_found() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_where", PRACTISED, true);
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &["No."]);
        says(
            &t,
            &[
                "How are we doing? Have you found out more about the submarine?",
                "Maybe that rather ill spoken penguin would know.",
                "I think you mean Noodle.",
                "Well, let's get on with it, then. Are you ready to be a penguin?",
            ],
        );
        assert_eq!(stage(engine, &client), SUB_ASKED);
        no_errors(engine);
    });
}

#[test]
fn noodle_trades_an_id_card_for_a_favour() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_noodle", SUB_ASKED, true);
        let t = talk_at(engine, &mut client, NOODLE, 1, &[]);
        says(&t, &["I can't speak to the penguins when I'm not in my disguise."]);
        suit_up_in_lair(engine, &client);
        let t = talk_at(engine, &mut client, NOODLE, 1, &["Yes."]);
        says(
            &t,
            &[
                "Wotcha! Wha' u bin up to?",
                "Still wanna deal?",
                "Yes. I'll make that deal with you.",
                "Propa! 'hen here's yur ID. Ya dinna git it from me.",
                "Noodle hands you an ID card.",
            ],
        );
        assert_eq!(held(engine, &client, "inv", "peng_rak_id"), 1);
        assert_eq!(stage(engine, &client), NOODLE_ID);
        let t = talk_at(engine, &mut client, NOODLE, 1, &[]);
        says(&t, &["Use yer ID to git in"]);
        let id = obj_id(engine, "peng_rak_id");
        inv_mut(engine, &client, "inv").delete(id, 28);
        let t = talk_at(engine, &mut client, NOODLE, 1, &[]);
        says(&t, &["Oi, you be mor' carful next time."]);
        assert_eq!(held(engine, &client, "inv", "peng_rak_id"), 1);
        no_errors(engine);
    });
}

#[test]
fn the_agent_wants_an_id_before_the_filing_room() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_agent", SUB_ASKED, true);
        suit_up_in_lair(engine, &client);
        let t = talk(engine, &mut client, AGENT, &[]);
        says(&t, &["I'm afraid no one is permitted to pass, comrade."]);
        set_low_byte(engine, &client, "peng_rak_main", NOODLE_ID);
        let t = use_loc(engine, &mut client, FILING_DOOR, Some((2662, 10383)));
        says(&t, &["No ID, no entry."]);
        assert_eq!(player_at(engine, &client), (2662, 10383));
        give(engine, &client, 0, "peng_rak_id");
        let t = use_loc(engine, &mut client, FILING_DOOR, Some((2662, 10383)));
        says(&t, &["You show the penguin your ID.", "You are permitted to pass, comrade."]);
        assert_eq!(player_at(engine, &client), (2663, 10383));
        use_loc(engine, &mut client, FILING_DOOR, Some((2663, 10383)));
        assert_eq!(player_at(engine, &client), (2662, 10383));
        no_errors(engine);
    });
}

#[test]
fn the_sorting_table_holds_the_telegram() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_table", NOODLE_ID, true);
        suit_up_in_lair(engine, &client);
        use_loc(engine, &mut client, SORTING_TABLE, Some(AT_TABLE));
        assert_eq!(held(engine, &client, "inv", "peng_rak_telegram"), 1);
        assert_eq!(stage(engine, &client), TELEGRAM_TAKEN);
        client.if_button(1, rs_test::names::com("peng_rak_telegram:com_13"), 0xFFFF, TypeId::NULL);
        let t = converse(engine, &mut client, &[], 40);
        says(&t, &["I'd better get out of here and go show Larry what I've found."]);
        let t = use_loc(engine, &mut client, SORTING_TABLE, Some(AT_TABLE));
        says(&t, &["I already have the important telegram."]);
        let id = obj_id(engine, "peng_rak_telegram");
        inv_mut(engine, &client, "inv").delete(id, 28);
        let t = use_loc(engine, &mut client, SORTING_TABLE, Some(AT_TABLE));
        says(&t, &["Good thing the penguins made copies of the telegram."]);
        assert_eq!(held(engine, &client, "inv", "peng_rak_telegram"), 1);
        no_errors(engine);
    });
}

#[test]
fn logging_out_in_the_filing_room_loses_the_telegram() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_relog", TELEGRAM_TAKEN, true);
        give(engine, &client, 0, "peng_rak_telegram");
        engine.harness_telejump(client.pid, AT_TABLE.0, 0, AT_TABLE.1);
        settle(engine, &mut client, 8);
        let mut client = engine.harness_relog(client.pid, "rak_relog").expect("relog");
        settle(engine, &mut client, 10);
        assert_eq!(held(engine, &client, "inv", "peng_rak_telegram"), 0);
        assert_eq!(player_at(engine, &client), (2655, 10406));
        no_errors(engine);
    });
}

#[test]
fn larry_reads_the_telegram_and_heads_for_yanille() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_show", TELEGRAM_TAKEN, true);
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(&t, &["Really? Let me see it!", "I don't seem to have it with me."]);
        assert_eq!(stage(engine, &client), TELEGRAM_TAKEN);
        give(engine, &client, 0, "peng_rak_telegram");
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(&t, &["You hand Larry the telegram.", "meet me on the coast east of Yanille!"]);
        assert_eq!(held(engine, &client, "inv", "peng_rak_telegram"), 0);
        assert_eq!(stage(engine, &client), TELEGRAM_SHOWN);
        let t = talk_at(engine, &mut client, LARRY_ICE, 1, &[]);
        says(&t, &["meet me on the coast east of Yanille!"]);
        no_errors(engine);
    });
}

/// Part 5: the submarine. 105 (curtain), 120 (fish tools, `peng_rak_eng_onload`), 125 (broken
/// engine) come from the cache; 130 and 135 are Chuck's `chuck_12188` range.
const SHOWN_LARRY: i32 = 100;
const ABOARD: i32 = 105;
const BRIG: i32 = 120;
const MAROONED: i32 = 130;
const COMPLETE: i32 = 140;

const PERISCOPE: (u16, u16) = (2646, 3072);
const BRIG_DOOR: (&str, u16, u16) = ("peng_rak_sub_brig_bars_door_closed", 3558, 5801);
const HATSTAND: (&str, u16, u16) = ("peng_rak_sub_hatstand", 3550, 5801);
const PANEL: (&str, u16, u16) = ("peng_rak_sub_engine_panel", 3561, 5802);

fn press(engine: &mut Engine, client: &mut HarnessClient, com: &str, out: &mut Vec<String>) {
    client.if_button(1, rs_test::names::com(com), 0xFFFF, TypeId::NULL);
    for _ in 0..3 {
        engine.tick();
        let packets = client.packets();
        out.extend(HarnessClient::game_messages(&packets).into_iter().map(|(_, m)| m));
        out.extend(settexts(&packets).into_iter().map(|(_, t)| t));
    }
}

fn has(out: &[String], line: &str) {
    let joined = out.join(" ").replace("<br>", " ");
    assert!(joined.contains(line), "{line:?} in {out:?}");
}

#[test]
fn the_conch_greeting_boards_the_submarine() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_conch", SHOWN_LARRY, true);
        // The captive's greeting is shiver, spin, clap; his hat the pufferfish.
        let v = var(engine, &client, "peng_var");
        set_var(engine, &client, "peng_var", v | (1 << 16) | (2 << 20) | (3 << 24));
        let v = var(engine, &client, "peng_rak_main");
        set_var(engine, &client, "peng_rak_main", v | (1 << 10));

        let t = talk_at(engine, &mut client, "peng_rak_multi_larry_yan", 0, &[]);
        says(&t, &["do you have everything you need?", "forgotten to bring the penguin suit."]);
        give(engine, &client, 0, "peng_suit_wound");
        give(engine, &client, 1, "peng_rak_conch");
        give(engine, &client, 2, "peng_rak_toolbox");
        give(engine, &client, 3, "peng_rak_hat_pufferfish");
        let t = talk_at(
            engine,
            &mut client,
            "peng_rak_multi_larry_yan",
            0,
            &["Alright, I guess so."],
        );
        says(&t, &["Now I just need to call the submarine!"]);

        let conch = obj_id(engine, "peng_rak_conch").g2();
        engine.harness_telejump(client.pid, PERISCOPE.0 - 2, 0, PERISCOPE.1);
        settle(engine, &mut client, 4);
        client.if_button(1, rs_test::names::BACKPACK, 1, TypeId::from_int(conch as i32));
        let t = converse(engine, &mut client, &[], 60);
        says(&t, &["I need to be wearing the fish hat"]);

        let hat = obj_id(engine, "peng_rak_hat_pufferfish");
        inv_mut(engine, &client, "worn").set(0, hat, 1);
        client.if_button(1, rs_test::names::BACKPACK, 1, TypeId::from_int(conch as i32));
        settle(engine, &mut client, 4);
        let mut out = Vec::new();
        press(engine, &mut client, "peng_emote:peng_emote_shiver", &mut out);
        let t = converse(engine, &mut client, &[], 30);
        has(&[out, t.texts].concat(), "Two more moves to do.");
        let mut out = Vec::new();
        press(engine, &mut client, "peng_emote:peng_emote_spin", &mut out);
        converse(engine, &mut client, &[], 30);
        press(engine, &mut client, "peng_emote:peng_emote_clap", &mut out);
        let t = converse(engine, &mut client, &[], 60);
        out.extend(t.messages);
        has(&out, "You enter the submarine.");
        assert_eq!(stage(engine, &client), ABOARD);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x() >> 6, c.z() >> 6), (55, 90), "aboard");
        no_errors(engine);
    });
}

#[test]
fn the_brig_and_the_sabotage() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_brig", ABOARD, true);
        give(engine, &client, 0, "peng_rak_toolbox");
        give(engine, &client, 1, "peng_rak_hat_pufferfish");
        give(engine, &client, 2, "peng_rak_hat_octopus");
        let t = talk_at(engine, &mut client, "peng_rak_penguin_sub_captain", 1, &["Lie"]);
        says(&t, &["you've come to destroy me", "they took my toolbox"]);
        assert_eq!(stage(engine, &client), BRIG);
        assert_eq!(held(engine, &client, "inv", "peng_rak_toolbox"), 0);
        let inside = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(inside.x() < BRIG_DOOR.1, "in the brig at {}", inside.x());

        let t = click_loc(engine, &mut client, BRIG_DOOR, 0);
        says(&t, &["I need to find something to use on this lock"]);
        let t = click_loc(engine, &mut client, HATSTAND, 0);
        assert!(
            t.messages.iter().any(|m| m.contains("odd items on the hatstand")),
            "{:?}",
            t.messages
        );
        for tool in ["crab", "sharktooth", "eel", "seaweed", "swordfish"] {
            assert_eq!(held(engine, &client, "inv", &format!("peng_rak_tool_{tool}")), 1);
        }
        let before = engine.harness_player(client.pid).unwrap().stats.xp[THIEVING];
        let mut log = Vec::new();
        let loc = *engine.cache.locs.debugnames.get(BRIG_DOOR.0).unwrap();
        for (ax, az) in near_at(BRIG_DOOR.1, BRIG_DOOR.2, 0).into_iter().take(6) {
            engine.harness_telejump(client.pid, ax, 0, az);
            for i in 0..20 {
                if i == 8 {
                    client.op_loc(1, BRIG_DOOR.1, BRIG_DOOR.2, loc);
                }
                engine.tick();
                let m = HarnessClient::game_messages(&client.packets());
                let Some(p) = engine.harness_player(client.pid) else {
                    log.push(format!("gone at {ax},{az} +{i} {m:?}"));
                    break;
                };
                if i % 4 == 0 || i == 9 || !m.is_empty() {
                    log.push(format!(
                        "{ax},{az} +{i} r{} a{} q{} i{} d{:?} at {},{} bans{:?} {m:?}",
                        engine.clock - p.last_response,
                        engine.clock - p.last_active,
                        p.logout_requested,
                        p.logout_idle_requested,
                        p.disconnected_at,
                        p.pathing.coord.x(),
                        p.pathing.coord.z(),
                        engine.harness_rejected_requests(client.pid),
                    ));
                }
            }
        }
        panic!("{}", log.join("\n"));
        assert_eq!(after - before, 1000, "100 Thieving experience");

        click_loc(engine, &mut client, PANEL, 0);
        let mut out = Vec::new();
        press(engine, &mut client, "peng_rak_engine:valve_wheel", &mut out);
        has(&out, "encrusted with sea salt");
        for (tool, part) in [
            ("crab", "wirebox_cover"),
            ("sharktooth", "wirebox"),
            ("eel", "wirebox"),
            ("seaweed", "wirebox"),
            ("blowfish", "pipes"),
            ("blowfish", "pipes"),
            ("octopus", "valve_wheel"),
            ("swordfish", "no_lever"),
        ] {
            press(engine, &mut client, &format!("peng_rak_engine:{tool}"), &mut out);
            press(engine, &mut client, &format!("peng_rak_engine:{part}"), &mut out);
        }
        press(engine, &mut client, "peng_rak_engine:lever_up_fish", &mut out);
        let t = converse(engine, &mut client, &[], 300);
        out.extend(t.texts);
        has(&out, "There goes the engine. Land ho!");
        has(&out, "So long");
        has(&out, "How am I going to get out of here?");
        assert_eq!(stage(engine, &client), MAROONED);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((c.x() >> 6, c.z() >> 6), (44, 40), "on the island");
        no_errors(engine);
    });
}

#[test]
fn chuck_finishes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rak_chuck", MAROONED, true);
        let xp = |engine: &Engine, client: &HarnessClient| {
            let s = &engine.harness_player(client.pid).unwrap().stats;
            [s.xp[CONSTRUCTION], s.xp[THIEVING], s.xp[HUNTER]]
        };
        let before = xp(engine, &client);
        // The palm tree's talk runs straight on to the zoo and the quest's end.
        let t = talk_at(engine, &mut client, "peng_rak_polar_bear_palm_tree", 0, &[]);
        says(
            &t,
            &[
                "Trees can't talk.",
                "an interesting way to travel",
                "This is my new assignment.",
            ],
        );
        assert_eq!(stage(engine, &client), COMPLETE);
        let after = xp(engine, &client);
        let gained: Vec<_> = (0..3).map(|i| after[i] - before[i]).collect();
        assert_eq!(gained, [30000, 20000, 15000]);
        no_errors(engine);
    });
}

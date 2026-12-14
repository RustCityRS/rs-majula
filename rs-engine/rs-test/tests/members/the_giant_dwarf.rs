//! The Giant Dwarf at 647 (`quests/quest_the_giant_dwarf`): quest config 134, done at
//! `giantdwarf_quest` = 50, the boatman's crash, Veldaban's offer and the sculptor's first talks.
//!
//! Lines are the 2011 wiki's (The Giant Dwarf, oldid 557288). The stage value 10 (Blasidar's
//! errands taken on) is content's own.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const QUEST_LIST: i32 = 190 << 16 | 18;
const GIANT_DWARF: i32 = 54;
const JOURNAL_LINE_1: u32 = 275 << 16 | 16;

const FIREMAKING: usize = 11;
const CRAFTING: usize = 12;
const MAGIC: usize = 6;
const THIEVING: usize = 17;

/// The mine's boatman, Veldaban, Blasidar and Riki: cache 786's maps n44_158, n44_159 and n45_159.
const BOATMAN: (u16, u16) = (2842, 10129);
const SCULPTOR: (u16, u16) = (2906, 10205);

fn varp(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = engine
        .cache
        .varps
        .get_by_debugname("giantdwarf_main")
        .expect("giantdwarf_main")
        .id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// `giantdwarf_quest`, bits 0-6 of varp 482.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client) & 0x7F
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = engine
        .cache
        .varps
        .get_by_debugname("giantdwarf_main")
        .unwrap()
        .id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn beside(x: u16, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in with the quest at `value` of its varp, standing beside `at`, with the stats the quest asks.
fn login(engine: &mut Engine, name: &str, value: i32, at: (u16, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_varp(engine, &client, value);
    for stat in [FIREMAKING, CRAFTING, MAGIC, THIEVING] {
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[stat] = 50;
        player.stats.base_levels[stat] = 50;
    }
    let (x, z) = beside(at.0, at.1);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, &mut client, 3);
    client
}

fn npc_near(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let want = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id;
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
        .unwrap_or_else(|| panic!("npc {name} is spawned"))
        .npc
        .uid
        .nid()
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let nid = npc_near(engine, client, npc);
    talk_to(client, nid);
    let t = converse(engine, client, choices, 600);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(GIANT_DWARF);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.cycle();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    let mut plain = String::new();
    for line in 0..40 {
        let text = texts
            .iter()
            .find(|(c, _)| *c == JOURNAL_LINE_1 + line)
            .map_or("", |(_, t)| t.as_str());
        let mut tag = false;
        for ch in text.chars() {
            match ch {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => plain.push(ch),
                _ => {}
            }
        }
        plain.push(' ');
    }
    plain
}

const YES: &str = "Yes, I'm ready and don't mind it taking a few minutes.";

#[test]
fn the_quests_varp_is_saved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_debugname("giantdwarf_main")
            .expect("giantdwarf_main is registered");
        assert_eq!(varp.scope, VarPlayerScope::Perm);
    });
}

#[test]
fn the_boatman_crashes_the_player_into_veldabans_offer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_start", 0, BOATMAN);
        let t = talk(
            engine,
            &mut client,
            "dwarven_boatman_2205",
            &[YES, "Not Right Now"],
        );
        says(
            &t,
            &[
                "Ho there, human!",
                "For a human like you, I can do it for free!",
                "Well, let's not waste any more time then!",
                "Five hundred years have passed since the rule of King Alvis, saviour of Keldagrim, victim of his own intentions.",
                "Look, there's the statue of King Alvis, guarding the entrance to Keldagrim!",
                "Halt! By the order of the Black Guard, you are under arrest!",
                "Come with us, human! Commander Veldaban wants a word with you!",
                "Identify yourself, human!",
                "Ah, so you're the one who knocked over the statue of our glorious king!",
                "But let me introduce myself. I am Veldaban, son of Dondakan. I am the Commander of the Black Guard in Keldagrim.",
                "Now listen carefully. I have a task for you.",
                "You destroy our statue and you cannot be bothered to help rebuild it? By Guthix, you are rude... even for a human!",
            ],
        );
        assert_eq!(stage(engine, &client), 0, "rejected");
        assert_eq!((varp(engine, &client) >> 7) & 1, 1, "Veldaban introduced");
        no_script_errors(engine, "the grand entrance");
    });
}

#[test]
fn declining_the_ride_leaves_the_quest_alone() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_decline", 0, BOATMAN);
        let t = talk(
            engine,
            &mut client,
            "dwarven_boatman_2205",
            &["No, I don't have time right now"],
        );
        says(&t, &["Sure, sure! Come back when you need to!"]);
        assert_eq!(varp(engine, &client), 0);
    });
}

#[test]
fn the_boatman_greets_a_returning_player_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_again", 1 << 7, BOATMAN);
        let t = talk(
            engine,
            &mut client,
            "dwarven_boatman_2205",
            &["What, on your ship?"],
        );
        says(
            &t,
            &[
                "Want to go back to Keldagrim?",
                "Hey, it was only a little accident! Calm down!",
            ],
        );
    });
}

#[test]
fn veldaban_offers_and_the_player_accepts() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_accept", 1 << 7, (2826, 10215));
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_black_guard_leader",
            &["Accept Quest"],
        );
        says(
            &t,
            &[
                "Will you do this for us?",
                "Now, I need you to go to Blasidar, he is a sculptor who lives in Keldagrim-East, in the building north-west of the brewery.",
                "I'll see what I can do.",
            ],
        );
        assert_eq!(stage(engine, &client), 5, "started");
        let text = journal(engine, &mut client);
        assert!(text.contains("Blasidar"), "{text}");
        no_script_errors(engine, "the offer");
    });
}

#[test]
fn veldaban_wants_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_reqs", 1 << 7, (2826, 10215));
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[MAGIC] = 32;
            player.stats.base_levels[MAGIC] = 32;
        }
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_black_guard_leader",
            &["Accept Quest"],
        );
        assert!(
            t.messages
                .iter()
                .any(|m| m.contains("You do not meet the requirements to start : 'The Giant Dwarf'.")),
            "{:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn veldaban_asks_how_the_statue_goes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_status", (1 << 7) | 5, (2826, 10215));
        let t = talk(engine, &mut client, "dwarf_city_black_guard_leader", &[]);
        says(
            &t,
            &[
                "How are you getting on with rebuilding our statue,",
                "I haven't really done much yet...",
                "Get back to it as soon as you can, please!",
            ],
        );
    });
}

#[test]
fn blasidar_takes_the_player_on_and_riki_waits() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_sculptor", (1 << 7) | 5, SCULPTOR);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture",
            &["Yes, I will do this."],
        );
        says(
            &t,
            &[
                "Excuse me, are you Blasidar, the famous sculptor?",
                "Why, yes, yes, that I am!",
                "Excellent, excellent! Now what I need is the following...",
                "But it's a beautiful city, Keldagrim is. I'm sure you'll see many things while you do these tasks!",
            ],
        );
        assert_eq!(stage(engine, &client), 10, "errands taken on");
        assert_eq!((varp(engine, &client) >> 8) & 1, 1, "sculptor introduced");
        let t = talk(engine, &mut client, "dwarf_city_shop_sculpture", &[]);
        says(
            &t,
            &[
                "How are you getting along with those items,",
                "I don't have your boots yet.",
                "Look a little harder please!",
            ],
        );
        let t = talk(engine, &mut client, "dwarf_city_shop_sculpture_model_multi", &[]);
        says(
            &t,
            &["Don't worry, I'll be back later with all those items!"],
        );
        no_script_errors(engine, "Blasidar");
    });
}

#[test]
fn blasidar_offers_again_after_a_refusal_and_riki_sends_the_player_to_him() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "gd_refuse", (1 << 7) | 5, SCULPTOR);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture_model_multi",
            &[],
        );
        says(&t, &["Talk... to Blasidar.", "Alright, alright."]);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture",
            &["No, I can't be bothered."],
        );
        says(
            &t,
            &["How rude is that? I don't think the Black Guard will be very pleased with you!"],
        );
        assert_eq!(stage(engine, &client), 5);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_shop_sculpture",
            &["No, I can't be bothered."],
        );
        says(&t, &["What was it you needed doing again?"]);
        let _ = TypeId::NULL;
    });
}

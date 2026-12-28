//! Desert Treasure at 647 (`quests/quest_desert_treasure`), part 1: the start and the research
//! chain. The lines are the 2011 transcript's.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use rs_util::Nid;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::InteractionTarget;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;
const QUEST_LIST: i32 = 190 << 16 | 18;
const DESERT_TREASURE_ROW: i32 = 30;
const JOURNAL_TITLE_LINE: u32 = 275 << 16 | 16;
/// Magic, firemaking, thieving, slayer.
const SKILLS: [(usize, u16); 4] = [(6, 50), (11, 50), (17, 53), (18, 10)];
/// The stage numbers are unsourced, but for 0.
const ETCHINGS: i32 = 1;
const DELIVERED: i32 = 2;
const TRANSLATED: i32 = 3;
const HANDED_OVER: i32 = 4;
const PARTNERS: i32 = 5;
const DRANK: i32 = 6;
const DIAMONDS: i32 = 7;

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// Every spawned npc of that name: its nid, tile and level.
fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16, u8)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .collect()
}

/// Talks to an npc that wanders or stands in a cell: from each walkable tile near it in turn,
/// until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let mut last = Conversation::default();
    for attempt in 0..12usize {
        let (nid, x, z, level) = npcs(engine, npc)
            .into_iter()
            .max_by_key(|n| n.3)
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| {
                [
                    (r, 0),
                    (-r, 0),
                    (0, r),
                    (0, -r),
                    (r, r),
                    (-r, -r),
                    (r, -r),
                    (-r, r),
                ]
            })
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        assert!(!tiles.is_empty(), "a tile near {npc}");
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        talk_to(client, nid);
        // A short look first: a talk that never starts must not idle the client out. The
        // first box's lines are kept for what the talk said.
        let mut first: Vec<String> = Vec::new();
        let mut chat: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.tick();
            let packets = client.packets();
            first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
            chat.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| m),
            );
            if !first.is_empty() {
                break;
            }
        }
        last = Conversation::default();
        last.messages = chat;
        if !first.is_empty() {
            let more = converse(engine, client, choices, 300);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            first.extend(more.texts);
            last.texts = first;
            last.messages.extend(more.messages);
            return last;
        }
    }
    panic!("{npc} was never reached: {:?}", last.messages);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

/// What an op shows: a short look first (an op that only writes to the chat must not idle the
/// client out), then the boxes, taking `choices`.
fn shown(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut first: Vec<String> = Vec::new();
    let mut chat: Vec<String> = Vec::new();
    for _ in 0..12 {
        engine.tick();
        let packets = client.packets();
        first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
        chat.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
        if !first.is_empty() {
            break;
        }
    }
    let mut t = Conversation {
        messages: chat,
        ..Default::default()
    };
    if !first.is_empty() {
        let more = converse(engine, client, choices, 400);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        first.extend(more.texts);
        t.messages.extend(more.messages);
    }
    t.texts = first;
    t
}

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn put(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str, n: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get(inv).unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, n);
}

fn empty(engine: &mut Engine, client: &HarnessClient) {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().clear();
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "deserttreasuremain") & 0x7FFF
}

/// A player with every requirement, at `stage`.
fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    empty(engine, &client);
    for (varp, value) in [
        ("itexamlevel", 9),
        ("desertrescue", 30),
        ("ikov", 80),
        ("priestperil", 60),
        ("troll_quest", 50),
        ("waterfall_quest", 10),
        ("deserttreasuremain", stage),
    ] {
        set_var(engine, &client, varp, value);
    }
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (skill, level) in SKILLS {
        player.stats.levels[skill] = level;
        player.stats.base_levels[skill] = level;
    }
    client
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 has {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn asgarnia(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    talk_near(engine, client, "fourdiamonds_indiana", choices)
}

fn balando(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    talk_near(engine, client, "archaeological_expert", &[])
}

/// Clicks the quest's row and returns the journal's scroll, which closes again.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(DESERT_TREASURE_ROW);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    settle(engine, client, 2);
    assert!(
        texts.iter().any(|(c, _)| *c >= JOURNAL_TITLE_LINE),
        "the journal opens: {texts:?}"
    );
    texts.into_iter().map(|(_, t)| t).collect()
}

fn opens_journal(engine: &mut Engine, client: &mut HarnessClient) {
    let texts = journal(engine, client);
    assert!(
        texts.iter().any(|t| t.contains("Desert Treasure")),
        "titled: {texts:?}"
    );
}

const ACCEPT: &[&str] = &["Do you have any quests?", "Accept quest"];

#[test]
fn desert_treasure_is_refused_without_its_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_refused", 0);
        set_var(engine, &client, "waterfall_quest", 0);
        let t = asgarnia(engine, &mut client, ACCEPT);
        says(&t, &["ancient stone tablet"]);
        assert_eq!(stage(engine, &client), 0);
        assert_eq!(held(engine, &client, "four_diamonds_etchings"), 0);

        set_var(engine, &client, "waterfall_quest", 10);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .stats
            .base_levels[17] = 52;
        asgarnia(engine, &mut client, ACCEPT);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

#[test]
fn desert_treasure_research_chain_runs_from_etchings_to_the_diamonds() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_chain", 0);
        opens_journal(engine, &mut client);

        // The start needs a free slot.
        for slot in 0..28 {
            put(engine, &client, "inv", slot, "coins", 1);
        }
        let t = asgarnia(engine, &mut client, ACCEPT);
        says(&t, &["clear some junk out of your inventory"]);
        assert_eq!(stage(engine, &client), 0);
        empty(engine, &client);
        let t = asgarnia(engine, &mut client, ACCEPT);
        says(&t, &["Give it to nobody but him."]);
        assert_eq!(stage(engine, &client), ETCHINGS);
        assert_eq!(held(engine, &client, "four_diamonds_etchings"), 1);
        opens_journal(engine, &mut client);

        // Lost etchings are made again.
        empty(engine, &client);
        let t = asgarnia(engine, &mut client, &[]);
        says(&t, &["make another set"]);
        assert_eq!(held(engine, &client, "four_diamonds_etchings"), 1);
        let t = asgarnia(engine, &mut client, &[]);
        says(&t, &["A written invitation?"]);
        assert_eq!(held(engine, &client, "four_diamonds_etchings"), 1);

        let t = balando(engine, &mut client);
        says(
            &t,
            &[
                "who wants to know",
                "I might be able to make a rough translation",
            ],
        );
        assert_eq!(stage(engine, &client), DELIVERED);
        assert_eq!(held(engine, &client, "four_diamonds_etchings"), 0);
        opens_journal(engine, &mut client);
        let t = asgarnia(engine, &mut client, &[]);
        says(&t, &["could you go and get me that translation?"]);

        let t = balando(engine, &mut client);
        says(&t, &["that book contains the sum"]);
        assert_eq!(stage(engine, &client), TRANSLATED);
        assert_eq!(held(engine, &client, "four_diamonds_translation_primer"), 1);
        opens_journal(engine, &mut client);
        let t = balando(engine, &mut client);
        says(&t, &["strangest delivery"]);
        assert_eq!(held(engine, &client, "four_diamonds_translation_primer"), 1);
        empty(engine, &client);
        let t = balando(engine, &mut client);
        says(&t, &["I mostly remember what it said anyway!"]);
        assert_eq!(held(engine, &client, "four_diamonds_translation_primer"), 1);

        // Reading it.
        let primer = id(engine, "obj", "four_diamonds_translation_primer");
        client.if_button(1, BACKPACK, 0, primer);
        let t = shown(engine, &mut client, &[]);
        says(&t, &["rough translation of the stone tablet"]);
        engine.harness_close_modal(client.pid);
        settle(engine, &mut client, 3);

        let t = asgarnia(engine, &mut client, &["Don't read book"]);
        says(&t, &["give me a moment to read this"]);
        assert_eq!(stage(engine, &client), HANDED_OVER);
        assert_eq!(held(engine, &client, "four_diamonds_translation_primer"), 0);
        opens_journal(engine, &mut client);
        let t = balando(engine, &mut client);
        says(&t, &["I think it was, thanks!"]);

        let t = asgarnia(engine, &mut client, &["Don't help him", "Don't help him"]);
        says(&t, &["crawling back"]);
        assert_eq!(stage(engine, &client), HANDED_OVER);
        let t = asgarnia(engine, &mut client, &["Help him"]);
        says(&t, &["head due South"]);
        assert_eq!(stage(engine, &client), PARTNERS);
        opens_journal(engine, &mut client);
        let t = asgarnia(engine, &mut client, &[]);
        says(&t, &["head south to that bandit camp"]);

        put(engine, &client, "inv", 0, "coins", 700);
        let t = talk_near(
            engine,
            &mut client,
            "fourdiamonds_bartender",
            &["Buy a drink", "Buy a beer"],
        );
        says(&t, &["It'll cost ya 650 coins."]);
        assert_eq!(held(engine, &client, "coins"), 50);
        assert_eq!(held(engine, &client, "bandit_brew"), 1);
        assert_eq!(stage(engine, &client), DRANK);
        opens_journal(engine, &mut client);

        let t = talk_near(
            engine,
            &mut client,
            "fourdiamonds_bartender",
            &["I heard about four diamonds..."],
        );
        says(&t, &["village elders might know more"]);
        assert_eq!(stage(engine, &client), DIAMONDS);
        opens_journal(engine, &mut client);
        let t = asgarnia(engine, &mut client, &[]);
        says(&t, &["Diamonds are always promising!"]);
        no_errors(engine);
    });
}

#[test]
fn a_bandit_answers_and_minds_the_gods() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_bandit", 0);
        let t = talk_near(engine, &mut client, "fourdiamonds_sword_bandit_1", &[]);
        says(&t, &["I'm here on an archaeological expedition"]);

        assert!(!targeted(engine, &mut client), "no god item, no attack");
        put(engine, &client, "worn", 1, "saradomin_cape", 1);
        assert!(targeted(engine, &mut client), "Saradomin's cape");
        no_errors(engine);
    });
}

/// Whether a swordsman goes for the player standing beside it.
fn targeted(engine: &mut Engine, client: &mut HarnessClient) -> bool {
    let (nid, x, z, level) = npcs(engine, "fourdiamonds_sword_bandit_1")[0];
    let at = [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
        .into_iter()
        .find(|&(ax, az)| walkable(ax, level, az))
        .expect("a tile beside the bandit");
    engine.harness_telejump(client.pid, at.0, level, at.1);
    for _ in 0..12 {
        engine.tick();
        let npc = &engine.get_npc(nid).unwrap().npc;
        if matches!(npc.interaction.target, Some(InteractionTarget::Player { pid }) if pid == client.pid)
        {
            client.packets();
            return true;
        }
    }
    client.packets();
    false
}

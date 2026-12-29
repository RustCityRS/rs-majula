//! Desert Treasure at 647 (`quests/quest_desert_treasure`): the start and the research chain,
//! then Eblis, his mirrors and the Stranger. The lines are the 2011 transcript's.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use rs_util::Nid;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::InteractionTarget;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::server;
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

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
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
        // A book is no chat box: a few ticks, not a conversation.
        let mut t = Conversation::default();
        for _ in 0..3 {
            engine.tick();
            t.texts
                .extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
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

const GATHERING: i32 = 8;
const MIRRORS: i32 = 10;
const HUNT: i32 = 11;
/// `fd_mirror_present`, bit 20 of the main varp.
const MIRRORS_UP: i32 = 1 << 20;
/// `varp:life_points` holds the life points from bit 1.
const LIFE: u16 = 1240;

/// Keeps a long wait's player alive and logged in: full life points, and neither the
/// no-response nor the no-input logout.
fn keep_alive(engine: &mut Engine, client: &HarnessClient) {
    let now = engine.clock;
    let active = engine.harness_player_mut(client.pid).unwrap();
    active.last_response = now;
    active.last_active = now;
    active.vars.set(LIFE, VarValue::Int(990 << 1));
}

/// (logs, steel, glass, bones, ash, charcoal, blood rune) handed to Eblis.
fn handed(engine: &Engine, client: &HarnessClient) -> [i32; 7] {
    let a = var(engine, client, "deserttreasurevarbit");
    let b = var(engine, client, "deserttreasurevarbit2");
    [
        a >> 6 & 0xFFF,
        a >> 18 & 0x3F,
        a >> 24 & 0x3F,
        a >> 30 & 1,
        a >> 31 & 1,
        b & 1,
        b >> 1 & 1,
    ]
}

fn mirrors_up(engine: &Engine, client: &HarnessClient) -> bool {
    var(engine, client, "deserttreasuremain") & MIRRORS_UP != 0
}

/// Uses the item in `slot` on Eblis, from a tile beside him, until he or the game answers.
fn use_on_eblis(
    engine: &mut Engine,
    client: &mut HarnessClient,
    slot: u16,
    obj: &str,
) -> Conversation {
    let item = id(engine, "obj", obj);
    let (nid, x, z, level) = npcs(engine, "fourdiamonds_elder")[0];
    let at = [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
        .into_iter()
        .find(|&(ax, az)| walkable(ax, level, az))
        .expect("a tile beside Eblis");
    engine.harness_telejump(client.pid, at.0, level, at.1);
    settle(engine, client, 2);
    client.op_npc_t(nid, BACKPACK, slot, item);
    let t = converse(engine, client, &[], 15);
    settle(engine, client, 2);
    t
}

#[test]
fn eblis_takes_the_mirror_ingredients_and_sets_up_his_mirrors() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_eblis", DIAMONDS);
        set_var(engine, &client, "deserttreasurevarbit", 0);
        set_var(engine, &client, "deserttreasurevarbit2", 0);
        let t = talk_near(
            engine,
            &mut client,
            "fourdiamonds_elder",
            &[
                "Tell me of The four diamonds of Azzanadra",
                "Yes",
                "Yes, I will go get those for you.",
            ],
        );
        says(
            &t,
            &[
                "This is the treasure which you seek???",
                "six scrying glasses should be sufficient",
            ],
        );
        assert_eq!(stage(engine, &client), GATHERING);

        // Part of them, some noted.
        for slot in 0..5 {
            put(engine, &client, "inv", slot, "magic_logs", 1);
        }
        put(engine, &client, "inv", 5, "bones", 1);
        put(engine, &client, "inv", 6, "cert_steel_bar", 2);
        let t = talk_near(engine, &mut client, "fourdiamonds_elder", &[]);
        says(
            &t,
            &[
                "pass over the ingredients",
                "Before I can complete the spell",
            ],
        );
        assert_eq!(handed(engine, &client), [5, 2, 0, 1, 0, 0, 0]);
        for obj in ["magic_logs", "bones", "cert_steel_bar"] {
            assert_eq!(held(engine, &client, obj), 0, "{obj} taken");
        }
        assert_eq!(stage(engine, &client), GATHERING);

        // Used on him, one at a time.
        put(engine, &client, "inv", 0, "molten_glass", 1);
        let t = use_on_eblis(engine, &mut client, 0, "molten_glass");
        assert!(
            t.messages
                .iter()
                .any(|m| m == "You hand over some molten glass."),
            "{:?}",
            t.messages
        );
        assert_eq!(handed(engine, &client), [5, 2, 1, 1, 0, 0, 0]);
        put(engine, &client, "inv", 0, "coins", 1);
        let t = use_on_eblis(engine, &mut client, 0, "coins");
        says(&t, &["I don't have any need for that."]);
        assert_eq!(held(engine, &client, "coins"), 1);

        empty(engine, &client);
        put(engine, &client, "inv", 0, "cert_magic_logs", 20);
        put(engine, &client, "inv", 1, "cert_steel_bar", 4);
        put(engine, &client, "inv", 2, "cert_molten_glass", 5);
        put(engine, &client, "inv", 3, "ashes", 1);
        put(engine, &client, "inv", 4, "charcoal", 1);
        put(engine, &client, "inv", 5, "bloodrune", 3);
        let t = talk_near(engine, &mut client, "fourdiamonds_elder", &[]);
        says(&t, &["Those are all the ingredients I need"]);
        assert_eq!(handed(engine, &client), [12, 6, 6, 1, 1, 1, 1]);
        assert_eq!(held(engine, &client, "cert_magic_logs"), 13);
        assert_eq!(held(engine, &client, "bloodrune"), 2);
        assert_eq!(stage(engine, &client), MIRRORS);
        assert!(mirrors_up(engine, &client), "the mirrors stand");

        let t = talk_near(engine, &mut client, "fourdiamonds_elder", &[]);
        says(&t, &["Meet me again in the desert East of here"]);

        let t = talk_near(engine, &mut client, "fourdiamonds_elder2", &[]);
        says(
            &t,
            &[
                "Ah, so you got here at last.",
                "By simply looking into each mirror",
            ],
        );
        assert_eq!(stage(engine, &client), HUNT);
        let t = talk_near(engine, &mut client, "fourdiamonds_elder2", &[]);
        says(&t, &["the enchantment is very inaccurate"]);
        put(engine, &client, "inv", 0, "fd_blood_diamond", 1);
        let t = talk_near(engine, &mut client, "fourdiamonds_elder2", &[]);
        says(&t, &["I have collected 1 of the Diamonds so far!"]);
        no_errors(engine);
    });
}

#[test]
fn each_mirror_shows_a_place_and_gives_the_view_back() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_mirrors", HUNT | MIRRORS_UP);
        let mut views = Vec::new();
        for (n, x, z) in [
            (1, 3214, 2951),
            (2, 3211, 2953),
            (3, 3211, 2956),
            (4, 3214, 2958),
            (5, 3217, 2956),
            (6, 3217, 2953),
        ] {
            let loc = id(engine, "loc", &format!("sword_mirror{n}"));
            let at = [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
                .into_iter()
                .find(|&(ax, az)| walkable(ax, 0, az))
                .expect("a tile beside the mirror");
            engine.harness_telejump(client.pid, at.0, 0, at.1);
            settle(engine, &mut client, 3);
            client.op_loc(1, x, z, loc);
            let mut moved = Vec::new();
            let mut chat = Vec::new();
            for _ in 0..40 {
                engine.tick();
                let packets = client.packets();
                moved.extend(server::cam_movetos(&packets));
                chat.extend(
                    HarnessClient::game_messages(&packets)
                        .into_iter()
                        .map(|(_, m)| m),
                );
            }
            assert!(
                chat.iter().any(|m| m == "You gaze into the mirror..."),
                "mirror {n}: {chat:?}"
            );
            assert_eq!(moved.len(), 1, "mirror {n} moves the camera");
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert!(
                c.x().abs_diff(x) <= 2 && c.z().abs_diff(z) <= 2,
                "mirror {n} brings the player back"
            );
            views.push(n);
        }
        assert_eq!(views.len(), 6);
        no_errors(engine);
    });
}

#[test]
fn a_stranger_comes_for_a_carried_diamond() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_stranger", MIRRORS | MIRRORS_UP);
        talk_near(engine, &mut client, "fourdiamonds_elder2", &[]);
        assert_eq!(stage(engine, &client), HUNT);
        let wait = |engine: &mut Engine, client: &mut HarnessClient, rounds: usize| {
            for _ in 0..rounds {
                for _ in 0..100 {
                    keep_alive(engine, client);
                    engine.tick();
                }
                client.send(ClientProt::NoTimeout, &[]);
                client.packets();
                if !npcs(engine, "fourdiamonds_assasin").is_empty() {
                    return true;
                }
            }
            false
        };
        assert!(!wait(engine, &mut client, 10), "none without a diamond");
        put(engine, &client, "inv", 0, "fd_blood_diamond", 1);
        assert!(wait(engine, &mut client, 100), "a Stranger comes");
        assert_eq!(npcs(engine, "fourdiamonds_assasin").len(), 1);
        let nid = npcs(engine, "fourdiamonds_assasin")[0].0;
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Defence as usize] = 0;
        let mut said = Conversation::default();
        for _ in 0..30 {
            if engine.get_npc(nid).is_some() {
                client.op_npc(2, nid);
            }
            keep_alive(engine, &client);
            let c = converse(engine, &mut client, &[], 5);
            said.texts.extend(c.texts);
        }
        says(&said, &["I wonder what that was all about?"]);
        assert!(
            npcs(engine, "fourdiamonds_assasin").is_empty(),
            "it is gone"
        );
        no_errors(engine);
    });
}

/// Inside the Hair of the Dog.
const PUB: (u16, u16) = (3494, 3476);
/// Dessous' tomb, a 5x3 loc.
const TOMB: (u16, u16) = (3568, 3401);

fn subquest(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "deserttreasurevarbit2") >> 3 & 0xF
}

fn set_subquest(engine: &mut Engine, client: &HarnessClient, n: i32) {
    set_var(engine, client, "deserttreasurevarbit2", 1 << 2 | n << 3);
}

fn life(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(LIFE)
        .as_int()
        >> 1
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let inv = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28u16)
        .find(|&s| inv.get(s).is_some_and(|item| item.obj == o))
        .unwrap_or_else(|| panic!("{name} is carried"))
}

/// Uses the carried `used` on the carried `on`, and returns what the game said.
fn combine(engine: &mut Engine, client: &mut HarnessClient, used: &str, on: &str) -> Vec<String> {
    let a = slot_of(engine, client, used);
    let b = slot_of(engine, client, on);
    let (x, y) = (id(engine, "obj", used), id(engine, "obj", on));
    client.if_button_t(BACKPACK, a, x, BACKPACK, b, y);
    let t = converse(engine, client, &[], 6);
    settle(engine, client, 2);
    t.messages
}

/// Pours the carried pot on the tomb, from the first tile beside it that reaches it.
fn pour(engine: &mut Engine, client: &mut HarnessClient, pot: &str) -> Vec<String> {
    let item = id(engine, "obj", pot);
    let tomb = id(engine, "loc", "vampire_big_grave_noblood");
    let tiles: Vec<(u16, u16)> = (-1i16..=5)
        .flat_map(|d| [(d, -1), (d, 3), (-1, d), (5, d)])
        .map(|(dx, dz)| {
            (
                TOMB.0.wrapping_add_signed(dx),
                TOMB.1.wrapping_add_signed(dz),
            )
        })
        .filter(|&(x, z)| walkable(x, 0, z))
        .collect();
    for at in tiles {
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        settle(engine, client, 2);
        let slot = slot_of(engine, client, pot);
        client.op_loc_t(TOMB.0, TOMB.1, tomb, BACKPACK, slot, item);
        let mut chat = Vec::new();
        for _ in 0..8 {
            keep_alive(engine, client);
            engine.tick();
            chat.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, m)| m),
            );
        }
        if chat.iter().any(|m| m.starts_with("You pour")) {
            return chat;
        }
    }
    panic!("the tomb was never reached with {pot}");
}

fn chatted(chat: &[String], line: &str) {
    assert!(chat.iter().any(|m| m == line), "{line:?}: {chat:?}");
}

#[test]
fn malak_comes_for_his_tithe_once() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_tithe", HUNT);
        set_var(engine, &client, "deserttreasurevarbit2", 0);
        engine.harness_telejump(client.pid, PUB.0, 0, PUB.1);
        let t = converse(engine, &mut client, &[], 80);
        says(
            &t,
            &[
                "M-my lord Malak, what brings you here?",
                "You know very well that your tithe is due, Roavar.",
                "Is this not Gadderanks job",
                "You there!",
                "Come here, I would like to know what you are doing in these lands.",
            ],
        );
        assert!(!server::cam_movetos(&t.packets).is_empty(), "the camera moves");
        settle(engine, &mut client, 5);
        engine.harness_telejump(client.pid, PUB.0, 0, PUB.1 + 30);
        settle(engine, &mut client, 5);
        engine.harness_telejump(client.pid, PUB.0, 0, PUB.1);
        let t = converse(engine, &mut client, &[], 20);
        assert!(t.texts.is_empty(), "only once: {:?}", t.texts);
        no_errors(engine);
    });
}

#[test]
fn the_blood_diamond_is_won_from_dessous() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_blood", HUNT);
        set_subquest(engine, &client, 0);
        let malak = "fourdiamonds_vampire_lord";
        let t = talk_near(
            engine,
            &mut client,
            malak,
            &[
                "I am looking for a special Diamond",
                "Yes",
                "How can I kill Dessous?",
                "Actually",
            ],
        );
        says(
            &t,
            &[
                "Give me one good reason",
                "The current owner of this diamond is named Dessous.",
                "take a silver bar to the man living in the sewers in Draynor.",
                "Come and see me when you have managed to kill Dessous.",
            ],
        );
        assert_eq!(subquest(engine, &client), 2);

        let t = talk_near(engine, &mut client, "malak", &[]);
        says(&t, &["I will happily make you thisss pot"]);
        put(engine, &client, "inv", 0, "silver_bar", 1);
        let t = talk_near(engine, &mut client, "malak", &[]);
        says(&t, &["There you are, put it to good usssse..."]);
        assert_eq!(held(engine, &client, "silver_bar"), 0);
        assert_eq!(held(engine, &client, "fd_silver_pot"), 1);

        let t = talk_near(engine, &mut client, "high_priest_of_entrana", &[]);
        says(&t, &["can you quickly bless this for me?", "May Saradomin walk with you."]);
        assert_eq!(held(engine, &client, "fd_silver_pot_blessed"), 1);

        keep_alive(engine, &client);
        let t = talk_near(engine, &mut client, malak, &[]);
        says(
            &t,
            &[
                "Malak cuts you and pours some of your blood into the pot.",
                "There you go. As fresh as it gets.",
            ],
        );
        assert_eq!(held(engine, &client, "fd_silver_pot_blood_blessed"), 1);
        let hurt = life(engine, &client);
        assert!((940..=945).contains(&hurt), "50 life points: {hurt}");

        put(engine, &client, "inv", 1, "garlic", 1);
        put(engine, &client, "inv", 2, "pestle_and_mortar", 1);
        put(engine, &client, "inv", 3, "spicespot", 1);
        let chat = combine(engine, &mut client, "garlic", "fd_silver_pot_blood_blessed");
        chatted(&chat, "You need to crush the garlic before adding it to the pot.");
        let chat = combine(engine, &mut client, "pestle_and_mortar", "garlic");
        chatted(&chat, "You crush the garlic into a fine powder.");
        let chat = combine(
            engine,
            &mut client,
            "fd_crushed_garlic",
            "fd_silver_pot_blood_blessed",
        );
        chatted(&chat, "You add some crushed garlic to the pot.");
        let chat = combine(
            engine,
            &mut client,
            "fd_silver_pot_blood_garlic_blessed",
            "spicespot",
        );
        chatted(&chat, "You add some spices to the pot.");
        let full = "fd_silver_pot_blood_garlic_spiced_blessed";
        assert_eq!(held(engine, &client, full), 1);
        assert_eq!(held(engine, &client, "spicespot"), 0);

        assert!(npcs(engine, "dessous").is_empty());
        let chat = pour(engine, &mut client, full);
        chatted(&chat, "You pour the blood from the pot onto the tomb.");
        assert_eq!(held(engine, &client, "fd_silver_pot_blessed"), 1);
        let found = npcs(engine, "dessous");
        assert_eq!(found.len(), 1, "Dessous rises");
        let nid = found[0].0;
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Defence as usize] = 0;
        let mut said = Conversation::default();
        for _ in 0..30 {
            if engine.get_npc(nid).is_some() {
                client.op_npc(2, nid);
            }
            keep_alive(engine, &client);
            let c = converse(engine, &mut client, &[], 5);
            said.texts.extend(c.texts);
        }
        says(
            &said,
            &[
                "Well that's Dessous dead",
                "If Malak lied to me about it, he is going to pay!",
            ],
        );
        assert!(npcs(engine, "dessous").is_empty(), "he is gone");
        assert_eq!(subquest(engine, &client), 3);

        let t = talk_near(engine, &mut client, malak, &[]);
        says(&t, &["Here, take your precious little bauble."]);
        assert_eq!(held(engine, &client, "fd_blood_diamond"), 1);
        assert_eq!(held(engine, &client, "fd_silver_pot_blessed"), 0);
        assert_eq!(subquest(engine, &client), 4);
        let t = talk_near(engine, &mut client, malak, &[]);
        says(&t, &["Be lucky I have let you live, meat."]);
        empty(engine, &client);
        let t = talk_near(engine, &mut client, malak, &[]);
        says(&t, &["I know you have it!", "I have no use for it."]);
        assert_eq!(held(engine, &client, "fd_blood_diamond"), 1);
        no_errors(engine);
    });
}

#[test]
fn an_unfinished_pot_does_nothing_and_dessous_tires_of_a_distant_foe() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "dt_tomb", HUNT);
        set_subquest(engine, &client, 2);
        put(engine, &client, "inv", 0, "fd_silver_pot_blood_blessed", 1);
        let chat = pour(engine, &mut client, "fd_silver_pot_blood_blessed");
        chatted(&chat, "You pour the blood onto the grave.");
        chatted(&chat, "Nothing happens.");
        assert_eq!(held(engine, &client, "fd_silver_pot_blessed"), 1);
        assert!(npcs(engine, "dessous").is_empty());

        empty(engine, &client);
        let full = "fd_silver_pot_blood_garlic_spiced_blessed";
        put(engine, &client, "inv", 0, full, 1);
        pour(engine, &mut client, full);
        assert_eq!(npcs(engine, "dessous").len(), 1);
        let mut trail = Vec::new();
        for _ in 0..3 {
            let Some(&(nid, x, z, _)) = npcs(engine, "dessous").first() else {
                break;
            };
            let far = [(x - 8, z), (x + 8, z), (x, z - 8), (x, z + 8)]
                .into_iter()
                .find(|&(ax, az)| walkable(ax, 0, az))
                .expect("a tile away from Dessous");
            engine.harness_telejump(client.pid, far.0, 0, far.1);
            client.op_npc(2, nid);
            trail.push(format!("from {x},{z} to {},{}:", far.0, far.1));
            for _ in 0..12 {
                keep_alive(engine, &client);
                engine.tick();
                if let Some(&(_, x, z, _)) = npcs(engine, "dessous").first() {
                    trail.push(format!("{x},{z}"));
                }
            }
            client.packets();
        }
        let left = npcs(engine, "dessous");
        assert!(left.is_empty(), "he goes back: {}", trail.join(" "));
        assert_eq!(subquest(engine, &client), 2);
        no_errors(engine);
    });
}

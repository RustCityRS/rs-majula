//! Dealing with Scabaras at 647 (`quests/quest_scabaras`): the start at the High Priest of Sophanem,
//! the ladder scene, Maisa, and the archaeologists' maths test and crate. The lines are the
//! runescape.wiki "Transcript:Dealing with Scabaras" (a 2016 revision, the earliest found), checked
//! against the recordings youtube mKWoMsO3iIs, ncDsxJNo_N8, olQEeMuO1bY and dhz4A67AN40.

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

const ACCEPTED: i32 = 100;
const MAISA_TALKED: i32 = 200;
const CRATE_GIVEN: i32 = 310;
const COMPLETE_CONTACT: i32 = 130;
/// The life points' varp (bit 0 is another's).
const LIFE: u16 = 1240;

/// Sophanem temple's west ladder (l51_43 level 0 x 14 z 16), cache 786's map.
const LADDER: (u16, u16) = (3278, 2768);
/// The east one (x 20), which plays no scene.
const EAST_LADDER: (u16, u16) = (3284, 2768);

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


/// The quest's stage: the low ten bits of `scab_1`; bit 22 is `scab_maisa_invis`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "scab_1") & 1023
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32, maisa_shown: bool) {
    set_var(engine, client, "scab_1", stage | (i32::from(maisa_shown) << 22));
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage, false);
    set_var(engine, &client, "contact_master", COMPLETE_CONTACT);
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    assert!(
        walkable(x, level, z),
        "({x}, {z}) on level {level} is walkable"
    );
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// Every spawned npc of that name: its nid, tile and level.
fn npcs(engine: &Engine, name: &str) -> Vec<(rs_util::Nid, u16, u16, u8)> {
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
            .next()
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

/// Talks to the first spawn of an npc from the tile beside it that the engine lets us reach
/// (the same approach as the Contact! tests).
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", npc);
    let (nid, x, z, level) = npcs(engine, npc)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let _ = want;
    for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2)] {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(at.0, at.1, level, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, at.0, level, at.1);
        for _ in 0..6 {
            engine.tick();
            client.packets();
        }
        talk_to(client, nid);
        let t = converse(engine, client, choices, 400);
        if !t.texts.is_empty() {
            return t;
        }
    }
    panic!("could not talk to {npc}");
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

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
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

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "289 has {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn tells(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "289 has {line:?}; chat {:?} (texts {:?})",
        t.messages,
        t.texts
    );
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// `OPLOC1` (`p2_alt1(z) p2_alt1(loc) p1(ctrl) p2_alt2(x)`) or `OPLOC2` (`p2_alt1(loc)
/// p1_alt2(ctrl) p2_alt2(z) p2_alt3(x)`) on a loc, taking `choices`.
fn op_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    if op == 1 {
        p.p2_alt1(z as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    } else {
        p.p2_alt1(loc.int())
            .p1_alt2(0)
            .p2_alt2(z as i32)
            .p2_alt3(x as i32);
        client.send(ClientProt::OpLoc2, &p.finish());
    }
    shown(engine, client, choices)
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



/// Level 99 in every skill (its xp, in tenths) and full life: no level-up box follows a reward,
/// and a fall is survived.
fn seasoned(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

/// The High Priest offers the quest to a player who has the levels and Contact! done; "What news?"
/// starts it, with no quest window.
#[test]
fn the_high_priest_offers_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sc_start", 0);
        seasoned(engine, &client);
        let t = talk(engine, &mut client, "priest_5291", &["What news?"]);
        says(&t, &["I have grave news for you.", "I have a corpse for you to identify."]);
        says(&t, &["You should go upstairs and see if you recognise the corpse."]);
        assert!(!t.said("directly east of my altar"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), ACCEPTED);
        no_errors(engine);
    });
}

/// A player short of a level has no quest from him.
#[test]
fn the_high_priest_wants_the_levels() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sc_low", 0);
        let t = talk(engine, &mut client, "priest_5291", &[]);
        assert!(!t.said("I have grave news for you."), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

/// The ladder scene: the first climb of the west ladder at stage 100 shows Maisa.
#[test]
fn the_ladder_shows_maisa_alive() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sc_ladder", ACCEPTED);
        seasoned(engine, &client);
        tele(engine, &mut client, (LADDER.0 - 1, LADDER.1), 0);
        tele(engine, &mut client, (EAST_LADDER.0 - 1, EAST_LADDER.1), 0);
        let t = op_loc(engine, &mut client, 1, "contact_ladder", EAST_LADDER, &[]);
        assert!(t.texts.is_empty(), "no scene on the east ladder: {:?}", t.texts);
        assert_eq!(var(engine, &client, "scab_1") >> 22 & 1, 0);
        tele(engine, &mut client, (LADDER.0 - 1, LADDER.1), 0);
        let t = op_loc(engine, &mut client, 1, "contact_ladder", LADDER, &[]);
        says(&t, &["Here is the young lady whose corpse you are supposed to see."]);
        says(&t, &["Uuurgh... Don't pull my brain out... I still need it."]);
        assert_eq!(var(engine, &client, "scab_1") >> 22 & 1, 1);
        no_errors(engine);
    });
}

/// Maisa's menu: the first question carries the mission.
#[test]
fn maisa_sends_the_player_east() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sc_maisa", ACCEPTED);
        set_stage(engine, &client, ACCEPTED, true);
        let t = talk_near(
            engine,
            &mut client,
            "scab_maisa_multi",
            &["Why are you here?", "Actually, I don't have any more questions."],
        );
        says(&t, &["Excuse my vagueness, but I have just awoken from a drug-induced stupor."]);
        says(&t, &["there are tunnels leading from the east coast of the desert into those below Sophanem."]);
        assert_eq!(stage(engine, &client), MAISA_TALKED);
        no_errors(engine);
    });
}

/// Abigail's maths test: not being ready leaves the quest where it was.
#[test]
fn abigail_tests_the_player() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sc_abigail", 250);
        let t = talk_near(
            engine,
            &mut client,
            "scab_archaeo_1",
            &["I'm not quite ready for this test, whatever it might be."],
        );
        says(&t, &["We need you to talk to a certain Simon Templeton but, first, we require you to prove your mathematical competence."]);
        assert_eq!(stage(engine, &client), 260);
        no_errors(engine);
    });
}

/// After the test Kerner hands out the crate once.
#[test]
fn kerner_gives_one_crate() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sc_kerner", CRATE_GIVEN);
        let t = talk_near(engine, &mut client, "scab_archaeo_2", &["Indeed, I am.", "Not really. I just wanted to say 'Hello', which I now have."]);
        says(&t, &["Here you are. My boss will tell you what to do with it."]);
        assert_eq!(held(engine, &client, "scab_crate_empty"), 1);
        assert!(!t.messages.iter().any(|m| m.contains("empty crate")), "{:?}", t.messages);
        talk_near(engine, &mut client, "scab_archaeo_2", &["Indeed, I am.", "Not really. I just wanted to say 'Hello', which I now have."]);
        assert_eq!(held(engine, &client, "scab_crate_empty"), 1);
        no_errors(engine);
    });
}

/// The maths test chains each sum from the answer before. The stored seed (bits 5-18 of
/// scab_temp_1) is set to 1, which makes the numbers 19, 15, 31, 13, then 39 and 23.
#[test]
fn abigails_sums_chain_from_the_last_answer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "sc_maths", 250);
        set_var(engine, &client, "scab_temp_1", 1 << 5);
        let t = talk_near(
            engine,
            &mut client,
            "scab_archaeo_1",
            &["I've had dealings with his sort before", "31 multiplied by 1.5."],
        );
        says(&t, &["Which is the largest number?", "19 added to 15.", "13 multiplied by 2.5."]);
        says(&t, &["What is 46 plus 39 plus 23?"]);
        no_errors(engine);
    });
}

/// Templeton's order is 18, 9 or 6 of the item.
#[test]
fn abigail_asks_for_the_items_count() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, item, line) in [
            ("sc_count_a", 1, "He wants 18 ancient bronze daggers."),
            ("sc_count_b", 5, "He wants 9 ancient bronze longswords."),
            ("sc_count_c", 12, "He wants 6 ancient bronze plateskirts."),
        ] {
            let mut client = login(engine, name, 300);
            // scab_st_item is bits 24-27 of scab_1.
            set_var(engine, &client, "scab_1", 300 | (item << 24));
            let t = talk_near(engine, &mut client, "scab_archaeo_1", &[]);
            says(&t, &[line]);
        }
        no_errors(engine);
    });
}

//! The Curse of Arrav at 647 (`quests/quest_curse_of_arrav`): Ali the Wise's start, Arrav, the
//! tapestry, the plans, the jar chain, the pedestal and the reward. Stage 10 and 240 are cache
//! 786's (quest 117, `mah3_main`), 230 is the cache's pedestal multiloc (heart gone); the others
//! are ours.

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
const BACKPACK: i32 = 149 << 16;

const STARTED: i32 = 10;
const ARRAV_MET: i32 = 20;
const PLANS_SHOWN: i32 = 30;
const JAR_GIVEN: i32 = 40;
const PLAN_MADE: i32 = 50;
const HEART_TAKEN: i32 = 230;
const COMPLETE: i32 = 240;

const MINING: usize = 13;
const THIEVING: usize = 10;
const RANGED: usize = 3;
const AGILITY: usize = 8;
const STRENGTH: usize = 2;
const SUMMONING: usize = 24;
const SLAYER: usize = 20;

/// Cache 786's map: the fort's tapestry (l44_60), the vault's chest, a table and the pedestal.
const TAPESTRY: (u16, u16) = (2836, 3849);
const CELLAR_BOOKCASE: (u16, u16) = (2808, 10261);
const CHEST: (u16, u16) = (3289, 10005);
const TABLE: (u16, u16) = (3290, 10007);
const PEDESTAL: (u16, u16) = (3303, 10022);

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

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "mah3_base1", stage);
    set_var(engine, &client, "mah1_perm1", 250);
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
fn npcs(engine: &Engine, name: &str) -> Vec<(u16, u16, u16, u8)> {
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
            engine.cycle();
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
        engine.cycle();
    }
    client.packets();
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "expected {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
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
        engine.cycle();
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

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

/// What the chat is told over `ticks` (an op that opens no box).
fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..ticks {
        engine.cycle();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, text)| text));
        t.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    t
}

/// `OPLOC1` on a loc, and what the chat is told over `ticks`.
fn search(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
    ticks: usize,
) -> Conversation {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    p.p2_alt1(z as i32)
        .p2_alt1(loc.int())
        .p1(0)
        .p2_alt2(x as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    watch(engine, client, ticks)
}

/// Uses the backpack's `obj` on a loc (`OPLOCT`: `p2_alt2(obj) p2_alt2(slot) p2(z)
/// p4_alt2(component) p2_alt2(x) p1_alt1(ctrl) p2_alt1(loc)`), and what the chat is told over
/// `ticks`.
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, z): (u16, u16),
    ticks: usize,
) -> Conversation {
    let slot = slot_of(engine, client, obj);
    let (obj, loc) = (id(engine, "obj", obj), id(engine, "loc", loc));
    let mut p = ClientPacket::new();
    p.p2_alt2(obj.int())
        .p2_alt2(slot)
        .p2(z as i32)
        .p4_alt2(BACKPACK)
        .p2_alt2(x as i32)
        .p1_alt1(0)
        .p2_alt1(loc.int());
    client.send(ClientProt::OpLocT, &p.finish());
    watch(engine, client, ticks)
}

/// Level 99 in every skill (its xp, in tenths): no level-up box follows a reward.
fn seasoned(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
}

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "mah3_base1")
}

/// The walkable tiles within two of a tile on `level`, nearest first.
fn about((x, z): (u16, u16), level: u8) -> Vec<(u16, u16)> {
    let mut tiles: Vec<(i16, i16)> = (-2i16..=2)
        .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(ax, az)| walkable(ax, level, az))
        .collect()
}

/// The backpack's `obj` on a loc from each tile about it in turn, until it is reached.
fn use_from(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    tile: (u16, u16),
    level: u8,
) -> Conversation {
    for at in about(tile, level) {
        tele(engine, client, at, level);
        use_on(engine, client, obj, loc, tile, 0);
        let t = shown(engine, client, &[]);
        if !t.messages.iter().any(|m| m == "I can't reach that!") {
            return t;
        }
    }
    panic!("{loc} at {tile:?} on level {level} was never reached with {obj}");
}

/// With Death Plateau and Troll Stronghold done and 31 Herblore, Sanfew asks for goutweed.

/// An op on a loc from each walkable tile about it in turn, until it is reached.
fn op_from(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    tile: (u16, u16),
    level: u8,
    choices: &[&str],
) -> Conversation {
    for at in about(tile, level) {
        tele(engine, client, at, level);
        let t = op_loc(engine, client, op, loc, tile, choices);
        if !t.messages.iter().any(|m| m == "I can't reach that!") {
            return t;
        }
    }
    panic!("{loc} at {tile:?} on level {level} was never reached");
}

fn clear_backpack(engine: &mut Engine, client: &HarnessClient) {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().clear();
}

/// Ali the Wise's start: the quest is accepted and the tunnel questions are left.
#[test]
fn ali_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_start", 0);
        seasoned(engine, &client);
        let t = talk_near(
            engine,
            &mut client,
            "mah3_ali_the_wise_multi",
            &["Yes, that sounds interesting.", "Well, I must be going."],
        );
        says(&t, &["Excellent. Now, one of my other contacts has been doing some exploring"]);
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Arrav fights the player's help away: he points to the tapestry and the quest moves on.
#[test]
fn arrav_points_to_the_tapestry() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_arrav", STARTED);
        seasoned(engine, &client);
        let t = talk_near(engine, &mut client, "arrav_8169", &[]);
        says(
            &t,
            &[
                "I really don't wish to attack you, but my master compels me to.",
                "flame tapestry",
            ],
        );
        assert_eq!(stage(engine, &client), ARRAV_MET);
        no_errors(engine);
    });
}

/// The tapestry hides the base key and the plans.
#[test]
fn the_tapestry_hides_the_plans_and_key() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_tapestry", ARRAV_MET);
        seasoned(engine, &client);
        clear_backpack(engine, &client);
        let t = op_from(engine, &mut client, 1, "mah3_fort_tapestry1", TAPESTRY, 0, &[]);
        says(&t, &["You find a key and some plans attached to the back of the tapestry."]);
        assert_eq!(held(engine, &client, "mah3_base_plans"), 1);
        assert_eq!(held(engine, &client, "mah3_base_key"), 1);
        no_errors(engine);
    });
}

/// The cellar's bookcase gives the first notes, once.
#[test]
fn the_bookcase_gives_the_notes_once() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_notes", ARRAV_MET);
        seasoned(engine, &client);
        clear_backpack(engine, &client);
        op_from(engine, &mut client, 1, "mah3_cellar_bookcase1", CELLAR_BOOKCASE, 0, &[]);
        assert_eq!(held(engine, &client, "mah3_ritual_notes"), 1);
        op_from(engine, &mut client, 1, "mah3_cellar_bookcase1", CELLAR_BOOKCASE, 0, &[]);
        assert_eq!(held(engine, &client, "mah3_ritual_notes"), 1);
        no_errors(engine);
    });
}

/// Ali reads the plans and sends the player to the mummy.
#[test]
fn ali_reads_the_plans() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_plans", ARRAV_MET);
        seasoned(engine, &client);
        clear_backpack(engine, &client);
        give(engine, &client, 0, "mah3_base_plans");
        let t = talk_near(engine, &mut client, "mah3_ali_the_wise_multi", &[]);
        says(
            &t,
            &["Hmm... there seems to be something on here marked as the heart of Arrav."],
        );
        assert_eq!(stage(engine, &client), PLANS_SHOWN);
        no_errors(engine);
    });
}

/// Ali takes the prepared jar's news and lays out the plan.
#[test]
fn ali_devises_the_plan() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_plan", JAR_GIVEN);
        seasoned(engine, &client);
        clear_backpack(engine, &client);
        give(engine, &client, 0, "mah3_canopic_jar_complete");
        let t = talk_near(engine, &mut client, "mah3_ali_the_wise_multi", &[]);
        says(&t, &["Well, that's one step dealt with."]);
        assert_eq!(stage(engine, &client), PLAN_MADE);
        no_errors(engine);
    });
}

/// Hartwin takes the player to Zemouregal's base.
#[test]
fn hartwin_takes_the_player_to_the_base() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_hartwin", PLAN_MADE);
        seasoned(engine, &client);
        let t = talk_near(engine, &mut client, "zemo_hartwin_pq_visible", &["Yes."]);
        says(&t, &["Yes, I can take you there, but I'm very busy"]);
        settle(engine, &mut client, 6);
        assert!(coord(engine, &client).1 >= 9984, "in the base");
        no_errors(engine);
    });
}

/// The vault's chest and tables give the code key, the strips and the second notes.
#[test]
fn the_vault_chest_and_tables() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_vault", PLAN_MADE);
        seasoned(engine, &client);
        clear_backpack(engine, &client);
        op_from(engine, &mut client, 2, "mah3_base_chest_closed", CHEST, 1, &[]);
        let t = op_from(engine, &mut client, 1, "mah3_base_chest_open", CHEST, 1, &[]);
        says(&t, &["You find a piece of card with four letters on it."]);
        assert_eq!(held(engine, &client, "mah3_code_key"), 1);
        let t = op_from(engine, &mut client, 1, "mah3_base_table_charts1", TABLE, 1, &[]);
        says(&t, &["You find some strange pieces of paper with holes in."]);
        assert_eq!(held(engine, &client, "mah3_decoder_strips"), 1);
        no_errors(engine);
    });
}

/// The heart goes into the jar, and the pedestal is empty after.
#[test]
fn the_heart_goes_into_the_jar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_heart", PLAN_MADE);
        seasoned(engine, &client);
        clear_backpack(engine, &client);
        give(engine, &client, 0, "mah3_canopic_jar_complete");
        let t = op_from(engine, &mut client, 1, "mah3_base_pedestal_heart", PEDESTAL, 1, &[]);
        says(&t, &["Now to take this back to Ali the Wise, so we can think of a way to help Arrav."]);
        assert_eq!(stage(engine, &client), HEART_TAKEN);
        assert_eq!(held(engine, &client, "mah3_canopic_jar_liquid_heart"), 1);
        assert_eq!(held(engine, &client, "mah3_canopic_jar_complete"), 0);
        no_errors(engine);
    });
}

/// Ali takes the heart: the quest is complete with the 2011 wiki's rewards.
#[test]
fn ali_takes_the_heart_and_rewards() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "coa_done", HEART_TAKEN);
        seasoned(engine, &client);
        clear_backpack(engine, &client);
        give(engine, &client, 0, "mah3_canopic_jar_liquid_heart");
        let before: Vec<i32> = [MINING, THIEVING, RANGED, AGILITY, STRENGTH, SUMMONING, SLAYER]
            .iter()
            .map(|&s| xp(engine, &client, s))
            .collect();
        let t = talk_near(engine, &mut client, "mah3_ali_the_wise_multi", &[]);
        says(&t, &["I've done it, Ali, I've got the heart!"]);
        settle(engine, &mut client, 8);
        assert_eq!(stage(engine, &client), COMPLETE);
        let gained = [300_000, 140_000, 90_000, 90_000, 90_000, 40_000, 25_000];
        for (i, &s) in [MINING, THIEVING, RANGED, AGILITY, STRENGTH, SUMMONING, SLAYER]
            .iter()
            .enumerate()
        {
            assert_eq!(xp(engine, &client, s) - before[i], gained[i], "skill {s}");
        }
        assert_eq!(held(engine, &client, "mah3_canopic_jar_liquid_heart"), 0);
        no_errors(engine);
    });
}

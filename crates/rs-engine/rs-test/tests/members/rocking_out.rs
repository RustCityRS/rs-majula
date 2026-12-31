//! Rocking Out, part 1 (`quests/quest_rocking_out`): the wiring, Bill Teach's start, and the arrest
//! at the Rimmington Customs Office into the cell on Rock Island Prison. Sources: rs-majula-spec
//! 647/quests/rocking_out.toml, cache 786 (varbits, locs, npcs), and the current wiki's dialogue.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The life points' varp (bit 0 is another's).
const LIFE: u16 = 1240;
const SMITHING: usize = 13;

/// `rocko_quest`: bits 0-10 of varp `rocko_var_1` (cache 786, varbit 4797).
const STARTED: i32 = 10;
const UNDER_ARREST: i32 = 12;
const IN_CELL: i32 = 20;
/// The Great Brain Robbery's `brain_quest_var` when complete.
const BRAIN_COMPLETE: i32 = 130;

const SERGEANT: (u16, u16) = (2964, 3195);
const LOCKER: (u16, u16) = (2965, 3198);
const CELL: (u16, u16) = (3033, 2987);

/// Cache 786's varbits of the cell: (name, base varp, start bit, end bit).
const VARBITS: [(&str, &str, u32, u32); 22] = [
    ("rocko_tapped_pipe", "rocko_var_1", 25, 25),
    ("rocko_used_shirt", "rocko_var_1", 27, 27),
    ("rocko_perch_rock", "rocko_harry_hand_varp", 19, 22),
    ("rocko_ralph_position", "rocko_harry_hand_varp", 15, 16),
    ("rocko_had_bottle", "rocko_harry_hand_varp", 17, 17),
    ("rocko_brain_quest", "rocko_var_2", 0, 4),
    ("rocko_brain_bar_drunk", "rocko_var_2", 5, 9),
    ("rocko_brain_bar_beard", "rocko_var_2", 10, 10),
    ("rocko_brain_bar_moustache", "rocko_var_2", 11, 11),
    ("rocko_brain_bar_monocle", "rocko_var_2", 12, 12),
    ("rocko_brain_bar_curly", "rocko_var_2", 13, 13),
    ("rocko_brain_bar_straight", "rocko_var_2", 14, 14),
    ("rocko_brain_bar_paid", "rocko_var_2", 30, 30),
    ("rocko_brain_taken_items", "rocko_var_2", 31, 31),
    ("rocko_teach_quest", "rocko_var_2", 17, 19),
    ("rocko_teach_key_karamthulhu", "rocko_var_2", 21, 21),
    ("rocko_teach_rubble", "rocko_var_2", 22, 24),
    ("rocko_harry_quest", "rocko_var_2", 28, 29),
    ("rocko_harry_seen_mark", "rocko_harry_hand_varp", 18, 18),
    ("rocko_frank_quest", "rocko_var_2", 25, 27),
    ("rocko_izzy_quest", "rocko_var_2", 15, 16),
    ("rocko_izzy_matress", "rocko_var_2", 20, 20),
];

fn raw_var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    if let Some((_, base, lo, hi)) = VARBITS.iter().find(|b| b.0 == name) {
        let mask = ((1u64 << (hi - lo + 1)) - 1) as u32;
        return ((raw_var(engine, client, base) as u32 >> lo) & mask) as i32;
    }
    raw_var(engine, client, name)
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let (base, value) = match VARBITS.iter().find(|b| b.0 == name) {
        Some((_, base, lo, hi)) => {
            let mask = (((1u64 << (hi - lo + 1)) - 1) as u32) << lo;
            let old = raw_var(engine, client, base) as u32;
            (
                *base,
                ((old & !mask) | (((value as u32) << lo) & mask)) as i32,
            )
        }
        None => (name, value),
    };
    let v = id(engine, "varp", base);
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

fn tele(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    assert!(
        walkable(x, level, z),
        "({x}, {z}) on level {level} is walkable"
    );
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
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
        // A choice box's texts are left in the queue for `converse`, which reads the options.
        let choice = engine.harness_player(client.pid).is_some_and(|p| {
            [228u16, 230, 232, 234]
                .iter()
                .any(|i| p.is_interface_open(*i))
        });
        if choice {
            first.push(String::new());
            break;
        }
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

/// `OPLOC1` on a loc from each walkable tile about it in turn, until it is reached; then the
/// boxes that follow.
fn reach(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let mut tiles: Vec<(i16, i16)> = (-2i16..=2)
        .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    for (dx, dz) in tiles {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if !walkable(at.0, 0, at.1) {
            continue;
        }
        tele(engine, client, at, 0);
        let t = op_loc(engine, client, 1, loc, (x, z), choices);
        if !t.messages.iter().any(|m| m == "I can't reach that!") {
            return t;
        }
    }
    panic!("{loc} at ({x}, {z}) was never reached");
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
    // As a login sets it: zombie pirates and customs officers leave a level 138 alone.
    player.combat_level = player.get_combat_level();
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
    for attempt in 0..40usize {
        let (nid, x, z, level) = npcs(engine, npc)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=4)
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
            // A talk that opens on a choice box: its texts are left for `converse`.
            let choice = engine.harness_player(client.pid).is_some_and(|p| {
                [228u16, 230, 232, 234]
                    .iter()
                    .any(|i| p.is_interface_open(*i))
            });
            if choice {
                first.push(String::new());
                break;
            }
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

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "rocko_var_1") & 0x7FF
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = var(engine, client, "rocko_var_1");
    set_var(engine, client, "rocko_var_1", (v & !0x7FF) | stage);
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    seasoned(engine, &client);
    set_var(engine, &client, "brain_quest_var", BRAIN_COMPLETE);
    set_stage(engine, &client, stage);
    client
}

fn set_level(engine: &mut Engine, client: &HarnessClient, skill: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[skill] = level;
    player.stats.base_levels[skill] = level;
}

fn inv_named<'a>(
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
        .or_insert_with(|| rs_inv::Inventory::with_stack_mode(516, rs_inv::StackMode::Always))
}

fn clear(engine: &mut Engine, client: &HarnessClient, name: &str) {
    inv_named(engine, client, name).clear();
}

fn wear(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    inv_named(engine, client, "worn").set(slot, o, 1);
}

fn wears(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) -> bool {
    let o = id(engine, "obj", name);
    inv_named(engine, client, "worn").has_at(slot, o)
}

/// The three pieces of pirate clothing the Sergeant looks for.
fn dress_as_pirate(engine: &mut Engine, client: &HarnessClient) {
    clear(engine, client, "worn");
    wear(engine, client, 0, "pirate_bandana_blue");
    wear(engine, client, 4, "pirate_torso_blue");
    wear(engine, client, 7, "pirate_legs_blue");
}

fn bank_total(engine: &mut Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    inv_named(engine, client, "bank").total(o)
}

fn sergeant(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    reach(
        engine,
        client,
        "rocko_customs_officer_snooze",
        SERGEANT,
        choices,
    )
}

const PIRATE_PATH: &[&str] = &[
    "I'm a mighty pirate.",
    "That's one of your ships!",
    "Yes, that's right, I served on her.",
];

/// Bill Teach starts the quest for a player with the requirements: The Great Brain Robbery done and
/// Agility 60, Thieving 63, Crafting 66 and Smithing 69 (spec; the wiki's, boosts not allowed).
#[test]
fn bill_teach_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_start", 0);
        let t = talk_near(engine, &mut client, "bill_teach", &[]);
        says(
            &t,
            &[
                "Bill, I have to ask you something about Rabid Jack.",
                "The man that killed him",
                "Young Ralph",
                "go te the Office in Rimmington",
            ],
        );
        assert_eq!(stage(engine, &client), STARTED);
        // Asking again hints at where to go.
        let t = talk_near(engine, &mut client, "bill_teach", &[]);
        says(&t, &["So, can you at least hint at what is going on?"]);
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Without the requirements the quest does not start: no talk, and no message (none is sourced).
#[test]
fn bill_teach_refuses_without_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_refuse_stat", 0);
        set_level(engine, &client, SMITHING, 68);
        try_bill_teach(engine, &mut client);
        assert_eq!(stage(engine, &client), 0);
        let mut client = login(engine, "ro_refuse_brain", 0);
        set_var(engine, &client, "brain_quest_var", BRAIN_COMPLETE - 10);
        try_bill_teach(engine, &mut client);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

/// Talks to Bill Teach from the tile beside him, expecting nothing back.
fn try_bill_teach(engine: &mut Engine, client: &mut HarnessClient) {
    let (nid, x, z, level) = npcs(engine, "bill_teach")
        .into_iter()
        .next()
        .expect("bill_teach is spawned");
    engine.harness_telejump(client.pid, x + 1, level, z);
    settle(engine, client, 2);
    talk_to(client, nid);
    settle(engine, client, 10);
}

/// The notice board names the ships, and the locker refuses anyone not under arrest.
#[test]
fn notice_board_and_locker_before_the_arrest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_board", STARTED);
        let t = reach(
            engine,
            &mut client,
            "rocko_rimmington_notice_board",
            (2961, 3199),
            &[],
        );
        let said = t.said("The Reaver") || t.messages.iter().any(|m| m.contains("The Reaver"));
        assert!(said, "{:?} {:?}", t.texts, t.messages);
        let t = reach(
            engine,
            &mut client,
            "rocko_customs_office_locker",
            LOCKER,
            &[],
        );
        says(
            &t,
            &["Hey! Nobody stores anything in there unless they are under arrest."],
        );
        assert_eq!(stage(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Fewer than three pieces of pirate clothing and the Sergeant will not arrest.
#[test]
fn sergeant_wants_three_pieces_of_pirate_clothing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_few", STARTED);
        clear(engine, &client, "worn");
        wear(engine, &client, 0, "pirate_bandana_blue");
        wear(engine, &client, 4, "pirate_torso_blue");
        let t = sergeant(engine, &mut client, &["I'm a mighty pirate."]);
        says(
            &t,
            &[
                "Zzzzzzzzzzzzzzzzzzz.",
                "This had better be important.",
                "Pull the other one-it's got bells on. You don't even look like a pirate.",
            ],
        );
        assert!(stage(engine, &client) < UNDER_ARREST);
        no_errors(engine);
    });
}

/// A wrong answer to the trick question is not an arrest.
#[test]
fn sergeant_sees_through_a_wrong_answer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_wrong", STARTED);
        dress_as_pirate(engine, &client);
        let t = sergeant(
            engine,
            &mut client,
            &["I'm a mighty pirate.", "Heard about it? I was there!"],
        );
        says(
            &t,
            &["Close, but not quite! Nice disguise, but you can't talk the talk."],
        );
        assert!(stage(engine, &client) < UNDER_ARREST);
        no_errors(engine);
    });
}

/// The right answers arrest the player: everything must go in the locker (the bank), and then
/// Heavy-Handed Harry puts the player in the cell in the prison uniform.
#[test]
fn arrest_stores_everything_and_puts_the_player_in_the_cell() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_arrest", STARTED);
        dress_as_pirate(engine, &client);
        give(engine, &client, 0, "logs");
        let t = sergeant(engine, &mut client, PIRATE_PATH);
        says(
            &t,
            &[
                "You ARE a pirate!",
                "I'm arresting you under Article 4 of Maritime Law! It's prison for you.",
                "Great blistering barracudas! I've been caught.",
                "put all of your belongings into that locker as evidence",
            ],
        );
        assert_eq!(stage(engine, &client), UNDER_ARREST);

        // Items left: the Sergeant sends the player back to the locker.
        let t = sergeant(engine, &mut client, &[]);
        says(&t, &["I said store ALL of it, prisoner."]);
        assert_eq!(stage(engine, &client), UNDER_ARREST);

        // The locker is the bank's: everything carried goes in.
        clear(engine, &client, "inv");
        clear(engine, &client, "worn");
        let log = id(engine, "obj", "logs");
        inv_named(engine, &client, "bank").set(0, log, 1);
        let t = sergeant(engine, &mut client, &[]);
        says(
            &t,
            &[
                "That's the last of it.",
                "Heavy-Handed Harry has had a go at you",
                "Your pirating days are over, scum!",
                "Nobody escapes from the Rock.",
            ],
        );
        assert_eq!(stage(engine, &client), IN_CELL);
        assert_eq!(coord(engine, &client), CELL);
        assert!(wears(engine, &client, 4, "rocko_prison_top"));
        assert!(wears(engine, &client, 7, "rocko_prison_legs"));
        assert_eq!(held(engine, &client, "logs"), 0);
        assert_eq!(bank_total(engine, &client, "logs"), 1);
        no_errors(engine);
    });
}

// ---- Part 2: the cell, Harry and Young Ralph ----

const WINDOW: (u16, u16) = (3034, 2987);
const DOOR: (u16, u16) = (3033, 2986);
const HEAP: (u16, u16) = (3032, 2988);
const SHARP_ROCK: (u16, u16) = (3033, 2989);
const PERCH_ROCK: (u16, u16) = (3036, 2989);
const PIER: (u16, u16) = (3051, 2979);
/// Musa Point's shore, Karamja: where the dive lands.
const KARAMJA: (u16, u16) = (2952, 3147);

/// The cell at stage `stage`, the player standing in it, the prison clothes on.
fn in_cell(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let mut client = login(engine, name, stage);
    clear(engine, &client, "inv");
    clear(engine, &client, "worn");
    wear(engine, &client, 4, "rocko_prison_top");
    wear(engine, &client, 7, "rocko_prison_legs");
    tele(engine, &mut client, CELL, 0);
    client
}

/// Op 1 or 2 on a loc, or the backpack item in `used` (its slot and name) used on it, from each
/// walkable tile about it in turn until it is reached; then the boxes that follow.
/// The loc the map places: the client sends this id, and the engine shows the child by varbit.
fn placed(loc: &str) -> &str {
    if loc.starts_with("pipes_") {
        "rocko_multi_tapping_pipe"
    } else if loc.starts_with("perch_rock_") {
        "rocko_multi_perch_rock"
    } else if loc == "bed_31452" {
        "rocko_izzy_multi_matress_top"
    } else {
        loc
    }
}

fn reach_with(
    engine: &mut Engine,
    client: &mut HarnessClient,
    used: Option<(u16, &str)>,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let mut tiles: Vec<(i16, i16)> = (-3i16..=3)
        .flat_map(|dx| (-3i16..=3).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    for (dx, dz) in tiles {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if !walkable(at.0, 0, at.1) {
            continue;
        }
        tele(engine, client, at, 0);
        let t = match used {
            Some((slot, obj)) => {
                let (l, o) = (id(engine, "loc", placed(loc)), id(engine, "obj", obj));
                client.op_loc_t(x, z, l, BACKPACK, slot, o);
                shown(engine, client, choices)
            }
            None => op_loc(engine, client, op, placed(loc), (x, z), choices),
        };
        if !t.messages.iter().any(|m| m == "I can't reach that!") {
            return t;
        }
    }
    panic!("{loc} at ({x}, {z}) was never reached");
}

/// The backpack item in `a` used on the one in `b`, then the boxes that follow.
fn use_items(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (sa, a): (u16, &str),
    (sb, b): (u16, &str),
    choices: &[&str],
) -> Conversation {
    let (oa, ob) = (id(engine, "obj", a), id(engine, "obj", b));
    client.if_button_t(BACKPACK, sa, oa, BACKPACK, sb, ob);
    shown(engine, client, choices)
}

/// Op 1 on the backpack item in `slot` (Play).
fn op_held(engine: &mut Engine, client: &mut HarnessClient, slot: u16, name: &str) -> Conversation {
    let o = id(engine, "obj", name);
    client.if_button(1, BACKPACK, slot, o);
    shown(engine, client, &[])
}

fn chat(t: &Conversation, line: &str) {
    assert!(
        t.said(line) || t.messages.iter().any(|m| m.contains(line)),
        "{line:?} missing: {:?} (chat {:?})",
        t.texts,
        t.messages
    );
}

#[test]
fn shouting_through_the_window_and_the_cup_on_the_door() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = in_cell(engine, "ro_cup", IN_CELL);
        let t = reach_with(
            engine,
            &mut client,
            None,
            1,
            "rocko_prison_wall_custom",
            WINDOW,
            &[],
        );
        says(
            &t,
            &[
                "Hey, you!",
                "Can't you hear me?",
                "are you Young Ralph? I need to talk to you.",
                "He's as deaf as a post.",
                "How am I supposed to make him turn around?",
            ],
        );
        assert_eq!(stage(engine, &client), IN_CELL + 3);
        let t = reach_with(
            engine,
            &mut client,
            None,
            1,
            "rocko_prison_wall_custom",
            WINDOW,
            &[],
        );
        says(
            &t,
            &["I still need to find a way to attract his attention."],
        );

        give(engine, &client, 0, "rocko_tin_cup");
        let t = reach_with(
            engine,
            &mut client,
            Some((0, "rocko_tin_cup")),
            1,
            "rocko_prison_wall_custom",
            WINDOW,
            &[],
        );
        chat(
            &t,
            "The tin cup makes some noise, but not enough to make Ralph turn around.",
        );

        let t = reach_with(
            engine,
            &mut client,
            Some((0, "rocko_tin_cup")),
            1,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        says(
            &t,
            &[
                "Hey, guard! I'm hungry.",
                "Shut your whiny yap-hole, prisoner! You're disturbing my lunch.",
                "Harry seems irritated, but you did not get your stew. Maybe you should try again.",
            ],
        );
        let t = reach_with(
            engine,
            &mut client,
            Some((0, "rocko_tin_cup")),
            1,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        says(
            &t,
            &[
                "Give me some of that stew.",
                "You'll get fed when I say you get fed and not before!",
                "Harry seems a lot angrier",
            ],
        );
        assert_eq!(var(engine, &client, "rocko_used_shirt"), 0);
        let t = reach_with(
            engine,
            &mut client,
            Some((0, "rocko_tin_cup")),
            1,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        says(
            &t,
            &[
                "I demand stew!",
                "You want stew? Here, have some.",
                "The fish stew soaks into the cheap fabric of your prison top, making it reek of seafood.",
                "Gah! That's hot!",
                "Eat up, loudmouth. That's all you're going to get.",
            ],
        );
        assert_eq!(var(engine, &client, "rocko_used_shirt"), 1);
        assert!(wears(engine, &client, 4, "rocko_fishy_top"));
        assert!(!wears(engine, &client, 4, "rocko_prison_top"));
        assert_eq!(held(engine, &client, "rocko_tin_cup"), 1);
        assert_eq!(stage(engine, &client), IN_CELL + 3);

        // Waving anything else at the bars.
        give(engine, &client, 1, "logs");
        let t = reach_with(
            engine,
            &mut client,
            Some((1, "logs")),
            1,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        chat(
            &t,
            "You waive the item back and forth against the bars. Nothing interesting happens.",
        );
        no_errors(engine);
    });
}

#[test]
fn the_door_gives_writing_things_and_the_pipe_gives_a_pipe() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = in_cell(engine, "ro_door", IN_CELL);
        tele(engine, &mut client, CELL, 0);
        let t = op_loc(
            engine,
            &mut client,
            2,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        says(
            &t,
            &[
                "I can't get this open.",
                "Oh dear, the hinges must be stuck. We'll get someone to look at that.",
                "No! Now stop rattling those bars or I'll come in there and rattle you!",
            ],
        );
        tele(engine, &mut client, CELL, 0);
        let t = op_loc(
            engine,
            &mut client,
            1,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        says(
            &t,
            &[
                "I want to write out a confession.",
                "Hah! Broken already?",
                "write fast",
                "escape-proof",
            ],
        );
        assert_eq!(held(engine, &client, "rocko_quill"), 1);
        assert_eq!(held(engine, &client, "rocko_paper"), 1);
        assert_eq!(held(engine, &client, "rocko_ink_bottle"), 1);
        assert_eq!(var(engine, &client, "rocko_had_bottle"), 1);
        tele(engine, &mut client, CELL, 0);
        let t = op_loc(
            engine,
            &mut client,
            1,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        says(
            &t,
            &[
                "You'll not get anything from me!",
                "We're already getting a lot of unwanted noise.",
            ],
        );
        // The paper used up: more is asked for.
        clear(engine, &client, "inv");
        tele(engine, &mut client, CELL, 0);
        let t = op_loc(
            engine,
            &mut client,
            1,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        says(
            &t,
            &[
                "Guard! I need more paper.",
                "You've used that lot up confessing already? Wow! Here, keep going.",
            ],
        );
        assert_eq!(held(engine, &client, "rocko_paper"), 1);

        let t = reach_with(engine, &mut client, None, 2, "pipes_31456", WINDOW, &[]);
        says(
            &t,
            &[
                "I think there is a prisoner in a lower cell trying to communicate with me.",
                "You carefully tap out what you think is a message to the prisoner below.",
            ],
        );
        chat(
            &t,
            "With one last flurry of blows the pipe vibrates clean off.",
        );
        assert_eq!(held(engine, &client, "rocko_pipe"), 1);
        assert_eq!(var(engine, &client, "rocko_tapped_pipe"), 1);
        let t = reach_with(engine, &mut client, None, 1, "pipes_31457", WINDOW, &[]);
        chat(&t, "What remains of the pipe will not shake loose.");
        no_errors(engine);
    });
}

#[test]
fn quill_and_paper_write_a_note_or_a_confession() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = in_cell(engine, "ro_write", IN_CELL);
        give(engine, &client, 0, "rocko_quill");
        give(engine, &client, 1, "rocko_ink_bottle");
        give(engine, &client, 2, "rocko_paper");
        use_items(
            engine,
            &mut client,
            (1, "rocko_ink_bottle"),
            (0, "rocko_quill"),
            &[],
        );
        assert_eq!(held(engine, &client, "rocko_quill_inky"), 1);
        let t = use_items(
            engine,
            &mut client,
            (0, "rocko_quill_inky"),
            (2, "rocko_paper"),
            &["Write a note to Ralph."],
        );
        says(
            &t,
            &[
                "No, I'll not confess! I'll die first.",
                "That's what they all say.",
                "I suppose I should write something.",
                "You scribble a little note onto the paper.",
            ],
        );
        assert_eq!(held(engine, &client, "rocko_note"), 1);
        assert_eq!(held(engine, &client, "rocko_paper"), 0);
        let t = use_items(
            engine,
            &mut client,
            (0, "rocko_quill_inky"),
            (2, "rocko_note"),
            &[],
        );
        says(
            &t,
            &["I don't think there is anything else I can add to this."],
        );

        give(engine, &client, 2, "rocko_paper");
        let t = use_items(
            engine,
            &mut client,
            (0, "rocko_quill_inky"),
            (2, "rocko_paper"),
            &["Write a serious confession."],
        );
        says(&t, &["You scribble a confession note onto the paper."]);
        assert_eq!(held(engine, &client, "rocko_confession"), 1);

        let t = reach_with(
            engine,
            &mut client,
            Some((2, "rocko_confession")),
            1,
            "rocko_prison_door_custom",
            DOOR,
            &[],
        );
        says(
            &t,
            &[
                "Here is my confession.",
                "Toss it through the bars and I'll take a look, prisoner.",
                "You toss the confession to Harry, who starts reading.",
                "You sick little monkey! I should have you flogged!",
                "That's what she said!",
                "I should dump you in solitary for what you did, filth",
                "Harry screws up the confession and drops it in a slop bucket.",
            ],
        );
        assert_eq!(held(engine, &client, "rocko_confession"), 0);

        give(engine, &client, 2, "rocko_paper");
        use_items(
            engine,
            &mut client,
            (0, "rocko_quill_inky"),
            (2, "rocko_paper"),
            &["Write nothing."],
        );
        assert_eq!(held(engine, &client, "rocko_paper"), 1);
        no_errors(engine);
    });
}

#[test]
fn the_chain_builds_the_vacuum_pump_and_catches_a_gull() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = in_cell(engine, "ro_pump", IN_CELL + 3);
        let t = reach_with(
            engine,
            &mut client,
            None,
            1,
            "rocko_prison_spoil_heap01",
            HEAP,
            &[],
        );
        chat(&t, "You find an old accordion.");
        chat(&t, "I wonder what I can do with this.");
        assert_eq!(held(engine, &client, "rocko_accordian"), 1);
        let t = reach_with(
            engine,
            &mut client,
            None,
            1,
            "rocko_prison_spoil_heap01",
            HEAP,
            &[],
        );
        chat(
            &t,
            "I think I've got everything I need from that heap for now.",
        );
        assert_eq!(held(engine, &client, "rocko_accordian"), 1);

        let slot = |engine: &mut Engine, client: &HarnessClient, name: &str| -> u16 {
            let o = id(engine, "obj", name);
            (0..28u16)
                .find(|&s| inv_named(engine, client, "inv").has_at(s, o))
                .unwrap_or_else(|| panic!("{name} not carried"))
        };
        let a = slot(engine, &client, "rocko_accordian");
        let t = op_held(engine, &mut client, a, "rocko_accordian");
        says(
            &t,
            &["The accordion makes a sad clunking noise. No wonder it was thrown away."],
        );

        give(engine, &client, 10, "rocko_ink_bottle");
        give(engine, &client, 11, "rocko_paper");
        let t = use_items(
            engine,
            &mut client,
            (10, "rocko_ink_bottle"),
            (11, "rocko_paper"),
            &[],
        );
        says(
            &t,
            &[
                "The cheap ink soaks into the paper, leaving you with a damp, inky, sticky wad.",
                "I wonder if there is anything I can use this bottle for.",
            ],
        );
        assert_eq!(held(engine, &client, "rocko_inky_paper"), 1);
        assert_eq!(held(engine, &client, "rocko_empty_bottle"), 1);

        let b = slot(engine, &client, "rocko_empty_bottle");
        let t = reach_with(
            engine,
            &mut client,
            Some((b, "rocko_empty_bottle")),
            1,
            "rocko_prison_sharp_rock01",
            SHARP_ROCK,
            &[],
        );
        says(
            &t,
            &[
                "The glass of this bottle is pretty think around the bottom",
                "You smash the bottom of the bottle on the sharp rock.",
                "I could fight my way to freedom with this broken bottle",
            ],
        );
        assert_eq!(held(engine, &client, "rocko_broken_bottle"), 1);

        let (a, br) = (
            slot(engine, &client, "rocko_accordian"),
            slot(engine, &client, "rocko_broken_bottle"),
        );
        let t = use_items(
            engine,
            &mut client,
            (br, "rocko_broken_bottle"),
            (a, "rocko_accordian"),
            &[],
        );
        says(
            &t,
            &[
                "You carefully grind the broken bottle into the side of the accordion, until a neat hole can be seen through to the workings.",
                "While it ruins the instrument, I'm sure I can find a use for it.",
            ],
        );
        let a = slot(engine, &client, "rocko_accordian_holed");
        let t = op_held(engine, &mut client, a, "rocko_accordian_holed");
        says(
            &t,
            &["The accordion was broken BEFORE you drilled a hole in it."],
        );

        give(engine, &client, 12, "rocko_pipe");
        let t = use_items(
            engine,
            &mut client,
            (12, "rocko_pipe"),
            (a, "rocko_accordian_holed"),
            &[],
        );
        says(
            &t,
            &[
                "You insert the pipe into the hole in the accordion. It is just too thin to sit flush with the edges.",
                "it doesn't seem to quite fit properly.",
            ],
        );
        let a = slot(engine, &client, "rocko_accordian_piped");
        let p = slot(engine, &client, "rocko_inky_paper");
        let t = use_items(
            engine,
            &mut client,
            (p, "rocko_inky_paper"),
            (a, "rocko_accordian_piped"),
            &[],
        );
        says(
            &t,
            &[
                "The sticky paper wad fills the gap nicely, although you do get ink all over your fingers putting it in place.",
                "I can use it to...um... do something?",
            ],
        );
        let h = slot(engine, &client, "rocko_hoover");
        let t = op_held(engine, &mut client, h, "rocko_hoover");
        says(
            &t,
            &[
                "The accordion makes a whistling noise through the pipe, but it is distinctly tuneless.",
            ],
        );

        // No gull yet.
        let t = reach_with(
            engine,
            &mut client,
            Some((h, "rocko_hoover")),
            1,
            "perch_rock_31557",
            PERCH_ROCK,
            &[],
        );
        chat(&t, "Nothing interesting happens.");
        // The fishy top on the rock brings a gull.
        give(engine, &client, 13, "rocko_fishy_top");
        let t = reach_with(
            engine,
            &mut client,
            Some((13, "rocko_fishy_top")),
            1,
            "perch_rock_31557",
            PERCH_ROCK,
            &[],
        );
        says(
            &t,
            &[
                "A seagull flies down and begins pecking at the fishy shirt.",
                "Seagulls are noisy birds. I wonder if I could use it to disrupt the guard's picnic.",
            ],
        );
        // The gull is there: the cup, the pipe, the note and anything else are refused.
        give(engine, &client, 14, "logs");
        let t = reach_with(
            engine,
            &mut client,
            Some((14, "logs")),
            1,
            "perch_rock_31559",
            PERCH_ROCK,
            &[],
        );
        chat(
            &t,
            "The seagull snaps its beak at you and threatens to fly away.",
        );
        give(engine, &client, 12, "rocko_pipe");
        let t = reach_with(
            engine,
            &mut client,
            Some((12, "rocko_pipe")),
            1,
            "perch_rock_31559",
            PERCH_ROCK,
            &[],
        );
        chat(
            &t,
            "You try to stun the seagull with the pip but it ducks away, cawing and snapping at you.",
        );

        let h = slot(engine, &client, "rocko_hoover");
        let t = reach_with(
            engine,
            &mut client,
            Some((h, "rocko_hoover")),
            1,
            "perch_rock_31559",
            PERCH_ROCK,
            &[],
        );
        says(
            &t,
            &[
                "as unobtrusively as a",
                "Steady...",
                "The seagull eyes you curiously as you point the vacuum pump at it. It turns to fly away.",
                "Gotcha!",
                "With a loud squawk the seagull is sucked into the pipe.",
                "I can use it to attract Young Ralph's attention.",
            ],
        );
        assert_eq!(held(engine, &client, "rocko_hoover_gull"), 1);
        assert_eq!(held(engine, &client, "rocko_hoover"), 0);
        let g = slot(engine, &client, "rocko_hoover_gull");
        let t = op_held(engine, &mut client, g, "rocko_hoover_gull");
        says(
            &t,
            &["If you try to play that, the seagull will be propelled out."],
        );
        no_errors(engine);
    });
}

#[test]
fn the_gull_in_a_tube_turns_ralph_who_whispers_the_five_captains() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = in_cell(engine, "ro_ralph", IN_CELL + 3);
        give(engine, &client, 0, "rocko_hoover_gull");
        let t = reach_with(
            engine,
            &mut client,
            Some((0, "rocko_hoover_gull")),
            1,
            "rocko_prison_wall_custom",
            WINDOW,
            &[],
        );
        says(
            &t,
            &[
                "Aaaaaaaargh!",
                "Young Ralph turns around.",
                "I love it when a plan comes together.",
            ],
        );
        assert_eq!(stage(engine, &client), IN_CELL + 10);
        assert_eq!(var(engine, &client, "rocko_ralph_position"), 1);

        let t = reach_with(
            engine,
            &mut client,
            None,
            1,
            "rocko_prison_wall_custom",
            WINDOW,
            &[
                "(Yes! I've been sent to find you. I have to ask you about... Rabid Jack.)",
                "(You have to help me, Ralph! I have to know who he is, and Bill Teach told me you were the only person that could help.)",
                "(The what?)",
                "(No, all they did was tell me to come see you.)",
                "(And who were they?)",
                "(I'm sorry, but Hector is dead.)",
                "(Yes, he is.)",
                "(I've come such a long way. Will you not give me a hint as to who he is?)",
                "(Right. Well, I'll get these marks and come right back.)",
            ],
        );
        says(
            &t,
            &[
                "Can you hear me?",
                "Mumblemumblemumble!",
                "Ten years firing a cannon will do that to ye!",
                "I read yer flappin' lips.",
                "Stop shouting you two, or you're off to solitary. Both of you.",
                "You turn and mouth your words to Ralph so the guard cannot hear.",
                "Are ye gonna tell me why yer firing seagulls near my head?",
                "You didn't say his name!",
                "Have you the captains' marks?",
                "Cap'n Braindeath, Izzy No-Beard, Bill Teach, Brass Hand Harry and One-Eyed Hector.",
                "Is his boatswain, Frank, still alive?",
                "Best room in the house.",
            ],
        );
        assert_eq!(stage(engine, &client), IN_CELL + 11);

        let t = reach_with(
            engine,
            &mut client,
            None,
            1,
            "rocko_prison_wall_custom",
            WINDOW,
            &["(Not yet.)"],
        );
        says(
            &t,
            &[
                "Have ye the Cap'ns marks?",
                "Aye, then ye'll have te wait te hear my tale.",
            ],
        );
        assert_eq!(stage(engine, &client), IN_CELL + 11);
        no_errors(engine);
    });
}

#[test]
fn diving_from_the_pier_swims_to_karamja_and_loses_the_items() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert!(walkable(KARAMJA.0, 0, KARAMJA.1), "the landing is walkable");
        let mut client = in_cell(engine, "ro_dive", IN_CELL + 4);
        give(engine, &client, 0, "logs");
        set_var(engine, &client, "rocko_used_shirt", 0);
        let t = reach_with(
            engine,
            &mut client,
            None,
            1,
            "pier_31651",
            PIER,
            &["Don't dive"],
        );
        chat(
            &t,
            "If you jump off this pier, you will lose some items and swim to Karamja.",
        );
        assert_eq!(held(engine, &client, "logs"), 1);

        let t = reach_with(engine, &mut client, None, 1, "pier_31651", PIER, &["Dive"]);
        says(
            &t,
            &[
                "You make it back from the prison by swimming through the channel",
                "You lose the items you were holding and wearing on the swim back to shore.",
            ],
        );
        settle(engine, &mut client, 3);
        let (x, z) = coord(engine, &client);
        assert!(
            x.abs_diff(KARAMJA.0) <= 3 && z.abs_diff(KARAMJA.1) <= 3,
            "on Karamja's shore, not ({x}, {z})"
        );
        assert_eq!(held(engine, &client, "logs"), 0);
        assert!(!wears(engine, &client, 4, "rocko_prison_top"));
        // Out before Ralph was told: the arrest starts again.
        assert_eq!(stage(engine, &client), 11);
        no_errors(engine);
    });
}

const DISGUISES: [(&str, &str); 5] = [
    ("rocko_brain_fake_beard", "rocko_brain_bar_beard"),
    ("rocko_brain_fake_mustache", "rocko_brain_bar_moustache"),
    ("rocko_brain_monocle", "rocko_brain_bar_monocle"),
    ("rocko_brain_curly_wig", "rocko_brain_bar_curly"),
    ("rocko_brain_straight_wig", "rocko_brain_bar_straight"),
];

const ASK_RUM: &str = "I'll have a shot of Braindeath's finest 'rum' please!";
const ROUND: &str = "I'll have a drink... and you have one too!";
const DEMAND: &str = "Excuse me, sir. Do you have any Braindeath 'rum' today?";

#[test]
fn braindeath_disguises_the_barman_loop_the_order_and_the_mark() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_brain", 31);
        seasoned(engine, &client);
        let t = talk_near(engine, &mut client, "captain_braindeath", &[]);
        says(
            &t,
            &[
                "Come back fer more 'rum', eh?",
                "This'll need some sneakin' and I got a big bag of disguises ye can use. I'm sure they'll come in handy on a sneaky mission like this.",
            ],
        );
        for (disguise, _) in DISGUISES {
            assert_eq!(held(engine, &client, disguise), 1, "{disguise}");
        }
        assert_eq!(var(engine, &client, "rocko_brain_quest"), 1);
        assert_eq!(var(engine, &client, "rocko_brain_taken_items"), 1);

        // The barman refuses the 'rum' until five ask.
        let coin = id(engine, "obj", "coins");
        inv_named(engine, &client, "inv").set(20, coin, 100);
        let t = talk_near(engine, &mut client, "rustyanchor_bartender", &[ASK_RUM]);
        says(&t, &["Five would do it."]);
        assert_eq!(var(engine, &client, "rocko_brain_quest"), 2);

        // Five rounds, the sixth refused.
        let coins = held(engine, &client, "coins");
        for round in 1..=5 {
            let t = talk_near(engine, &mut client, "rustyanchor_bartender", &[ROUND]);
            assert_eq!(var(engine, &client, "rocko_brain_bar_drunk"), round);
            assert!(!t.texts.is_empty());
        }
        assert_eq!(held(engine, &client, "beer"), 5);
        assert_eq!(held(engine, &client, "coins"), coins - 20);
        let t = talk_near(engine, &mut client, "rustyanchor_bartender", &[ROUND]);
        says(
            &t,
            &["Shure. I must have a cold or something, 'cos I feel very unsteady."],
        );
        assert_eq!(var(engine, &client, "rocko_brain_bar_drunk"), 5);

        // The five disguises.
        for (disguise, bit) in DISGUISES {
            assert_eq!(var(engine, &client, bit), 0);
            wear(engine, &client, 0, disguise);
            let t = talk_near(engine, &mut client, "rustyanchor_bartender", &[DEMAND]);
            says(
                &t,
                &[
                    "What? Braindeath 'rum'? No, we don't. Sorry, I didn't think there was much demand.",
                ],
            );
            assert_eq!(var(engine, &client, bit), 1, "{disguise}");
            clear(engine, &client, "worn");
        }
        assert_eq!(var(engine, &client, "rocko_brain_quest"), 3);

        // Out of disguise: the order.
        let t = talk_near(engine, &mut client, "rustyanchor_bartender", &[]);
        says(&t, &["There is 20 gold in it for you, if you hurry."]);
        assert_eq!(var(engine, &client, "rocko_brain_quest"), 4);
        assert_eq!(held(engine, &client, "rocko_brain_order"), 1);

        let t = talk_near(engine, &mut client, "captain_braindeath", &[]);
        says(&t, &["And here's my mark."]);
        assert_eq!(held(engine, &client, "rocko_brain_order"), 0);
        assert_eq!(held(engine, &client, "rocko_brain_mark"), 1);
        assert_eq!(var(engine, &client, "rocko_brain_quest"), 5);

        let before = held(engine, &client, "coins");
        let t = talk_near(engine, &mut client, "rustyanchor_bartender", &[]);
        says(&t, &["That's great! Here's the gold I promised you."]);
        assert_eq!(held(engine, &client, "coins"), before + 20);
        assert_eq!(var(engine, &client, "rocko_brain_bar_paid"), 1);
        no_errors(engine);
    });
}

/// `OPLOC1` on a loc from each walkable tile about it on `level` in turn, until it is reached.
/// None of these opens a box, and a swim or a climb may unlock a music track, so only the chat is
/// read: `op_loc` would take the track's name for a talk and idle the client out.
fn op_on_level(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
    level: u8,
) {
    let want = id(engine, "loc", loc);
    let mut tiles: Vec<(i16, i16)> = (-2i16..=2)
        .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    for (dx, dz) in tiles {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if !walkable(at.0, level, at.1) {
            continue;
        }
        tele(engine, client, at, level);
        let mut p = ClientPacket::new();
        p.p2_alt1(z as i32)
            .p2_alt1(want.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        let mut reached = true;
        for _ in 0..12 {
            engine.tick();
            reached &= !HarnessClient::game_messages(&client.packets())
                .iter()
                .any(|(_, m)| m == "I can't reach that!");
        }
        if reached {
            return;
        }
    }
    panic!("{loc} at ({x}, {z}) on level {level} was never reached");
}

/// The Karamthulhu says nothing: from each tile about it in turn until the key is held.
fn catch_karamthulhu(engine: &mut Engine, client: &mut HarnessClient) {
    let (nid, x, z, level) = npcs(engine, "rocko_teach_multi_key_karamthulhu")[0];
    for (dx, dz) in [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (2, 0),
        (-2, 0),
        (0, 2),
        (0, -2),
    ] {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if !walkable(at.0, level, at.1) {
            continue;
        }
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 3);
        talk_to(client, nid);
        settle(engine, client, 10);
        if held(engine, client, "rocko_teach_cabin_key") == 1 {
            return;
        }
    }
}

fn level(engine: &Engine, client: &HarnessClient) -> u8 {
    engine.harness_player(client.pid).unwrap().pathing.coord.y()
}

#[test]
fn teachs_task_the_dive_the_wreck_and_the_idol() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_teach", 31);
        clear(engine, &client, "inv");
        clear(engine, &client, "worn");
        let t = talk_near(engine, &mut client, "bill_teach", &[]);
        says(&t, &["'Tis a letter of introduction to Brass Hand Harry."]);
        assert_eq!(var(engine, &client, "rocko_teach_quest"), 1);
        assert_eq!(held(engine, &client, "rocko_harry_introduction"), 1);
        let t = talk_near(engine, &mut client, "bill_teach", &[]);
        says(&t, &["Not too good. I have not spoken to Mufassah yet."]);

        let t = talk_near(
            engine,
            &mut client,
            "rocko_teach_50_ships",
            &["Yes! Where do I sign up?"],
        );
        says(&t, &["Sorry, Captain, I have to go ash my hair."]);
        assert_eq!(var(engine, &client, "rocko_teach_quest"), 2);
        let t = talk_near(engine, &mut client, "rocko_teach_50_ships", &[]);
        says(&t, &["I get the feeling you would."]);

        // No diving gear: the chain keeps the player ashore.
        op_on_level(
            engine,
            &mut client,
            "rocko_dragontooth_diving_point",
            (3818, 3571),
            0,
        );
        assert!(coord(engine, &client).1 < 6400);
        wear(engine, &client, 0, "hundred_pirate_diving_helmet");
        wear(engine, &client, 1, "hundred_pirate_diving_backpack");
        op_on_level(
            engine,
            &mut client,
            "rocko_dragontooth_diving_point",
            (3818, 3571),
            0,
        );
        assert_eq!(coord(engine, &client), (3795, 9938));

        catch_karamthulhu(engine, &mut client);
        assert_eq!(held(engine, &client, "rocko_teach_cabin_key"), 1);
        assert_eq!(var(engine, &client, "rocko_teach_key_karamthulhu"), 1);

        // Aboard: the ladder, the upper stairs, the chest, and back down.
        op_on_level(
            engine,
            &mut client,
            "brain_boat_loc_ladder_bottom",
            (3808, 9954),
            0,
        );
        assert_eq!(level(engine, &client), 1);
        op_on_level(
            engine,
            &mut client,
            "brain_boat_upperfloor_stairs_mid_02",
            (3804, 9954),
            1,
        );
        assert_eq!(level(engine, &client), 2);
        op_on_level(engine, &mut client, "rocko_treasure_chest", (3799, 9953), 2);
        assert_eq!(held(engine, &client, "rocko_teach_crowbar"), 1);
        op_on_level(
            engine,
            &mut client,
            "brain_boat_stairs_down",
            (3803, 9954),
            2,
        );
        assert_eq!(level(engine, &client), 1);
        op_on_level(
            engine,
            &mut client,
            "brain_boat_loc_ladder_top",
            (3808, 9954),
            1,
        );
        assert_eq!(level(engine, &client), 0);

        for dug in 1..=4 {
            op_on_level(engine, &mut client, "rocko_multi_rubble", (3797, 9953), 0);
            assert_eq!(var(engine, &client, "rocko_teach_rubble"), dug);
        }
        op_on_level(engine, &mut client, "rocko_multi_rubble", (3797, 9953), 0);
        assert_eq!(held(engine, &client, "rocko_teach_many_headed_idol"), 1);

        op_on_level(engine, &mut client, "rocko_anchor_bottom", (3795, 9937), 0);
        assert!(coord(engine, &client).1 < 6400);

        let t = talk_near(engine, &mut client, "bill_teach", &[]);
        says(&t, &["See, nice and simple!"]);
        assert_eq!(held(engine, &client, "rocko_teach_many_headed_idol"), 0);
        assert_eq!(held(engine, &client, "rocko_teach_mark"), 1);
        assert_eq!(var(engine, &client, "rocko_teach_quest"), 3);
        assert_eq!(stage(engine, &client), 31);
        let t = talk_near(engine, &mut client, "rocko_teach_50_ships", &[]);
        says(
            &t,
            &["I'd best tighten my laces now to prevent excess boot-trembling."],
        );
        no_errors(engine);
    });
}

#[test]
fn brass_hand_harrys_broken_hands_the_ink_pad_and_his_mark() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_harry", 31);
        clear(engine, &client, "inv");
        give(engine, &client, 0, "rocko_harry_introduction");
        let t = talk_near(engine, &mut client, "brass_hand_harry_7857", &[]);
        says(&t, &["with a hammer?"]);
        assert_eq!(var(engine, &client, "rocko_harry_quest"), 1);
        assert_eq!(held(engine, &client, "rocko_harry_introduction"), 0);
        let hands = [
            ("rocko_harry_hand_a", "rocko_harry_fingers"),
            ("rocko_harry_hand_b", "rocko_harry_thumb"),
            ("rocko_harry_hand_c", "rocko_harry_hand"),
            ("rocko_harry_hand_d", "rocko_harry_wrist"),
            ("rocko_harry_hand_e", "rocko_harry_brace"),
        ];
        clear(engine, &client, "inv");
        for (slot, (hand, piece)) in hands.into_iter().enumerate() {
            give(engine, &client, slot as u16, hand);
            op_held(engine, &mut client, slot as u16, hand);
            assert_eq!(held(engine, &client, hand), 0, "{hand}");
            assert_eq!(held(engine, &client, piece), 1, "{piece}");
        }

        // The puzzle is not built: the finished hand is given here.
        clear(engine, &client, "inv");
        give(engine, &client, 0, "rocko_harry_fixed_hand");
        let t = talk_near(engine, &mut client, "brass_hand_harry_7857", &[]);
        says(
            &t,
            &["That was quick. Here is the ink pad and paper I generally use."],
        );
        assert_eq!(var(engine, &client, "rocko_harry_quest"), 2);
        assert_eq!(held(engine, &client, "rocko_harry_ink_pad"), 1);
        assert_eq!(held(engine, &client, "rocko_harry_paper"), 1);

        let slot = |engine: &mut Engine, client: &HarnessClient, name: &str| {
            let o = id(engine, "obj", name);
            (0..28)
                .find(|&s| inv_named(engine, client, "inv").has_at(s, o))
                .unwrap_or_else(|| panic!("{name} is carried"))
        };
        let hand = slot(engine, &client, "rocko_harry_fixed_hand");
        let pad = slot(engine, &client, "rocko_harry_ink_pad");
        use_items(
            engine,
            &mut client,
            (hand, "rocko_harry_fixed_hand"),
            (pad, "rocko_harry_ink_pad"),
            &[],
        );
        assert_eq!(held(engine, &client, "rocko_harry_inky_hand"), 1);
        let inky = slot(engine, &client, "rocko_harry_inky_hand");
        let paper = slot(engine, &client, "rocko_harry_paper");
        let t = use_items(
            engine,
            &mut client,
            (inky, "rocko_harry_inky_hand"),
            (paper, "rocko_harry_paper"),
            &[],
        );
        chat(&t, "You make the mark of a brass hand on the paper.");
        assert_eq!(held(engine, &client, "rocko_harry_mark"), 1);

        let t = talk_near(engine, &mut client, "brass_hand_harry_7857", &[]);
        says(&t, &["Young Ralph will certainly take that as my mark."]);
        assert_eq!(var(engine, &client, "rocko_harry_quest"), 3);
        assert_eq!(var(engine, &client, "rocko_harry_seen_mark"), 1);
        assert_eq!(held(engine, &client, "rocko_harry_mark"), 1);
        assert_eq!(stage(engine, &client), 31);
        no_errors(engine);
    });
}

// ---- Part 5: Redbeard Frank and Cap'n Izzy No-Beard ----

/// Young Ralph has asked for the marks.
const RALPH_TOLD: i32 = 31;

#[test]
fn frank_wants_a_letter_then_a_captains_plans_before_his_mark() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_frank", RALPH_TOLD);
        clear(engine, &client, "inv");
        clear(engine, &client, "worn");
        let t = talk_near(engine, &mut client, "redbeard_frank", &[]);
        says(&t, &["Okay, wait right here."]);
        assert_eq!(var(engine, &client, "rocko_frank_quest"), 1);

        let t = talk_near(engine, &mut client, "brain_tranquility", &[]);
        says(&t, &["Here you go."]);
        assert_eq!(held(engine, &client, "rocko_frank_letter"), 1);
        let t = talk_near(engine, &mut client, "redbeard_frank", &[]);
        says(&t, &["Sounds like fun. I'll let you be off, then!"]);
        assert_eq!(var(engine, &client, "rocko_frank_quest"), 2);
        assert_eq!(held(engine, &client, "rocko_frank_letter"), 0);

        let t = talk_near(engine, &mut client, "deal_captian_donnie", &[]);
        says(&t, &["Away with ye!"]);
        assert_eq!(held(engine, &client, "rocko_frank_plans"), 0);
        dress_as_pirate(engine, &client);
        let t = talk_near(engine, &mut client, "deal_captian_donnie", &[]);
        says(&t, &["On that note, I leave."]);
        assert_eq!(held(engine, &client, "rocko_frank_plans"), 1);

        let t = talk_near(engine, &mut client, "deal_50luke", &[]);
        says(&t, &["without some charcoal and the incomplete plans."]);
        op_on_level(engine, &mut client, "deal_crate2", (2121, 5099), 0);
        assert_eq!(held(engine, &client, "charcoal"), 1);
        let t = talk_near(engine, &mut client, "deal_50luke", &[]);
        says(&t, &["Good day to you, sir!"]);
        assert_eq!(held(engine, &client, "rocko_frank_complete_plans"), 1);
        assert_eq!(held(engine, &client, "rocko_frank_plans"), 0);
        assert_eq!(held(engine, &client, "charcoal"), 0);

        let t = talk_near(engine, &mut client, "redbeard_frank", &[]);
        says(&t, &["Here, take my mark and I wish ye luck!"]);
        assert_eq!(held(engine, &client, "rocko_frank_mark"), 1);
        assert_eq!(var(engine, &client, "rocko_frank_quest"), 3);

        // A lost mark is given again.
        clear(engine, &client, "inv");
        let t = talk_near(engine, &mut client, "redbeard_frank", &[]);
        says(&t, &["I'm going to need to get training."]);
        assert_eq!(held(engine, &client, "rocko_frank_mark"), 1);
        no_errors(engine);
    });
}

/// Izzy sets the task, the Sergeant arrests the player again, and the player is back in the cell.
fn arrested_for_izzy(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = login(engine, name, RALPH_TOLD);
    clear(engine, &client, "inv");
    clear(engine, &client, "worn");
    let t = talk_near(engine, &mut client, "agilityarena_clerk", &[]);
    says(&t, &["Ye shouldn't say his name by the way; it's bad luck!"]);
    assert_eq!(var(engine, &client, "rocko_izzy_quest"), 1);
    give(engine, &client, 0, "logs");
    let t = sergeant(engine, &mut client, &[]);
    says(&t, &["put all of your belongings into that locker"]);
    assert_eq!(var(engine, &client, "rocko_izzy_quest"), 2);
    let t = sergeant(engine, &mut client, &[]);
    says(&t, &["I said store ALL of it, prisoner."]);
    clear(engine, &client, "inv");
    let t = sergeant(engine, &mut client, &[]);
    says(&t, &["That's the last of it."]);
    assert_eq!(coord(engine, &client), CELL);
    assert_eq!(var(engine, &client, "rocko_izzy_matress"), 1);
    assert_eq!(stage(engine, &client), RALPH_TOLD);
    client
}

#[test]
fn izzy_wants_wandas_brooch_from_the_evidence_lockers() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = arrested_for_izzy(engine, "ro_izzy");
        let t = reach_with(engine, &mut client, None, 1, "bed_31452", (3032, 2987), &[]);
        says(&t, &["find the lockpicks that Izzy left."]);
        assert_eq!(held(engine, &client, "rocko_izzy_lockpicks"), 1);

        tele(engine, &mut client, CELL, 0);
        let t = op_loc(engine, &mut client, 2, "rocko_prison_door_custom", DOOR, &[]);
        says(&t, &["slip out into the corridor."]);
        assert_eq!(coord(engine, &client), (3033, 2985));
        let t = op_loc(engine, &mut client, 1, "rocko_prison_door_custom", DOOR, &[]);
        says(&t, &["Or are you?"]);
        let t = op_loc(engine, &mut client, 2, "rocko_prison_door_custom", DOOR, &[]);
        says(&t, &["It is very easy to get back into the cell, oddly enough."]);
        assert_eq!(coord(engine, &client), DOOR);

        op_on_level(engine, &mut client, "rocko_prison_stairs01", (3033, 2981), 0);
        settle(engine, &mut client, 3);
        assert_eq!(level(engine, &client), 1);
        assert_eq!(coord(engine, &client), (3035, 2981));
        op_on_level(engine, &mut client, "rocko_prison_stairs01", (3037, 2981), 1);
        settle(engine, &mut client, 3);
        assert_eq!(level(engine, &client), 2);
        assert_eq!(coord(engine, &client), (3037, 2980));

        // The guard's things open the lockers' door.
        wear(engine, &client, 0, "rocko_izzy_guard_hat");
        wear(engine, &client, 4, "rocko_izzy_guard_shirt");
        wear(engine, &client, 7, "rocko_izzy_guard_trousers");
        wear(engine, &client, 3, "mithril_scimitar");
        tele(engine, &mut client, (3035, 2979), 2);
        let t = op_loc(engine, &mut client, 1, "door_31454", (3035, 2979), &[]);
        says(&t, &["You hear bolts and bars being drawn back."]);
        assert_eq!(coord(engine, &client), (3034, 2979));

        let t = talk_near(engine, &mut client, "rocko_files_guard", &[]);
        says(&t, &["It's got to be in the cabinets somewhere."]);
        tele(engine, &mut client, (3034, 2979), 2);
        op_loc(
            engine,
            &mut client,
            1,
            "cabinet_31543",
            (3034, 2980),
            &["Yes. Wanda the Fish."],
        );
        assert_eq!(held(engine, &client, "rocko_izzy_right_file"), 1);
        let t = talk_near(engine, &mut client, "rocko_files_guard", &[]);
        says(&t, &["Here are all the personal effects."]);
        assert_eq!(held(engine, &client, "rocko_izzy_broach"), 1);
        assert_eq!(held(engine, &client, "rocko_izzy_right_file"), 0);

        // The brooch survives the swim.
        tele(engine, &mut client, CELL, 0);
        reach_with(engine, &mut client, None, 1, "pier_31651", PIER, &["Dive"]);
        settle(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "rocko_izzy_broach"), 1);

        let t = talk_near(engine, &mut client, "agilityarena_clerk", &[]);
        says(&t, &["Ye can have my mark."]);
        assert_eq!(held(engine, &client, "rocko_izzy_mark"), 1);
        assert_eq!(held(engine, &client, "rocko_izzy_broach"), 0);
        assert_eq!(var(engine, &client, "rocko_izzy_quest"), 3);
        no_errors(engine);
    });
}

#[test]
fn leaving_the_prison_without_the_brooch_starts_izzys_task_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = arrested_for_izzy(engine, "ro_izzy_dive");
        reach_with(engine, &mut client, None, 1, "pier_31651", PIER, &["Dive"]);
        settle(engine, &mut client, 3);
        assert_eq!(var(engine, &client, "rocko_izzy_quest"), 1);
        assert_eq!(var(engine, &client, "rocko_izzy_matress"), 0);
        no_errors(engine);
    });
}

// Part 6: the finale and the rewards.

const MARKS: [&str; 5] = [
    "rocko_teach_mark",
    "rocko_harry_mark",
    "rocko_brain_mark",
    "rocko_frank_mark",
    "rocko_izzy_mark",
];
const THIEVING: usize = 17;
const AGILITY: usize = 16;
const CRAFTING: usize = 12;

fn slot_of(engine: &mut Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = id(engine, "obj", name);
    let inv = inv_named(engine, client, "inv");
    (0..28u16)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held"))
}

/// At the Sergeant with all five marks, then the folder, the confession and back to the cell.
fn confessed(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = login(engine, name, RALPH_TOLD);
    clear(engine, &client, "inv");
    clear(engine, &client, "worn");
    for (slot, mark) in MARKS.iter().enumerate() {
        give(engine, &client, slot as u16, mark);
    }
    let t = sergeant(engine, &mut client, &[]);
    says(&t, &["You? How did you escape?", "Now, put it all in nice and neat"]);
    assert_eq!(held(engine, &client, "rocko_folder"), 1);
    assert_eq!(stage(engine, &client), 40);

    let folder = slot_of(engine, &client, "rocko_folder");
    let mark = slot_of(engine, &client, "rocko_teach_mark");
    let t = use_items(
        engine,
        &mut client,
        (mark, "rocko_teach_mark"),
        (folder, "rocko_folder"),
        &[],
    );
    says(&t, &["You stuff the marks into the folder."]);
    for mark in MARKS {
        assert_eq!(held(engine, &client, mark), 0, "{mark} is in the folder");
    }
    assert_eq!(held(engine, &client, "rocko_folder_full"), 1);

    let t = sergeant(engine, &mut client, &[]);
    says(&t, &["store everything you have in the locker"]);
    assert_eq!(held(engine, &client, "rocko_folder_full"), 0);
    assert_eq!(stage(engine, &client), 41);
    client
}

#[test]
fn the_finale_tells_ralphs_tale_and_pays_the_rewards() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = confessed(engine, "ro_finale");
        clear(engine, &client, "inv");
        give(engine, &client, 0, "rocko_tin_cup");
        let t = sergeant(engine, &mut client, &[]);
        says(&t, &["store everything you have in the locker"]);
        assert_eq!(stage(engine, &client), 41);

        clear(engine, &client, "inv");
        clear(engine, &client, "worn");
        let t = sergeant(engine, &mut client, &[]);
        says(&t, &["Are you ready to go now that you've confessed?"]);
        assert_eq!(coord(engine, &client), CELL);
        assert_eq!(stage(engine, &client), 42);

        tele(engine, &mut client, CELL, 0);
        let t = reach_with(engine, &mut client, None, 1, "rocko_prison_wall_custom", WINDOW, &[]);
        says(&t, &["Eh? How's that work?"]);
        assert_eq!(stage(engine, &client), 43);

        // Out through the bars with Izzy's picks, dressed as a guard, to the Locker Officer.
        reach_with(engine, &mut client, None, 1, "bed_31452", (3032, 2987), &[]);
        assert_eq!(held(engine, &client, "rocko_izzy_lockpicks"), 1);
        wear(engine, &client, 0, "rocko_izzy_guard_hat");
        wear(engine, &client, 4, "rocko_izzy_guard_shirt");
        wear(engine, &client, 7, "rocko_izzy_guard_trousers");
        wear(engine, &client, 3, "mithril_scimitar");
        tele(engine, &mut client, (3035, 2979), 2);
        op_loc(engine, &mut client, 1, "door_31454", (3035, 2979), &[]);
        assert_eq!(coord(engine, &client), (3034, 2979));
        let t = talk_near(engine, &mut client, "rocko_files_guard", &[]);
        says(&t, &["Sure, I hadn't got around to filing it yet."]);
        assert_eq!(held(engine, &client, "rocko_folder_full"), 1);
        let t = talk_near(engine, &mut client, "rocko_files_guard", &[]);
        says(&t, &["The saddest thing is"]);
        assert_eq!(held(engine, &client, "rocko_folder_full"), 1);

        let xp = [THIEVING, SMITHING, AGILITY, CRAFTING];
        for skill in xp {
            engine.harness_player_mut(client.pid).unwrap().stats.xp[skill] = 140_000_000;
        }
        tele(engine, &mut client, CELL, 0);
        let t = reach_with(engine, &mut client, None, 1, "rocko_prison_wall_custom", WINDOW, &[]);
        says(
            &t,
            &[
                "this is not a tale fer multiple tellin's",
                "Flog him anyway!",
                "Captain of This Albatross.",
                "here are some kittens",
                "A representative of the fish community declined to comment.",
            ],
        );
        assert_eq!(stage(engine, &client), 100);
        assert_eq!(held(engine, &client, "rocko_folder_full"), 0);
        for skill in xp {
            let now = engine.harness_player(client.pid).unwrap().stats.xp[skill];
            assert_eq!(now, 140_250_000, "25,000 xp in skill {skill}");
        }
        engine.harness_close_modal(client.pid);
        settle(engine, &mut client, 3);

        let t = reach_with(engine, &mut client, None, 1, "rocko_prison_wall_custom", WINDOW, &[]);
        says(&t, &["this is the safest place te be"]);
        no_errors(engine);
    });
}

#[test]
fn leaving_the_prison_before_the_tale_puts_the_folder_back() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = confessed(engine, "ro_folder_dive");
        clear(engine, &client, "inv");
        clear(engine, &client, "worn");
        sergeant(engine, &mut client, &[]);
        assert_eq!(stage(engine, &client), 42);
        give(engine, &client, 0, "rocko_folder_full");
        tele(engine, &mut client, CELL, 0);
        reach_with(engine, &mut client, None, 1, "pier_31651", PIER, &["Dive"]);
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 41);
        assert_eq!(held(engine, &client, "rocko_folder_full"), 0);
        no_errors(engine);
    });
}

#[test]
fn after_the_quest_teach_gives_the_cage_and_harry_chats() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_after", 100);
        clear(engine, &client, "inv");
        let t = talk_near(engine, &mut client, "bill_teach", &[]);
        says(&t, &["I think it be magical."]);
        assert_eq!(held(engine, &client, "rocko_magic_cage"), 1);
        let t = talk_near(engine, &mut client, "bill_teach", &[]);
        says(&t, &["I suppose we wait te see what he does next."]);
        assert_eq!(held(engine, &client, "rocko_magic_cage"), 1);
        let t = talk_near(engine, &mut client, "brass_hand_harry_7857", &[]);
        says(&t, &["I wish you luck"]);
        no_errors(engine);
    });
}

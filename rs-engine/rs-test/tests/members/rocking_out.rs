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
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The life points' varp (bit 0 is another's).
const LIFE: u16 = 1240;
const CRAFTING: usize = 12;
const SMITHING: usize = 13;
const AGILITY: usize = 16;
const THIEVING: usize = 17;

/// `rocko_quest`: bits 0-10 of varp `rocko_var_1` (cache 786, varbit 4797).
const STARTED: i32 = 10;
const UNDER_ARREST: i32 = 12;
const IN_CELL: i32 = 20;
/// The Great Brain Robbery's `brain_quest_var` when complete.
const BRAIN_COMPLETE: i32 = 130;

const SERGEANT: (u16, u16) = (2964, 3195);
const LOCKER: (u16, u16) = (2965, 3198);
const CELL: (u16, u16) = (3033, 2987);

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
        if last.messages.iter().any(|m| m.starts_with("You need ")) {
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
    reach(engine, client, "rocko_customs_officer_snooze", SERGEANT, choices)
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

/// Without the requirements the quest does not start.
#[test]
fn bill_teach_refuses_without_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_refuse_stat", 0);
        set_level(engine, &client, SMITHING, 68);
        let _ = talk_near(engine, &mut client, "bill_teach", &[]);
        assert_eq!(stage(engine, &client), 0);
        let mut client = login(engine, "ro_refuse_brain", 0);
        set_var(engine, &client, "brain_quest_var", BRAIN_COMPLETE - 10);
        let _ = talk_near(engine, &mut client, "bill_teach", &[]);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

/// The notice board names the ships, and the locker refuses anyone not under arrest.
#[test]
fn notice_board_and_locker_before_the_arrest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ro_board", STARTED);
        let t = reach(engine, &mut client, "rocko_rimmington_notice_board", (2961, 3199), &[]);
        let said = t.said("The Reaver") || t.messages.iter().any(|m| m.contains("The Reaver"));
        assert!(said, "{:?} {:?}", t.texts, t.messages);
        let t = reach(engine, &mut client, "rocko_customs_office_locker", LOCKER, &[]);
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

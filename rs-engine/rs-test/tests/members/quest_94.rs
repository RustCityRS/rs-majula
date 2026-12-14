//! The Elemental Workshop II, part 1 (`quests/quest_94`): the quest list and points, the Exam
//! Centre bookcase start with its requirement check, the Beaten book and its scroll, the key
//! hidden in the machinery, and the hatch it unlocks. Spec: rs-majula-spec 647/quests/quest_94.toml.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;
const MAGIC: usize = 6;
const SMITHING: usize = 13;
/// `elemental_workshop_bits` bit 20: Elemental Workshop I complete.
const EW1_COMPLETE: i32 = 1 << 20;
const QUEST_INTRO: u16 = 178;
const START_YES: i32 = 73;
const BOOKCASE: (u16, u16) = (3366, 3335);
const BOILER: (u16, u16) = (2715, 9902);
const HATCH: (u16, u16) = (2719, 9890);
/// `elemental_quest_2_bits`: main is bits 0-4, then the hide-key and hatch bits.
const HIDE_KEY: i32 = 1 << 5;
const HATCH_OPEN: i32 = 1 << 6;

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

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

/// Stands the player on a walkable tile within two of a loc's tile, nearest first.
fn stand_by(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    let mut tiles: Vec<(i16, i16)> = (-2i16..=2)
        .flat_map(|dx| (-2i16..=2).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| (dx, dz) != (0, 0))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    let at = tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| walkable(ax, level, az))
        .unwrap_or_else(|| panic!("a tile by ({x}, {z})"));
    tele(engine, client, at, level);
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

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    client
}

/// 20 Magic, 30 Smithing (cache struct 549) and Elemental Workshop I done.
fn qualified(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[MAGIC] = 20;
    player.stats.base_levels[MAGIC] = 20;
    player.stats.xp[MAGIC] = 7_370;
    player.stats.levels[SMITHING] = 30;
    player.stats.base_levels[SMITHING] = 30;
    player.stats.xp[SMITHING] = 27_380;
    set_var(engine, client, "elemental_workshop_bits", EW1_COMPLETE);
}

fn bits(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "elemental_quest_2_bits")
}

fn said(t: &Conversation, line: &str) -> bool {
    t.messages.iter().any(|m| m == line) || t.said(line)
}

fn bookcase(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    stand_by(engine, client, BOOKCASE, 0);
    let loc = id(engine, "loc", "elemental_workshop_2_bookcase");
    let mut p = ClientPacket::new();
    p.p2_alt1(BOOKCASE.1 as i32)
        .p2_alt1(loc.int())
        .p1(0)
        .p2_alt2(BOOKCASE.0 as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    let mut t = watch(engine, client, 4);
    let open = engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(QUEST_INTRO);
    if open {
        // The quest-start window (interface 178): "Yes".
        client.if_button(1, (i32::from(QUEST_INTRO) << 16) | START_YES, 0xFFFF, TypeId::NULL);
        let rest = converse(engine, client, &[], 30);
        t.texts.extend(rest.texts);
        t.messages.extend(rest.messages);
    }
    t
}

fn read(engine: &mut Engine, client: &mut HarnessClient, obj: &str) -> Conversation {
    let slot = slot_of(engine, client, obj);
    let o = id(engine, "obj", obj);
    let mut p = ClientPacket::new();
    p.p4(BACKPACK).p2_alt3(o.int()).p2_alt1(slot as u16 as i32);
    client.send(ClientProt::IfButton1, &p.finish());
    converse(engine, client, &[], 30)
}

/// With the requirements met and room in the pack, the bookcase gives the Beaten book and starts the quest.
#[test]
fn the_bookcase_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_start");
        qualified(engine, &client);
        let t = bookcase(engine, &mut client);
        assert!(
            said(&t, "You find an old-looking book."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elemental_workshop_helm_book"), 1);
        assert_eq!(bits(engine, &client) & 31, 1, "started");

        // Holding the book, the bookcase has nothing.
        let t = bookcase(engine, &mut client);
        assert!(said(&t, "The bookcase has nothing in it that interests you."));
        assert_eq!(held(engine, &client, "elemental_workshop_helm_book"), 1);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

/// Without the skills, or without Elemental Workshop I, the quest is not started.
#[test]
fn the_bookcase_checks_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_reject");
        let t = bookcase(engine, &mut client);
        assert!(
            said(
                &t,
                "<col=ff0000>You do not meet the requirements to start : 'Elemental Workshop II'.</col>"
            ),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elemental_workshop_helm_book"), 0);
        assert_eq!(bits(engine, &client), 0);
    });
}

/// Reading the book leaves the scroll in the pack; the scroll's path ends at the machinery, where
/// the third pipe hides the key.
#[test]
fn the_book_the_scroll_and_the_key() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_key");
        qualified(engine, &client);
        bookcase(engine, &mut client);

        // Before the scroll the machinery gives nothing.
        stand_by(engine, &mut client, BOILER, 0);
        let t = search(engine, &mut client, "elemental_workshop_2_boiler_multi", BOILER, 4);
        assert_eq!(held(engine, &client, "elemental_workshop_2_key"), 0, "{:?}", t.messages);

        let t = read(engine, &mut client, "elemental_workshop_helm_book");
        assert!(
            said(&t, "You find a slip of paper that has been used for a bookmark. You put it in your pack to study later."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elemental_workshop_2_note"), 1);
        read(engine, &mut client, "elemental_workshop_2_note");
        assert_ne!(bits(engine, &client) & HIDE_KEY, 0, "the key is hidden");

        stand_by(engine, &mut client, BOILER, 0);
        let t = search(
            engine,
            &mut client,
            "elemental_workshop_2_boiler_multi",
            BOILER,
            4,
        );
        assert!(
            said(&t, "You find a key hidden in the third pipe."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elemental_workshop_2_key"), 1);
    });
}

/// The locked hatch refuses without the key; the key opens it for good and is taken.
#[test]
fn the_key_opens_the_hatch() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_hatch");
        qualified(engine, &client);
        set_var(engine, &client, "elemental_quest_2_bits", 1);
        stand_by(engine, &mut client, HATCH, 0);
        let t = search(engine, &mut client, "elem2_stairs_door", HATCH, 4);
        assert!(
            said(&t, "You're unable to open the locked hatch."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(bits(engine, &client) & HATCH_OPEN, 0);

        give(engine, &client, 0, "elemental_workshop_2_key");
        let t = use_on(
            engine,
            &mut client,
            "elemental_workshop_2_key",
            "elem2_stairs_door",
            HATCH,
            4,
        );
        assert!(
            said(&t, "The key fits the lock in the hatch perfectly."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elemental_workshop_2_key"), 0);
        assert_ne!(bits(engine, &client) & HATCH_OPEN, 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

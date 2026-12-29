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
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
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
        engine.tick();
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

/// Stands the player where the engine counts a loc as reached: `has_arrived` for its size,
/// angle and shape (`(width, length, angle, shape)` as the map places it), nearest tile first.
fn stand_in_reach(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (x, z): (u16, u16),
    level: u8,
    (width, length, angle, shape): (u8, u8, u8, i8),
) {
    let mut tiles: Vec<(i16, i16)> = (-4i16..=6)
        .flat_map(|dx| (-4i16..=6).map(move |dz| (dx, dz)))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    if shape == 4 {
        // The engine counts a wall decoration (shape 4) as reached only from its own tile, which the
        // map blocks, so the player is put on it directly.
        engine.harness_telejump(client.pid, x, level, z);
        settle(engine, client, 3);
        return;
    }
    let at = tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| {
            walkable(ax, level, az)
                && rsmod::has_arrived(level, ax, az, x, z, width, length, 1, angle, shape, 0)
        })
        .unwrap_or_else(|| {
            let flags: Vec<String> = (-2i16..=2)
                .flat_map(|dz| (-2i16..=2).map(move |dx| (dx, dz)))
                .map(|(dx, dz)| {
                    let (ax, az) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                    format!(
                        "({ax},{az}) w={} arr={}",
                        walkable(ax, level, az),
                        rsmod::has_arrived(level, ax, az, x, z, width, length, 1, angle, shape, 0)
                    )
                })
                .collect();
            panic!("a tile that reaches ({x}, {z}): {flags:?}")
        });
    tele(engine, client, at, level);
}

/// What the chat is told over `ticks` (an op that opens no box).
fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..ticks {
        engine.tick();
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
        client.if_button(
            1,
            (i32::from(QUEST_INTRO) << 16) | START_YES,
            0xFFFF,
            TypeId::NULL,
        );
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
        assert!(said(
            &t,
            "The bookcase has nothing in it that interests you."
        ));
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
        let t = search(
            engine,
            &mut client,
            "elemental_workshop_2_boiler_multi",
            BOILER,
            4,
        );
        assert_eq!(
            held(engine, &client, "elemental_workshop_2_key"),
            0,
            "{:?}",
            t.messages
        );

        let t = read(engine, &mut client, "elemental_workshop_helm_book");
        assert!(
            said(
                &t,
                "You find a slip of paper that has been used for a bookmark. You put it in your pack to study later."
            ),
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

// Part 2: the crane and the cart. Region l30_80 on level 2 is (1920, 5120) plus the local tile.
const CRATE: (u16, u16) = (1952, 5148);
const JIG_LEVER: (u16, u16) = (1953, 5151);
/// `elem2_fire_lever_1`: rotates the arm; `elem2_fire_lever_2`: lowers and raises the claw.
const ROTATE_LEVER: (u16, u16) = (1955, 5148);
const CLAW_LEVER: (u16, u16) = (1953, 5148);
const CRANE: (u16, u16) = (1952, 5143);
const CART: (u16, u16) = (1954, 5147);
/// The one opening in the railing before the crane and the cart.
const OPENING: (u16, u16) = (1954, 5148);
const WORKBENCH: (u16, u16) = (2717, 9887);
const CRANE_LEVEL: u8 = 2;
// `elemental_quest_2_bits` fields: jig_pos 7-8, jig_state 9-11, fire_state 12-13, fire_pos 14-15.
const JIG_POS: (i32, i32) = (7, 2);
const JIG_STATE: (i32, i32) = (9, 3);
const FIRE_STATE: (i32, i32) = (12, 2);
const FIRE_POS: (i32, i32) = (14, 2);
const CLAW_DOWN: i32 = 1;
const OVER_LAVA: i32 = 2;

fn field(engine: &Engine, client: &HarnessClient, (shift, width): (i32, i32)) -> i32 {
    (bits(engine, client) >> shift) & ((1 << width) - 1)
}

fn set_field(engine: &mut Engine, client: &HarnessClient, (shift, width): (i32, i32), v: i32) {
    let mask = ((1 << width) - 1) << shift;
    let now = bits(engine, client);
    set_var(
        engine,
        client,
        "elemental_quest_2_bits",
        (now & !mask) | (v << shift),
    );
}

/// The crane loc the map shows before anything is pulled.
const CRANE_MAP: &str = "elem2_crane_lava_down_broken";

fn crane_name(engine: &Engine, client: &HarnessClient) -> String {
    let pos = field(engine, client, FIRE_POS);
    let state =
        ["broken", "empty", "cool_bar", "hot_bar"][field(engine, client, FIRE_STATE) as usize];
    format!(
        "elem2_crane_{}_{}_{}",
        if pos & OVER_LAVA != 0 {
            "lava"
        } else {
            "track"
        },
        if pos & CLAW_DOWN != 0 { "down" } else { "up" },
        state
    )
}

fn pull(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    stand_by(engine, client, at, CRANE_LEVEL);
    search(engine, client, loc, at, 8)
}

fn claw_lever(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    pull(engine, client, "elem2_fire_lever_2", CLAW_LEVER)
}

fn rotate_lever(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    pull(engine, client, "elem2_fire_lever_1", ROTATE_LEVER)
}

fn repaired(engine: &mut Engine, client: &HarnessClient) {
    set_field(engine, client, FIRE_STATE, 1);
}

/// The schematic crate offers two schematics and gives a copy of the one chosen.
#[test]
fn the_schematic_crate_gives_a_copy() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_crate");
        stand_by(engine, &mut client, CRATE, CRANE_LEVEL);
        let loc = id(engine, "loc", "elem2_maintenance_book_crate");
        let mut p = ClientPacket::new();
        p.p2_alt1(CRATE.1 as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(CRATE.0 as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        let t = converse(engine, &mut client, &["Crane schematic."], 30);
        assert!(
            said(&t, "There are two schematics here..."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert!(
            said(&t, "You take a copy of the schematic drawing."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elemental_workshop_claw_book"), 1);
        assert_eq!(held(engine, &client, "elemental_workshop_lever_book"), 0);

        // With the pack full, nothing is taken.
        let mut client = login(engine, "q94_crate_full");
        for s in 0..28 {
            give(engine, &client, s, "logs");
        }
        stand_by(engine, &mut client, CRATE, CRANE_LEVEL);
        let mut p = ClientPacket::new();
        p.p2_alt1(CRATE.1 as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(CRATE.0 as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        let t = converse(engine, &mut client, &["Lever schematic."], 30);
        assert!(
            said(
                &t,
                "You don't have space in your inventory to take a copy of the schematic drawing."
            ),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elemental_workshop_lever_book"), 0);
    });
}

/// With the crane schematic in the pack, a bar on the workbench is smithed into a crane claw.
#[test]
fn the_workbench_smiths_a_claw() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_claw");
        qualified(engine, &client);
        give(engine, &client, 0, "elemental_workshop_bar");
        give(engine, &client, 1, "elemental_workshop_claw_book");
        stand_by(engine, &mut client, WORKBENCH, 0);
        let t = use_on(
            engine,
            &mut client,
            "elemental_workshop_bar",
            "elemental_workshop_workbench",
            WORKBENCH,
            10,
        );
        assert!(
            said(
                &t,
                "Following the instructions from the schematic, you make an elemental claw."
            ),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elem_broken_finger"), 1);
        assert_eq!(held(engine, &client, "elemental_workshop_bar"), 0);
    });
}

/// The claw goes on the crane only while the claw is lowered.
#[test]
fn the_claw_repairs_the_crane() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_repair");
        qualified(engine, &client);
        give(engine, &client, 0, "elem_broken_finger");
        stand_in_reach(engine, &mut client, CRANE, CRANE_LEVEL, (5, 5, 1, 10));
        let t = use_on(
            engine,
            &mut client,
            "elem_broken_finger",
            CRANE_MAP,
            CRANE,
            6,
        );
        assert!(
            said(&t, "You can't reach that at the moment."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elem_broken_finger"), 1);

        claw_lever(engine, &mut client);
        assert_eq!(field(engine, &client, FIRE_POS), CLAW_DOWN);
        let name = crane_name(engine, &client);
        tele(engine, &mut client, OPENING, CRANE_LEVEL);
        let t = use_on(engine, &mut client, "elem_broken_finger", &name, CRANE, 6);
        assert!(
            said(&t, "You replace the broken claw."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(held(engine, &client, "elem_broken_finger"), 0);
        assert_eq!(field(engine, &client, FIRE_STATE), 1);
    });
}

/// The arm will not rotate with the claw down; the claw lever works the claw.
#[test]
fn the_arm_rotates_only_with_the_claw_up() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_rotate");
        qualified(engine, &client);
        repaired(engine, &client);
        claw_lever(engine, &mut client);
        assert_eq!(field(engine, &client, FIRE_POS), CLAW_DOWN);
        let t = rotate_lever(engine, &mut client);
        assert!(
            said(&t, "The arm cannot be rotated while the claw is down."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(field(engine, &client, FIRE_POS), CLAW_DOWN);
        claw_lever(engine, &mut client);
        assert_eq!(field(engine, &client, FIRE_POS), 0);
        rotate_lever(engine, &mut client);
        assert_eq!(field(engine, &client, FIRE_POS), OVER_LAVA);
        rotate_lever(engine, &mut client);
        assert_eq!(field(engine, &client, FIRE_POS), 0);
    });
}

/// A bar on the cart is picked up, dipped in the lava, dropped back and moved on by the jig lever.
#[test]
fn the_bar_is_lifted_heated_dropped_and_moved_on() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_bar");
        qualified(engine, &client);
        repaired(engine, &client);
        set_field(engine, &client, JIG_STATE, 1);

        claw_lever(engine, &mut client); // down: takes the bar off the cart
        assert_eq!(
            field(engine, &client, FIRE_STATE),
            2,
            "a cool bar in the claw"
        );
        assert_eq!(field(engine, &client, JIG_STATE), 0);
        claw_lever(engine, &mut client); // up
        rotate_lever(engine, &mut client); // over the lava
        claw_lever(engine, &mut client); // down: the bar is dipped
        assert_eq!(
            field(engine, &client, FIRE_STATE),
            3,
            "a hot bar in the claw"
        );
        claw_lever(engine, &mut client);
        rotate_lever(engine, &mut client); // back over the track
        claw_lever(engine, &mut client); // down: the bar is dropped on the cart
        assert_eq!(field(engine, &client, FIRE_STATE), 1);
        assert_eq!(
            field(engine, &client, JIG_STATE),
            2,
            "a hot bar on the cart"
        );
        claw_lever(engine, &mut client);

        let before = field(engine, &client, JIG_POS);
        pull(engine, &mut client, "elem2_lever_3way", JIG_LEVER);
        assert_eq!(field(engine, &client, JIG_POS), (before + 1) & 3);
    });
}

/// The jig cart stands under the crane, and a hot bar on it cannot be taken.
#[test]
fn the_cart_holds_the_bar() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_cart");
        qualified(engine, &client);
        let want = id(engine, "npc", "elem2_cart_npc");
        let cart = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("the jig cart is spawned");
        tele(engine, &mut client, OPENING, CRANE_LEVEL);
        give(engine, &client, 0, "hammer");
        let t = use_on_npc(engine, &mut client, "hammer", cart);
        assert!(
            said(&t, "The jig isn't made to hold that."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        set_field(engine, &client, JIG_STATE, 2);
        talk_to(&mut client, cart);
        let t = watch(engine, &mut client, 8);
        assert!(
            said(&t, "The bar is too hot to touch."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
    });
}

// Part 3: the junction box and the press lever. The box is on level 3 over the press, the lever on
// level 2 (l30_80 local (23,33) and (30,33)).
const JUNCTION_BOX: (u16, u16) = (1943, 5153);
const PRESS_LEVER: (u16, u16) = (1950, 5153);
const PIPES_UI: i32 = 262;
// elem_magicpress_pipes components (interface.pack 262): the top inlets a, b, c and the bottom 1, 2, 3.
const TOP_A: i32 = 24;
const TOP_B: i32 = 25;
const TOP_C: i32 = 20;
const BOT_1: i32 = 21;
const BOT_2: i32 = 22;
const BOT_3: i32 = 23;
const CLOSE_WIN: i32 = 27;
const WHEEL_AND_BELLOWS: i32 = (1 << 5) | (1 << 9);

fn open_box(engine: &mut Engine, client: &mut HarnessClient) {
    stand_by(engine, client, JUNCTION_BOX, 3);
    search(engine, client, "elem2_press_junction_box", JUNCTION_BOX, 4);
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(PIPES_UI as u16),
        "the junction box opens the pipe interface"
    );
}

fn click(engine: &mut Engine, client: &mut HarnessClient, a: i32, b: i32) {
    for com in [a, b] {
        client.if_button(1, (PIPES_UI << 16) | com, 0xFFFF, TypeId::NULL);
        settle(engine, client, 1);
    }
}

fn pipe_states(engine: &Engine, client: &HarnessClient) -> [i32; 3] {
    [
        var_bits(engine, client, 16),
        var_bits(engine, client, 20),
        var_bits(engine, client, 24),
    ]
}

fn var_bits(engine: &Engine, client: &HarnessClient, shift: i32) -> i32 {
    (bits(engine, client) >> shift) & 15
}

fn lever(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    pull(engine, client, "elem2_earth_lever_1", PRESS_LEVER)
}

/// Clicking an inlet and then another joins them with a pipe, the same pair again takes it away.
#[test]
fn the_junction_box_joins_and_detaches_pipes() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_box");
        qualified(engine, &client);
        open_box(engine, &mut client);
        click(engine, &mut client, TOP_A, BOT_3);
        assert_eq!(pipe_states(engine, &client), [8, 0, 0], "TOP 1 to BOTTOM 3");
        click(engine, &mut client, TOP_C, TOP_B);
        assert_eq!(pipe_states(engine, &client), [8, 13, 0], "TOP 2 to TOP 3");
        click(engine, &mut client, BOT_2, BOT_1);
        assert_eq!(
            pipe_states(engine, &client),
            [8, 13, 4],
            "BOTTOM 1 to BOTTOM 2"
        );
        click(engine, &mut client, TOP_A, BOT_3);
        assert_eq!(
            pipe_states(engine, &client),
            [0, 13, 4],
            "the pipe is taken away again"
        );
        client.if_button(1, (PIPES_UI << 16) | CLOSE_WIN, 0xFFFF, TypeId::NULL);
        let t = converse(engine, &mut client, &[], 30);
        assert!(
            said(&t, "I hope I got that right."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
    });
}

/// The press lever: no pipes, wrong pipes, no pressure, then the bar is flattened.
#[test]
fn the_press_lever_flattens_the_bar() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_press");
        qualified(engine, &client);
        set_field(engine, &client, JIG_POS, 1);
        set_field(engine, &client, JIG_STATE, 2);
        let t = lever(engine, &mut client);
        assert!(
            said(
                &t,
                "You pull the lever but nothing happens. Maybe it's broken."
            ),
            "{:?} {:?}",
            t.texts,
            t.messages
        );

        open_box(engine, &mut client);
        click(engine, &mut client, TOP_A, TOP_B);
        client.if_button(1, (PIPES_UI << 16) | CLOSE_WIN, 0xFFFF, TypeId::NULL);
        converse(engine, &mut client, &[], 30);
        let t = lever(engine, &mut client);
        assert!(
            said(
                &t,
                "You pull the lever but nothing happens. Maybe the pipes are connected the wrong way round."
            ),
            "{:?} {:?}",
            t.texts,
            t.messages
        );

        open_box(engine, &mut client);
        click(engine, &mut client, TOP_A, TOP_B); // takes the wrong pipe away
        click(engine, &mut client, TOP_A, BOT_3);
        click(engine, &mut client, TOP_B, TOP_C);
        click(engine, &mut client, BOT_1, BOT_2);
        client.if_button(1, (PIPES_UI << 16) | CLOSE_WIN, 0xFFFF, TypeId::NULL);
        converse(engine, &mut client, &[], 30);
        let t = lever(engine, &mut client);
        assert!(
            said(&t, "The system is not pressurized."),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(field(engine, &client, JIG_STATE), 2);

        let ew1 = var(engine, &client, "elemental_workshop_bits");
        set_var(
            engine,
            &client,
            "elemental_workshop_bits",
            ew1 | WHEEL_AND_BELLOWS,
        );
        set_field(engine, &client, JIG_POS, 0);
        let t = lever(engine, &mut client);
        assert!(
            said(
                &t,
                "You pull the lever but nothing happens. Maybe the jig needs to be under the press first."
            ),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        set_field(engine, &client, JIG_POS, 1);
        let t = lever(engine, &mut client);
        assert!(
            said(
                &t,
                "You pull the lever and the press responds. The hardy comes down, hitting the elemental bar. The bar has been flattened."
            ),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(
            field(engine, &client, JIG_STATE),
            3,
            "a flat, still hot bar"
        );
    });
}

// Part 4: the crates, the spare pipe and the cooling tank (l30_80 locals, x 1920 and z 5120 added).
// The first five crates, the lever, valves and corkscrew are on level 2, crates 6 and 7 and the
// piping on level 3.
const CRATES: [((u16, u16), u8); 8] = [
    ((1951, 5148), 2),
    ((1950, 5161), 2),
    ((1952, 5155), 2),
    ((1959, 5149), 2),
    ((1960, 5151), 2),
    ((1941, 5158), 3),
    ((1957, 5141), 3),
    ((1947, 5160), 2),
];
const PIPING: (u16, u16) = (1953, 5168);
const WATER_LEVER: (u16, u16) = (1953, 5161);
const CORKSCREW: (u16, u16) = (1955, 5161);
const VALVE_1: (u16, u16) = (1949, 5161);
const VALVE_2: (u16, u16) = (1957, 5161);
const TANK_LEVEL: u8 = 2;

fn bits_2(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "elemental_quest_2_bits_2")
}

/// The water door varbit (bits 1 to 4 of bits_2): door in bit 0, rack in bits 1 to 3.
fn water_door(engine: &Engine, client: &HarnessClient) -> i32 {
    (bits_2(engine, client) >> 1) & 15
}

fn level(engine: &Engine, client: &HarnessClient) -> i32 {
    (bits_2(engine, client) >> 5) & 1
}

fn at_tank(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    // The levers are forced to approach from the south side of the room.
    tele(engine, client, (at.0, at.1 - 1), TANK_LEVEL);
    search(engine, client, loc, at, 10)
}

/// Searching the eight crates finds the pipe and the three cogs once each, and the rest are empty.
#[test]
fn the_crates_hold_a_pipe_and_three_cogs() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_crates");
        qualified(engine, &client);
        for (n, (at, lvl)) in CRATES.iter().enumerate() {
            stand_by(engine, &mut client, *at, *lvl);
            let t = search(
                engine,
                &mut client,
                &format!("elemental_workshop_2_box_{}", n + 1),
                *at,
                4,
            );
            assert!(
                !t.messages.is_empty(),
                "crate {} said nothing: {:?}",
                n + 1,
                t.texts
            );
        }
        for obj in [
            "elem2_spare_pipe",
            "elem2_smallgear",
            "elem2_medgear",
            "elem2_biggear",
        ] {
            assert_eq!(held(engine, &client, obj), 1, "one {obj} across the crates");
        }
    });
}

/// The pipe mends the piping, anything else does not; the cooling runs door, rack, flood, drain.
#[test]
fn the_pipe_and_the_cooling_tank() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_cool");
        qualified(engine, &client);
        set_field(engine, &client, JIG_POS, 2);
        set_field(engine, &client, JIG_STATE, 3);

        // The wrong order first.
        let t = at_tank(engine, &mut client, "elem2_corkscrew", CORKSCREW);
        assert!(
            said(&t, "You cannot extend the rack while the door is closed."),
            "{:?}",
            t.messages
        );

        // The piping: another item does nothing, the pipe mends it.
        give(engine, &client, 0, "elem_broken_finger");
        give(engine, &client, 1, "elem2_spare_pipe");
        tele(engine, &mut client, (PIPING.0, PIPING.1 - 1), 3); // no tile reaches the piping; it answers from two tiles off
        let t = use_on(
            engine,
            &mut client,
            "elem_broken_finger",
            "elemental_piping_blue_broken_multi",
            PIPING,
            6,
        );
        assert!(said(&t, "That isn't going to help."), "{:?}", t.messages);
        let t = use_on(
            engine,
            &mut client,
            "elem2_spare_pipe",
            "elemental_piping_blue_broken_multi",
            PIPING,
            6,
        );
        assert!(
            said(&t, "You replace the section of broken pipe."),
            "{:?}",
            t.messages
        );
        assert_eq!(held(engine, &client, "elem2_spare_pipe"), 0);
        assert_eq!(field(engine, &client, (28, 1)), 1, "the piping is mended");

        // Door open; it cannot shut with the rack out; two turns take the jig into the chamber.
        at_tank(engine, &mut client, "elem2_water_lever", WATER_LEVER);
        assert_eq!(water_door(engine, &client), 1, "the door is open");
        let t = at_tank(engine, &mut client, "elem2_valve_1", VALVE_1);
        assert!(
            said(
                &t,
                "The valve won't turn, maybe the door needs to be closed first."
            ),
            "{:?}",
            t.messages
        );
        let t = at_tank(engine, &mut client, "elem2_water_lever", WATER_LEVER);
        assert!(
            said(
                &t,
                "You pull the lever but nothing happens. Maybe the rack needs retracting first."
            ),
            "{:?}",
            t.messages
        );
        at_tank(engine, &mut client, "elem2_corkscrew", CORKSCREW);
        at_tank(engine, &mut client, "elem2_corkscrew", CORKSCREW);
        assert_eq!(
            water_door(engine, &client),
            1 + 2 * 2,
            "the jig is in the chamber"
        );
        at_tank(engine, &mut client, "elem2_water_lever", WATER_LEVER);
        assert_eq!(water_door(engine, &client), 2 * 2, "door shut, jig inside");

        let t = at_tank(engine, &mut client, "elem2_valve_1", VALVE_1);
        assert!(said(&t, "You open the valve."), "{:?}", t.messages);
        assert_eq!(level(engine, &client), 1, "the chamber is flooded");
        let t = at_tank(engine, &mut client, "elem2_water_lever", WATER_LEVER);
        assert!(
            said(
                &t,
                "You pull the lever but nothing happens. Maybe the tank needs to be empty first."
            ),
            "{:?}",
            t.messages
        );
        let t = at_tank(engine, &mut client, "elem2_valve_2", VALVE_2);
        assert!(said(&t, "The water is drained."), "{:?}", t.messages);
        assert_eq!(level(engine, &client), 0);
        assert_eq!(field(engine, &client, JIG_STATE), 4, "the bar is blue");
        assert!(said(&t, "You open the valve."), "{:?}", t.texts);
        let t = at_tank(engine, &mut client, "elem2_valve_2", VALVE_2);
        assert!(said(&t, "You close the valve."), "{:?}", t.texts);

        // Door open, the rack back out, door shut.
        at_tank(engine, &mut client, "elem2_water_lever", WATER_LEVER);
        at_tank(engine, &mut client, "elem2_corkscrew", CORKSCREW);
        at_tank(engine, &mut client, "elem2_corkscrew", CORKSCREW);
        assert_eq!(water_door(engine, &client), 1, "the rack is back out");
        at_tank(engine, &mut client, "elem2_water_lever", WATER_LEVER);
        assert_eq!(water_door(engine, &client), 0);
        assert_eq!(field(engine, &client, JIG_STATE), 4);
    });
}

/// Draining with the piping broken only whistles; the blue bar stays on the cart; the cart moves on.
#[test]
fn the_broken_piping_does_not_drain_and_the_blue_bar_waits() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_whistle");
        qualified(engine, &client);
        set_var(engine, &client, "elemental_quest_2_bits_2", 1 << 5);
        let t = at_tank(engine, &mut client, "elem2_valve_2", VALVE_2);
        assert!(
            said(
                &t,
                "You open the valve and hear the whistling of air being sucked through a hole above the tank."
            ),
            "{:?}",
            t.messages
        );
        assert_eq!(level(engine, &client), 1, "nothing drained");

        set_field(engine, &client, JIG_POS, 2);
        set_field(engine, &client, JIG_STATE, 4);
        let want = id(engine, "npc", "elem2_cart_npc");
        let cart = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("the jig cart is spawned");
        tele(engine, &mut client, OPENING, CRANE_LEVEL);
        talk_to(&mut client, cart);
        let t = watch(engine, &mut client, 8);
        assert!(
            said(&t, "You should finish the process before taking the bar."),
            "{:?}",
            t.messages
        );
        pull(engine, &mut client, "elem2_lever_3way", JIG_LEVER);
        assert_eq!(field(engine, &client, JIG_POS), 3, "the cart moves on");
    });
}

// Part 5: the cog pins, the old fan lever and the primed bar (l30_80 local (39,34), (39,36), (39,37)).
const FAN_LEVER: (u16, u16) = (1959, 5154);
const PIN_HIGH: (u16, u16) = (1959, 5157);
const PIN_LOW: (u16, u16) = (1959, 5157);
const PIN_LEFT: (u16, u16) = (1959, 5156);
const WATER_FLOWING: i32 = 1 << 5;

/// `elemental_quest_2_bits_2` fields: cogs 1 to 3 in bits 6-7, 8-9, 10-11, running 12, fan 13-14.
fn cog(engine: &Engine, client: &HarnessClient, n: i32) -> i32 {
    (bits_2(engine, client) >> (4 + 2 * n)) & 3
}

fn running(engine: &Engine, client: &HarnessClient) -> i32 {
    (bits_2(engine, client) >> 12) & 1
}

fn fan(engine: &Engine, client: &HarnessClient) -> i32 {
    (bits_2(engine, client) >> 13) & 3
}

fn at_fan(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    // The low pin is a wall decoration on the high pin's blocked tile: it is worked from beside it.
    if loc.starts_with("elem2_wind_pin") && loc != "elem2_wind_pin_low_multi" {
        stand_in_reach(engine, client, at, TANK_LEVEL, pin_shape(loc));
    } else {
        stand_by(engine, client, at, TANK_LEVEL);
    }
    let mut t = search(engine, client, loc, at, 10);
    // The lever's lines are dialog boxes, one after the other.
    let rest = converse(engine, client, &[], 10);
    t.texts.extend(rest.texts);
    t.messages.extend(rest.messages);
    t
}

/// The map's (width, length, angle, shape) of each pin: high and left are shape 10 at angle 2 (left is
/// two long), low is a wall decoration (shape 4).
fn pin_shape(pin: &str) -> (u8, u8, u8, i8) {
    match pin {
        "elem2_wind_pin_low_multi" => (1, 1, 2, 4),
        "elem2_wind_pin_left_multi" => (1, 2, 2, 10),
        _ => (1, 1, 2, 10),
    }
}

fn on_pin(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    pin: &str,
    at: (u16, u16),
) -> Conversation {
    if pin == "elem2_wind_pin_low_multi" {
        stand_by(engine, client, at, TANK_LEVEL);
    } else {
        stand_in_reach(engine, client, at, TANK_LEVEL, pin_shape(pin));
    }
    use_on(engine, client, obj, pin, at, 6)
}

/// Cogs on the pins, the machine needing the water wheel, the wrong and right layouts, and the
/// primed bar off the cart once the fan has blown over the blue bar at the cogs.
#[test]
fn the_cogs_start_the_fan_and_give_the_primed_bar() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_cogs");
        qualified(engine, &client);
        give(engine, &client, 0, "elem2_smallgear");
        give(engine, &client, 1, "elem2_medgear");
        give(engine, &client, 2, "elem2_biggear");

        // The water wheel upstairs is not running.
        let t = at_fan(engine, &mut client, "elem2_air_lever", FAN_LEVER);
        assert!(
            said(
                &t,
                "You pull the lever but nothing happens. Maybe the machine needs powering from somewhere?"
            ),
            "{:?}",
            t.messages
        );
        assert_eq!(running(engine, &client), 0);

        // Running with no cogs only rumbles; the lever stops it again.
        let flowing = var(engine, &client, "elemental_workshop_bits") | WATER_FLOWING;
        set_var(engine, &client, "elemental_workshop_bits", flowing);
        let t = at_fan(engine, &mut client, "elem2_air_lever", FAN_LEVER);
        assert!(said(&t, "The machine starts rumbling."), "{:?}", t.messages);
        assert_eq!(fan(engine, &client), 0, "no cogs, the fan stays still");
        let t = on_pin(
            engine,
            &mut client,
            "elem2_smallgear",
            "elem2_wind_pin_high_multi",
            PIN_HIGH,
        );
        assert!(
            said(&t, "You should stop the machine before you try that."),
            "{:?}",
            t.messages
        );
        let t = at_fan(engine, &mut client, "elem2_air_lever", FAN_LEVER);
        assert!(
            said(&t, "The machine grinds to a standstill."),
            "{:?}",
            t.messages
        );

        // The big cog only fits the long pin.
        let t = on_pin(
            engine,
            &mut client,
            "elem2_biggear",
            "elem2_wind_pin_high_multi",
            PIN_HIGH,
        );
        assert!(said(&t, "The big cog won't fit here."), "{:?}", t.messages);
        let t = on_pin(
            engine,
            &mut client,
            "elem2_biggear",
            "elem2_wind_pin_low_multi",
            PIN_LOW,
        );
        assert!(said(&t, "The big cog won't fit here."), "{:?}", t.messages);
        assert_eq!(held(engine, &client, "elem2_biggear"), 1);

        // Wrong: the small cog on the long pin, the fan sucks.
        let t = on_pin(
            engine,
            &mut client,
            "elem2_smallgear",
            "elem2_wind_pin_left_multi",
            PIN_LEFT,
        );
        assert!(
            said(&t, "You put the small cog onto the shaft."),
            "{:?}",
            t.messages
        );
        assert_eq!(cog(engine, &client, 3), 1);
        let t = at_fan(engine, &mut client, "elem2_air_lever", FAN_LEVER);
        assert!(
            said(
                &t,
                "The fan is sucking, but it really needs to blow instead."
            ),
            "{:?}",
            t.messages
        );
        assert!(said(&t, "The machine starts rumbling."), "{:?}", t.messages);
        assert_eq!(fan(engine, &client), 2);
        let t = at_fan(engine, &mut client, "elem2_wind_pin_left_multi", PIN_LEFT);
        assert!(
            said(&t, "You should stop the machine before you try that."),
            "{:?}",
            t.messages
        );
        at_fan(engine, &mut client, "elem2_air_lever", FAN_LEVER);
        assert_eq!(running(engine, &client), 0);

        // Take it back, then the right layout.
        let t = at_fan(engine, &mut client, "elem2_wind_pin_left_multi", PIN_LEFT);
        assert!(said(&t, "You take the small cog."), "{:?}", t.messages);
        assert_eq!(cog(engine, &client, 3), 0);
        on_pin(
            engine,
            &mut client,
            "elem2_smallgear",
            "elem2_wind_pin_high_multi",
            PIN_HIGH,
        );
        let t = on_pin(
            engine,
            &mut client,
            "elem2_medgear",
            "elem2_wind_pin_low_multi",
            PIN_LOW,
        );
        assert!(
            said(&t, "You put the medium-sized cog onto the shaft."),
            "{:?}",
            t.messages
        );
        let t = on_pin(
            engine,
            &mut client,
            "elem2_biggear",
            "elem2_wind_pin_left_multi",
            PIN_LEFT,
        );
        assert!(
            said(&t, "You put the big cog onto the shaft."),
            "{:?}",
            t.messages
        );
        // Every pin now holds a cog: another one stays in the pack (2011-08 recording).
        give(engine, &client, 5, "elem2_smallgear");
        for (pin, at) in [
            ("elem2_wind_pin_high_multi", PIN_HIGH),
            ("elem2_wind_pin_low_multi", PIN_LOW),
            ("elem2_wind_pin_left_multi", PIN_LEFT),
        ] {
            let t = on_pin(engine, &mut client, "elem2_smallgear", pin, at);
            assert!(
                said(&t, "There's something on the shaft already."),
                "{pin}: {:?} {:?}",
                t.messages,
                t.texts
            );
            assert_eq!(held(engine, &client, "elem2_smallgear"), 1, "{pin}");
        }
        // The low cog comes off again from beside the machine.
        let t = at_fan(engine, &mut client, "elem2_wind_pin_low_multi", PIN_LOW);
        assert!(
            said(&t, "You take the medium-sized cog."),
            "{:?}",
            t.messages
        );
        on_pin(
            engine,
            &mut client,
            "elem2_medgear",
            "elem2_wind_pin_low_multi",
            PIN_LOW,
        );
        assert_eq!(
            (
                cog(engine, &client, 1),
                cog(engine, &client, 2),
                cog(engine, &client, 3)
            ),
            (1, 2, 3)
        );

        // The blue bar waits at the cogs; the fan blows; stopping it primes the bar.
        set_field(engine, &client, JIG_POS, 3);
        set_field(engine, &client, JIG_STATE, 4);
        let t = at_fan(engine, &mut client, "elem2_air_lever", FAN_LEVER);
        assert!(said(&t, "The fan starts to blow."), "{:?}", t.messages);
        assert!(said(&t, "The machine starts rumbling."), "{:?}", t.messages);
        assert_eq!(fan(engine, &client), 1);
        assert_eq!(
            field(engine, &client, JIG_STATE),
            4,
            "not primed while it runs"
        );
        let t = at_fan(engine, &mut client, "elem2_air_lever", FAN_LEVER);
        assert!(
            said(&t, "The machine grinds to a standstill."),
            "{:?}",
            t.messages
        );
        assert_eq!(field(engine, &client, JIG_STATE), 5, "the bar is primed");

        let want = id(engine, "npc", "elem2_cart_npc");
        let cart = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("the jig cart is spawned");
        tele(engine, &mut client, OPENING, CRANE_LEVEL);
        talk_to(&mut client, cart);
        let t = watch(engine, &mut client, 8);
        assert!(said(&t, "You take the primed bar."), "{:?}", t.messages);
        assert_eq!(held(engine, &client, "elem_primed_bar"), 1);
        assert_eq!(field(engine, &client, JIG_STATE), 0, "the cart is empty");
    });
}

const EXTRACTOR_LEVEL: u8 = 0;
/// The right leaf of the Mind door on level 0.
const MIND_DOOR: (u16, u16) = (1952, 5150);
const GUN: (u16, u16) = (1962, 5148);
const HAT: (u16, u16) = (1962, 5150);
const CRAFTING: usize = 12;
const MIND_JIG: &str = "elemental_quest_2_mind_jig";

/// Reads a cache varbit's value out of its base varp (our own varbit lookup is by bits: the mind jig
/// is bits 15 to 16 of `elemental_quest_2_bits_2`).
fn mind_jig(engine: &Engine, client: &HarnessClient) -> i32 {
    (var(engine, client, "elemental_quest_2_bits_2") >> 15) & 3
}

fn at_extractor(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    stand_by(engine, client, at, EXTRACTOR_LEVEL);
    search(engine, client, loc, at, 12)
}

/// The client draws the gun with its "Take-from" option, the cogs, the fan and the mended pipe from
/// `elemental_quest_2_bits_2`, so it must be sent that varp.
#[test]
fn the_client_is_told_of_the_bar_in_the_gun() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_sent");
        qualified(engine, &client);
        give(engine, &client, 0, "elem_primed_bar");
        stand_by(engine, &mut client, GUN, EXTRACTOR_LEVEL);
        settle(engine, &mut client, 2);
        let slot = slot_of(engine, &client, "elem_primed_bar");
        let (bar, gun) = (
            id(engine, "obj", "elem_primed_bar"),
            id(engine, "loc", "elem_extractor_gun"),
        );
        client.op_loc_t(GUN.0, GUN.1, gun, BACKPACK, slot as u16, bar);
        let bits_2 = id(engine, "varp", "elemental_quest_2_bits_2").g2();
        let mut sent = Vec::new();
        for _ in 0..8 {
            engine.tick();
            sent.extend(rs_test::server::varps(&client.packets()));
        }
        assert_eq!(mind_jig(engine, &client), 1, "the bar is under the gun");
        assert!(
            sent.iter().any(|&(v, n)| v == bits_2 && (n >> 15) & 3 == 1),
            "the client is told: {sent:?}"
        );
    });
}

/// The extractor: a primed bar under the gun, 20 Magic for the hat, the shock, the mind bar; then
/// the Beaten book at the workbench makes the helmet and completes the quest, the Slashed book the
/// shield.
#[test]
fn the_mind_bar_is_made_and_the_helm_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_mind");
        qualified(engine, &client);
        let _ = MIND_JIG;
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            rs_test::life::set(p, 99 * rs_test::life::SCALE);
        }
        give(engine, &client, 0, "elem_primed_bar");
        give(engine, &client, 1, "elemental_workshop_helm_book");
        give(engine, &client, 2, "elemental_workshop_shield_book_slashed");
        give(engine, &client, 3, "elem_mind_bar");
        set_var(engine, &client, "elemental_quest_2_bits", 1);

        // Other items, and the finished bar, are refused or already charged.
        give(engine, &client, 4, "hammer");
        stand_by(engine, &mut client, GUN, EXTRACTOR_LEVEL);
        let t = use_on(engine, &mut client, "hammer", "elem_extractor_gun", GUN, 8);
        assert!(
            said(&t, "I don't think the device is made for that."),
            "{:?} {:?}",
            t.messages,
            t.texts
        );
        let t = use_on(
            engine,
            &mut client,
            "elem_mind_bar",
            "elem_extractor_gun",
            GUN,
            8,
        );
        assert!(
            said(&t, "The bar is fully charged."),
            "{:?} {:?}",
            t.messages,
            t.texts
        );

        // Nothing under the gun: the hat shocks and costs 40 to 100 life points.
        let full = rs_test::life::get(engine, client.pid);
        let t = at_extractor(engine, &mut client, "elem_extractor_hat", HAT);
        let lost = full - rs_test::life::get(engine, client.pid);
        assert!(
            (40..=100).contains(&lost),
            "lost {lost} life points {:?}",
            t.messages
        );
        assert_eq!(mind_jig(engine, &client), 0);
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            rs_test::life::set(p, 99 * rs_test::life::SCALE);
        }

        // The primed bar under the gun, then the hat: the bar turns to a mind bar and Magic drops 20.
        let t = use_on(
            engine,
            &mut client,
            "elem_primed_bar",
            "elem_extractor_gun",
            GUN,
            8,
        );
        assert!(
            said(&t, "You place the primed bar under the device."),
            "{:?} {:?}",
            t.messages,
            t.texts
        );
        assert_eq!(held(engine, &client, "elem_primed_bar"), 0);
        assert_eq!(mind_jig(engine, &client), 1);
        let t = at_extractor(engine, &mut client, "elem_extractor_hat", HAT);
        assert!(said(&t, "You feel magically weakened."), "{:?}", t.messages);
        assert_eq!(mind_jig(engine, &client), 2);
        assert!(engine.harness_player(client.pid).unwrap().stats.levels[MAGIC] < 20);

        // Under 20 Magic the chair is refused.
        let t = at_extractor(engine, &mut client, "elem_extractor_hat", HAT);
        assert!(
            said(
                &t,
                "You must have a Magic level of 20 and above to use the device."
            ),
            "{:?}",
            t.messages
        );

        // Taking the mind bar from the gun.
        let before = held(engine, &client, "elem_mind_bar");
        stand_by(engine, &mut client, GUN, EXTRACTOR_LEVEL);
        search(engine, &mut client, "elem_extractor_gun", GUN, 8);
        assert_eq!(held(engine, &client, "elem_mind_bar"), before + 1);
        assert_eq!(mind_jig(engine, &client), 0);

        // The Slashed book (no Beaten book) makes the shield. This goes first: the helmet's
        // completion scroll holds the interface open.
        let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
        {
            let book = id(engine, "obj", "elemental_workshop_helm_book");
            let p = engine.harness_player_mut(client.pid).unwrap();
            p.invs.get_mut(&inv).unwrap().delete(book, 1);
        }
        give(engine, &client, 5, "elem_mind_bar");
        stand_by(engine, &mut client, WORKBENCH, 0);
        let smithing = engine.harness_player(client.pid).unwrap().stats.xp[SMITHING];
        use_on(
            engine,
            &mut client,
            "elem_mind_bar",
            "elemental_workshop_workbench",
            WORKBENCH,
            10,
        );
        assert_eq!(held(engine, &client, "elemental_mind_shield"), 1);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[SMITHING],
            smithing + 300,
            "30 Smithing xp for the shield"
        );
        give(engine, &client, 1, "elemental_workshop_helm_book");

        // The workbench: the Beaten book makes the helmet and completes the quest.
        let (smithing, crafting) = {
            let p = engine.harness_player(client.pid).unwrap();
            (p.stats.xp[SMITHING], p.stats.xp[CRAFTING])
        };
        stand_by(engine, &mut client, WORKBENCH, 0);
        let t = use_on(
            engine,
            &mut client,
            "elem_mind_bar",
            "elemental_workshop_workbench",
            WORKBENCH,
            10,
        );
        assert!(
            said(
                &t,
                "Following the instructions in the book you make a mind helm."
            ),
            "{:?} {:?}",
            t.messages,
            t.texts
        );
        assert_eq!(held(engine, &client, "elem_mind_helm"), 1);
        assert_eq!(bits(engine, &client) & 31, 11, "complete");
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.stats.xp[SMITHING], smithing + 75_000);
        assert_eq!(p.stats.xp[CRAFTING], crafting + 75_000);

        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

/// The tiles a walking player reaches from `from` on one level, within the map square of `from`.
fn reachable(from: (u16, u16), level: u8) -> std::collections::HashSet<(u16, u16)> {
    let mut seen = std::collections::HashSet::from([from]);
    let mut open = vec![from];
    let base = (from.0 & !63, from.1 & !63);
    while let Some((x, z)) = open.pop() {
        for (dx, dz) in [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)] {
            let at = (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            );
            if (base.0..base.0 + 64).contains(&at.0)
                && (base.1..base.1 + 64).contains(&at.1)
                && rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && walkable(at.0, level, at.1)
                && seen.insert(at)
            {
                open.push(at);
            }
        }
    }
    seen
}

/// Ops a stair from a tile that reaches it, and returns where the player lands.
fn climb(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: &str,
    at: (u16, u16),
    level: u8,
    shape: (u8, u8, u8, i8),
) -> (u16, u8, u16) {
    stand_in_reach(engine, client, at, level, shape);
    search(engine, client, op, at, 5);
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    assert!(
        walkable(c.x(), c.y(), c.z()),
        "{op} lands on a walkable tile: {} {} {}",
        c.x(),
        c.y(),
        c.z()
    );
    (c.x(), c.y(), c.z())
}

/// Every floor of the second workshop is reached and left by its own stairs, on foot.
#[test]
fn the_stairs_join_the_hatch_to_every_floor() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_stairs");
        qualified(engine, &client);
        set_var(engine, &client, "elemental_quest_2_bits", 1 | HATCH_OPEN);
        let c = &mut client;
        let two = |angle| (2, 2, angle, 10);
        let beside = |seen: &std::collections::HashSet<(u16, u16)>, (x, z): (u16, u16)| {
            [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
                .iter()
                .any(|t| seen.contains(t))
        };

        // Hatch: down to the main floor, from which the stairwell and both gantry stairs are walked to.
        let (x, y, z) = climb(engine, c, "elem2_stairs_door", HATCH, 0, two(0));
        assert_eq!(y, 2);
        let main = reachable((x, z), 2);
        for goal in [(1949, 5149), (1958, 5159), (1948, 5158)] {
            assert!(
                beside(&main, goal),
                "main floor reaches {goal:?} from {x} {z}"
            );
        }

        // Back up to the first workshop.
        let (_, y, _) = climb(engine, c, "elem2_stairs1", (1953, 5154), 2, two(0));
        assert_eq!(y, 0);

        // Gantry stairs: up, along the walkway to the broken piping's side, and down.
        for (stair, angle) in [((1949, 5149), 0), ((1958, 5159), 2)] {
            let (x, y, z) = climb(engine, c, "elem_gantry_stairs", stair, 2, (1, 1, angle, 10));
            assert_eq!(y, 3);
            assert!(
                reachable((x, z), 3).contains(&(1953, 5167)),
                "the walkway reaches the pipe from {x} {z}"
            );
            let (x, y, z) = climb(
                engine,
                c,
                "elem_gantry_stairs_top",
                stair,
                3,
                (1, 1, angle, 10),
            );
            assert_eq!(y, 2);
            assert!(main.contains(&(x, z)), "back on the main floor at {x} {z}");
        }

        // Stairwell: down to the extractor room and up again.
        let (dx, y, dz) = climb(
            engine,
            c,
            "elem2_stairs_door_open_no_hatch",
            (1948, 5158),
            2,
            two(0),
        );
        assert_eq!(y, 0);
        assert_eq!(
            (dx, dz),
            (1947, 5159),
            "the stairwell's foot, as the 2011 minimap has it"
        );
        let (x, y, z) = climb(engine, c, "elem2_stairs2", (1948, 5159), 0, two(2));
        assert_eq!(y, 2);
        assert!(main.contains(&(x, z)), "back on the main floor at {x} {z}");
        assert_eq!(
            (x, z),
            (1950, 5158),
            "the stairwell's head, as the 2011 minimap has it"
        );

        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

// The whole quest, from the bookcase to the reward.
const STAIRS_TOP: (u16, u16) = (2710, 3497);
const FURNACE: (u16, u16) = (2725, 9874);
/// The first workshop as Elemental Workshop I leaves it (`%elemental_workshop_bits`): book read
/// and cut, entered, both valves, the wheel turning, the bellows mended and blowing, the furnace
/// lit, the quest complete.
const EW1_DONE: i32 = (1 << 1)
    | (1 << 2)
    | (1 << 3)
    | (1 << 4)
    | (1 << 5)
    | (1 << 6)
    | (1 << 7)
    | (1 << 9)
    | (1 << 13)
    | EW1_COMPLETE;

fn here(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// Moves to the nearest tile about `at` that `ok` takes, only if it can be walked to from where
/// the player stands.
fn walk_where(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (x, z): (u16, u16),
    span: std::ops::RangeInclusive<i16>,
    ok: impl Fn(u16, u8, u16) -> bool,
) {
    let (px, level, pz) = here(engine, client);
    let seen = reachable((px, pz), level);
    let mut tiles: Vec<(i16, i16)> = span
        .clone()
        .flat_map(|dx| span.clone().map(move |dz| (dx, dz)))
        .collect();
    tiles.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    let to = tiles
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| seen.contains(&(ax, az)) && ok(ax, level, az))
        .unwrap_or_else(|| panic!("no walk from ({px}, {pz}) on level {level} to ({x}, {z})"));
    tele(engine, client, to, level);
}

fn walk_by(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16)) {
    walk_where(engine, client, at, -2..=2, |x, _, z| (x, z) != at);
}

fn walk_in_reach(
    engine: &mut Engine,
    client: &mut HarnessClient,
    at: (u16, u16),
    (width, length, angle, shape): (u8, u8, u8, i8),
) {
    walk_where(engine, client, at, -4..=6, |x, level, z| {
        rsmod::has_arrived(level, x, z, at.0, at.1, width, length, 1, angle, shape, 0)
    });
}

/// Walks to the nearest tile that is next to a `size` square and sees it: where an approach trigger
/// with range 1 runs.
fn walk_in_sight(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16), size: u8) {
    walk_where(engine, client, at, -2..=6, |x, level, z| {
        let near = |p: u16, base: u16| p + 1 >= base && p <= base + size as u16;
        near(x, at.0)
            && near(z, at.1)
            && rsmod::has_line_of_sight(
                level,
                x,
                z,
                at.0,
                at.1,
                1,
                1,
                size,
                size,
                rsmod::rsmod::flag::collision_flag::CollisionFlag::Player as u32,
            )
    });
}

fn walk_search(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    walk_by(engine, client, at);
    search(engine, client, loc, at, 12)
}

fn walk_use(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    at: (u16, u16),
) -> Conversation {
    walk_by(engine, client, at);
    use_on(engine, client, obj, loc, at, 10)
}

/// Walks to a stair or hatch, takes it, and asserts the level it leaves the player on.
fn take_stairs(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: &str,
    at: (u16, u16),
    shape: (u8, u8, u8, i8),
    to: u8,
) {
    walk_in_reach(engine, client, at, shape);
    search(engine, client, op, at, 6);
    assert_eq!(here(engine, client).1, to, "{op} at {at:?}");
}

fn spawned(engine: &Engine, name: &str) -> Vec<(rs_util::Nid, u16, u16)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .collect()
}

/// Mines an elemental rock, kills what rises, takes its ore and smelts it with four coal.
fn mine_and_smelt(engine: &mut Engine, client: &mut HarnessClient) {
    let (px, level, pz) = here(engine, client);
    let seen = reachable((px, pz), level);
    let (rock, rx, rz) = spawned(engine, "elem1_qip_earth_elemental_rock_version_rock")
        .into_iter()
        .find(|&(_, x, z)| {
            [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
                .iter()
                .any(|t| seen.contains(t))
        })
        .expect("an elemental rock that can be walked to");
    walk_by(engine, client, (rx, rz));
    talk_to(client, rock);
    watch(engine, client, 6);
    let (nid, ..) = spawned(engine, "elem1_qip_earth_elemental_rock_version")
        .into_iter()
        .next()
        .expect("the elemental rises");

    let mut fell = None;
    for tick in 0..200 {
        let Some(n) = engine.get_npc_mut(nid) else {
            break;
        };
        let c = n.npc.pathing.coord;
        let stats = &mut n.npc.stats.levels;
        let gone = stats[rs_pack::types::NpcStat::Hitpoints as usize] == 0;
        stats[rs_pack::types::NpcStat::Hitpoints as usize] =
            stats[rs_pack::types::NpcStat::Hitpoints as usize].min(1);
        stats[rs_pack::types::NpcStat::Defence as usize] = 1;
        if gone {
            fell = Some((c.x(), c.z()));
        }
        if tick % 6 == 0 {
            let mut p = ClientPacket::new();
            p.p1_alt2(0).p2_alt3(nid.int());
            client.send(ClientProt::OpNpc2, &p.finish());
        }
        engine.tick();
        client.packets();
        if fell.is_some() {
            break;
        }
    }
    let fell = fell.expect("the elemental is killed");
    settle(engine, client, 8);
    let ore = id(engine, "obj", "elemental_workshop_ore");
    let mut p = ClientPacket::new();
    p.p2_alt1(ore.int())
        .p2_alt2(fell.1 as i32)
        .p1(0)
        .p2(fell.0 as i32);
    client.send(ClientProt::OpObj3, &p.finish());
    settle(engine, client, 6);
    assert_eq!(held(engine, client, "elemental_workshop_ore"), 1, "the ore");
    walk_use(
        engine,
        client,
        "elemental_workshop_ore",
        "elemental_workshop_furnace",
        FURNACE,
    );
    assert_eq!(held(engine, client, "elemental_workshop_ore"), 0);
}

/// Uses the backpack's `obj` on an npc (`OPNPCT`).
fn use_on_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    nid: rs_util::Nid,
) -> Conversation {
    let slot = slot_of(engine, client, obj);
    let mut p = ClientPacket::new();
    p.p2_alt2(id(engine, "obj", obj).int())
        .p2_alt2(slot)
        .p2_alt1(nid.int())
        .p4_alt3(BACKPACK)
        .p1_alt2(0);
    client.send(ClientProt::OpNpcT, &p.finish());
    watch(engine, client, 10)
}

/// The jig cart, wherever it stands, walked to.
fn walk_to_cart(engine: &mut Engine, client: &mut HarnessClient) -> rs_util::Nid {
    let (nid, x, z) = spawned(engine, "elem2_cart_npc")[0];
    assert_eq!((x, z), CART, "the cart is on the track");
    walk_in_sight(engine, client, CART, 1);
    nid
}

/// From the bookcase to the reward through the real triggers: no quest stage is set, every quest
/// item comes from its source (the pickaxe, hammer and coal are brought along) and every room is
/// walked into by its own stairs. Only the skills and Elemental Workshop I are given.
#[test]
fn the_quest_plays_from_the_book_to_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "q94_whole");
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            for skill in 0..p.stats.levels.len() {
                p.stats.levels[skill] = 99;
                p.stats.base_levels[skill] = 99;
                p.stats.xp[skill] = 130_344_310;
            }
            rs_test::life::set(p, 99 * rs_test::life::SCALE);
        }
        set_var(engine, &client, "elemental_workshop_bits", EW1_DONE);
        give(engine, &client, 0, "bronze_pickaxe");
        give(engine, &client, 1, "hammer");
        for slot in 2..10 {
            give(engine, &client, slot, "coal");
        }
        let c = &mut client;
        let two = |angle| (2, 2, angle, 10);

        // The book, the scroll, the key.
        bookcase(engine, c);
        read(engine, c, "elemental_workshop_helm_book");
        read(engine, c, "elemental_workshop_2_note");
        stand_by(engine, c, STAIRS_TOP, 0); // overland to Seers' Village
        search(
            engine,
            c,
            "elemental_workshop_spiralstairstop",
            STAIRS_TOP,
            6,
        );
        assert!(here(engine, c).2 > 9800, "down in the workshop");
        walk_search(engine, c, "elemental_workshop_2_boiler_multi", BOILER);
        assert_eq!(held(engine, c, "elemental_workshop_2_key"), 1);
        walk_use(
            engine,
            c,
            "elemental_workshop_2_key",
            "elem2_stairs_door",
            HATCH,
        );
        assert_ne!(bits(engine, c) & HATCH_OPEN, 0);

        // Two bars: one for the claw, one for the jig.
        mine_and_smelt(engine, c);
        mine_and_smelt(engine, c);
        assert_eq!(held(engine, c, "elemental_workshop_bar"), 2);

        // Down the hatch for the schematic, up again to smith the claw.
        take_stairs(engine, c, "elem2_stairs_door", HATCH, two(0), 2);
        assert_eq!(here(engine, c), (1955, 2, 5155), "the hatch's lower end");
        walk_by(engine, c, CRATE);
        let loc = id(engine, "loc", "elem2_maintenance_book_crate");
        let mut p = ClientPacket::new();
        p.p2_alt1(CRATE.1 as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(CRATE.0 as i32);
        c.send(ClientProt::OpLoc1, &p.finish());
        converse(engine, c, &["Crane schematic."], 30);
        take_stairs(engine, c, "elem2_stairs1", (1953, 5154), two(0), 0);
        assert_eq!(here(engine, c), (2720, 0, 9892), "beside the hatch");
        walk_use(
            engine,
            c,
            "elemental_workshop_bar",
            "elemental_workshop_workbench",
            WORKBENCH,
        );
        assert_eq!(held(engine, c, "elem_broken_finger"), 1);
        take_stairs(engine, c, "elem2_stairs_door", HATCH, two(0), 2);

        // The claw onto the crane.
        walk_search(engine, c, "elem2_fire_lever_2", CLAW_LEVER);
        let name = crane_name(engine, c);
        walk_in_sight(engine, c, CRANE, 5);
        use_on(engine, c, "elem_broken_finger", &name, CRANE, 6);
        assert_eq!(field(engine, c, FIRE_STATE), 1, "the crane is mended");
        walk_search(engine, c, "elem2_fire_lever_2", CLAW_LEVER);

        // A bar onto the cart, through the lava and back.
        let cart = walk_to_cart(engine, c);
        use_on_npc(engine, c, "elemental_workshop_bar", cart);
        assert_eq!(field(engine, c, JIG_STATE), 1, "the bar is on the cart");
        assert_eq!(held(engine, c, "elemental_workshop_bar"), 0);
        for lever in [
            "claw", "claw", "rotate", "claw", "claw", "rotate", "claw", "claw",
        ] {
            if lever == "claw" {
                walk_search(engine, c, "elem2_fire_lever_2", CLAW_LEVER);
            } else {
                walk_search(engine, c, "elem2_fire_lever_1", ROTATE_LEVER);
            }
        }
        assert_eq!(field(engine, c, JIG_STATE), 2, "a hot bar on the cart");
        walk_search(engine, c, "elem2_lever_3way", JIG_LEVER);
        assert_eq!(field(engine, c, JIG_POS), 1, "under the press");

        // The press: pipes joined upstairs, the lever below.
        take_stairs(
            engine,
            c,
            "elem_gantry_stairs",
            (1949, 5149),
            (1, 1, 0, 10),
            3,
        );
        walk_search(engine, c, "elem2_press_junction_box", JUNCTION_BOX);
        click(engine, c, TOP_A, BOT_3);
        click(engine, c, TOP_B, TOP_C);
        click(engine, c, BOT_1, BOT_2);
        c.if_button(1, (PIPES_UI << 16) | CLOSE_WIN, 0xFFFF, TypeId::NULL);
        converse(engine, c, &[], 30);
        take_stairs(
            engine,
            c,
            "elem_gantry_stairs_top",
            (1949, 5149),
            (1, 1, 0, 10),
            2,
        );
        walk_search(engine, c, "elem2_earth_lever_1", PRESS_LEVER);
        assert_eq!(field(engine, c, JIG_STATE), 3, "a flat bar");
        walk_search(engine, c, "elem2_lever_3way", JIG_LEVER);
        assert_eq!(field(engine, c, JIG_POS), 2, "at the tank");

        // The crates of both floors: the pipe and the cogs. Then the piping upstairs.
        for level in [2u8, 3] {
            if level == 3 {
                take_stairs(
                    engine,
                    c,
                    "elem_gantry_stairs",
                    (1949, 5149),
                    (1, 1, 0, 10),
                    3,
                );
            }
            for (n, (at, l)) in CRATES.iter().enumerate() {
                if *l == level {
                    walk_search(
                        engine,
                        c,
                        &format!("elemental_workshop_2_box_{}", n + 1),
                        *at,
                    );
                }
            }
        }
        for obj in [
            "elem2_spare_pipe",
            "elem2_smallgear",
            "elem2_medgear",
            "elem2_biggear",
        ] {
            assert_eq!(held(engine, c, obj), 1, "{obj} from the crates");
        }
        walk_where(engine, c, PIPING, -2..=0, |x, _, z| {
            (x, z) == (PIPING.0, PIPING.1 - 1)
        });
        use_on(
            engine,
            c,
            "elem2_spare_pipe",
            "elemental_piping_blue_broken_multi",
            PIPING,
            6,
        );
        assert_eq!(field(engine, c, (28, 1)), 1, "the piping is mended");
        take_stairs(
            engine,
            c,
            "elem_gantry_stairs_top",
            (1949, 5149),
            (1, 1, 0, 10),
            2,
        );

        // Cooling: door, rack in, door, water in and out, door, rack out, door.
        for (loc, at) in [
            ("elem2_water_lever", WATER_LEVER),
            ("elem2_corkscrew", CORKSCREW),
            ("elem2_corkscrew", CORKSCREW),
            ("elem2_water_lever", WATER_LEVER),
            ("elem2_valve_1", VALVE_1),
            ("elem2_valve_2", VALVE_2),
            ("elem2_water_lever", WATER_LEVER),
            ("elem2_corkscrew", CORKSCREW),
            ("elem2_corkscrew", CORKSCREW),
            ("elem2_water_lever", WATER_LEVER),
        ] {
            walk_where(engine, c, at, -1..=0, |x, _, z| (x, z) == (at.0, at.1 - 1));
            search(engine, c, loc, at, 10);
        }
        assert_eq!(field(engine, c, JIG_STATE), 4, "a blue bar");
        walk_search(engine, c, "elem2_lever_3way", JIG_LEVER);
        assert_eq!(field(engine, c, JIG_POS), 3, "at the cogs");

        // The cogs and the fan.
        walk_in_reach(engine, c, PIN_HIGH, pin_shape("elem2_wind_pin_high_multi"));
        use_on(
            engine,
            c,
            "elem2_smallgear",
            "elem2_wind_pin_high_multi",
            PIN_HIGH,
            6,
        );
        walk_by(engine, c, PIN_LOW);
        use_on(
            engine,
            c,
            "elem2_medgear",
            "elem2_wind_pin_low_multi",
            PIN_LOW,
            6,
        );
        walk_in_reach(engine, c, PIN_LEFT, pin_shape("elem2_wind_pin_left_multi"));
        use_on(
            engine,
            c,
            "elem2_biggear",
            "elem2_wind_pin_left_multi",
            PIN_LEFT,
            6,
        );
        walk_search(engine, c, "elem2_air_lever", FAN_LEVER);
        walk_search(engine, c, "elem2_air_lever", FAN_LEVER);
        assert_eq!(field(engine, c, JIG_STATE), 5, "the bar is primed");
        let cart = walk_to_cart(engine, c);
        talk_to(c, cart);
        watch(engine, c, 8);
        assert_eq!(held(engine, c, "elem_primed_bar"), 1);

        // The extractor downstairs.
        take_stairs(
            engine,
            c,
            "elem2_stairs_door_open_no_hatch",
            (1948, 5158),
            two(0),
            0,
        );
        // The Mind door between the stairwell and the extractor.
        walk_in_reach(engine, c, MIND_DOOR, (0, 0, 0, 0));
        search(engine, c, "elem2_door_mind", MIND_DOOR, 6);
        walk_use(engine, c, "elem_primed_bar", "elem_extractor_gun", GUN);
        walk_search(engine, c, "elem_extractor_hat", HAT);
        assert_eq!(mind_jig(engine, c), 2, "the bar is charged");
        walk_search(engine, c, "elem_extractor_gun", GUN);
        assert_eq!(held(engine, c, "elem_mind_bar"), 1);

        // Up to the workbench.
        take_stairs(engine, c, "elem2_stairs2", (1948, 5159), two(2), 2);
        take_stairs(engine, c, "elem2_stairs1", (1953, 5154), two(0), 0);
        let (smithing, crafting) = {
            let p = engine.harness_player(c.pid).unwrap();
            (p.stats.xp[SMITHING], p.stats.xp[CRAFTING])
        };
        let t = walk_use(
            engine,
            c,
            "elem_mind_bar",
            "elemental_workshop_workbench",
            WORKBENCH,
        );
        assert_eq!(held(engine, c, "elem_mind_helm"), 1);
        assert_eq!(bits(engine, c) & 31, 11, "complete");
        assert!(
            t.texts
                .iter()
                .any(|s| s.contains("Ability to make and equip"))
                && t.texts
                    .iter()
                    .any(|s| s.contains("elemental mind equipment")),
            "the scroll: {:?}",
            t.texts
        );
        let p = engine.harness_player(c.pid).unwrap();
        assert_eq!(p.stats.xp[SMITHING], smithing + 75_000);
        assert_eq!(p.stats.xp[CRAFTING], crafting + 75_000);

        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

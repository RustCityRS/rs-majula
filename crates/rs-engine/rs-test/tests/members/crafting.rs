//! Crafting from 289, at 2011's spinning wheels, furnaces and potter's wheels.
//!
//! An item used on a loc goes as the client sends it (OPLOCT `p2_alt2(obj)
//! p2_alt2(slot) p2(z) p4_alt2(com) p2_alt2(x) p1_alt1(ctrl) p2_alt1(loc)`).
//! Wool on Lumbridge castle's spinning wheel (loc 36970, upstairs) spins a ball
//! of wool for 2.5 xp; a bucket of sand with soda ash on Lumbridge's furnace
//! (loc 45310) makes molten glass for 20 xp; soft clay on the Crafting Guild's
//! potter's wheel (loc 2642) asks in 2011's make-X dialogue (skillmulti2010,
//! 905) and a pot (its first item, a pause button) is shaped for 6.3 xp.
//! 2011's xp counter (varp 1801, in tenths) counts each.
//!
//! A gold bar used on Lumbridge's furnace opens 2011's gold jewellery
//! interface (crafting_gold, 446) with each item the moulds and gems held can
//! make in its model (IF_SETOBJECT `p4_alt1(com) p4_alt3(count) p2(obj)`) and its
//! button shown (IF_SETHIDE `p4_alt3(com) p1_alt2(hidden)`); a button's Make 1
//! (IF_BUTTON1 `p4(com) p2_alt3(obj) p2_alt1(slot)`) makes a sapphire ring for 40
//! xp. A silver bar opens 2011's silver casting (438): the Saradomin symbol's
//! row with its mould, the Zamorak symbol's "You need a ... mould" without;
//! Make All casts as many symbols as the bars make, 50 xp each. A ball of wool
//! on a gold amulet (IF_BUTTONT `p4(com) p2_alt1(slot) p2_alt1(slot) p2_alt2(obj)
//! p4_alt1(com) p2(obj)`) strings it for 4 xp.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
#[cfg(since_647)]
use rs_test::names::com;
use rs_test::runner;
#[cfg(since_647)]
use rs_test::server;
use rs_ver::TypeId;
#[cfg(all(since_647, before_742))]
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};
use std::sync::Mutex;

const CRAFTING: usize = 12;
#[cfg(since_647)]
const XP_COUNTER: u16 = 1801;
#[cfg(since_647)]
const NONE: i32 = 0xFFFF;
/// skillmulti2010's first item.
#[cfg(all(since_647, before_742))]
fn first_item() -> i32 {
    com("skillmulti2010:a")
}

/// Lumbridge's furnace, 2011's (loc 45310), and the tile it is used from.
#[cfg(since_647)]
const FURNACE: (u16, u16, u16) = (45310, 3226, 3256);
#[cfg(since_647)]
const AT_FURNACE: (u16, u8, u16) = (3226, 0, 3255);
/// Where the cases that use no loc start: beside the furnace, or on 530, whose furnace
/// stands elsewhere, Lumbridge's spawn.
#[cfg(all(since_530, before_647))]
const START: (u16, u8, u16) = (3222, 0, 3218);
#[cfg(since_647)]
const START: (u16, u8, u16) = AT_FURNACE;
/// The sapphire ring's model and button, the emerald ring's button.
#[cfg(since_647)]
fn sapphire_ring() -> i32 {
    com("crafting_gold:sapphire_dark1")
}

#[cfg(since_647)]
fn sapphire_ring_make() -> i32 {
    com("crafting_gold:sapphire_ring")
}

#[cfg(since_647)]
fn emerald_ring_make() -> i32 {
    com("crafting_gold:emerald_ring")
}

/// The ring row's "You need a ring mould" layer and its items' layer.
#[cfg(since_647)]
fn ring_mould_text() -> i32 {
    com("crafting_gold:com_17")
}

#[cfg(since_647)]
fn rings() -> i32 {
    com("crafting_gold:com_18")
}

/// The Saradomin symbol's row (its layer, model and button) and the Zamorak
/// symbol's two layers.
#[cfg(since_647)]
fn holy_row() -> i32 {
    com("crafting_silver_casting:com_15")
}

#[cfg(since_647)]
fn holy_model() -> i32 {
    com("crafting_silver_casting:com_17")
}

#[cfg(since_647)]
fn holy_make() -> i32 {
    com("crafting_silver_casting:com_16")
}

#[cfg(since_647)]
fn holy_need() -> i32 {
    com("crafting_silver_casting:com_19")
}

#[cfg(since_647)]
fn unholy_row() -> i32 {
    com("crafting_silver_casting:com_22")
}

#[cfg(since_647)]
fn unholy_need() -> i32 {
    com("crafting_silver_casting:com_26")
}

/// The tiara's row (its layer, model and Make button) and its "You need a tiara mould" layer.
#[cfg(since_647)]
fn tiara_row() -> i32 {
    com("crafting_silver_casting:silvercast_tiara")
}

#[cfg(since_647)]
fn tiara_model() -> i32 {
    com("crafting_silver_casting:silvercast_tiara_model")
}

#[cfg(since_647)]
fn tiara_make() -> i32 {
    com("crafting_silver_casting:com_44")
}

#[cfg(since_647)]
fn tiara_need() -> i32 {
    com("crafting_silver_casting:com_47")
}

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// Logs a crafter in at `(x, level, z)`, a walkable tile the loc is used from,
/// with `objs` in the backpack's first slots.
fn beside(
    engine: &mut Engine,
    name: &str,
    (x, level, z): (u16, u8, u16),
    objs: &[u16],
) -> HarnessClient {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    assert!(
        !rsmod::is_flagged(x, z, level, 0x100 | 0x200000),
        "{x},{z} is walkable"
    );
    engine.harness_telejump(client.pid, x, level, z);
    let player = engine.harness_player_mut(client.pid).unwrap();
    let backpack = player.invs.get_mut(&inv).unwrap();
    for (slot, &o) in objs.iter().enumerate() {
        backpack.set(slot as u16, TypeId::new(o), 1);
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

/// Uses the obj in `slot` on the loc `loc` at `(x, z)` (OPLOCT).
fn use_on(client: &mut HarnessClient, o: u16, slot: i32, (loc, x, z): (u16, u16, u16)) {
    client.op_loc_t(
        x,
        z,
        TypeId::from_int(loc as i32),
        BACKPACK,
        slot as u16,
        TypeId::from_int(o as i32),
    );
}

#[test]
fn wool_on_lumbridge_castle_s_wheel_spins_a_ball_of_wool() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let wool = obj(engine, "wool");
        let ball = obj(engine, "ball_of_wool");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mut client = beside(engine, "spinner", (3209, 1, 3213), &[wool.g2()]);
        let player = engine.harness_player(client.pid).unwrap();
        let xp = player.stats.xp[CRAFTING];
        #[cfg(since_647)]
        let counted = player.vars.get(XP_COUNTER).as_int();

        use_on(&mut client, wool.g2(), 0, (36970, 3209, 3212));
        let said = ticks(engine, &mut client, 8);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(ball), 1, "the game said {said:?}");
        assert_eq!(backpack.total(wool), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 25, "2.5 xp");
        #[cfg(since_647)]
        assert_eq!(player.vars.get(XP_COUNTER).as_int() - counted, 25);
        assert_eq!(said, ["You spin the wool into a nice ball of wool."]);
    });
}

#[cfg(since_647)]
#[test]
fn sand_and_soda_ash_on_lumbridge_s_furnace_make_molten_glass() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let sand = obj(engine, "bucket_sand");
        let ash = obj(engine, "soda_ash");
        let glass = obj(engine, "molten_glass");
        let bucket = obj(engine, "bucket_empty");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mut client = beside(
            engine,
            "glassmaker",
            (3226, 0, 3255),
            &[sand.g2(), ash.g2()],
        );
        let player = engine.harness_player(client.pid).unwrap();
        let xp = player.stats.xp[CRAFTING];
        #[cfg(since_647)]
        let counted = player.vars.get(XP_COUNTER).as_int();

        use_on(&mut client, sand.g2(), 0, (45310, 3226, 3256));
        let said = ticks(engine, &mut client, 8);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(glass), 1, "the game said {said:?}");
        assert_eq!(backpack.total(bucket), 1);
        assert_eq!(backpack.total(sand) + backpack.total(ash), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 200, "20 xp");
        #[cfg(since_647)]
        assert_eq!(player.vars.get(XP_COUNTER).as_int() - counted, 200);
        assert_eq!(
            said,
            ["You heat the sand and soda ash in the furnace to make glass."]
        );
    });
}

#[cfg(since_647)]
#[test]
fn soft_clay_on_a_potter_s_wheel_shapes_a_pot() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let clay = obj(engine, "softclay");
        let pot = obj(engine, "pot_unfired");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let wheel = (2642, 2935, 3289);
        let mut client = beside(engine, "potter", (2935, 0, 3288), &[clay.g2()]);
        let player = engine.harness_player(client.pid).unwrap();
        let xp = player.stats.xp[CRAFTING];

        use_on(&mut client, clay.g2(), 0, wheel);
        let said = ticks(engine, &mut client, 6);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(905),
            "2011's make-X asks which; the game said {said:?}"
        );
        // At 647 the second item: urns come first.
        #[cfg(before_742)]
        let item = com("skillmulti2010:b");
        #[cfg(since_742)]
        let item = com("skillmulti2010:a");
        client.resume_pausebutton(item, NONE as u16);
        let said = ticks(engine, &mut client, 8);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(pot), 1, "the game said {said:?}");
        assert_eq!(backpack.total(clay), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 63, "6.3 xp");
        assert_eq!(said, ["You make the clay into a pot."]);
    });
}

/// Each IF_SETOBJECT as `(com, obj)`.
#[cfg(since_647)]
fn objects(packets: &[(u16, Vec<u8>)]) -> Vec<(i32, u16)> {
    server::objects(packets)
        .into_iter()
        .map(|(c, o)| (c, o as u16))
        .collect()
}

/// Each IF_SETHIDE as `(com, hidden)`: `p4_alt3 com, p1_alt2 hidden`.
#[cfg(since_647)]
fn hides(packets: &[(u16, Vec<u8>)]) -> Vec<(i32, bool)> {
    server::hides(packets)
}

/// What the server sent, packet by packet, and said, over `n` ticks.
#[cfg(since_647)]
type Sent = (Vec<(u16, Vec<u8>)>, Vec<String>);

#[cfg(since_647)]
fn sent_over(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Sent {
    let mut sent = Vec::new();
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
        let packets = client.packets();
        said.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
        sent.extend(packets);
    }
    (sent, said)
}

/// Op `op` (1-4: Make 1, 5, All and X) on the component `com` (IF_BUTTON1-4).
#[cfg(since_647)]
fn button(client: &mut HarnessClient, op: u8, com: i32) {
    client.if_button(op.min(4), com, NONE as u16, TypeId::NULL);
}

#[cfg(since_647)]
#[test]
fn a_gold_bar_on_lumbridge_s_furnace_makes_a_sapphire_ring() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let bar = obj(engine, "gold_bar");
        let mould = obj(engine, "ring_mould");
        let sapphire = obj(engine, "sapphire");
        let ring = obj(engine, "sapphire_ring");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mut client = beside(
            engine,
            "goldsmith",
            AT_FURNACE,
            &[bar.g2(), mould.g2(), sapphire.g2()],
        );
        let player = engine.harness_player_mut(client.pid).unwrap();
        // Level 20, 4,470 xp (in tenths): 40 xp more is no level.
        player.stats.levels[CRAFTING] = 20;
        player.stats.base_levels[CRAFTING] = 20;
        player.stats.xp[CRAFTING] = 44700;
        let xp = player.stats.xp[CRAFTING];
        #[cfg(since_647)]
        let counted = player.vars.get(XP_COUNTER).as_int();

        use_on(&mut client, bar.g2(), 0, FURNACE);
        let (sent, said) = sent_over(engine, &mut client, 6);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(446),
            "2011's gold interface; the game said {said:?}"
        );
        assert!(
            objects(&sent).contains(&(sapphire_ring(), ring.g2())),
            "the sapphire ring in its model; sent {:?}",
            objects(&sent)
        );
        let hidden = hides(&sent);
        assert!(
            hidden.contains(&(ring_mould_text(), true)),
            "a ring mould is held"
        );
        assert!(hidden.contains(&(rings(), false)));
        assert!(
            hidden.contains(&(sapphire_ring_make(), false)),
            "a sapphire is held"
        );
        assert!(hidden.contains(&(emerald_ring_make(), true)), "no emerald");

        button(&mut client, 1, sapphire_ring_make());
        let said = ticks(engine, &mut client, 6);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(ring), 1, "the game said {said:?}");
        assert_eq!(backpack.total(bar) + backpack.total(sapphire), 0);
        assert_eq!(backpack.total(mould), 1);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 400, "40 xp");
        #[cfg(since_647)]
        assert_eq!(player.vars.get(XP_COUNTER).as_int() - counted, 400);
        assert_eq!(said, ["You make a sapphire ring."]);
        assert!(!player.is_interface_open(446), "the interface closes");
    });
}

#[cfg(since_647)]
#[test]
fn a_silver_bar_on_lumbridge_s_furnace_casts_holy_symbols() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let bar = obj(engine, "silver_bar");
        let mould = obj(engine, "holy_symbol_mould");
        let symbol = obj(engine, "nostringstar");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mut client = beside(
            engine,
            "silversmith",
            AT_FURNACE,
            &[bar.g2(), mould.g2(), bar.g2()],
        );
        let player = engine.harness_player_mut(client.pid).unwrap();
        // Level 16, 2,411 xp (in tenths): 100 xp more is no level.
        player.stats.levels[CRAFTING] = 16;
        player.stats.base_levels[CRAFTING] = 16;
        player.stats.xp[CRAFTING] = 24110;
        let xp = player.stats.xp[CRAFTING];

        use_on(&mut client, bar.g2(), 0, FURNACE);
        let (sent, said) = sent_over(engine, &mut client, 6);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(438),
            "2011's silver casting; the game said {said:?}"
        );
        assert!(
            objects(&sent).contains(&(holy_model(), symbol.g2())),
            "the symbol in its row; sent {:?}",
            objects(&sent)
        );
        let hidden = hides(&sent);
        assert!(
            hidden.contains(&(holy_row(), false)),
            "a holy mould is held"
        );
        assert!(hidden.contains(&(holy_need(), true)));
        assert!(hidden.contains(&(unholy_row(), true)), "no unholy mould");
        assert!(hidden.contains(&(unholy_need(), false)));

        button(&mut client, 3, holy_make());
        let said = ticks(engine, &mut client, 10);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(symbol), 2, "the game said {said:?}");
        assert_eq!(backpack.total(bar), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 1000, "50 xp each");
        assert_eq!(
            said,
            [
                // The furnace is Lumbridge's: "Made to Order" (task 114) on the first symbol.
                #[cfg(before_742)]
                "You have completed the Task 'Made to Order' in the Medium Lumbridge/Draynor set!",
                "You make a Holy Symbol of Saradomin",
                "You make a Holy Symbol of Saradomin"
            ],
            "no word of running out"
        );
    });
}

#[test]
fn a_ball_of_wool_strings_a_gold_amulet() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let wool = obj(engine, "ball_of_wool");
        let amulet = obj(engine, "unstrung_gold_amulet");
        let strung = obj(engine, "strung_gold_amulet");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mut client = beside(engine, "stringer", START, &[wool.g2(), amulet.g2()]);
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING];

        use_on_obj(&mut client, (wool.g2(), 0), (amulet.g2(), 1));
        let said = ticks(engine, &mut client, 3);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(strung), 1, "the game said {said:?}");
        assert_eq!(backpack.total(wool) + backpack.total(amulet), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 40, "4 xp");
        assert_eq!(said, ["You put some string on your amulet."]);
    });
}

/// Uses the obj `used` in its slot on the obj `target` in its (IF_BUTTONT).
fn use_on_obj(client: &mut HarnessClient, used: (u16, i32), target: (u16, i32)) {
    client.if_button_t(
        BACKPACK,
        used.1 as u16,
        TypeId::from_int(used.0 as i32),
        BACKPACK,
        target.1 as u16,
        TypeId::from_int(target.0 as i32),
    );
}

/// Logs a crafter in with `objs` at crafting level `level` (and its xp), and
/// returns the client and the crafting xp it starts with.
fn crafter(
    engine: &mut Engine,
    name: &str,
    objs: &[u16],
    level: usize,
    xp: i32,
) -> (HarnessClient, i32) {
    let client = beside(engine, name, START, objs);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[CRAFTING] = level as _;
    player.stats.base_levels[CRAFTING] = level as _;
    player.stats.xp[CRAFTING] = xp as _;
    (client, xp)
}

#[cfg(since_647)]
#[test]
fn a_needle_on_leather_asks_in_2011_s_make_x_and_makes_gloves() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let needle = obj(engine, "needle");
        let thread = obj(engine, "thread");
        let leather = obj(engine, "leather");
        let gloves = obj(engine, "leather_gloves");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let (mut client, xp) = crafter(
            engine,
            "leatherworker",
            &[needle.g2(), thread.g2(), leather.g2(), leather.g2()],
            1,
            0,
        );

        use_on_obj(&mut client, (needle.g2(), 0), (leather.g2(), 2));
        let said = ticks(engine, &mut client, 3);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(905),
            "2011's make-X asks which; the game said {said:?}"
        );
        // The second item, gloves (289's order: body, gloves, boots, ...).
        client.resume_pausebutton(com("skillmulti2010:b"), NONE as u16);
        let said = ticks(engine, &mut client, 6);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(gloves), 1, "the game said {said:?}");
        assert_eq!(backpack.total(leather), 1, "one made");
        assert_eq!(player.stats.xp[CRAFTING] - xp, 138, "13.8 xp");
        let mut said = said;
        said.retain(|m| !rs_test::talk::is_task_line(m));
        assert_eq!(said, ["You make a pair of Leather Gloves."]);
    });
}

#[test]
fn a_chisel_cuts_a_sapphire() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let chisel = obj(engine, "chisel");
        let uncut = obj(engine, "uncut_sapphire");
        let sapphire = obj(engine, "sapphire");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        // Level 20, 4,470 xp: 50 xp more is no level.
        let (mut client, xp) = crafter(engine, "gemcutter", &[chisel.g2(), uncut.g2()], 20, 44700);

        use_on_obj(&mut client, (chisel.g2(), 0), (uncut.g2(), 1));
        let said = ticks(engine, &mut client, 3);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(sapphire), 1, "the game said {said:?}");
        assert_eq!(backpack.total(uncut), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 500, "50 xp");
        assert_eq!(said, ["You cut the Sapphire."]);
    });
}

#[test]
fn studs_on_a_leather_body_make_a_studded_body() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let studs = obj(engine, "studs");
        let body = obj(engine, "leather_armour");
        let studded = obj(engine, "studded_body");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        // Level 41, 22,406 xp.
        let (mut client, xp) = crafter(engine, "studder", &[studs.g2(), body.g2()], 41, 224060);

        use_on_obj(&mut client, (studs.g2(), 0), (body.g2(), 1));
        let said = ticks(engine, &mut client, 3);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(studded), 1, "the game said {said:?}");
        assert_eq!(backpack.total(studs) + backpack.total(body), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 400, "40 xp");
        assert_eq!(said, ["You make a studded body."]);
    });
}

#[test]
fn a_fire_orb_on_a_battlestaff_makes_a_fire_battlestaff() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let staff = obj(engine, "battlestaff");
        let orb = obj(engine, "fire_orb");
        let fire_staff = obj(engine, "fire_battlestaff");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        // Level 62, 333,804 xp.
        let (mut client, xp) = crafter(engine, "staffmaker", &[orb.g2(), staff.g2()], 62, 3338040);

        use_on_obj(&mut client, (orb.g2(), 0), (staff.g2(), 1));
        let said = ticks(engine, &mut client, 3);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(fire_staff), 1, "the game said {said:?}");
        assert_eq!(backpack.total(staff) + backpack.total(orb), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 1250, "125 xp");
    });
}

#[test]
fn red_and_yellow_dye_make_orange_which_dyes_a_cape() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let red = obj(engine, "reddye");
        let yellow = obj(engine, "yellowdye");
        let orange = obj(engine, "orangedye");
        let black_cape = obj(engine, "black_cape");
        let orange_cape = obj(engine, "orange_cape");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let (mut client, xp) = crafter(
            engine,
            "dyer",
            &[red.g2(), yellow.g2(), black_cape.g2()],
            1,
            0,
        );

        use_on_obj(&mut client, (red.g2(), 0), (yellow.g2(), 1));
        let mut said = ticks(engine, &mut client, 3);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        let slot = (0..28)
            .find(|&s| backpack.get(s).is_some_and(|o| o.obj == orange))
            .unwrap_or_else(|| panic!("an orange dye; the game said {said:?}"));
        use_on_obj(
            &mut client,
            (orange.g2(), slot as i32),
            (black_cape.g2(), 2),
        );
        said.extend(ticks(engine, &mut client, 3));
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(orange_cape), 1, "the game said {said:?}");
        assert_eq!(backpack.total(black_cape) + backpack.total(orange), 0);
        assert_eq!(player.stats.xp[CRAFTING] - xp, 25, "2.5 xp for the cape");
        assert_eq!(
            said,
            [
                "You mix the two dyes and make an orange one.",
                "You dye the black cape orange."
            ]
        );
    });
}

/// 2011's tiara (wiki "Tiara" rev 557884): Crafting 23, a silver bar used on a furnace with a tiara
/// mould held, 52.5 Crafting xp. Rommik and Dommik sell the mould on free worlds ("Tiara mould"
/// rev 557885); cache 742 stocks 10 of it in each shop.
#[cfg(since_647)]
#[test]
fn a_silver_bar_and_a_tiara_mould_cast_a_tiara() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let bar = obj(engine, "silver_bar");
        let mould = obj(engine, "tiara_mould");
        let tiara = obj(engine, "tiara");
        for shop in ["craftingshop_free", "craftingshop2_free"] {
            let inv = engine.cache.invs.get_by_debugname(shop).unwrap();
            let line = inv
                .stockobj
                .as_deref()
                .unwrap_or_default()
                .iter()
                .position(|&o| o == mould);
            let count = line.and_then(|i| inv.stockcount.as_deref().map(|c| c[i]));
            assert_eq!(count, Some(10), "{shop} stocks 10 tiara moulds");
        }

        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mut client = beside(engine, "tiaramaker", AT_FURNACE, &[bar.g2(), mould.g2()]);
        let player = engine.harness_player_mut(client.pid).unwrap();
        // Level 23, 6,291 xp (in tenths): one tiara's 52.5 xp is no level.
        player.stats.levels[CRAFTING] = 23;
        player.stats.base_levels[CRAFTING] = 23;
        player.stats.xp[CRAFTING] = 62910;
        let xp = player.stats.xp[CRAFTING];

        use_on(&mut client, bar.g2(), 0, FURNACE);
        let (sent, said) = sent_over(engine, &mut client, 6);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(438),
            "2011's silver casting; the game said {said:?}"
        );
        assert!(
            objects(&sent).contains(&(tiara_model(), tiara.g2())),
            "the tiara in its row; sent {:?}",
            objects(&sent)
        );
        let hidden = hides(&sent);
        assert!(
            hidden.contains(&(tiara_row(), false)),
            "a tiara mould is held"
        );
        assert!(hidden.contains(&(tiara_need(), true)));

        button(&mut client, 1, tiara_make());
        let said = ticks(engine, &mut client, 10);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(tiara), 1, "the game said {said:?}");
        assert_eq!(backpack.total(bar), 0);
        assert_eq!(backpack.total(mould), 1, "the mould stays");
        assert_eq!(player.stats.xp[CRAFTING] - xp, 525, "52.5 xp");
    });
}

/// Members' spinning (2011 wiki, Crafting rev 526889): each of sinew, a tree's roots, magic
/// roots and yak hair spins on Lumbridge castle's wheel at its level for its experience, with
/// nothing said; one level short leaves it unspun.
#[cfg(all(since_647, before_742))]
#[test]
fn sinew_roots_and_yak_hair_spin_at_their_levels() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        // (raw, product, level, tenths of experience)
        for (raw, product, level, xp) in [
            ("xbows_sinew", "xbows_crossbow_string", 10, 150),
            ("oak_roots", "xbows_crossbow_string", 10, 150),
            ("willow_roots", "xbows_crossbow_string", 10, 150),
            ("maple_roots", "xbows_crossbow_string", 10, 150),
            ("yew_roots", "xbows_crossbow_string", 10, 150),
            ("magic_roots", "magic_string", 19, 300),
            ("yak_hair", "rope", 30, 250),
        ] {
            let (raw, product) = (obj(engine, raw), obj(engine, product));
            for (at, short) in [(level, false), (level - 1, true)] {
                let mut client = beside(engine, "spinner", (3209, 1, 3213), &[raw.g2()]);
                let player = engine.harness_player_mut(client.pid).unwrap();
                player.stats.levels[CRAFTING] = at as _;
                player.stats.base_levels[CRAFTING] = at as _;
                let before = player.stats.xp[CRAFTING];

                use_on(&mut client, raw.g2(), 0, (36970, 3209, 3212));
                let said = ticks(engine, &mut client, 8);
                let player = engine.harness_player(client.pid).unwrap();
                let backpack = player.invs.get(&inv).unwrap();
                if short {
                    assert_eq!(backpack.total(raw), 1, "level {at}: {said:?}");
                    assert_eq!(player.stats.xp[CRAFTING], before);
                } else {
                    assert_eq!(backpack.total(product), 1, "level {at}: {said:?}");
                    assert_eq!(backpack.total(raw), 0);
                    assert_eq!(player.stats.xp[CRAFTING] - before, xp);
                    assert!(said.is_empty(), "{said:?}");
                }
            }
        }
    });
}

/// Spin on a wheel asks "What would you like to spin?" in 2011's make-X with all six entries,
/// whatever is carried (Vqz6CMU9UPQ, 2010-12-24 @100, a backpack of flax only; E0VS9SdFhEA,
/// 2010-04-10 @111): Ball of wool (Wool), Bow string (Flax), C'bow string (Sinew), C'bow string
/// (Tree roots), Magic string (Magic roots), Rope (Yak hair), in that order; each spins what it
/// names.
#[cfg(all(since_647, before_742))]
#[test]
fn spin_on_a_wheel_offers_all_six_strings() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let flax = obj(engine, "flax");
        let mut client = beside(engine, "spinmenu", (3209, 1, 3213), &[flax.g2()]);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[CRAFTING] = 40;
        player.stats.base_levels[CRAFTING] = 40;
        client.op_loc(2, 3209, 3212, TypeId::from_int(36970));
        let mut names = Vec::new();
        for _ in 0..4 {
            engine.tick();
            let packets = client.packets();
            names.extend(
                server::varcstrs(&packets)
                    .into_iter()
                    .filter(|(id, _)| (132..=137).contains(id)),
            );
        }
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(905),
            "make-X is open"
        );
        let mut texts: Vec<_> = names.iter().map(|(id, t)| (*id, t.as_str())).collect();
        texts.sort();
        assert_eq!(
            texts,
            [
                (132, "Ball of wool<br>(Wool)"),
                (133, "Bow string<br>(Flax)"),
                (134, "C'bow string<br>(Sinew)"),
                (135, "C'bow string<br>(Tree roots)"),
                (136, "Magic string<br>(Magic roots)"),
                (137, "Rope<br>(Yak hair)"),
            ]
        );
        // Each entry spins what it names, here from a backpack of that one fibre.
        for (entry, raw, product) in [
            ("skillmulti2010:b", "flax", "bow_string"),
            ("skillmulti2010:c", "xbows_sinew", "xbows_crossbow_string"),
            ("skillmulti2010:d", "willow_roots", "xbows_crossbow_string"),
            ("skillmulti2010:e", "magic_roots", "magic_string"),
            ("skillmulti2010:f", "yak_hair", "rope"),
        ] {
            let (raw, product) = (obj(engine, raw), obj(engine, product));
            let mut client = beside(engine, "spinpick", (3209, 1, 3213), &[raw.g2()]);
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[CRAFTING] = 40;
            player.stats.base_levels[CRAFTING] = 40;
            client.op_loc(2, 3209, 3212, TypeId::from_int(36970));
            ticks(engine, &mut client, 4);
            client.resume_pausebutton(com(entry), NONE as u16);
            let said = ticks(engine, &mut client, 8);
            let backpack = engine
                .harness_player(client.pid)
                .unwrap()
                .invs
                .get(&inv)
                .unwrap();
            assert_eq!(backpack.total(product), 1, "{entry}: {said:?}");
            assert_eq!(backpack.total(raw), 0, "{entry}");
            // Flax says nothing either (Vqz6CMU9UPQ, 2010-12-24, the chat box from @105).
            assert!(said.is_empty(), "{entry}: {said:?}");
        }
    });
}

/// A bag of flax on the wheel (Vqz6CMU9UPQ, 2010-12-24 @105-120): the player leans into the
/// wheel (seq 896) at the start, the first bow string comes three ticks later and one every
/// three after, and the lean plays again with every second one.
#[cfg(all(since_647, before_742))]
#[test]
fn spinning_flax_leans_into_the_wheel_with_every_second_bow_string() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let flax = obj(engine, "flax");
        let string = obj(engine, "bow_string");
        let mut client = beside(engine, "spinlean", (3209, 1, 3213), &[flax.g2(); 7]);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[CRAFTING] = 40;
        player.stats.base_levels[CRAFTING] = 40;
        client.op_loc(2, 3209, 3212, TypeId::from_int(36970));
        ticks(engine, &mut client, 4);
        // Make 5, twice +1.
        client.if_button(
            1,
            com("skillmulti2010_numbers:com_6"),
            NONE as u16,
            TypeId::NULL,
        );
        ticks(engine, &mut client, 1);
        for _ in 0..2 {
            client.if_button(
                1,
                com("skillmulti2010_numbers:up"),
                NONE as u16,
                TypeId::NULL,
            );
            ticks(engine, &mut client, 1);
        }
        client.resume_pausebutton(com("skillmulti2010:b"), NONE as u16);

        // Each tick from the lean: what was played, and the bow strings there are.
        let mut played = Vec::new();
        let mut strings = Vec::new();
        set_recording(true);
        for _ in 0..22 {
            forget_calls();
            ticks(engine, &mut client, 1);
            let anims = calls_for("anim");
            if played.is_empty() && anims.is_empty() {
                continue;
            }
            let tick = played.len();
            played.push(anims);
            let player = engine.harness_player(client.pid).unwrap();
            let made = player.invs.get(&inv).unwrap().total(string);
            if made as usize > strings.len() {
                strings.push(tick);
            }
        }
        set_recording(false);
        assert_eq!(strings[..6], [3, 6, 9, 12, 15, 18], "played {played:?}");
        for (tick, anims) in played.iter().enumerate().take(19) {
            let want: &[&str] = if tick % 6 == 0 { &["896"] } else { &[] };
            assert_eq!(anims, want, "tick {tick}");
        }
    });
}

/// A needle on snakeskin asks in the make-X dialogue and makes the first of the five, the
/// boots (45, 30 xp, six snakeskins); with five it says it has too few.
#[cfg(all(since_647, before_742))]
#[test]
fn a_needle_on_snakeskin_makes_boots_from_six() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let needle = obj(engine, "needle");
        let thread = obj(engine, "thread");
        let skin = obj(engine, "village_snake_skin");
        let boots = obj(engine, "snakeskin_boots");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let mut objs = vec![needle.g2(), thread.g2()];
        objs.extend([skin.g2(); 7]);
        let (mut client, xp) = crafter(engine, "snakeskinner", &objs, 45, 0);

        use_on_obj(&mut client, (needle.g2(), 0), (skin.g2(), 2));
        let said = ticks(engine, &mut client, 3);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(905),
            "make-X asks which; the game said {said:?}"
        );
        client.resume_pausebutton(first_item(), NONE as u16);
        let said = ticks(engine, &mut client, 6);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(boots), 1, "the game said {said:?}");
        assert_eq!(backpack.total(skin), 1, "six used of seven");
        assert_eq!(player.stats.xp[CRAFTING] - xp, 300, "30 xp");
        assert_eq!(said, ["You make a pair of snakeskin boots."]);

        let mut objs = vec![needle.g2(), thread.g2()];
        objs.extend([skin.g2(); 5]);
        let (mut client, xp) = crafter(engine, "snakeskinner", &objs, 45, 0);
        use_on_obj(&mut client, (needle.g2(), 0), (skin.g2(), 2));
        ticks(engine, &mut client, 3);
        client.resume_pausebutton(first_item(), NONE as u16);
        let said = ticks(engine, &mut client, 6);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(boots), 0, "{said:?}");
        assert_eq!(backpack.total(skin), 5);
        assert_eq!(player.stats.xp[CRAFTING], xp);
        assert_eq!(
            said,
            ["You don't have enough leather to make a pair of snakeskin boots."]
        );
    });
}

/// A needle on cured yak-hide: the second of the two is the body (46, 32 xp, two hides).
#[cfg(all(since_647, before_742))]
#[test]
fn a_needle_on_cured_yak_hide_makes_a_body_from_two() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let needle = obj(engine, "needle");
        let thread = obj(engine, "thread");
        let hide = obj(engine, "yak_hide_cured");
        let body = obj(engine, "yak_hide_armour_body");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let (mut client, xp) = crafter(
            engine,
            "yakker",
            &[needle.g2(), thread.g2(), hide.g2(), hide.g2(), hide.g2()],
            46,
            0,
        );

        use_on_obj(&mut client, (needle.g2(), 0), (hide.g2(), 2));
        ticks(engine, &mut client, 3);
        client.resume_pausebutton(com("skillmulti2010:b"), NONE as u16);
        let said = ticks(engine, &mut client, 6);
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        assert_eq!(backpack.total(body), 1, "the game said {said:?}");
        assert_eq!(backpack.total(hide), 1, "two used of three");
        assert_eq!(player.stats.xp[CRAFTING] - xp, 320, "32 xp");
    });
}

/// 2011 skill guide (cache cs2 skill_advance_guide_entry_crafting, case 12) and the wiki
/// "Crafting" page (revid 526889, 2011-05-18): a sapphire necklace needs Crafting 22.
#[cfg(since_647)]
#[test]
fn a_sapphire_necklace_needs_crafting_22() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let bar = obj(engine, "gold_bar");
        let mould = obj(engine, "necklace_mould");
        let sapphire = obj(engine, "sapphire");
        let necklace = obj(engine, "sapphire_necklace");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let make = com("crafting_gold:sapphire_necklace");
        for (level, made) in [(21, 0), (22, 1)] {
            let mut client = beside(
                engine,
                "necklacer",
                AT_FURNACE,
                &[bar.g2(), mould.g2(), sapphire.g2()],
            );
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[CRAFTING] = level;
            player.stats.base_levels[CRAFTING] = level;
            use_on(&mut client, bar.g2(), 0, FURNACE);
            let (_, said) = sent_over(engine, &mut client, 6);
            button(&mut client, 1, make);
            let said2 = ticks(engine, &mut client, 6);
            let backpack = engine
                .harness_player(client.pid)
                .unwrap()
                .invs
                .get(&inv)
                .unwrap();
            assert_eq!(
                backpack.total(necklace),
                made,
                "Crafting {level}; the game said {said:?} {said2:?}"
            );
        }
    });
}

//! 2011's logs and light sources, lit with a tinderbox.
//!
//! - Teak, arctic pine, mahogany and eucalyptus logs light at 35, 42, 50 and 58 for
//!   105, 125, 157.5 and 193.5 experience, and achey logs at 1 for 40 (2011 wiki,
//!   Firemaking, rev 532321, 2011-05-17, and each log's own page).
//! - A Gnomish firelighter used on logs makes the coloured logs, which burn at 1 for 50
//!   experience and make a fire of their colour (2011 wiki, Gnomish firelighters, rev
//!   534532, and Red logs, rev 549641).
//! - A light source needs a Firemaking level to light, 26 for the oil lantern (cache 786's
//!   param_771, 2011 wiki Oil lantern, rev 545883), gives no experience, and goes back out
//!   with its Extinguish option. The wording of the refusal ("You need to have a Firemaking
//!   level of N."), of lighting ("You light the lantern.") and of putting out ("You extinguish
//!   the flame.", the candle's being 289's "You extinguish the candle.") is void-634's
//!   (gap fill): no 2011 source gives it.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use std::fs;
use std::sync::Mutex;

const FIREMAKING: usize = 11;
/// Fires burn on the world's one map, so a case takes its own tile: the first open tile at
/// or after this one that no earlier case used.
const FIRST_TILE: (u16, u16) = (3221, 3219);
/// The cases share one loaded engine and one map, so they take turns.
static TURN: Mutex<()> = Mutex::new(());
static USED: Mutex<Vec<u16>> = Mutex::new(Vec::new());

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

/// A loc's id by its name in the rev's `pack/loc.pack`.
fn loc_id(name: &str) -> u16 {
    let pack = format!(
        "{}/../../{}/pack/loc.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    fs::read_to_string(pack)
        .expect("loc.pack")
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == name))
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("no loc {name}"))
}

fn loc_at(engine: &Engine, name: &str, x: u16, z: u16) -> bool {
    engine
        .zones
        .zone(x, 0, z)
        .and_then(|zone| zone.get_loc(x, z, TypeId::from(loc_id(name))))
        .is_some()
}

fn fresh_tile() -> (u16, u16) {
    let mut used = USED.lock().unwrap_or_else(|e| e.into_inner());
    let x = (FIRST_TILE.0..FIRST_TILE.0 + 40)
        .find(|x| {
            !used.contains(x)
                && !rsmod::is_flagged(*x, FIRST_TILE.1, 0, 0x100 | 0x200000)
                && !rsmod::is_flagged(*x - 1, FIRST_TILE.1, 0, 0x100 | 0x200000)
        })
        .expect("an open tile");
    used.push(x);
    (x, FIRST_TILE.1)
}

/// A player at `at` with `items` in the backpack from slot 0, a tinderbox first, Firemaking
/// `level` and the welcome packets read.
fn lighter(
    engine: &mut Engine,
    name: &str,
    at: (u16, u16),
    level: u16,
    items: &[(TypeId, u32)],
) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    let tinderbox = obj(engine, "tinderbox");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[FIREMAKING] = level;
    player.stats.base_levels[FIREMAKING] = level;
    let backpack = player.invs.get_mut(&inv).unwrap();
    backpack.set(0, tinderbox, 1);
    for (i, (item, count)) in items.iter().enumerate() {
        backpack.set(i as u16 + 1, *item, *count);
    }
    engine.cycle();
    client.packets();
    client
}

fn slot(engine: &Engine, client: &HarnessClient, slot: u16) -> Option<(TypeId, u32)> {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .and_then(|p| p.invs.get(&inv))
        .and_then(|b| b.get(slot))
        .map(|o| (o.obj, o.num))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// Lights the item in slot 1 for a player of Firemaking `level` on a fresh tile, and on to
/// the next tile where a fire "can't" be lit there (a roof or a wall of the area): the
/// messages said, the player and the tile.
fn burn(
    engine: &mut Engine,
    item: TypeId,
    level: u16,
    wait: usize,
) -> (Vec<String>, HarnessClient, (u16, u16)) {
    for _ in 0..12 {
        let at = fresh_tile();
        let mut client = lighter(engine, "burner", at, level, &[(item, 1)]);
        use_tinderbox(engine, &mut client);
        let said = ticks(engine, &mut client, wait);
        if !said.iter().any(|m| m == "You can't light a fire here.") {
            return (said, client, at);
        }
    }
    panic!("no tile took a fire");
}

/// The tinderbox (slot 0) used on the item in slot 1.
fn use_tinderbox(engine: &Engine, client: &mut HarnessClient) {
    let tinderbox = obj(engine, "tinderbox");
    let (target, _) = slot(engine, client, 1).expect("an item in slot 1");
    client.if_button_t(BACKPACK, 0, tinderbox, BACKPACK, 1, target);
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

/// Teak, arctic pine, mahogany, eucalyptus and achey logs: refused one level short, lit
/// at the level, for the log's experience.
#[test]
fn the_rarer_logs_light_at_their_level_for_their_experience() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // (log, its name in the refusal, level, experience in tenths of a point)
        let logs = [
            ("teak_logs", "Teak logs", 35, 1050),
            ("arctic_pine_log", "Arctic pine logs", 42, 1250),
            ("mahogany_logs", "Mahogany logs", 50, 1575),
            ("eucalyptus_logs", "Eucalyptus logs", 58, 1935),
            ("achey_tree_logs", "Achey tree logs", 1, 400),
        ];
        for (log, name, level, tenths) in logs {
            let log = obj(engine, log);
            let at = fresh_tile();
            if level > 1 {
                let mut client = lighter(engine, "short", at, level - 1, &[(log, 1)]);
                use_tinderbox(engine, &mut client);
                let said = ticks(engine, &mut client, 8);
                assert!(
                    said.contains(&format!(
                        "You need a Firemaking level of {level} to burn {name}."
                    )),
                    "{name}: {said:?}"
                );
                assert_eq!(slot(engine, &client, 1), Some((log, 1)), "{name} kept");
            }
            let (said, client, at) = burn(engine, log, level, 60);
            assert!(
                said.contains(&"The fire catches and the logs begin to burn.".to_string()),
                "{name} lit at {level}: {said:?}"
            );
            let before = 0;
            assert_eq!(xp(engine, &client, FIREMAKING) - before, tenths, "{name}");
            assert!(loc_at(engine, "fire", at.0, at.1), "{name}: a fire");
        }
    });
}

/// Each firelighter on normal logs, in either order, makes its colour's logs and is used
/// up; the coloured logs burn for 50 into a fire of their colour. Oak logs are left alone.
#[test]
fn a_firelighter_colours_logs_which_burn_in_that_colour() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let logs = obj(engine, "logs");
        // (firelighter, coloured logs, its colour, its fire)
        let colours = [
            ("gnomish_firelighter_red", "red_logs", "red", "red_fire"),
            (
                "gnomish_firelighter_green",
                "green_logs",
                "green",
                "green_fire",
            ),
            ("gnomish_firelighter_blue", "blue_logs", "blue", "blue_fire"),
            (
                "trail_gnomish_firelighter_purple",
                "trail_logs_purple",
                "purple",
                "trail_purple_fire",
            ),
            (
                "trail_gnomish_firelighter_white",
                "trail_logs_white",
                "white",
                "trail_white_fire",
            ),
        ];
        for (i, (lighter_name, coloured, colour, fire)) in colours.into_iter().enumerate() {
            let firelighter = obj(engine, lighter_name);
            let coloured = obj(engine, coloured);
            let (mut at, mut client, mut said);
            let mut tries = 0;
            loop {
                at = fresh_tile();
                // Firemaking 99: 289's roll (stat_random 64/512) always catches there, where
                // level 1's one in four can miss for all 60 ticks.
                client = lighter(engine, "colours", at, 99, &[(logs, 1), (firelighter, 3)]);
                // The firelighter on the logs, then (the other half) the logs on the firelighter.
                if i % 2 == 0 {
                    client.if_button_t(BACKPACK, 2, firelighter, BACKPACK, 1, logs);
                } else {
                    client.if_button_t(BACKPACK, 1, logs, BACKPACK, 2, firelighter);
                }
                said = ticks(engine, &mut client, 2);
                assert!(
                    said.contains(&format!("You coat the logs with the {colour} chemicals.")),
                    "{colour}: {said:?}"
                );
                assert_eq!(slot(engine, &client, 1), Some((coloured, 1)), "{colour}");
                assert_eq!(slot(engine, &client, 2), Some((firelighter, 2)), "one used");
                use_tinderbox(engine, &mut client);
                said = ticks(engine, &mut client, 60);
                tries += 1;
                if tries > 12 || !said.iter().any(|m| m == "You can't light a fire here.") {
                    break;
                }
            }
            assert!(
                said.contains(&"The fire catches and the logs begin to burn.".to_string()),
                "{colour}: {said:?}"
            );
            assert_eq!(xp(engine, &client, FIREMAKING), 500, "{colour}");
            assert!(loc_at(engine, fire, at.0, at.1), "a {colour} fire");
        }

        // Only normal logs take a firelighter.
        let oak = obj(engine, "oak_logs");
        let red = obj(engine, "gnomish_firelighter_red");
        let mut client = lighter(engine, "oak", fresh_tile(), 1, &[(oak, 1), (red, 1)]);
        client.if_button_t(BACKPACK, 2, red, BACKPACK, 1, oak);
        let said = ticks(engine, &mut client, 2);
        assert!(!said.iter().any(|m| m.contains("chemicals")), "{said:?}");
        assert_eq!(slot(engine, &client, 1), Some((oak, 1)));
        assert_eq!(slot(engine, &client, 2), Some((red, 1)));
    });
}

/// The unlit torch and the oil lantern: the lantern is refused at 25 and lights at 26
/// without experience; both go out with their Extinguish.
#[test]
fn torches_and_lanterns_light_and_go_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let torch = obj(engine, "torch_unlit");
        let torch_lit = obj(engine, "torch_lit");
        let lantern = obj(engine, "oil_lantern_unlit");
        let lantern_lit = obj(engine, "oil_lantern_lit");
        let at = fresh_tile();

        let mut client = lighter(engine, "torch", at, 1, &[(torch, 1)]);
        let before = xp(engine, &client, FIREMAKING);
        use_tinderbox(engine, &mut client);
        let said = ticks(engine, &mut client, 3);
        assert_eq!(said, ["You light the torch."]);
        assert_eq!(slot(engine, &client, 1), Some((torch_lit, 1)));
        assert_eq!(xp(engine, &client, FIREMAKING), before, "no experience");
        // Extinguish is the lit torch's iop1.
        client.if_button(1, BACKPACK, 1, torch_lit);
        let said = ticks(engine, &mut client, 2);
        assert_eq!(said, ["You extinguish the flame."]);
        assert_eq!(slot(engine, &client, 1), Some((torch, 1)), "out again");

        let mut client = lighter(engine, "lantern", at, 25, &[(lantern, 1)]);
        use_tinderbox(engine, &mut client);
        let said = ticks(engine, &mut client, 3);
        assert_eq!(said, ["You need to have a Firemaking level of 26."]);
        assert_eq!(slot(engine, &client, 1), Some((lantern, 1)), "still unlit");

        let mut client = lighter(engine, "lantern26", at, 26, &[(lantern, 1)]);
        let before = xp(engine, &client, FIREMAKING);
        use_tinderbox(engine, &mut client);
        let said = ticks(engine, &mut client, 3);
        assert_eq!(said, ["You light the lantern."]);
        assert_eq!(slot(engine, &client, 1), Some((lantern_lit, 1)));
        assert_eq!(xp(engine, &client, FIREMAKING), before, "no experience");
        // Extinguish is the lit lantern's iop2.
        client.if_button(2, BACKPACK, 1, lantern_lit);
        let said = ticks(engine, &mut client, 2);
        assert_eq!(said, ["You extinguish the flame."]);
        assert_eq!(slot(engine, &client, 1), Some((lantern, 1)), "out again");

        // The candle's line is 289's, with its own wording.
        let candle = obj(engine, "unlit_candle");
        let candle_lit = obj(engine, "lit_candle");
        let mut client = lighter(engine, "candle", at, 1, &[(candle_lit, 1)]);
        client.if_button(1, BACKPACK, 1, candle_lit);
        let said = ticks(engine, &mut client, 2);
        assert_eq!(said, ["You extinguish the candle."]);
        assert_eq!(slot(engine, &client, 1), Some((candle, 1)), "out again");
    });
}

/// The other light sources: each lights at its level, and the empty ones do not light.
#[test]
fn every_light_source_lights_at_its_level() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // (unlit, lit, level)
        let sources = [
            ("unlit_candle", "lit_candle", 1),
            ("unlit_black_candle", "lit_black_candle", 1),
            ("candle_lantern_unlit", "candle_lantern_lit", 4),
            ("candle_lantern_black_unlit", "candle_lantern_black_lit", 4),
            ("oil_lamp_unlit", "oil_lamp_lit", 12),
            ("bullseye_lantern_unlit", "bullseye_lantern_lit", 49),
            ("tog_sapphire_lantern_unlit", "tog_sapphire_lantern_lit", 49),
            (
                "bullseye_lantern_unlit_lunar_quest",
                "bullseye_lantern_lit_lunar_quest",
                49,
            ),
            (
                "cave_goblin_mining_helmet_unlit",
                "cave_goblin_mining_helmet_lit",
                65,
            ),
            ("slayer_buglan_off", "slayer_buglan_on", 33),
        ];
        for (unlit, lit, level) in sources {
            let (unlit, lit) = (obj(engine, unlit), obj(engine, lit));
            if level > 1 {
                let mut client = lighter(engine, "short", FIRST_TILE, level - 1, &[(unlit, 1)]);
                use_tinderbox(engine, &mut client);
                ticks(engine, &mut client, 3);
                assert_eq!(slot(engine, &client, 1), Some((unlit, 1)), "level {level}");
            }
            let mut client = lighter(engine, "lights", FIRST_TILE, level, &[(unlit, 1)]);
            use_tinderbox(engine, &mut client);
            ticks(engine, &mut client, 3);
            assert_eq!(slot(engine, &client, 1), Some((lit, 1)), "level {level}");
        }
        for empty in [
            "oil_lamp_empty",
            "oil_lantern_empty",
            "candle_lantern_empty",
        ] {
            let empty = obj(engine, empty);
            let mut client = lighter(engine, "empty", FIRST_TILE, 99, &[(empty, 1)]);
            use_tinderbox(engine, &mut client);
            ticks(engine, &mut client, 3);
            assert_eq!(slot(engine, &client, 1), Some((empty, 1)), "stays empty");
        }
    });
}

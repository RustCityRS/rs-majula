//! The potter's wheel's and pottery oven's menus (`skill_crafting/scripts/pottery/pottery.rs2`),
//! in the Draynor Village potter's house. The suite runs in both test binaries: a free world's
//! wheel and oven have no Plantpot.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;
const NONE: u16 = 0xFFFF;
/// The make-X dialogue's verb.
const VERB: u16 = 754;

/// A wheel or an oven: the loc, its tile, and the tile the player stands on.
struct Place {
    loc: i32,
    at: (u16, u16),
    from: (u16, u16),
}

const WHEEL: Place = Place {
    loc: 2642,
    at: (3089, 3282),
    from: (3090, 3282),
};
const OVEN: Place = Place {
    loc: 11601,
    at: (3094, 3283),
    from: (3093, 3283),
};

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

/// A level 40 crafter beside `place` with `objs` in the backpack.
fn crafter(engine: &mut Engine, name: &str, place: &Place, objs: &[&str]) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    engine.harness_telejump(client.pid, place.from.0, 0, place.from.1);
    let ids: Vec<_> = objs.iter().map(|o| obj(engine, o)).collect();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[CRAFTING] = 40;
    player.stats.base_levels[CRAFTING] = 40;
    let backpack = player.invs.get_mut(&inv).unwrap();
    for (slot, id) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, 1);
    }
    ticks(engine, &mut client, 3);
    client
}

/// What the game said over `n` ticks.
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

/// The menu the place's first op opens: its verb, its prompt and its entries' names.
struct Menu {
    verb: i32,
    prompt: String,
    names: Vec<String>,
}

fn open(engine: &mut Engine, client: &mut HarnessClient, place: &Place) -> Menu {
    client.op_loc(1, place.at.0, place.at.1, TypeId::from_int(place.loc));
    menu(engine, client, 5)
}

/// The menu open after `n` ticks.
fn menu(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Menu {
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.cycle();
        packets.extend(client.packets());
    }
    let player = engine.harness_player(client.pid).unwrap();
    assert!(
        player.is_interface_open(905),
        "no menu; the game said {:?}",
        HarnessClient::game_messages(&packets)
    );
    let mut names: Vec<_> = server::varcstrs(&packets)
        .into_iter()
        .filter(|(id, _)| (132..=137).contains(id))
        .collect();
    names.sort();
    let text = com("skillmulti2010_numbers:text");
    Menu {
        verb: server::varcs(&packets)
            .into_iter()
            .rfind(|(id, _)| *id == VERB)
            .map_or(0, |(_, v)| v),
        prompt: server::settexts(&packets)
            .into_iter()
            .rfind(|(c, _)| *c == text)
            .expect("the prompt")
            .1,
        names: names.into_iter().map(|(_, n)| n).collect(),
    }
}

fn pick(engine: &mut Engine, client: &mut HarnessClient, entry: &str, n: usize) -> Vec<String> {
    client.resume_pausebutton(com(&format!("skillmulti2010:{entry}")), NONE);
    ticks(engine, client, n)
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(obj(engine, name)) as i32
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[CRAFTING]
}

fn run(f: impl FnOnce(&mut Engine) + Send + 'static) {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_world(crate::MEMBERS, f);
}

#[test]
fn form_on_the_wheel_opens_its_menu_and_shapes_a_pot() {
    run(|engine| {
        let mut client = crafter(engine, "pottery_form", &WHEEL, &["softclay"]);
        let menu = open(engine, &mut client, &WHEEL);
        let mut names = vec!["Urns", "Pot", "Pie dish", "Bowl"];
        if crate::MEMBERS {
            names.push("Plantpot");
        }
        assert_eq!(menu.names, names);
        assert_eq!(
            menu.prompt,
            "Choose how many you wish to make, then<br>click on the chosen item to begin."
        );
        assert_eq!(menu.verb, 0, "Make");
        let said = pick(engine, &mut client, "b", 8);
        assert_eq!(held(engine, &client, "pot_unfired"), 1, "{said:?}");
        // A new player's first pot also does the Task "Very Potter".
        assert_eq!(said.last().unwrap(), "You make the clay into a pot.");
    });
}

#[test]
fn a_plant_pot_is_formed_and_fired_on_a_members_world() {
    if !crate::MEMBERS {
        return;
    }
    run(|engine| {
        let mut client = crafter(engine, "pottery_plant", &WHEEL, &["softclay"]);
        let before = xp(engine, &client);
        open(engine, &mut client, &WHEEL);
        let said = pick(engine, &mut client, "e", 8);
        assert_eq!(held(engine, &client, "plantpot_unfired"), 1, "{said:?}");
        assert_eq!(said, ["You make the clay into a plant pot."]);
        assert_eq!(xp(engine, &client) - before, 200);

        // The oven cracks some, so one is fired until it holds.
        for n in 0..10 {
            let name = format!("pottery_fire{n}");
            let mut client = crafter(engine, &name, &OVEN, &["plantpot_unfired"]);
            let before = xp(engine, &client);
            assert_eq!(open(engine, &mut client, &OVEN).names, ["Plantpot"]);
            let said = pick(engine, &mut client, "a", 12);
            if held(engine, &client, "plantpot_empty") == 1 {
                assert_eq!(
                    said,
                    [
                        "You put a plant pot in the oven.",
                        "You remove the plant pot from the oven."
                    ]
                );
                assert_eq!(xp(engine, &client) - before, 175);
                return;
            }
        }
        panic!("ten plant pots cracked");
    });
}

#[test]
fn level_18_cannot_form_a_plant_pot() {
    if !crate::MEMBERS {
        return;
    }
    run(|engine| {
        let mut client = crafter(engine, "pottery_low", &WHEEL, &["softclay"]);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[CRAFTING] = 18;
        open(engine, &mut client, &WHEEL);
        pick(engine, &mut client, "e", 8);
        assert_eq!(held(engine, &client, "softclay"), 1);
    });
}

#[test]
fn the_oven_offers_what_is_carried_to_bake() {
    run(|engine| {
        let mut client = crafter(
            engine,
            "pottery_bake",
            &OVEN,
            &["bowl_unfired", "pot_unfired", "bowl_unfired"],
        );
        let menu = open(engine, &mut client, &OVEN);
        assert_eq!(menu.names, ["Pot", "Bowl"]);
        assert_eq!(
            menu.prompt,
            "How many do you wish to bake?<br>Click the item to begin."
        );
        assert_eq!(menu.verb, 6, "Bake");
        client.resume_pausebutton(com("skillmulti2010:b"), NONE);
        let mut packets = Vec::new();
        for _ in 0..12 {
            engine.cycle();
            packets.extend(client.packets());
        }
        let said = HarnessClient::game_messages(&packets);
        assert_eq!(said[0].1, "You put a bowl in the oven.");
        // The animation block holds the seq four times, as two bytes each.
        let seq = 899u16.to_be_bytes().repeat(4);
        assert!(
            packets
                .iter()
                .filter(|(op, _)| *op == ServerProt::PlayerInfo as u16)
                .any(|(_, body)| body.windows(seq.len()).any(|w| w == seq)),
            "the held items go out of sight while the pottery is put in"
        );
        assert_eq!(held(engine, &client, "bowl_unfired"), 1);
        assert_eq!(held(engine, &client, "pot_unfired"), 1);
    });
}

#[test]
fn the_oven_with_nothing_to_fire_says_so() {
    run(|engine| {
        let mut client = crafter(engine, "pottery_none", &OVEN, &[]);
        let menu = open(engine, &mut client, &OVEN);
        let mut names = vec!["Urns", "Pot", "Clay ring", "Pie dish", "Bowl"];
        if crate::MEMBERS {
            names.push("Plantpot");
        }
        assert_eq!(menu.names, names);
        let said = pick(engine, &mut client, "b", 4);
        assert_eq!(said, ["You don't have any pots which need firing."]);
    });
}

/// Chooses an entry and reads the menu it opens.
fn pick_menu(engine: &mut Engine, client: &mut HarnessClient, entry: &str) -> Menu {
    client.resume_pausebutton(com(&format!("skillmulti2010:{entry}")), NONE);
    menu(engine, client, 3)
}

fn set_crafting(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[CRAFTING] = level;
    player.stats.base_levels[CRAFTING] = level;
}

#[test]
fn urns_ask_for_a_skill_then_an_urn_and_take_two_clay() {
    run(|engine| {
        let mut client = crafter(engine, "urn_form", &WHEEL, &["softclay"; 4]);
        let before = xp(engine, &client);
        open(engine, &mut client, &WHEEL);
        let skills = pick_menu(engine, &mut client, "a");
        assert_eq!(
            skills.prompt,
            "Which skill would you like to make urns for?"
        );
        assert_eq!(
            skills.names,
            [
                "Cooking urns",
                "Fishing urns",
                "Mining urns",
                "Smelting urns",
                "Woodcutting urns",
                "Prayer urns"
            ]
        );
        assert_eq!(skills.verb, 1, "Make sets");
        let urns = pick_menu(engine, &mut client, "a");
        assert_eq!(urns.prompt, "Which urn would you like to make?");
        let mut names = vec!["Cracked cooking urn", "Fragile cooking urn", "Cooking urn"];
        if crate::MEMBERS {
            names.extend(["Strong cooking urn", "Decorated cooking urn"]);
        }
        assert_eq!(urns.names, names);
        let said = pick(engine, &mut client, "c", 8);
        assert_eq!(said, ["You make the clay into a cooking urn."]);
        assert_eq!(held(engine, &client, "urns_cooking3_unfired"), 1);
        assert_eq!(held(engine, &client, "softclay"), 2);
        assert_eq!(xp(engine, &client) - before, 286);
    });
}

#[test]
fn every_urn_is_formed_and_fired_for_its_xp() {
    // The menu letters of the skill and the urn, the obj, its level and both its xp.
    const URNS: &[(&str, &str, &str, u16, i32, i32, bool)] = &[
        ("a", "a", "cooking1", 2, 120, 180, false),
        ("a", "b", "cooking2", 12, 160, 240, false),
        ("a", "c", "cooking3", 36, 286, 429, false),
        ("a", "d", "cooking4", 51, 350, 525, true),
        ("a", "e", "cooking5", 81, 520, 780, true),
        ("b", "a", "fishing1", 2, 120, 180, false),
        ("b", "b", "fishing2", 15, 200, 300, false),
        ("b", "c", "fishing3", 41, 312, 468, false),
        ("b", "d", "fishing4", 53, 360, 540, true),
        ("b", "e", "fishing5", 76, 480, 720, true),
        ("c", "a", "mining1", 1, 112, 168, false),
        ("c", "b", "mining2", 17, 212, 318, false),
        ("c", "c", "mining3", 32, 272, 408, false),
        ("c", "d", "mining4", 48, 308, 492, true),
        ("c", "e", "mining5", 59, 380, 570, true),
        ("d", "a", "smithing1", 4, 154, 231, false),
        ("d", "b", "smithing2", 17, 212, 318, false),
        ("d", "c", "smithing3", 35, 280, 420, false),
        ("d", "d", "smithing4", 49, 334, 501, true),
        ("e", "a", "woodcutting1", 4, 154, 231, false),
        ("e", "b", "woodcutting2", 15, 200, 300, false),
        ("e", "c", "woodcutting3", 44, 320, 480, false),
        ("e", "d", "woodcutting4", 61, 388, 582, true),
        ("f", "a", "prayer1", 2, 120, 180, false),
        ("f", "b", "prayer2", 26, 250, 375, false),
        ("f", "c", "prayer3", 62, 400, 600, true),
    ];
    run(|engine| {
        for &(skill, entry, urn, level, form, fire, members) in URNS {
            if members && !crate::MEMBERS {
                continue;
            }
            let unfired = format!("urns_{urn}_unfired");
            let mut client = crafter(
                engine,
                &format!("wheel_{skill}{entry}"),
                &WHEEL,
                &["softclay"; 2],
            );
            set_crafting(engine, &client, level);
            let before = xp(engine, &client);
            open(engine, &mut client, &WHEEL);
            pick_menu(engine, &mut client, "a");
            pick_menu(engine, &mut client, skill);
            let said = pick(engine, &mut client, entry, 8);
            assert_eq!(held(engine, &client, &unfired), 1, "{urn} {said:?}");
            assert_eq!(xp(engine, &client) - before, form, "{urn}");

            // Fired by a level that can't crack it.
            let mut client = crafter(engine, &format!("oven_{skill}{entry}"), &OVEN, &[&unfired]);
            let before = xp(engine, &client);
            let menu = open(engine, &mut client, &OVEN);
            assert_eq!(menu.names.len(), 1, "{urn}");
            assert_eq!(menu.verb, 0, "Make");
            assert_eq!(
                menu.prompt,
                "Choose how many you wish to make, then<br>click on the item to begin."
            );
            let said = pick(engine, &mut client, "a", 10);
            let name = menu.names[0].to_lowercase();
            let a = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            assert_eq!(
                said,
                [
                    format!("You put {a} {name} in the oven."),
                    format!("You remove the {name} from the oven.")
                ]
            );
            assert_eq!(held(engine, &client, &format!("urns_{urn}_norune")), 1);
            assert_eq!(xp(engine, &client) - before, fire, "{urn}");
        }
    });
}

#[test]
fn too_low_a_level_is_told_the_level_an_urn_needs() {
    run(|engine| {
        let mut client = crafter(engine, "urn_low", &WHEEL, &["softclay"; 2]);
        open(engine, &mut client, &WHEEL);
        pick_menu(engine, &mut client, "a");
        pick_menu(engine, &mut client, "b");
        client.resume_pausebutton(com("skillmulti2010:c"), NONE);
        let mut packets = Vec::new();
        for _ in 0..4 {
            engine.cycle();
            packets.extend(client.packets());
        }
        assert!(
            server::settexts(&packets)
                .iter()
                .any(|(_, t)| t == "You need a Crafting skill of 41 to make a fishing urn."),
            "{:?}",
            server::settexts(&packets)
        );
        assert_eq!(held(engine, &client, "softclay"), 2);
    });
}

#[test]
fn urns_come_ahead_of_pots_in_the_oven() {
    run(|engine| {
        let mut client = crafter(
            engine,
            "urn_mixed",
            &OVEN,
            &[
                "pot_unfired",
                "urns_mining1_unfired",
                "urns_cooking2_unfired",
            ],
        );
        let menu = open(engine, &mut client, &OVEN);
        assert_eq!(
            menu.names,
            ["Fragile cooking urn", "Cracked mining urn", "Pot"]
        );
        let said = pick(engine, &mut client, "c", 10);
        assert_eq!(said[0], "You put a pot in the oven.");
        assert_eq!(held(engine, &client, "pot_unfired"), 0);
    });
}

#[test]
fn no_urns_to_fire_asks_the_skill_and_says_so() {
    run(|engine| {
        let mut client = crafter(engine, "urn_none", &OVEN, &[]);
        open(engine, &mut client, &OVEN);
        let menu = pick_menu(engine, &mut client, "a");
        assert_eq!(menu.prompt, "What skill would you like to fire urns for?");
        let said = pick(engine, &mut client, "d", 4);
        assert_eq!(
            said,
            ["You don't have any urns in this skill that need firing."]
        );
    });
}

#[test]
fn an_unfired_urn_on_the_oven_opens_its_menu() {
    run(|engine| {
        let mut client = crafter(engine, "urn_use", &OVEN, &["urns_smithing4_unfired"; 2]);
        let urn = obj(engine, "urns_smithing4_unfired");
        client.op_loc_t(
            OVEN.at.0,
            OVEN.at.1,
            TypeId::from_int(OVEN.loc),
            BACKPACK,
            0,
            urn,
        );
        // A strong urn is members' only.
        if crate::MEMBERS {
            assert_eq!(menu(engine, &mut client, 5).names, ["Strong smelting urn"]);
        }
    });
}

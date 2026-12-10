//! The potter's wheel's and pottery oven's menus (`skill_crafting/scripts/pottery/pottery.rs2`),
//! in the Draynor Village potter's house. The suite runs in both test binaries: a free world's
//! wheel and oven have no Plantpot.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::com;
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
    let mut packets = Vec::new();
    for _ in 0..5 {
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
        let mut names = vec!["Pot", "Pie dish", "Bowl"];
        if crate::MEMBERS {
            names.push("Plantpot");
        }
        assert_eq!(menu.names, names);
        assert_eq!(
            menu.prompt,
            "Choose how many you wish to make, then<br>click on the chosen item to begin."
        );
        assert_eq!(menu.verb, 0, "Make");
        let said = pick(engine, &mut client, "a", 8);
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
        let said = pick(engine, &mut client, "d", 8);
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
        pick(engine, &mut client, "d", 8);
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
        let mut names = vec!["Pot", "Clay ring", "Pie dish", "Bowl"];
        if crate::MEMBERS {
            names.push("Plantpot");
        }
        assert_eq!(menu.names, names);
        let said = pick(engine, &mut client, "a", 4);
        assert_eq!(said, ["You don't have any pots which need firing."]);
    });
}

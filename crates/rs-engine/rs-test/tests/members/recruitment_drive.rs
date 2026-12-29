//! Recruitment Drive at 647 (`quests/quest_recruitment_drive`), part 1: the start with Sir Amik and
//! Sir Tiffy, the no-items rule, the training grounds' portals and exit doors, and leaving them.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// Falador park, beside Sir Tiffy.
const PARK: (u16, u16) = (2997, 3373);

fn varp(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
}

fn get(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn rd_main(engine: &Engine, client: &HarnessClient) -> i32 {
    get(engine, client, "recruitmentdrive") & 7
}

fn passed(engine: &Engine, client: &HarnessClient) -> i32 {
    (get(engine, client, "recruitmentdrive") >> 15) & 0x7f
}

/// The five rooms drawn for this run, in order.
fn order(engine: &Engine, client: &HarnessClient) -> Vec<i32> {
    let v = get(engine, client, "rd_rooms_tempvar") >> 8;
    (0..5).map(|i| (v >> (i * 3)) & 7).collect()
}

fn slot_of(engine: &Engine, inv: &str) -> TypeId {
    engine.cache.invs.get_by_debugname(inv).unwrap().id
}

fn put(engine: &mut Engine, client: &HarnessClient, inv: &str, name: &str) {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = slot_of(engine, inv);
    let slot = if name == "bronze_sword" { 3 } else { 0 };
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn empty(engine: &mut Engine, client: &HarnessClient, inv: &str) {
    let inv = slot_of(engine, inv);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .clear();
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn in_grounds(engine: &Engine, client: &HarnessClient) -> bool {
    let (x, z) = at(engine, client);
    (x >> 6, z >> 6) == (38, 77)
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

/// Stands beside the npc of that name and talks to it, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Vec<String> {
    let want = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let (nid, level, x, z): (Nid, u8, u16, u16) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.y(), c.x(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk.texts
}

/// Clicks the loc's first option from (x, z) and answers what it asks.
fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    loc: (u16, u16),
    choices: &[&str],
) -> Vec<String> {
    let id = engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id;
    client.op_loc(1, loc.0, loc.1, id);
    converse(engine, client, choices, 40).texts
}

fn local(x: u16, z: u16) -> (u16, u16) {
    (38 * 64 + x, 77 * 64 + z)
}

/// (exit door, exit portal) of rooms 1 to 7, from the map (l38_77).
fn exits(room: i32) -> ((u16, u16), (u16, u16)) {
    let (d, p) = match room {
        1 => ((40, 44), (39, 44)),
        2 => ((15, 51), (14, 51)),
        3 => ((31, 35), (32, 35)),
        4 => ((48, 28), (49, 28)),
        5 => ((14, 28), (15, 28)),
        6 => ((46, 12), (47, 12)),
        7 => ((20, 15), (20, 16)),
        _ => panic!("no room {room}"),
    };
    (local(d.0, d.1), local(p.0, p.1))
}

#[test]
fn recruitment_drive_start_rooms_and_leaving() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let mut client = engine.harness_login_returning("rd_start").expect("login");
        settle(engine, &mut client, 10);
        empty(engine, &client, "inv");
        empty(engine, &client, "worn");

        // Sir Amik does not recommend without Black Knights' Fortress and Druidic Ritual.
        set(engine, &client, "spy", 4);
        talk(engine, &mut client, "sir_amik_varze", &[]);
        assert_eq!(rd_main(engine, &client), 0);

        set(engine, &client, "druidquest", 4);
        let amik = talk(
            engine,
            &mut client,
            "sir_amik_varze",
            &["Yes, please. Sign me up!"],
        );
        assert!(
            amik.join(" ").contains("already HAVE put you forward"),
            "{amik:?}"
        );
        assert_eq!(rd_main(engine, &client), 1);

        // No items, nothing worn, no familiar.
        let go = ["Yes, let's go!"];
        for inv in ["inv", "worn"] {
            put(engine, &client, inv, "bronze_sword");
            talk(engine, &mut client, "rd_teleporter_guy", &go);
            assert!(!in_grounds(engine, &client), "taken in with {inv}");
            empty(engine, &client, inv);
        }
        // Any npc but Hans stands for a familiar (lore_has_familiar); 6829 is a spirit wolf.
        set(engine, &client, "lore_npc_head", 6829);
        talk(engine, &mut client, "rd_teleporter_guy", &go);
        assert!(!in_grounds(engine, &client), "taken in with a familiar");
        set(engine, &client, "lore_npc_head", -1);

        talk(engine, &mut client, "rd_teleporter_guy", &go);
        settle(engine, &mut client, 3);
        assert!(in_grounds(engine, &client), "{:?}", at(engine, &client));
        let rooms = order(engine, &client);
        let mut distinct = rooms.clone();
        distinct.sort();
        distinct.dedup();
        assert!(
            distinct.len() == 5 && distinct.iter().all(|r| (1..=7).contains(r)),
            "{rooms:?}"
        );

        // The first room's exit door stays shut until the room is passed.
        let (door, _) = exits(rooms[0]);
        let before = at(engine, &client);
        click(
            engine,
            &mut client,
            &format!("rd_room{}_exitdoor", rooms[0]),
            door,
            &[],
        );
        settle(engine, &mut client, 5);
        assert_eq!(passed(engine, &client), 0);
        assert!(in_grounds(engine, &client), "{before:?}");

        // Passed rooms, each through its door and exit portal to the next; after the fifth, the park.
        for (i, &room) in rooms.iter().enumerate() {
            let v = get(engine, &client, "recruitmentdrive");
            set(engine, &client, "recruitmentdrive", v | 1 << (14 + room));
            let (door, portal) = exits(room);
            click(
                engine,
                &mut client,
                &format!("rd_room{room}_exitdoor"),
                door,
                &[],
            );
            settle(engine, &mut client, 5);
            click(
                engine,
                &mut client,
                &format!("rd_portal_room{room}_exit"),
                portal,
                &[],
            );
            settle(engine, &mut client, 8);
            assert_eq!(
                in_grounds(engine, &client),
                i < 4,
                "after room {room}: {:?}",
                at(engine, &client)
            );
        }
        // Part 5 gives the rewards; the run's progress is cleared on leaving.
        assert_eq!(passed(engine, &client), 0);
        assert_eq!(rd_main(engine, &client), 1);

        // Back again, then out by the entrance portal: a chat option keeps the player in.
        talk(engine, &mut client, "rd_teleporter_guy", &go);
        settle(engine, &mut client, 3);
        let (x, z) = at(engine, &client);
        let first = order(engine, &client)[0];
        let entrance = match first {
            1 => local(58, 44),
            2 => local(28, 51),
            3 => local(23, 36),
            4 => local(39, 28),
            5 => local(7, 28),
            6 => local(35, 12),
            _ => local(19, 7),
        };
        let portal = format!("rd_portal_room{first}_entrance");
        click(engine, &mut client, &portal, entrance, &["NO"]);
        assert!(in_grounds(engine, &client), "from {x},{z}");
        let v = get(engine, &client, "recruitmentdrive");
        set(engine, &client, "recruitmentdrive", v | 1 << (14 + first));
        let mut out = click(engine, &mut client, &portal, entrance, &["YES"]);
        // Sir Tiffy speaks once the fade back to the park is over.
        out.extend(converse(engine, &mut client, &[], 40).texts);
        settle(engine, &mut client, 3);
        assert_eq!(at(engine, &client), PARK);
        assert!(out.join(" ").contains("jolly bad luck"), "{out:?}");
        assert_eq!(passed(engine, &client), 0);

        // Leaving by any other way also ends the run and takes the puzzle items.
        talk(engine, &mut client, "rd_teleporter_guy", &go);
        settle(engine, &mut client, 3);
        put(engine, &client, "inv", "rd_metal_spade");
        engine.harness_telejump(client.pid, PARK.0, 0, PARK.1);
        settle(engine, &mut client, 3);
        let spade = engine
            .cache
            .objs
            .get_by_debugname("rd_metal_spade")
            .unwrap()
            .id;
        let inv = slot_of(engine, "inv");
        assert_eq!(
            engine.harness_player(client.pid).unwrap().invs[&inv].total(spade),
            0
        );

        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

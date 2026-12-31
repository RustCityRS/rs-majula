//! Recruitment Drive at 647 (`quests/quest_recruitment_drive`), part 1: the start with Sir Amik and
//! Sir Tiffy, the no-items rule, the training grounds' portals and exit doors, and leaving them.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::subject::ScriptSubject;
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
        // As the real client: an idle one still says it is there.
        client.send(ClientProt::NoTimeout, &[]);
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

/// Where the player lands in rooms 1 to 7 (the ^rd_arrive_room constants).
fn arrival(room: i32) -> (u16, u16) {
    let (x, z) = match room {
        1 => (57, 44),
        2 => (27, 51),
        3 => (24, 36),
        4 => (40, 28),
        5 => (8, 28),
        6 => (36, 12),
        7 => (19, 8),
        _ => panic!("no room {room}"),
    };
    local(x, z)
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
            // The room is passed, so its puzzle's way across (room 1's bridge) is behind the
            // player: stand on the near side of the exit door, away from the portal.
            let near = (2 * door.0 - portal.0, 2 * door.1 - portal.1);
            engine.harness_telejump(client.pid, near.0, 0, near.1);
            settle(engine, &mut client, 3);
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
            if i < 4 {
                let next = rooms[i + 1];
                assert_eq!(
                    at(engine, &client),
                    arrival(next),
                    "after room {room}, in room {next}"
                );
            }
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

/// Puts a run in a short passed room and takes its portal into `room`.
fn enter(engine: &mut Engine, client: &mut HarnessClient, room: i32) -> Vec<String> {
    talk(engine, client, "rd_teleporter_guy", &["Yes, let's go!"]);
    settle(engine, client, 3);
    converse(engine, client, &[], 60);
    // Lock room runs come through Sir Tinley's room: its door is a plain one, a few steps off.
    let prev = if room == 5 { 4 } else { 5 };
    let arrival = if prev == 5 {
        local(8, 28)
    } else {
        local(40, 28)
    };
    let low = get(engine, client, "rd_rooms_tempvar") & 0xff;
    let order = prev | room << 3 | 1 << 6 | 3 << 9 | 6 << 12;
    set(engine, client, "rd_rooms_tempvar", low | order << 8);
    let v = get(engine, client, "recruitmentdrive");
    set(engine, client, "recruitmentdrive", v | 1 << (14 + prev));
    engine.harness_telejump(client.pid, arrival.0, 0, arrival.1);
    settle(engine, client, 3);
    let (door, portal) = exits(prev);
    let name = format!("rd_room{prev}_exitdoor");
    click(engine, client, &name, door, &[]);
    settle(engine, client, 25);
    let name = format!("rd_portal_room{prev}_exit");
    let mut said = click(engine, client, &name, portal, &[]);
    settle(engine, client, 1);
    said.extend(converse(engine, client, &[], 80).texts);
    said
}

/// Whether the room's passed bit is set.
fn done(engine: &Engine, client: &HarnessClient, room: i32) -> bool {
    get(engine, client, "recruitmentdrive") & 1 << (14 + room) != 0
}

/// Puts the player on a free tile beside the loc at (x, z), for a click.
fn beside(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    engine.harness_telejump(client.pid, x, 0, z - 1);
    settle(engine, client, 3);
}

fn statue(engine: &mut Engine, client: &mut HarnessClient, n: u16) -> Vec<String> {
    let at = local(18 + (n - 1) / 3 * 2, 54 - (n - 1) % 3 * 3);
    let name = format!("rd_statue_multi_{n}");
    let id = engine.cache.locs.get_by_debugname(&name).unwrap().id;
    client.op_loc(1, at.0, at.1, id);
    let talk = converse(engine, client, &[], 60);
    let mut out = talk.texts;
    out.extend(talk.messages);
    out
}

fn press(engine: &mut Engine, client: &mut HarnessClient, com: &str) -> Vec<String> {
    client.if_button(1, rs_test::names::com(com), 0xFFFF, rs_ver::TypeId::NULL);
    let talk = converse(engine, client, &[], 60);
    let mut out = talk.texts;
    out.extend(talk.messages);
    out
}

/// The player is back in the park with the run cleared, told off by Sir Tiffy.
fn thrown_out(engine: &mut Engine, client: &mut HarnessClient, mut said: Vec<String>) {
    // Two waits with nothing to answer in a row outlast the engine's silent-client limit.
    // Only the packet: a tick here would swallow the box the next converse has to answer.
    client.send(ClientProt::NoTimeout, &[]);
    said.extend(converse(engine, client, &[], 60).texts);
    settle(engine, client, 3);
    assert_eq!(at(engine, client), PARK, "{said:?}");
    assert_eq!(passed(engine, client), 0);
    assert!(said.join(" ").contains("jolly bad luck"), "{said:?}");
}

/// The statue hidden at each value of rd_room_order (1 to 12).
const HIDDEN: [u16; 12] = [6, 5, 4, 3, 2, 1, 10, 11, 12, 9, 8, 7];

const WORDS: [[u8; 4]; 6] = [*b"BITE", *b"FISH", *b"LAST", *b"MEAT", *b"RAIN", *b"TIME"];

#[test]
fn recruitment_drive_table_tinley_itchood_terprett() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let mut client = engine.harness_login_returning("rd_wits").expect("login");
        let c = &mut client;
        settle(engine, c, 10);
        empty(engine, c, "inv");
        empty(engine, c, "worn");
        set(engine, c, "spy", 4);
        set(engine, c, "druidquest", 4);
        set(engine, c, "recruitmentdrive", 1);

        // Lady Table: the statue that was missing is the one to touch.
        for right in [true, false] {
            let said = enter(engine, c, 2).join(" ");
            assert!(
                said.contains("test your observation"),
                "table {right}: [{said}]"
            );
            let v = get(engine, c, "rd_rooms_tempvar") & 0xff;
            assert!((1..=12).contains(&v), "no statue taken: {v}");
            settle(engine, c, 20);
            converse(engine, c, &[], 60);
            assert_eq!((get(engine, c, "recruitmentdrive") >> 3) & 0xfff, 0);
            let hidden = HIDDEN[v as usize - 1];
            let n = if right { hidden } else { hidden % 12 + 1 };
            beside(engine, c, local(18 + (n - 1) / 3 * 2, 54 - (n - 1) % 3 * 3));
            let said = statue(engine, c, n);
            if right {
                assert!(done(engine, c, 2), "{said:?}");
                engine.harness_telejump(c.pid, PARK.0, 0, PARK.1);
                settle(engine, c, 3);
            } else {
                thrown_out(engine, c, said);
            }
        }

        // Sir Tinley: standing still passes, a step fails.
        for still in [true, false] {
            enter(engine, c, 4);
            let said = talk(engine, c, "rd_observer_room_4", &[]).join(" ");
            assert!(said.contains("Patience"), "tinley {still}: [{said}]");
            if still {
                settle(engine, c, 20);
                let said = converse(engine, c, &[], 60).texts;
                assert!(done(engine, c, 4), "{said:?}");
                engine.harness_telejump(c.pid, PARK.0, 0, PARK.1);
                settle(engine, c, 3);
            } else {
                let (x, z) = at(engine, c);
                c.move_gameclick(x, z + 3);
                let said = converse(engine, c, &[], 60).texts;
                thrown_out(engine, c, said);
            }
        }

        // Sir Ren Itchood: the word in his rhyme opens the lock.
        for right in [true, false] {
            enter(engine, c, 5);
            let said = talk(
                engine,
                c,
                "rd_observer_room_5",
                &["Can I have a different clue?"],
            );
            assert!(said.join(" ").contains("Hidden amongst"), "{said:?}");
            let word = WORDS[(get(engine, c, "rd_rooms_tempvar") & 7) as usize - 1];
            let (door, _) = exits(5);
            beside(engine, c, door);
            engine.harness_telejump(c.pid, door.0 - 1, 0, door.1);
            settle(engine, c, 3);
            click(engine, c, "rd_room5_exitdoor", door, &[]);
            for (i, letter) in ["a", "b", "c", "d"].iter().enumerate() {
                let mut steps = i32::from(word[i] - b'A');
                if !right && i == 0 {
                    steps += 1;
                }
                for _ in 0..steps {
                    let com = rs_test::names::com(&format!("rd_combolock:rd{letter}_right"));
                    c.if_button(1, com, 0xFFFF, rs_ver::TypeId::NULL);
                    engine.tick();
                }
            }
            let said = press(engine, c, "rd_combolock:rdenter");
            if right {
                assert!(done(engine, c, 5), "{said:?}");
                engine.harness_telejump(c.pid, PARK.0, 0, PARK.1);
                settle(engine, c, 3);
            } else {
                assert!(said.join(" ").contains("failed to solve"), "{said:?}");
                thrown_out(engine, c, said);
            }
        }

        // Ms Hynn Terprett: each of the five riddles, answered right and then wrong.
        for riddle in 1..=5 {
            for right in [true, false] {
                enter(engine, c, 7);
                let low = get(engine, c, "rd_rooms_tempvar") & !0xff;
                set(engine, c, "rd_rooms_tempvar", low | riddle);
                let choice = match (riddle, right) {
                    (2, true) => "The number of false statements here is three.",
                    (2, false) => "The number of false statements here is one.",
                    (4, true) => "The wolves.",
                    (4, false) => "The large fire.",
                    (5, true) => "Bucket A",
                    (5, false) => "Bucket D",
                    _ => "",
                };
                let mut said = talk(engine, c, "rd_observer_room_7", &[choice]);
                if riddle == 1 || riddle == 3 {
                    let answer = if riddle == 1 { 0 } else { 10 };
                    c.resume_p_countdialog(if right { answer } else { answer + 1 });
                    said.extend(converse(engine, c, &[], 60).texts);
                }
                if right {
                    assert!(done(engine, c, 7), "riddle {riddle}: {said:?}");
                    engine.harness_telejump(c.pid, PARK.0, 0, PARK.1);
                    settle(engine, c, 3);
                } else {
                    thrown_out(engine, c, said);
                }
            }
        }

        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// Room 1's item locs, on the side the player starts and on the far one.
const FOX: (u16, u16) = (53, 46);
const GRAIN: (u16, u16) = (54, 46);
const CHICKEN: (u16, u16) = (55, 46);
const FOX_FAR: (u16, u16) = (43, 42);
const GRAIN_FAR: (u16, u16) = (42, 42);
const CHICKEN_FAR: (u16, u16) = (41, 42);

/// Picks up one of the crossing's three from its side of the bridge.
fn pick(engine: &mut Engine, client: &mut HarnessClient, what: &str, far: bool) {
    let (name, at) = match (what, far) {
        ("fox", false) => ("rd_room2_fox_multi", FOX),
        ("sack", false) => ("rd_room2_grain_multi", GRAIN),
        ("chicken", false) => ("rd_room2_chicken_multi", CHICKEN),
        ("fox", true) => ("rd_room2_fox_multi_right", FOX_FAR),
        ("sack", true) => ("rd_room2_grain_multi_right", GRAIN_FAR),
        ("chicken", true) => ("rd_room2_chicken_multi_right", CHICKEN_FAR),
        _ => panic!("no {what}"),
    };
    let at = local(at.0, at.1);
    beside(engine, client, at);
    click(engine, client, name, at, &[]);
    settle(engine, client, 3);
}

/// Takes what is carried off again, which sets it down.
fn set_down(engine: &mut Engine, client: &mut HarnessClient, what: &str) {
    let com = match what {
        "fox" => "wornitems:rhand",
        "chicken" => "wornitems:lhand",
        _ => "wornitems:back",
    };
    client.if_button(1, rs_test::names::com(com), 0xFFFF, rs_ver::TypeId::NULL);
    settle(engine, client, 3);
}

fn carried(engine: &Engine, client: &HarnessClient) -> usize {
    let player = engine.harness_player(client.pid).unwrap();
    let ids: Vec<TypeId> = ["rd_fox", "rd_chicken", "rd_sack"]
        .iter()
        .map(|n| engine.cache.objs.get_by_debugname(n).unwrap().id)
        .collect();
    let inv = slot_of(engine, "worn");
    let worn = player.invs.get(&inv).unwrap();
    ids.iter().filter(|&&id| worn.total(id) > 0).count()
}

/// Clicks Cross at whichever end the player is on; what was said.
fn cross(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let west = at(engine, client).0 < local(48, 44).0;
    let (name, loc, from) = if west {
        ("rd_bridge_right", local(45, 44), local(44, 44))
    } else {
        ("rd_bridge_left", local(51, 44), local(52, 44))
    };
    engine.harness_telejump(client.pid, from.0, 0, from.1);
    settle(engine, client, 3);
    let id = engine.cache.locs.get_by_debugname(name).unwrap().id;
    client.op_loc(1, loc.0, loc.1, id);
    let talk = converse(engine, client, &[], 60);
    let mut said = talk.texts;
    said.extend(talk.messages);
    settle(engine, client, 12);
    said.extend(converse(engine, client, &[], 60).texts);
    said
}

fn leye(engine: &Engine) -> Option<(Nid, u16)> {
    let want = engine
        .cache
        .npcs
        .get_by_debugname("rd_combat_npc_room_3")
        .unwrap()
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.stats.levels[NpcStat::Hitpoints as usize],
            )
        })
}

#[test]
fn recruitment_drive_spishyus_and_leye() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let mut client = engine.harness_login_returning("rd_leye").expect("login");
        let c = &mut client;
        settle(engine, c, 10);
        empty(engine, c, "inv");
        empty(engine, c, "worn");
        set(engine, c, "spy", 4);
        set(engine, c, "druidquest", 4);
        set(engine, c, "recruitmentdrive", 1);

        // Sir Spishyus: grain alone across leaves the fox with the chicken.
        let said = enter(engine, c, 1).join(" ");
        assert!(said.contains("take this fox, this chicken"), "{said}");
        let again = talk(engine, c, "rd_observer_room_1", &[]).join(" ");
        assert!(again.contains("I am afraid not"), "{again}");
        pick(engine, c, "sack", false);
        assert_eq!(carried(engine, c), 1);
        let said = cross(engine, c);
        thrown_out(engine, c, said);
        assert_eq!(carried(engine, c), 0);

        // Fox alone across leaves the chicken with the grain.
        enter(engine, c, 1);
        pick(engine, c, "fox", false);
        let said = cross(engine, c);
        thrown_out(engine, c, said);

        // Two at once are too heavy for the bridge; then the known order.
        enter(engine, c, 1);
        pick(engine, c, "fox", false);
        pick(engine, c, "chicken", false);
        let said = cross(engine, c).join(" ");
        assert!(said.contains("more than 5 Kg"), "{said}");
        assert_eq!(at(engine, c), local(52, 44));
        set_down(engine, c, "fox");
        assert_eq!(carried(engine, c), 1);
        let said = cross(engine, c).join(" ");
        assert!(said.contains("rickety bridge"), "{said}");
        assert_eq!(at(engine, c), local(44, 44));
        set_down(engine, c, "chicken");
        cross(engine, c);
        assert_eq!(at(engine, c), local(52, 44));
        pick(engine, c, "fox", false);
        cross(engine, c);
        set_down(engine, c, "fox");
        pick(engine, c, "chicken", true);
        cross(engine, c);
        set_down(engine, c, "chicken");
        pick(engine, c, "sack", false);
        cross(engine, c);
        set_down(engine, c, "sack");
        cross(engine, c);
        pick(engine, c, "chicken", false);
        cross(engine, c);
        assert!(!done(engine, c, 1));
        set_down(engine, c, "chicken");
        assert!(done(engine, c, 1));
        assert_eq!(carried(engine, c), 0);
        let well = talk(engine, c, "rd_observer_room_1", &[]).join(" ");
        assert!(well.contains("well done on solving my puzzle"), "{well}");
        engine.harness_telejump(c.pid, PARK.0, 0, PARK.1);
        settle(engine, c, 3);

        // Sir Leye: no man can finish him, a woman can. No prayers in his room.
        for female in [false, true] {
            engine.harness_player_mut(c.pid).unwrap().gender = u8::from(female);
            // He sets on the player at once and hits hard: a new account would be dead first.
            let player = engine.harness_player_mut(c.pid).unwrap();
            player.stats.levels[..3].fill(99);
            rs_test::life::set(player, 99 * rs_test::life::SCALE);
            let said = enter(engine, c, 3).join(" ");
            assert!(said.contains("undefeatable by any man"), "{said}");
            client_pray(engine, c);
            let (nid, hp) = leye(engine).expect("Sir Leye comes");
            // The strong player hits back as soon as he sets on them.
            assert!(hp > 100 && hp <= 210, "{hp}");
            engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
            c.op_npc(2, nid);
            let mut healed = false;
            for _ in 0..200 {
                rs_test::life::set(
                    engine.harness_player_mut(c.pid).unwrap(),
                    99 * rs_test::life::SCALE,
                );
                settle(engine, c, 1);
                match leye(engine) {
                    Some((_, hp)) if !female && hp > 100 => healed = true,
                    None => break,
                    _ => {}
                }
                if healed {
                    break;
                }
            }
            if female {
                assert!(leye(engine).is_none(), "she cannot finish him");
                assert!(done(engine, c, 3));
                let well = talk(engine, c, "rd_observer_room_3", &[]).join(" ");
                assert!(well.contains("Excellent work"), "{well}");
            } else {
                assert!(healed, "{:?}", leye(engine).map(|l| l.1));
                assert!(!done(engine, c, 3));
            }
            // He goes when the player leaves.
            engine.harness_telejump(c.pid, PARK.0, 0, PARK.1);
            settle(engine, c, 10);
            assert!(leye(engine).is_none(), "Sir Leye stayed");
        }

        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// Thick Skin is refused: the prayer varp stays clear.
fn client_pray(engine: &mut Engine, client: &mut HarnessClient) {
    client.if_button(
        1,
        rs_test::names::com("prayer:prayer_buttons"),
        0,
        rs_ver::TypeId::NULL,
    );
    settle(engine, client, 3);
    let active = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(1395)
        .as_int();
    assert_eq!(active, 0, "a prayer took");
}

// -- Miss Cheevers, the room of resourcefulness (room 6). --

/// The backpack slot holding `name`.
fn held(engine: &Engine, client: &HarnessClient, name: &str) -> (u16, TypeId) {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = slot_of(engine, "inv");
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    let slot = (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("no {name} held"));
    (slot, o)
}

fn count(engine: &Engine, client: &HarnessClient, name: &str) -> usize {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = slot_of(engine, "inv");
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28).filter(|&s| inv.has_at(s, o)).count()
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

/// Everything the script showed: boxes, then chat messages.
fn heard(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> String {
    let talk = converse(engine, client, choices, 80);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    let mut out = talk.texts;
    out.extend(talk.messages);
    out.join(" ")
}

/// The server does not walk a player to a loc (the client does), so the room's
/// things are used from a free tile beside them. Locs off this list are used
/// from where the player is.
fn walk_up(engine: &mut Engine, client: &mut HarnessClient, loc: (u16, u16)) {
    let tile = match loc {
        (x @ 39..=42, 16) => (x, 15),
        (x @ 39..=42, 8) => (x, 9),
        (x @ 36..=37, 15) => (x, 14),
        (37, 9) | (36, 10) => (37, 10),
        (43, 15) => (42, 15),
        (44, 15) | (45, 14) => (44, 14),
        (44, 9) => (43, 9),
        (45, 12) => (44, 12),
        (40, 12) => (40, 11),
        _ => return,
    };
    let at = local(tile.0, tile.1);
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    settle(engine, client, 2);
}

fn search(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> String {
    walk_up(engine, client, (x, z));
    let at = local(x, z);
    let id = loc_id(engine, name);
    client.op_loc(1, at.0, at.1, id);
    heard(engine, client, choices)
}

fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    item: &str,
    name: &str,
    (x, z): (u16, u16),
) -> String {
    walk_up(engine, client, (x, z));
    let at = local(x, z);
    let id = loc_id(engine, name);
    let (slot, obj) = held(engine, client, item);
    client.op_loc_t(at.0, at.1, id, BACKPACK, slot, obj);
    heard(engine, client, &[])
}

fn use_on_item(
    engine: &mut Engine,
    client: &mut HarnessClient,
    item: &str,
    target: &str,
) -> String {
    let (from, a) = held(engine, client, item);
    let (to, b) = held(engine, client, target);
    client.if_button_t(BACKPACK, from, a, BACKPACK, to, b);
    heard(engine, client, &[])
}

#[test]
fn recruitment_drive_cheevers_chemistry_room() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let mut client = engine.harness_login_returning("rd_chem").expect("login");
        let c = &mut client;
        settle(engine, c, 10);
        empty(engine, c, "inv");
        empty(engine, c, "worn");
        set(engine, c, "spy", 4);
        set(engine, c, "druidquest", 4);
        set(engine, c, "recruitmentdrive", 1);

        let said = enter(engine, c, 6).join(" ");
        assert!(said.contains("Welcome to my challenge"), "{said}");
        solve_chemistry(engine, c);
        settle(engine, c, 25);
        search(engine, c, "rd_portal_room6_exit", (47, 12), &[]);
        settle(engine, c, 3);
        assert_eq!(self::at(engine, c), arrival(1), "on to the next room");

        // Giving up takes the room's things back.
        converse(engine, c, &[], 80);
        search(engine, c, "rd_portal_room1_entrance", (58, 44), &["YES"]);
        settle(engine, c, 10);
        assert_eq!(self::at(engine, c), PARK);
        for name in ["rd_chem_book", "rd_shears", "vial_empty", "ashes"] {
            assert_eq!(count(engine, c, name), 0, "{name} left the grounds");
        }
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// Room 6 from its arrival to the unlocked exit door.
fn solve_chemistry(engine: &mut Engine, c: &mut HarnessClient) {
    let said = talk(engine, c, "miss_cheevers", &[]).join(" ");
    assert!(said.contains("forbidden by our rules"), "{said}");

    // The notes are not there until she has been begged.
    let said = search(engine, c, "rd_bookshelf_old_tall2", (37, 15), &[]);
    assert!(said.contains("anything interesting"), "{said}");
    let said = talk(engine, c, "miss_cheevers", &[]).join(" ");
    assert!(said.contains("REALLY stuck"), "{said}");

    let said = search(engine, c, "rd_stone_door", (45, 12), &[]);
    assert!(said.contains("stone slab here"), "{said}");

    // The shelves: north row 1 to 4, south row 1 to 4.
    search(
        engine,
        c,
        "rd_shelves_chemicals_1",
        (39, 16),
        &["Take both vials."],
    );
    search(engine, c, "rd_shelves_chemicals_2", (40, 16), &["YES"]);
    search(engine, c, "rd_shelves_chemicals_3", (41, 16), &["YES"]);
    search(engine, c, "rd_shelves_chemicals_4", (42, 16), &["YES"]);
    search(
        engine,
        c,
        "rd_shelves_chemicals_5",
        (42, 8),
        &["Take all three vials"],
    );
    search(engine, c, "rd_shelves_chemicals_6", (41, 8), &["YES"]);
    search(engine, c, "rd_shelves_chemicals_7", (40, 8), &["YES"]);
    search(engine, c, "rd_shelves_chemicals_8", (39, 8), &["YES"]);
    let said = search(engine, c, "rd_shelves_chemicals_1", (39, 16), &[]);
    assert!(said.contains("nothing of interest"), "{said}");
    for (name, n) in [
        ("rd_acetic_acid", 1),
        ("rd_dihydrogen_monoxide", 4),
        ("rd_cupric_sulphate", 1),
        ("rd_gypsum", 1),
        ("rd_sodium_chloride", 1),
        ("rd_copper_ore_powder", 1),
        ("rd_tin_ore_powder", 1),
        ("rd_nitorus_oxide", 1),
    ] {
        assert_eq!(count(engine, c, name), n, "{name}");
    }

    // The bookshelves, the crates and the chest.
    search(engine, c, "rd_bookshelf_old_tall2", (37, 15), &[]);
    search(engine, c, "rd_bookshelf_old_tall", (36, 15), &[]);
    search(engine, c, "rd_bookshelf_old_tall4", (37, 9), &[]);
    let said = search(engine, c, "rd_small_crates", (43, 15), &[]);
    assert!(said.contains("you find a tin"), "{said}");
    let said = search(engine, c, "rd_large_crate", (44, 15), &[]);
    assert!(said.contains("you find some wire"), "{said}");
    search(engine, c, "rd_large_crates", (44, 9), &[]);
    search(engine, c, "rd_chest_closed", (45, 14), &[]);
    settle(engine, c, 3);
    search(engine, c, "rd_chest_open", (45, 14), &[]);
    for name in [
        "rd_chem_book",
        "rd_magnet",
        "rd_knife",
        "rd_tin",
        "rd_wire",
        "rd_chisel",
        "rd_shears",
    ] {
        assert_eq!(count(engine, c, name), 1, "{name}");
    }

    // The spade lies on the floor by the table; only one is carried.
    let at = local(41, 13);
    engine.harness_telejump(c.pid, at.0, 0, at.1);
    settle(engine, c, 2);
    let spade = engine
        .cache
        .objs
        .get_by_debugname("rd_metal_spade")
        .unwrap()
        .id;
    c.op_obj(3, at.0, at.1, spade);
    settle(engine, c, 8);
    assert_eq!(count(engine, c, "rd_metal_spade"), 1);
    engine.harness_add_obj(at.0, 0, at.1, spade, 1);
    settle(engine, c, 2);
    c.op_obj(3, at.0, at.1, spade);
    let said = heard(engine, c, &[]);
    assert!(said.contains("You don't need another spade"), "{said}");
    assert_eq!(count(engine, c, "rd_metal_spade"), 1);

    // The handle of the stone door.
    let (slot, n2o) = held(engine, c, "rd_nitorus_oxide");
    c.if_button(1, BACKPACK, slot, n2o);
    let said = heard(engine, c, &[]);
    assert!(said.contains("hahahahahahaha"), "{said}");
    use_on_loc(
        engine,
        c,
        "rd_metal_spade",
        "rd_wooden_table_bunsen_burner",
        (40, 12),
    );
    assert_eq!(count(engine, c, "rd_metal_spade_no_handle"), 1);
    assert_eq!(count(engine, c, "ashes"), 1);
    let head = "rd_metal_spade_no_handle";
    let said = use_on_loc(engine, c, head, "rd_stone_door", (45, 12));
    assert!(said.contains("nearly a perfect fit"), "{said}");
    // Pulled too soon, it slides out again.
    let said = search(engine, c, "rd_stone_door", (45, 12), &[]);
    assert!(said.contains("comes loose"), "{said}");
    use_on_loc(engine, c, head, "rd_stone_door", (45, 12));
    use_on_loc(engine, c, "rd_cupric_sulphate", "rd_stone_door", (45, 12));
    let said = use_on_loc(
        engine,
        c,
        "rd_dihydrogen_monoxide",
        "rd_stone_door",
        (45, 12),
    );
    assert!(said.contains("expands slightly"), "{said}");
    let said = search(engine, c, "rd_stone_door", (45, 12), &[]);
    assert!(said.contains("swing the stone door open"), "{said}");
    search(engine, c, "rd_stone_door", (45, 12), &[]);
    settle(engine, c, 3);
    assert_eq!(self::at(engine, c), local(46, 12), "through the stone door");

    // The key: plaster impression, both ores, the burner, then out of the tin.
    use_on_item(engine, c, "rd_gypsum", "rd_tin");
    let said = use_on_item(engine, c, "rd_dihydrogen_monoxide", "rd_tin_of_crap_empty");
    assert!(said.contains("seems to be hardening"), "{said}");
    let said = use_on_loc(engine, c, "rd_tinfull", "rd_key_chained", (36, 10));
    assert!(said.contains("impression of the key"), "{said}");
    use_on_item(engine, c, "rd_copper_ore_powder", "rd_keymould");
    use_on_item(engine, c, "rd_tin_ore_powder", "rd_full_keymould_copper");
    let said = use_on_loc(
        engine,
        c,
        "rd_full_keymould_unheated",
        "rd_wooden_table_bunsen_burner",
        (40, 12),
    );
    assert!(said.contains("duplicate of the key in bronze"), "{said}");
    use_on_item(engine, c, "rd_chisel", "rd_full_keymould_complete");
    assert_eq!(count(engine, c, "rd_puzzleroom_key"), 1);

    assert!(!done(engine, c, 6));
    let said = search(engine, c, "rd_room6_exitdoor", (46, 12), &[]);
    assert!(said.contains("unlock the door"), "{said}");
    assert!(done(engine, c, 6));
}

/// Solves whichever room the run has put the player in, as a player would.
fn solve(engine: &mut Engine, c: &mut HarnessClient, room: i32) {
    match room {
        1 => {
            // Sir Spishyus: the chicken first, then fox over, chicken back, grain over.
            for (what, far) in [
                ("chicken", false),
                ("fox", false),
                ("chicken", true),
                ("sack", false),
                ("chicken", false),
            ] {
                // Go back to the near side for what is still there.
                if at(engine, c).0 < local(48, 44).0 && !far {
                    cross(engine, c);
                }
                pick(engine, c, what, far);
                cross(engine, c);
                set_down(engine, c, what);
            }
        }
        2 => {
            settle(engine, c, 20);
            converse(engine, c, &[], 60);
            let v = get(engine, c, "rd_rooms_tempvar") & 0xff;
            let n = HIDDEN[v as usize - 1];
            beside(engine, c, local(18 + (n - 1) / 3 * 2, 54 - (n - 1) % 3 * 3));
            statue(engine, c, n);
        }
        3 => {
            let player = engine.harness_player_mut(c.pid).unwrap();
            player.stats.levels[..3].fill(99);
            rs_test::life::set(player, 99 * rs_test::life::SCALE);
            settle(engine, c, 5);
            let (nid, _) = leye(engine).expect("Sir Leye comes");
            // Shorten the fight; only a woman's blow finishes him.
            engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
            c.op_npc(2, nid);
            for _ in 0..200 {
                if leye(engine).is_none() {
                    break;
                }
                rs_test::life::set(
                    engine.harness_player_mut(c.pid).unwrap(),
                    99 * rs_test::life::SCALE,
                );
                settle(engine, c, 1);
            }
            converse(engine, c, &[], 60);
        }
        4 => {
            talk(engine, c, "rd_observer_room_4", &[]);
            settle(engine, c, 20);
            converse(engine, c, &[], 60);
        }
        5 => {
            talk(
                engine,
                c,
                "rd_observer_room_5",
                &["Can I have a different clue?"],
            );
            let word = WORDS[(get(engine, c, "rd_rooms_tempvar") & 7) as usize - 1];
            let (door, _) = exits(5);
            beside(engine, c, door);
            engine.harness_telejump(c.pid, door.0 - 1, 0, door.1);
            settle(engine, c, 3);
            click(engine, c, "rd_room5_exitdoor", door, &[]);
            for (i, letter) in ["a", "b", "c", "d"].iter().enumerate() {
                for _ in 0..word[i] - b'A' {
                    let com = rs_test::names::com(&format!("rd_combolock:rd{letter}_right"));
                    c.if_button(1, com, 0xFFFF, rs_ver::TypeId::NULL);
                    engine.tick();
                }
            }
            press(engine, c, "rd_combolock:rdenter");
        }
        6 => solve_chemistry(engine, c),
        _ => {
            let riddle = get(engine, c, "rd_rooms_tempvar") & 0xff;
            let choice = match riddle {
                2 => "The number of false statements here is three.",
                4 => "The wolves.",
                5 => "Bucket A",
                _ => "",
            };
            talk(engine, c, "rd_observer_room_7", &[choice]);
            if riddle == 1 || riddle == 3 {
                c.resume_p_countdialog(if riddle == 1 { 0 } else { 10 });
                converse(engine, c, &[], 60);
            }
        }
    }
    assert!(
        done(engine, c, room),
        "room {room} not passed at {:?}",
        at(engine, c)
    );
}

/// The quest from Sir Amik to the rewards, the shop and a death, in one run.
fn full_run(name: &str, female: bool) {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let mut client = engine.harness_login_returning(name).expect("login");
        let c = &mut client;
        settle(engine, c, 10);
        empty(engine, c, "inv");
        empty(engine, c, "worn");
        set(engine, c, "spy", 4);
        set(engine, c, "druidquest", 4);
        engine.harness_player_mut(c.pid).unwrap().gender = u8::from(female);

        let amik = ["Yes, please. Sign me up!"];
        talk(engine, c, "sir_amik_varze", &amik);
        assert_eq!(rd_main(engine, c), 1);

        // Sir Leye falls only to a woman: a man sees the Make-over Mage first.
        if !female {
            put(engine, c, "inv", "coins");
            let coins = engine.cache.objs.get_by_debugname("coins").unwrap().id;
            let inv = slot_of(engine, "inv");
            let player = engine.harness_player_mut(c.pid).unwrap();
            player.invs.get_mut(&inv).unwrap().set(0, coins, 3000);
            talk(engine, c, "make_over_mage_2676", &["Sure. Do it."]);
            for com in ["makeover_mage:choosefemale", "makeover_mage:confirm"] {
                c.if_button(1, rs_test::names::com(com), 0xFFFF, rs_ver::TypeId::NULL);
                settle(engine, c, 1);
            }
            converse(engine, c, &[], 60);
            assert_eq!(engine.harness_player(c.pid).unwrap().gender, 1);
            empty(engine, c, "inv");
        }

        let xp = |engine: &Engine, client: &HarnessClient| {
            let xp = &engine.harness_player(client.pid).unwrap().stats.xp;
            [xp[5], xp[15], xp[16]]
        };
        talk(engine, c, "rd_teleporter_guy", &["Yes, let's go!"]);
        settle(engine, c, 3);
        converse(engine, c, &[], 80);
        let rooms = order(engine, c);
        let before = xp(engine, c);
        for (i, &room) in rooms.iter().enumerate() {
            assert!(in_grounds(engine, c), "room {room}: {:?}", at(engine, c));
            solve(engine, c, room);
            let (door, portal) = exits(room);
            // Room 6's stone door and unlocked exit leave the player at its door already.
            if room != 6 {
                beside_door(engine, c, door, portal);
            }
            click(engine, c, &format!("rd_room{room}_exitdoor"), door, &[]);
            settle(engine, c, 25);
            let portal_name = format!("rd_portal_room{room}_exit");
            let mut said = click(engine, c, &portal_name, portal, &[]);
            settle(engine, c, 1);
            said.extend(converse(engine, c, &[], 80).texts);
            if i == 4 {
                settle(engine, c, 5);
                said.extend(converse(engine, c, &[], 60).texts);
                assert!(said.join(" ").contains("passed all five"), "{said:?}");
            }
        }
        settle(engine, c, 5);
        converse(engine, c, &[], 60);
        assert_eq!(at(engine, c), PARK, "{rooms:?}");
        assert_eq!(rd_main(engine, c), 2);
        let after = xp(engine, c);
        assert!((0..3).all(|i| after[i] > before[i]), "{before:?} {after:?}");
        assert_eq!(count(engine, c, "basic_tk_helm"), 1);
        assert_eq!(count(engine, c, "rd_makeover_ticket"), usize::from(!female));

        // What it opens: the Initiate armoury and a respawn in Falador.
        let coins = engine.cache.objs.get_by_debugname("coins").unwrap().id;
        let inv = slot_of(engine, "inv");
        let player = engine.harness_player_mut(c.pid).unwrap();
        player.invs.get_mut(&inv).unwrap().set(20, coins, 100_000);
        talk(engine, c, "rd_teleporter_guy", &["Can I buy some armour?"]);
        settle(engine, c, 3);
        assert!(engine.harness_player(c.pid).unwrap().is_interface_open(620));
        // Stock slot 0, the sallet; op 2 buys one.
        c.if_button(2, 620 << 16 | 25, 0, rs_ver::TypeId::NULL);
        settle(engine, c, 2);
        assert_eq!(count(engine, c, "basic_tk_helm"), 2);

        set(engine, c, "varplayerbit_9228", 2);
        let uid = engine.harness_player(c.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[queue,player_death]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("death");
        settle(engine, c, 12);
        assert_eq!(at(engine, c), (46 * 64 + 21, 52 * 64 + 50), "Falador");

        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

/// Stands at the near side of a passed room's exit door, away from its portal.
fn beside_door(engine: &mut Engine, c: &mut HarnessClient, door: (u16, u16), portal: (u16, u16)) {
    let near = (2 * door.0 - portal.0, 2 * door.1 - portal.1);
    engine.harness_telejump(c.pid, near.0, 0, near.1);
    settle(engine, c, 3);
}

#[test]
fn recruitment_drive_full_quest_as_a_woman() {
    full_run("rd_full_f", true);
}

#[test]
fn recruitment_drive_full_quest_as_a_man() {
    full_run("rd_full_m", false);
}

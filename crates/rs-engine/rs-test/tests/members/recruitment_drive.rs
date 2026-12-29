//! Recruitment Drive at 647 (`quests/quest_recruitment_drive`), part 1: the start with Sir Amik and
//! Sir Tiffy, the no-items rule, the training grounds' portals and exit doors, and leaving them.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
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
            assert!(said.contains("test your observation"), "{said}");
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
            assert!(said.contains("Patience"), "{said}");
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

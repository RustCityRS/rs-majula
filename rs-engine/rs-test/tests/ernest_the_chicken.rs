//! Ernest the Chicken at 647 (`quests/quest_haunted`, `areas/area_draynor`):
//! 289's quest in 2011's Draynor Manor. The basement's levers and doors are
//! per player (multilocs on %ernestlever and %ernest_doors), the secret room
//! opens from a candle sconce, and the front doors open from outside only.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, explore, talk_to};
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, set_recording};
use rsmod::rsmod::collision::collision_strategy::CollisionType;
#[cfg(since_647)]
use std::fs;
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

const LEVER_A: (u16, u16, u16) = (146, 3108, 9745);
const LEVER_B: (u16, u16, u16) = (147, 3118, 9752);
/// 289's 4to7, 2011's loc_144 on bit 7 of %ernest_doors.
const DOOR_4TO7: (u16, u16, u16) = (144, 3108, 9758);
/// 289's 1to2, 2011's loc_137 on bit 0.
const DOOR_1TO2: (u16, u16, u16) = (137, 3105, 9765);

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

#[cfg(since_647)]
fn loc(engine: &Engine, name: &str) -> u16 {
    let pack = &format!(
        "{}/../../{}/pack/loc.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    let _ = engine;
    fs::read_to_string(pack)
        .unwrap()
        .lines()
        .find_map(|l| {
            let (id, n) = l.split_once('=')?;
            (n == name).then(|| id.parse().unwrap())
        })
        .unwrap_or_else(|| panic!("loc.pack names {name}"))
}

fn op_loc1(client: &mut HarnessClient, (loc, x, z): (u16, u16, u16)) {
    client.op_loc(1, x, z, TypeId::from_int(loc as i32));
}

fn op_loc2(client: &mut HarnessClient, (loc, x, z): (u16, u16, u16)) {
    client.op_loc(2, x, z, TypeId::from_int(loc as i32));
}

/// A walkable tile beside (x, z), one step away.
fn next_to(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x},{z}"))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.cycle();
        client.packets();
    }
}

fn login(engine: &mut Engine, name: &str, (x, level, z): (u16, u8, u16)) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    engine.harness_telejump(client.pid, x, level, z);
    ticks(engine, &mut client, 3);
    set_recording(true);
    client
}

/// `ticks`, keeping the game messages the client was sent.
#[cfg(since_647)]
fn ticks_heard(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut heard = Vec::new();
    for _ in 0..n {
        engine.cycle();
        heard.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, text)| text),
        );
    }
    heard
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn said(text: &str) -> bool {
    calls_for("mes").iter().any(|m| m == text)
}

/// Levers start down (2011 wiki: "All levers start in the down position");
/// pulling B then A unlocks 289's 4to7 alone, which then lets the player
/// through; a door the levers keep locked offers no Open, so a click on it does
/// nothing.
#[test]
fn the_basement_levers_unlock_2011_s_doors() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let levers = varp(engine, "ernestlever");
        let doors = varp(engine, "ernestdoors");
        assert_eq!((levers, doors), (33, 668), "the cache's varps");
        let (bx, bz) = next_to(LEVER_B.1, 0, LEVER_B.2);
        let mut client = login(engine, "ernest_levers", (bx, 0, bz));
        let _ = engine.script_errors.take();
        let get = |engine: &Engine, client: &HarnessClient, id: u16| {
            engine
                .harness_player(client.pid)
                .unwrap()
                .vars
                .get(id)
                .as_int()
        };
        assert_eq!(
            get(engine, &client, doors),
            0,
            "no door unlocked at the start"
        );

        op_loc2(&mut client, LEVER_B);
        ticks(engine, &mut client, 6);
        assert!(said("The lever is down."), "{:?}", calls_for("mes"));
        op_loc1(&mut client, LEVER_B);
        ticks(engine, &mut client, 6);
        assert!(said("You pull lever B up."), "{:?}", calls_for("mes"));
        assert_eq!(get(engine, &client, levers), 1 << 2, "lever B is bit 2");

        let (ax, az) = next_to(LEVER_A.1, 0, LEVER_A.2);
        engine.harness_telejump(client.pid, ax, 0, az);
        ticks(engine, &mut client, 3);
        op_loc1(&mut client, LEVER_A);
        ticks(engine, &mut client, 6);
        assert!(said("You pull lever A up."));
        assert_eq!(get(engine, &client, levers), (1 << 1) | (1 << 2));
        assert_eq!(
            get(engine, &client, doors),
            1 << 7,
            "4to7 alone is unlocked"
        );

        // 4to7 lets the player through to the room beyond.
        let (dx, dz) = next_to(DOOR_4TO7.1, 0, DOOR_4TO7.2);
        engine.harness_telejump(client.pid, dx, 0, dz);
        ticks(engine, &mut client, 3);
        op_loc1(&mut client, DOOR_4TO7);
        ticks(engine, &mut client, 8);
        #[cfg(before_647)]
        let beyond = (2 * DOOR_4TO7.1 - dx, 2 * DOOR_4TO7.2 - dz);
        // 647 on: from beside the door, through the doorway to its frame's
        // side (south, the door's angle 3).
        #[cfg(since_647)]
        let beyond = (DOOR_4TO7.1, DOOR_4TO7.2 - 1);
        assert_eq!(
            coord(engine, &client),
            beyond,
            "through 4to7 from {dx},{dz}"
        );

        // 1to2 stays locked: no Open to click.
        let (lx, lz) = next_to(DOOR_1TO2.1, 0, DOOR_1TO2.2);
        engine.harness_telejump(client.pid, lx, 0, lz);
        ticks(engine, &mut client, 3);
        op_loc1(&mut client, DOOR_1TO2);
        ticks(engine, &mut client, 8);
        assert_eq!(
            coord(engine, &client),
            (lx, lz),
            "a locked door does not open"
        );

        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// 2011's secret room opens from the candle sconce on the west room's wall
/// (2011 wiki: "searching the candles hanging on the wall in the westernmost
/// room"), to where 289's bookcase sent the player.
#[cfg(since_647)]
#[test]
fn the_candle_sconce_opens_the_secret_room() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let sconce = (loc(engine, "fai_draynor_candle_lever"), 3097, 3360);
        let mut client = login(engine, "ernest_sconce", (3098, 0, 3360));
        op_loc1(&mut client, sconce);
        ticks(engine, &mut client, 8);
        assert!(said("You've found a secret door!"));
        assert_eq!(coord(engine, &client), (3096, 3359), "in the secret room");
    });
}

/// The front doors open from outside (south) only (2011 wiki, Vampire Slayer:
/// "To exit Draynor Manor you will not be able to use the main entrance").
#[cfg(since_647)]
#[test]
fn the_front_doors_open_from_outside_only() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let door = (
            loc(engine, "fai_draynor_exterior_wall_door_closed"),
            3108,
            3353,
        );
        let mut client = login(engine, "ernest_doors_out", (3108, 0, 3352));
        op_loc1(&mut client, door);
        ticks(engine, &mut client, 10);
        assert!(
            said("The doors slam shut behind you."),
            "{:?}",
            calls_for("mes")
        );
        assert!(
            coord(engine, &client).1 > 3353,
            "inside: {:?}",
            coord(engine, &client)
        );

        let mut client = login(engine, "ernest_doors_in", (3108, 0, 3354));
        op_loc1(&mut client, door);
        ticks(engine, &mut client, 10);
        assert!(said("The doors won't open."));
        assert_eq!(coord(engine, &client), (3108, 3354));
    });
}

/// Cache 786's nine basement doors (maps/l48_152.jm2, the same at 742): name, x, z, angle,
/// a %ernestlever that unlocks the door (`ernest_door_unlocked`'s conditions), and its
/// %ernestdoors bit.
#[cfg(since_647)]
const DOORS: [(&str, u16, u16, u8, i32, i32); 9] = [
    ("1to2", 3105, 9765, 0, 0b111_0000, 0),
    ("2to3", 3100, 9765, 0, 0b101_0000, 1),
    ("4to5", 3105, 9760, 0, 0b001_0110, 2),
    ("5to6", 3100, 9760, 0, 0b001_0000, 3),
    ("8to9", 3100, 9755, 0, 0b100_0000, 4),
    ("2to5", 3102, 9763, 3, 0b101_1000, 5),
    ("3to6", 3097, 9763, 3, 0b001_0000, 6),
    ("4to7", 3108, 9758, 3, 0b000_0110, 7),
    ("5to8", 3102, 9758, 3, 0b001_0000, 8),
];

/// Each door's frame (loc_85) closes the doorway on the side the door's angle names: west at
/// angle 0, south at angle 3. The frame is a wall, so from there the door is approached, not
/// reached, and Open still takes the player through (2011 wiki, Ernest the Chicken rev 531094:
/// "#Enter the northeastern door" from the ladder room, 4to7's frame side). Every unlocked door
/// is crossed from its frame's side, then back from the other, and 4to7 is also walked up to
/// from across the ladder room, as the bot did on world1.
#[cfg(since_647)]
#[test]
fn every_basement_door_opens_from_its_frame_s_side_too() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (levers, doors) = (varp(engine, "ernestlever"), varp(engine, "ernestdoors"));
        let walkable = |x: u16, z: u16| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000);
        for (name, x, z, angle, lever, bit) in DOORS {
            let (fx, fz): (i16, i16) = if angle == 0 { (-1, 0) } else { (0, -1) };
            let at = |n: i16| (x.wrapping_add_signed(fx * n), z.wrapping_add_signed(fz * n));
            let (frame, open) = (at(1), at(-1));
            assert!(
                walkable(frame.0, frame.1) && walkable(open.0, open.1),
                "{name}'s two sides"
            );
            let door = (loc(engine, name), x, z);

            // The frame's side, and for 4to7 a few tiles into the ladder room too.
            let mut starts = vec![frame];
            if name == "4to7" {
                starts.push(
                    (3..=4)
                        .map(at)
                        .find(|&(x, z)| walkable(x, z))
                        .expect("a ladder-room tile south of 4to7"),
                );
            }
            for start in starts {
                let mut client = login(engine, &format!("ernest_{name}"), (start.0, 0, start.1));
                let player = engine.harness_player_mut(client.pid).unwrap();
                player.vars.set(levers, VarValue::Int(lever));
                player.vars.set(doors, VarValue::Int(1 << bit));
                let _ = engine.script_errors.take();

                op_loc1(&mut client, door);
                let mut heard = ticks_heard(engine, &mut client, 12);
                assert_eq!(
                    coord(engine, &client),
                    open,
                    "{name}: through from {start:?}"
                );
                op_loc1(&mut client, door);
                heard.extend(ticks_heard(engine, &mut client, 8));
                assert_eq!(coord(engine, &client), frame, "{name}: and back");

                assert!(
                    !heard.iter().any(|m| m == "I can't reach that!"),
                    "{name}: {heard:?}"
                );
                let errors = engine.script_errors.take();
                assert!(errors.is_empty(), "{name}: {errors:?}");
            }
        }
    });
}

/// A spawn of npc `name`, and a tile beside it that one step from the npc
/// reaches.
fn beside(engine: &Engine, name: &str) -> (u16, u16, u8, u16) {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let (nid, nx, y, nz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| rsmod::can_travel(y, nx, nz, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                nx.wrapping_add_signed(dx as i16),
                nz.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or_else(|| panic!("a tile beside {name}"));
    (nid, sx, y, sz)
}

/// Veronica and Professor Oddenstein: every way through their Talk-to at each
/// stage (%haunted 0 to 3) says something and fails no script.
#[test]
fn veronica_and_oddenstein_answer_every_branch() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let haunted = varp(engine, "haunted");
        for npc in ["veronica", "professor_oddenstein"] {
            for stage in 0..=3 {
                let _ = engine.script_errors.take();
                let branches = explore(
                    engine,
                    |engine| {
                        engine.harness_reset();
                        let mut client = engine
                            .harness_login_returning("ernest_talker")
                            .expect("login");
                        for _ in 0..10 {
                            engine.cycle();
                        }
                        let (nid, x, y, z) = beside(engine, npc);
                        engine.harness_telejump(client.pid, x, y, z);
                        engine
                            .harness_player_mut(client.pid)
                            .unwrap()
                            .vars
                            .set(haunted, VarValue::Int(stage));
                        ticks(engine, &mut client, 3);
                        talk_to(&mut client, nid);
                        client
                    },
                    24,
                );
                let errors: Vec<String> = engine
                    .script_errors
                    .take()
                    .into_iter()
                    .map(|e| format!("{e:?}"))
                    .collect();
                assert!(errors.is_empty(), "{npc} at %haunted={stage}: {errors:?}");
                for branch in &branches {
                    assert!(
                        !branch.conversation.texts.is_empty(),
                        "{npc} at %haunted={stage}, path {:?}: nothing said",
                        branch.path
                    );
                }
            }
        }
    });
}

/// 2011's ending (2011-05-04 recording, YouTube sbY-Uq0JI4M, 462.5-477s): the three parts handed
/// in, Ernest's thanks with his clucks, and cache struct_516's reward, 3,000 coins, 10 eggs and
/// 300 feathers, where 289 paid 300 coins.
#[test]
fn ernest_pays_2011s_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (nid, x, y, z) = beside(engine, "professor_oddenstein");
        let mut client = login(engine, "ernest_reward", (x, y, z));
        let haunted = varp(engine, "haunted");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let obj = |e: &Engine, n: &str| e.cache.objs.get_by_debugname(n).unwrap().id;
        let parts = [
            obj(engine, "pressure_gauge"),
            obj(engine, "oil_can"),
            obj(engine, "rubber_tube"),
        ];
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(haunted, VarValue::Int(2));
        let pack = player.invs.get_mut(&inv).unwrap();
        for (slot, part) in parts.into_iter().enumerate() {
            pack.set(slot as u16, part, 1);
        }
        ticks(engine, &mut client, 2);
        talk_to(&mut client, nid);
        // The machine runs for ~5 ticks with no box open between "Give 'em here then." and
        // Ernest's thanks: one converse per side of that pause.
        let mut talk = converse(engine, &mut client, &[], 120);
        talk.texts
            .extend(converse(engine, &mut client, &[], 120).texts);
        for line in [
            "I have everything!",
            "How can *cluck* I ever thank you?",
            "A cash reward is always nice...",
            "You may as well have these eggs and *cluck* feathers I mysteriously *bwark* found in my pockets.",
        ] {
            assert!(talk.said(line), "2011 shows {line:?}; {:?}", talk.texts);
        }
        for _ in 0..10 {
            engine.cycle();
        }
        assert!(
            said("Ernest hands you 3,000 coins, 10 eggs and 300 feathers."),
            "{:?}",
            calls_for("mes")
        );
        let pack = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap();
        assert_eq!(pack.total(obj(engine, "coins")), 3000);
        assert_eq!(pack.total(obj(engine, "egg")), 10);
        assert_eq!(pack.total(obj(engine, "feather")), 300);
        assert_eq!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .vars
                .get(haunted)
                .as_int(),
            3,
            "Ernest the Chicken complete"
        );
    });
}

/// The quest's items lie in 2011's Draynor Manor (maps/o48_52.jm2, o48_152.jm2), and a player
/// beside each one can take it: the poison in the kitchen, the rubber tube in the skeleton's
/// room, the spade, the fish food upstairs and the oil can in the basement.
#[cfg(before_647)]
const ITEMS: [(&str, u16, u8, u16); 5] = [
    ("poison", 3097, 0, 3366),
    ("rubber_tube", 3111, 0, 3367),
    ("spade", 3120, 0, 3359),
    ("fish_food", 3108, 1, 3356),
    ("oil_can", 3092, 0, 9755),
];
#[cfg(since_647)]
const ITEMS: [(&str, u16, u8, u16); 5] = [
    ("poison", 3100, 0, 3364),
    ("rubber_tube", 3111, 0, 3367),
    ("spade", 3121, 0, 3361),
    ("fish_food", 3108, 1, 3356),
    ("oil_can", 3092, 0, 9755),
];

#[test]
fn the_quest_items_lie_in_the_manor() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for (name, x, level, z) in ITEMS {
            let obj = engine.cache.objs.get_by_debugname(name).unwrap().id;
            assert!(
                engine
                    .zones
                    .zone(x, level, z)
                    .is_some_and(|zone| zone.get_obj(x, z, obj, None).is_some()),
                "{name} lies at {x},{level},{z}"
            );
            let (bx, bz) = next_to(x, level, z);
            let mut client = login(engine, &format!("ernest_{name}"), (bx, level, bz));
            client.op_obj(3, x, z, obj);
            ticks(engine, &mut client, 6);
            let held = engine
                .harness_player(client.pid)
                .unwrap()
                .invs
                .get(&inv)
                .unwrap()
                .total(obj);
            assert_eq!(held, 1, "{name} taken from {x},{level},{z}");
            assert!(engine.script_errors.take().is_empty(), "{name}");
        }
    });
}

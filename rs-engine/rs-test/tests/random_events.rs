//! 289's random events at 2011: the Mysterious Old Man's Maze and Mime (the
//! only two of 289's that 2011 kept), and the Random event gift that 2011
//! gives for solving one (2011 wiki, Random events).
//!
//! The events are summoned with the dev cheat `~macro_event <event>`
//! (`_test/scripts/cheats/cheat_macro_events.rs2`), as the event timer's roll
//! would bring them. Inventory op 1 is `IF_BUTTON1` on `inventory:inv`.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::player::StaffModLevel;
#[cfg(since_647)]
use rs_protocol::network::game::server::npc_info::add_direction;
#[cfg(since_647)]
use rs_test::names::BACKPACK;
#[cfg(since_647)]
use rs_test::names::com;
use rs_test::runner;
#[cfg(rev = "647")]
use rs_test::talk;
use rs_ver::TypeId;
use rs_vm::ops::test::forget_calls;

/// Whether this suite's worlds are members' worlds. `random_events_free.rs` runs the suite again on a
/// free-to-play world, as World 1 runs (`--members false`): there this file is a module, and
/// `crate::MEMBERS` is that binary's.
#[allow(dead_code)]
const MEMBERS: bool = true;

/// `ame_rewards:com_15`, the layer the gift's choices are drawn on.
#[cfg(since_647)]
fn gift_choices() -> i32 {
    com("ame_rewards:menu")
}

/// Lumbridge, east of the castle.
const HOME: (u16, u16) = (3222, 3218);

#[cfg(since_647)]
fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn varp(engine: &Engine, pid: u16, name: &str) -> i32 {
    let id = engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id;
    engine
        .harness_player(pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn coord(engine: &Engine, pid: u16) -> (u16, u8, u16) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// `(obj, count)` in each slot of the player's `inv`.
fn inv(engine: &Engine, pid: u16, name: &str) -> Vec<Option<(TypeId, u32)>> {
    let id = engine.cache.invs.get_by_debugname(name).unwrap().id;
    let inv = engine
        .harness_player(pid)
        .unwrap()
        .invs
        .get(&id)
        .expect(name);
    (0..inv.capacity)
        .map(|slot| inv.get(slot as u16).map(|i| (i.obj, i.num)))
        .collect()
}

fn developer(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Maintainer;
    engine.cycle();
    engine.harness_telejump(client.pid, HOME.0, 0, HOME.1);
    // Past 289's "during combat" window (`%lastcombat` + 8 ticks), which a
    // fresh world's clock is still inside.
    for _ in 0..12 {
        engine.cycle();
    }
    client.packets();
    forget_calls();
    client
}

fn cheat(client: &mut HarnessClient, input: &str) {
    client.client_cheat(input);
}

#[cfg(since_647)]
fn button1(client: &mut HarnessClient, com: i32, slot: i32, obj: i32) {
    client.if_button(1, com, slot as u16, TypeId::from_int(obj));
}

/// Cycles `n` ticks; the game messages said meanwhile.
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

fn mapsquare(engine: &Engine, pid: u16) -> (u16, u16) {
    let (x, _, z) = coord(engine, pid);
    (x / 64, z / 64)
}

#[test]
fn the_maze_takes_a_player_in_and_their_run_never_tires() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "mazerunner");
        cheat(&mut client, "~macro_event 8");
        let said = ticks(engine, &mut client, 6);
        assert_eq!(
            mapsquare(engine, client.pid),
            (45, 71),
            "in the maze; said {said:?}"
        );
        assert!(
            varp(engine, client.pid, "macro_transmit") >= 99,
            "the reward starts full"
        );
        // The old man's word opens a dialogue; the maze's [mapzone] queues
        // behind it until the player dismisses it.
        engine.harness_close_modal(client.pid);
        ticks(engine, &mut client, 2);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(209),
            "mazetimer shows the reward left"
        );

        // "infinite run energy is given to players who are sent to the maze"
        engine.harness_player_mut(client.pid).unwrap().runenergy = 0;
        ticks(engine, &mut client, 2);
        assert_eq!(engine.harness_player(client.pid).unwrap().runenergy, 10000);

        // The shrine at the centre: 289's reward, and back home.
        let before = inv(engine, client.pid, "inv").iter().flatten().count();
        let shrine = 3634;
        let (sx, sz) = (45 * 64 + 31, 71 * 64 + 31);
        engine.harness_telejump(client.pid, sx + 1, 0, sz);
        ticks(engine, &mut client, 2);
        client.op_loc(1, sx, sz, TypeId::from_int(shrine));
        ticks(engine, &mut client, 12);
        let (x, _, z) = coord(engine, client.pid);
        assert!(
            x.abs_diff(HOME.0) <= 2 && z.abs_diff(HOME.1) <= 2,
            "back where they were: at {x},{z}"
        );
        let after = inv(engine, client.pid, "inv").iter().flatten().count();
        assert!(after > before, "the maze's reward");
        engine.harness_player_mut(client.pid).unwrap().runenergy = 0;
        ticks(engine, &mut client, 2);
        assert!(
            engine.harness_player(client.pid).unwrap().runenergy < 10000,
            "out of the maze, run tires again"
        );
    });
}

/// 2011's macro_mime_emotes (188) buttons by the mime's emote (289's
/// %npc_int: cry, think, laugh, dance, climb rope, lean, glass wall, glass box).
#[cfg(since_647)]
const MIME_BUTTONS: [i32; 8] = [3, 2, 4, 5, 6, 7, 9, 8];

#[cfg(since_647)]
#[test]
fn the_mime_takes_a_player_to_his_stage_and_four_right_answers_bring_a_gift() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "mimic");
        cheat(&mut client, "~macro_event 7");
        let said = ticks(engine, &mut client, 6);
        assert_eq!(
            mapsquare(engine, client.pid),
            (31, 74),
            "on the stage; said {said:?}"
        );

        let npc_int = engine.cache.varns.get_by_debugname("npc_int").unwrap().id;
        let mut answered = 0;
        for _ in 0..400 {
            ticks(engine, &mut client, 1);
            if mapsquare(engine, client.pid) != (31, 74) {
                break;
            }
            if !engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(188)
            {
                continue;
            }
            let emote = engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .find(|n| n.npc.base_type == TypeId::new(1056))
                .map(|n| n.npc.vars.get(npc_int.g2()).as_int())
                .expect("the mime");
            button1(
                &mut client,
                (188 << 16) | MIME_BUTTONS[emote as usize],
                -1,
                -1,
            );
            answered += 1;
            ticks(engine, &mut client, 2);
        }
        assert_eq!(answered, 4, "four right answers in a row");
        let (x, _, z) = coord(engine, client.pid);
        assert!(
            x.abs_diff(HOME.0) <= 2 && z.abs_diff(HOME.1) <= 2,
            "back where they were: at {x},{z}"
        );
        let gift = obj(engine, "macro_frog_token");
        assert!(
            inv(engine, client.pid, "inv")
                .iter()
                .flatten()
                .any(|&(o, _)| o == gift),
            "a Random event gift"
        );
        assert_eq!(varp(engine, client.pid, "random_event_gift_event"), 7);
    });
}

#[cfg(since_647)]
fn open_gift(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    cheat(client, "~macro_event_gift 7");
    ticks(engine, client, 2);
    let gift = obj(engine, "macro_frog_token");
    let slot = inv(engine, client.pid, "inv")
        .iter()
        .position(|s| matches!(s, Some((o, _)) if *o == gift))
        .expect("the gift");
    button1(client, BACKPACK, slot as i32, gift.int());
    ticks(engine, client, 2)
}

#[cfg(since_647)]
#[test]
fn a_gift_offers_2011_s_choices_and_gives_the_one_chosen() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "giftee");
        let said = open_gift(engine, &mut client);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(202),
            "ame_rewards opens; said {said:?}"
        );
        let choices = inv(engine, client.pid, "macro_certer");
        assert!(
            choices[26].is_some() && choices[27].is_some(),
            "the emote and the costume point"
        );
        let rewards = choices[..26].iter().flatten().count();
        assert!((2..=11).contains(&rewards), "{rewards} rewards");

        // The first reward offered: its choice is its slot (the category).
        let slot = choices[..26].iter().position(Option::is_some).unwrap();
        let (reward, count) = choices[slot].unwrap();
        button1(&mut client, gift_choices(), slot as i32 * 7, -1);
        let said = ticks(engine, &mut client, 2);
        assert!(
            said.iter().any(|m| m == "Enjoy your gift."),
            "said {said:?}"
        );
        let gift = obj(engine, "macro_frog_token");
        let held = inv(engine, client.pid, "inv");
        assert!(
            !held.iter().flatten().any(|&(o, _)| o == gift),
            "the gift is used up"
        );
        let got = held
            .iter()
            .flatten()
            .find(|&&(o, _)| {
                o == reward
                    || engine.cache.objs.get_by_id(o).and_then(|t| t.certlink) == Some(reward)
            })
            .copied();
        assert_eq!(
            got.map(|(_, c)| c),
            Some(count),
            "the reward chosen, {count} of it"
        );
        assert!(
            !engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(202)
        );
    });
}

#[cfg(since_647)]
#[test]
fn a_gift_s_emote_unlocks_one_of_the_mime_s_emotes() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "emoter");
        let before = varp(engine, client.pid, "emote_access") & 0xF;
        open_gift(engine, &mut client);
        let choices = inv(engine, client.pid, "macro_certer");
        assert!(choices[26].is_some(), "the emote is offered");
        button1(&mut client, gift_choices(), 26 * 7, -1);
        ticks(engine, &mut client, 2);
        let after = varp(engine, client.pid, "emote_access") & 0xF;
        assert_eq!(
            (after & !before).count_ones(),
            1,
            "one more of bits 0-3: {before:04b} -> {after:04b}"
        );
    });
}

/// 2011's audience faces the stage (user-reported: "sitting backwards"). The
/// watchers cannot turn, so the client keeps the facing of NPC_INFO's add
/// block, which the engine sent as 0 for every npc: angle 8192, their backs to
/// the Mime. Seen in-client, angle 0 (direction 4, the client's own default)
/// faces them at the stage.
#[cfg(since_647)]
#[test]
fn the_mime_s_audience_faces_the_stage() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // A player among the seats: the zone's npcs run their AI.
        engine.harness_reset();
        let client = engine
            .harness_login_returning("theatregoer")
            .expect("login");
        engine.harness_telejump(client.pid, 31 * 64 + 29, 0, 74 * 64 + 21);
        for _ in 0..20 {
            engine.cycle();
        }
        let audience: Vec<_> = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| (1057..=1059).contains(&n.npc.base_type.raw()))
            .map(|n| {
                // As NPC_INFO's add block reports it (info.rs).
                let c = n.npc.pathing.coord;
                let facing = n.npc.facing().map(|(fx, fz)| {
                    (
                        (c.x() * 2 + 1) as i32 - fx as i32,
                        (c.z() * 2 + 1) as i32 - fz as i32,
                    )
                });
                let dir = add_direction(facing);
                (n.npc.base_type, dir)
            })
            .collect();
        assert_eq!(audience.len(), 3, "three strange watchers: {audience:?}");
        assert!(
            audience.iter().all(|&(_, dir)| dir == 4),
            "each comes into view facing the stage: {audience:?}"
        );
    });
}

/// 2011's random events that take a player off the world map, each by the tile its event puts
/// them on: the Sandwich lady's café, Pinball, Prison Pete's prison, the Freaky Forester's
/// clearing, the Drill Demon's camp, Evil Bob's island and the Quiz Master's room (level 1).
/// Their squares are in `maps/free2play_server.csv`, which says why each is free-to-play.
#[cfg(rev = "647")]
const ARENAS: [(&str, &str); 7] = [
    ("the Sandwich lady", "0_29_80_59_6"),
    ("Pinball", "0_30_78_52_51"),
    ("Prison Pete", "0_32_69_34_50"),
    ("the Freaky Forester", "0_40_74_39_37"),
    ("the Drill Demon", "0_49_75_28_18"),
    ("Evil Bob", "0_53_74_29_41"),
    ("the Quiz Master", "1_30_74_32_28"),
];

/// Of [`ARENAS`], those whose tile holds the player: the Quiz Master's
/// contestant's spot is a pen of inviswalls (cache 786's map) with no step out.
#[cfg(rev = "647")]
const HELD: [&str; 1] = ["the Quiz Master"];

/// Each of [`ARENAS`] takes a player teleported there, on a free world too, where none of their
/// squares is in free2play.csv, and the player can walk there (or is held there: [`HELD`]).
#[cfg(rev = "647")]
#[test]
fn each_random_event_s_arena_takes_a_player_who_can_walk_there() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "arenas");
        for (event, tile) in ARENAS {
            let parts: Vec<u16> = tile.split('_').map(|p| p.parse().unwrap()).collect();
            let (level, x, z) = (
                parts[0] as u8,
                (parts[1] << 6) + parts[3],
                (parts[2] << 6) + parts[4],
            );
            cheat(&mut client, &format!("~tele {tile}"));
            let said = ticks(engine, &mut client, 2);
            assert_eq!(
                coord(engine, client.pid),
                (x, level, z),
                "{event}: on {tile}; said {said:?}"
            );
            if HELD.contains(&event) {
                assert_eq!(rs_test::world::beside(level, x, z), None, "{event}: held");
                continue;
            }
            let (to_x, to_z) = rs_test::world::beside(level, x, z)
                .unwrap_or_else(|| panic!("{event}: a tile beside"));
            client.move_gameclick(to_x, to_z);
            let said = ticks(engine, &mut client, 3);
            assert_eq!(
                coord(engine, client.pid),
                (to_x, level, to_z),
                "{event}: walked a step; said {said:?}"
            );
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// 2011's Quiz Master (macro_event_quiz_master.rs2): `~macro_event 15`.
#[cfg(rev = "647")]
const QUIZ_MASTER: &str = "~macro_event 15";

/// The quiz's items by kind, as RSBot's 2011 solver groups them: fish,
/// jewelry, weapons, farming.
#[cfg(rev = "647")]
const QUIZ_KINDS: [[&str; 2]; 4] = [
    ["macro_quiz_food1", "macro_quiz_food2"],
    ["macro_quiz_jewel1", "macro_quiz_jewel2"],
    ["macro_quiz_weapon2", "macro_quiz_armour2"],
    ["macro_quiz_tool1", "macro_quiz_tool2"],
];

/// The three items the question shows, left to right, from its packets.
#[cfg(rev = "647")]
fn quiz_items(packets: &[(u16, Vec<u8>)]) -> [i32; 3] {
    let shown = rs_test::server::objects(packets);
    ["com_6", "com_7", "com_8"].map(|c| {
        let c = com(&format!("macro_quizshow:{c}"));
        shown
            .iter()
            .rev()
            .find(|&&(at, _)| at == c)
            .map(|&(_, o)| o)
            .unwrap_or_else(|| panic!("an item at {c}: {shown:?}"))
    })
}

/// The place (0-2) of the odd one out: the item whose kind the others lack.
#[cfg(rev = "647")]
fn quiz_odd(engine: &Engine, items: [i32; 3]) -> usize {
    let kind = |o: i32| {
        QUIZ_KINDS
            .iter()
            .position(|k| k.iter().any(|n| obj(engine, n).raw() as i32 == o))
            .unwrap_or_else(|| panic!("obj {o} is no quiz item"))
    };
    let kinds = items.map(kind);
    let odd: Vec<_> = (0..3)
        .filter(|&i| kinds.iter().filter(|&&k| k == kinds[i]).count() == 1)
        .collect();
    assert_eq!(odd.len(), 1, "two of one kind, one of another: {kinds:?}");
    odd[0]
}

/// Clicks the button under place `place` (0-2).
#[cfg(rev = "647")]
fn quiz_answer(client: &mut HarnessClient, place: usize) {
    client.resume_pausebutton(
        com(&format!("macro_quizshow:rollover{}", place + 1)),
        0xFFFF,
    );
}

/// The Old Man takes the player to the quiz; what was said.
#[cfg(rev = "647")]
fn quiz_arrive(engine: &mut Engine, client: &mut HarnessClient) -> talk::Conversation {
    cheat(client, QUIZ_MASTER);
    let told = talk::converse(engine, client, &[], 40);
    let (x, level, z) = coord(engine, client.pid);
    assert_eq!(
        (x / 64, level, z / 64),
        (30, 1, 74),
        "in the quiz: {:?}",
        told.texts
    );
    told
}

#[cfg(rev = "647")]
#[test]
fn the_quiz_master_gives_a_gift_for_four_odd_ones_out_in_a_row() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "contestant");
        let told = quiz_arrive(engine, &mut client);
        for line in [
            "WELCOME to the GREATEST QUIZ SHOW in the whole of RuneScape:",
            "O D D   O N E   O U T",
            "Please welcome our newest contestant",
            "Just pick the ODD ONE OUT",
            "Four questions right, and then you win!",
        ] {
            assert!(told.said(line), "{line}: {:?}", told.texts);
        }
        // Its song, from the quiz square's music.
        assert!(
            told.messages
                .iter()
                .any(|m| m == "<col=ff0000>You have unlocked a new music track: The Quiz Master."),
            "{:?}",
            told.messages
        );
        let mut packets = told.packets;
        for right in 1..=4 {
            let place = quiz_odd(engine, quiz_items(&packets));
            quiz_answer(&mut client, place);
            let said = talk::converse(engine, &mut client, &[], 30);
            let line = match right {
                1 | 2 => "YES! You're RIGHT! Okay, next question!",
                3 => "Hey, you're good at this! CORRECT! Okay, next question!",
                _ => "CONGRATULATIONS! You are a WINNER! Take your PRIZE and off you go!",
            };
            assert!(said.said(line), "{right}: {:?}", said.texts);
            if right < 4 {
                assert_eq!(varp(engine, client.pid, "macro_event"), 700 + right);
            }
            packets = said.packets;
        }
        let home = ticks(engine, &mut client, 10);
        let (x, _, z) = coord(engine, client.pid);
        assert!(
            x.abs_diff(HOME.0) <= 2 && z.abs_diff(HOME.1) <= 2,
            "back where they were: at {x},{z}; {home:?}"
        );
        assert!(
            inv(engine, client.pid, "inv")
                .iter()
                .flatten()
                .any(|&(o, _)| {
                    engine
                        .cache
                        .objs
                        .get_by_id(o)
                        .and_then(|t| t.name.clone())
                        .as_deref()
                        == Some("Random event gift")
                }),
            "a Random event gift"
        );
        assert_eq!(varp(engine, client.pid, "macro_event"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn a_wrong_answer_starts_the_quiz_master_s_count_again() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "loser");
        let mut packets = quiz_arrive(engine, &mut client).packets;
        for _ in 0..2 {
            let place = quiz_odd(engine, quiz_items(&packets));
            quiz_answer(&mut client, place);
            packets = talk::converse(engine, &mut client, &[], 30).packets;
        }
        assert_eq!(varp(engine, client.pid, "macro_event"), 702);
        let place = quiz_odd(engine, quiz_items(&packets));
        quiz_answer(&mut client, (place + 1) % 3);
        let said = talk::converse(engine, &mut client, &[], 10);
        assert_eq!(
            varp(engine, client.pid, "macro_event"),
            700,
            "none right in a row: {:?}",
            said.texts
        );
        // Still in the quiz, with a new question.
        quiz_items(&said.packets);
        let (x, level, z) = coord(engine, client.pid);
        assert_eq!((x / 64, level, z / 64), (30, 1, 74));
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The quiz room's contestant spot, map square 30_74 at 32,28 on level 1.
#[cfg(rev = "647")]
const QUIZ_SPOT: (u16, u16) = (30 * 64 + 32, 74 * 64 + 28);

#[cfg(rev = "647")]
#[test]
fn a_log_out_in_the_quiz_master_s_room_starts_the_quiz_again() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // A relog, or a world restart, in the quiz room: the saved tile is
        // there, and %macro_event, which is not saved, is 0.
        engine.harness_reset();
        let mut client = engine
            .harness_login_saved_at(
                "quizzer",
                rs_grid::CoordGrid::new(QUIZ_SPOT.0, 1, QUIZ_SPOT.1),
                None,
            )
            .expect("login");
        let asked = talk::converse(engine, &mut client, &[], 10);
        assert_eq!(
            varp(engine, client.pid, "macro_event"),
            700,
            "{:?}",
            asked.texts
        );
        let place = quiz_odd(engine, quiz_items(&asked.packets));
        quiz_answer(&mut client, place);
        let said = talk::converse(engine, &mut client, &[], 30);
        assert!(
            said.said("YES! You're RIGHT! Okay, next question!"),
            "{:?}",
            said.texts
        );
        assert_eq!(varp(engine, client.pid, "macro_event"), 701);
        assert!(engine.script_errors.take().is_empty());
    });
}

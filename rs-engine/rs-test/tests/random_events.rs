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
#[cfg(rev = "647")]
use rs_inv::{Inventory, StackMode};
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
const ARENAS: [(&str, &str); 9] = [
    ("the Sandwich lady", "0_29_80_59_6"),
    ("Pinball", "0_30_78_52_51"),
    ("Prison Pete", "0_32_69_34_50"),
    ("the Freaky Forester", "0_40_74_39_37"),
    ("the Drill Demon", "0_49_75_28_18"),
    ("Evil Bob", "0_53_74_29_41"),
    ("the Quiz Master", "1_30_74_32_28"),
    // Leo's graveyard, where a log out in its copy comes back.
    ("the Gravedigger", "0_30_78_8_10"),
    // Molly's room, where a log out in its copy comes back.
    ("the Evil Twin", "0_29_80_6_17"),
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

/// 2011's Gravedigger (macro_event_gravedigger.rs2): `~macro_event 16`.
#[cfg(rev = "647")]
const GRAVEDIGGER: &str = "~macro_event 16";

/// Cache 786's graveyard, map square 30_78's south-west 16x16: grave n's tile
/// and its gravestone's, as local tiles.
#[cfg(rev = "647")]
const GRAVES: [(u16, u16); 5] = [(4, 4), (6, 7), (8, 4), (10, 7), (12, 4)];
#[cfg(rev = "647")]
const STONES: [(u16, u16); 5] = [(4, 6), (6, 9), (8, 6), (10, 9), (12, 6)];

/// Locs `macro_digger_open_grave_coffin_1`, `..._empty_1` and
/// `macro_digger_gravestone_1` (the others follow), `macro_digger_tree`; the
/// coffins, objs `macro_digger_coffin_object_1-5`.
#[cfg(rev = "647")]
const GRAVE_FULL: i32 = 12721;
#[cfg(rev = "647")]
const GRAVE_EMPTY: i32 = 12726;
#[cfg(rev = "647")]
const GRAVESTONE: i32 = 12716;
#[cfg(rev = "647")]
const DEAD_TREE: i32 = 12732;
#[cfg(rev = "647")]
const COFFIN: u16 = 7587;

/// Each trade's carving and its three items, as RSBot's 2011-era solver
/// (GraveDigger.java) groups them.
#[cfg(rev = "647")]
const TRADES: [(i32, [i32; 3]); 5] = [
    (7614, [7603, 7605, 7612]),
    (7615, [7600, 7601, 7604]),
    (7616, [7597, 7606, 7607]),
    (7617, [7602, 7609, 7610]),
    (7618, [7599, 7608, 7613]),
];

/// Cycles `n` ticks; what was said and the packets.
#[cfg(rev = "647")]
fn run(
    engine: &mut Engine,
    client: &mut HarnessClient,
    n: usize,
) -> (Vec<String>, Vec<(u16, Vec<u8>)>) {
    let mut said = Vec::new();
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.cycle();
        let p = client.packets();
        said.extend(HarnessClient::game_messages(&p).into_iter().map(|(_, t)| t));
        packets.extend(p);
    }
    (said, packets)
}

/// Leo's npc index.
#[cfg(rev = "647")]
fn leo(engine: &Engine) -> u16 {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.base_type == TypeId::new(3508))
        .map(|n| n.npc.uid.nid())
        .expect("Leo")
}

/// Leo takes the player to their copy of his graveyard; what was said, and
/// the copy's local tile 0,0.
#[cfg(rev = "647")]
fn grave_arrive(
    engine: &mut Engine,
    client: &mut HarnessClient,
) -> (talk::Conversation, (u16, u16)) {
    let told = talk::converse(engine, client, &[], 60);
    let (x, level, z) = coord(engine, client.pid);
    assert_eq!(level, 0, "{:?}", told.texts);
    assert_ne!(
        (x / 64, z / 64),
        (30, 78),
        "a copy of the graveyard, not the square: {:?}",
        told.texts
    );
    for line in [
        "I'm so sorry to drag you away like that, but I need your help.",
        "What do you want?",
        "I've put the wrong coffins into these graves.",
        "I need you to pick up the coffins and put them in the right graves.",
        "If you need to free up some space in your inventory, just store things in the mausoleum and I'll take them to the bank for you.",
        "Okay, I'll get right on it.",
    ] {
        assert!(told.said(line), "{line}: {:?}", told.texts);
    }
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(220),
        "the instructions' scroll"
    );
    for line in [
        "You need to:",
        "Pick up the coffins.",
        "Check the body inside.",
        "Find out where they need to be buried.",
        "Put all five coffins in the correct graves.",
        "Then talk to Leo to get a reward.",
        "You can store items in the mausoleum if you need more",
        "inventory space.",
    ] {
        assert!(
            told.texts.iter().any(|t| t == line),
            "{line}: {:?}",
            told.texts
        );
    }
    assert_eq!(varp(engine, client.pid, "macro_event"), 16);
    assert_ne!(varp(engine, client.pid, "macro_digger_var"), 0, "sent");
    engine.harness_close_modal(client.pid);
    // Arrived a step south of Leo, at local 8,10.
    (told, (x - 8, z - 10))
}

/// The backpack slot holding obj `obj` (a coffin).
#[cfg(rev = "647")]
fn coffin_slot(engine: &Engine, pid: u16, obj: u16) -> u16 {
    inv(engine, pid, "inv")
        .iter()
        .position(|s| s.is_some_and(|(o, _)| o.raw() == obj as u32))
        .unwrap_or_else(|| panic!("obj {obj} in the backpack")) as u16
}

/// Take-coffin on grave `n` (0-4); what was said.
#[cfg(rev = "647")]
fn take_coffin(
    engine: &mut Engine,
    client: &mut HarnessClient,
    origin: (u16, u16),
    n: usize,
) -> Vec<String> {
    let (gx, gz) = GRAVES[n];
    client.op_loc(
        1,
        origin.0 + gx,
        origin.1 + gz,
        TypeId::from_int(GRAVE_FULL + n as i32),
    );
    ticks(engine, client, 12)
}

/// Coffin `coffin` (0-4) used on empty grave `n`; what was said.
#[cfg(rev = "647")]
fn bury_coffin(
    engine: &mut Engine,
    client: &mut HarnessClient,
    origin: (u16, u16),
    coffin: u16,
    n: usize,
) -> Vec<String> {
    let (gx, gz) = GRAVES[n];
    let obj = COFFIN + coffin;
    let slot = coffin_slot(engine, client.pid, obj);
    client.op_loc_t(
        origin.0 + gx,
        origin.1 + gz,
        TypeId::from_int(GRAVE_EMPTY + n as i32),
        BACKPACK,
        slot,
        TypeId::new(obj),
    );
    ticks(engine, client, 12)
}

/// Grave `n`'s trade (0-4), from its gravestone's carving.
#[cfg(rev = "647")]
fn read_stone(
    engine: &mut Engine,
    client: &mut HarnessClient,
    origin: (u16, u16),
    n: usize,
) -> usize {
    let (sx, sz) = STONES[n];
    client.op_loc(
        1,
        origin.0 + sx,
        origin.1 + sz,
        TypeId::from_int(GRAVESTONE + n as i32),
    );
    let (said, packets) = run(engine, client, 12);
    assert!(
        said.iter().any(|m| m == "You look at the gravestone."),
        "{said:?}"
    );
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(143)
    );
    let at = com("gravedigger_macro3:grave_digger_profession");
    let carving = rs_test::server::objects(&packets)
        .into_iter()
        .rev()
        .find(|&(c, _)| c == at)
        .map(|(_, o)| o)
        .unwrap_or_else(|| panic!("a carving: {packets:?}"));
    engine.harness_close_modal(client.pid);
    TRADES
        .iter()
        .position(|&(c, _)| c == carving)
        .unwrap_or_else(|| panic!("{carving} is no carving"))
}

/// Coffin `coffin`'s (0-4) trade, from its Check: three of the trade's items
/// among bones and skulls.
#[cfg(rev = "647")]
fn check_coffin(engine: &mut Engine, client: &mut HarnessClient, coffin: u16) -> usize {
    let obj = COFFIN + coffin;
    let slot = coffin_slot(engine, client.pid, obj);
    client.if_button(1, BACKPACK, slot, TypeId::new(obj));
    let (_, packets) = run(engine, client, 2);
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(141)
    );
    let places: Vec<i32> = (1..=9)
        .map(|i| {
            let at = com(&format!("gravedigger_macro2:gd_{i}"));
            rs_test::server::objects(&packets)
                .into_iter()
                .rev()
                .find(|&(c, _)| c == at)
                .map(|(_, o)| o)
                .unwrap_or_else(|| panic!("an item at gd_{i}"))
        })
        .collect();
    engine.harness_close_modal(client.pid);
    let trades: Vec<usize> = places
        .iter()
        .filter_map(|o| TRADES.iter().position(|(_, items)| items.contains(o)))
        .collect();
    assert_eq!(trades.len(), 3, "three items of a trade: {places:?}");
    assert!(trades.iter().all(|&t| t == trades[0]), "{places:?}");
    let filler = [7598, 7611];
    assert!(
        places
            .iter()
            .filter(|o| !TRADES.iter().any(|(_, items)| items.contains(o)))
            .all(|o| filler.contains(o)),
        "bones and skulls besides: {places:?}"
    );
    trades[0]
}

#[cfg(rev = "647")]
#[test]
fn leo_s_five_coffins_in_the_right_graves_bring_a_gift() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "undertaker");
        // A coffin left in the bank from an earlier event: each start takes
        // every coffin away.
        let bank = engine.cache.invs.get_by_debugname("bank").unwrap().id;
        // A new player's bank comes when it is first opened: one made here,
        // as the engine makes it.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .entry(bank)
            .or_insert_with(|| Inventory::with_stack_mode(516, StackMode::Always))
            .set(0, TypeId::new(COFFIN), 1);
        let axe = obj(engine, "bronze_axe");
        let inv_id = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv_id)
            .unwrap()
            .set(0, axe, 1);
        cheat(&mut client, GRAVEDIGGER);
        let (_, origin) = grave_arrive(engine, &mut client);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .invs
                .get(&bank)
                .unwrap()
                .get(0)
                .is_none(),
            "the old coffin is gone"
        );

        // Every coffin out, and each one's trade.
        let mut coffin_trade = [0usize; 5];
        for n in 0..5 {
            let said = take_coffin(engine, &mut client, origin, n);
            assert!(
                said.iter()
                    .any(|m| m == "You take the coffin from the grave."),
                "grave {n}: {said:?}"
            );
        }
        for c in 0..5u16 {
            coffin_trade[c as usize] = check_coffin(engine, &mut client, c);
        }
        let mut sorted = coffin_trade;
        sorted.sort();
        assert_eq!(sorted, [0, 1, 2, 3, 4], "one coffin of each trade");
        let grave_trade: Vec<usize> = (0..5)
            .map(|n| read_stone(engine, &mut client, origin, n))
            .collect();
        let coffin_for = |grave: usize| {
            coffin_trade
                .iter()
                .position(|&t| t == grave_trade[grave])
                .unwrap() as u16
        };

        // 2011 wiki's trivia: an axe on a dead tree; an item buried in a grave.
        client.op_loc_t(
            origin.0 + 13,
            origin.1 + 7,
            TypeId::from_int(DEAD_TREE),
            BACKPACK,
            0,
            axe,
        );
        let said = ticks(engine, &mut client, 20);
        assert!(
            said.iter().any(|m| m
                == "You don't need any wood. What are you planning on doing, making them a fresh coffin?"),
            "{said:?}"
        );
        let (gx, gz) = GRAVES[0];
        client.op_loc_t(
            origin.0 + gx,
            origin.1 + gz,
            TypeId::from_int(GRAVE_EMPTY),
            BACKPACK,
            0,
            axe,
        );
        // A walk back across the graveyard from the tree.
        let said = ticks(engine, &mut client, 20);
        assert!(
            said.iter()
                .any(|m| m == "Burying that here would be very silly."),
            "{said:?}; at {:?}, the copy's 0,0 at {origin:?}",
            coord(engine, client.pid)
        );

        // The first two swapped: Leo looks, and the player stays.
        let mut order: Vec<u16> = (0..5).map(coffin_for).collect();
        order.swap(0, 1);
        for (n, &c) in order.iter().enumerate() {
            let said = bury_coffin(engine, &mut client, origin, c, n);
            assert!(
                said.iter()
                    .any(|m| m == "You put the coffin into the grave."),
                "grave {n}: {said:?}"
            );
        }
        talk::talk_to(&mut client, leo(engine));
        let said = talk::converse(engine, &mut client, &[], 30);
        assert!(said.said("How am I getting on?"), "{:?}", said.texts);
        assert!(said.said("Okay, let's have a look..."), "{:?}", said.texts);
        assert!(!said.said("Wonderful!"), "{:?}", said.texts);
        assert_eq!(varp(engine, client.pid, "macro_event"), 16, "still there");

        // Put right: Leo thanks the player and sends them home with a gift.
        for n in 0..2 {
            take_coffin(engine, &mut client, origin, n);
        }
        for n in 0..2 {
            bury_coffin(engine, &mut client, origin, coffin_for(n), n);
        }
        talk::talk_to(&mut client, leo(engine));
        let said = talk::converse(engine, &mut client, &[], 30);
        assert!(
            said.said("Wonderful! That's taken care of all of them."),
            "{:?}",
            said.texts
        );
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
        assert_eq!(varp(engine, client.pid, "macro_digger_var"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn a_log_out_in_leo_s_graveyard_starts_the_event_again() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // A relog, or a world restart, in the graveyard's copy: the copy's
        // exit is the graveyard's own tile, and %macro_event, which is not
        // saved, is 0.
        engine.harness_reset();
        let mut client = engine
            .harness_login_saved_at(
                "mourner",
                rs_grid::CoordGrid::new(30 * 64 + 8, 0, 78 * 64 + 10),
                None,
            )
            .expect("login");
        let (_, origin) = grave_arrive(engine, &mut client);
        let said = take_coffin(engine, &mut client, origin, 0);
        assert!(
            said.iter()
                .any(|m| m == "You take the coffin from the grave."),
            "{said:?}"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// 2011's Evil Twin (macro_event_evil_twin.rs2): `~macro_event 17`.
#[cfg(rev = "647")]
const EVIL_TWIN: &str = "~macro_event 17";

/// Cache 786's rooms, map square 29_80's south-west 24x24, as local tiles: the
/// door from Molly's room, the control panel, the claw's first place, the cage.
#[cfg(rev = "647")]
const TWIN_DOOR: (u16, u16) = (8, 17);
#[cfg(rev = "647")]
const TWIN_PANEL: (u16, u16) = (14, 15);
#[cfg(rev = "647")]
const TWIN_CLAW: (u16, u16) = (14, 12);

/// Locs `grab_evil_twin_poor_door` and `grab_evil_twin_control`.
#[cfg(rev = "647")]
const TWIN_DOOR_LOC: i32 = 14982;
#[cfg(rev = "647")]
const TWIN_PANEL_LOC: i32 = 14978;

/// Molly's looks are npcs 3892-3911; a suspect's is Molly's id - 40.
#[cfg(rev = "647")]
fn molly(engine: &Engine) -> (u16, u32) {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| (3892..=3911).contains(&n.npc.base_type.raw()))
        .map(|n| (n.npc.uid.nid(), n.npc.base_type.raw()))
        .expect("Molly")
}

/// The suspects (npcs 3852-3871) in the pen: `(type, local x, local z)`. They
/// are held where they stand (a wander range of 0 walks an npc back to its
/// spawn tile, so that becomes the tile it is on), so the claw can be brought
/// over one.
#[cfg(rev = "647")]
fn suspects(
    engine: &mut Engine,
    client: &mut HarnessClient,
    origin: (u16, u16),
) -> Vec<(u32, u16, u16)> {
    let hold = |engine: &mut Engine| {
        for active in engine.npc_list.npcs.iter_mut().flatten() {
            if (3852..=3871).contains(&active.npc.base_type.raw()) {
                active.npc.wander_range = 0;
                active.npc.spawn_coord = active.npc.pathing.coord;
            }
        }
    };
    // Twice: a step already queued is taken first.
    hold(engine);
    ticks(engine, client, 8);
    hold(engine);
    ticks(engine, client, 2);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| (3852..=3871).contains(&n.npc.base_type.raw()))
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.base_type.raw(), c.x() - origin.0, c.z() - origin.1)
        })
        .collect()
}

/// Molly takes the player to their copy of her rooms; what was said, and the
/// copy's local tile 0,0.
#[cfg(rev = "647")]
fn twin_arrive(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
) -> (talk::Conversation, (u16, u16)) {
    let told = talk::converse(engine, client, choices, 80);
    let (x, level, z) = coord(engine, client.pid);
    assert_eq!(level, 0, "{:?}", told.texts);
    assert_ne!(
        (x / 64, z / 64),
        (29, 80),
        "a copy of the rooms, not the square: {:?}",
        told.texts
    );
    for line in [
        "I'm sorry for abducting you like that but I really need your help",
        "What's the problem then?",
        "It's my evil twin sister! She's been gallivanting around RuneScape committing crimes and now I'm getting the blame!",
        "Through that door is a room with a cage and a control panel that operates a giant mechanical claw.",
        "I need you to go next door and use the claw to catch my sister.",
        "Fabulous! Now take a good long look at me because the door will be locked behind you. My twin looks exactly like me, even her clothes!",
        "One more thing to make your life difficult; the magic powering the claw is running low so you'll only have two attempts to catch her.",
        "By the way, would you like me to run through the controls for you, or do you think you'll manage?",
        "Good luck!",
    ] {
        assert!(told.said(line), "{line}: {:?}", told.texts);
    }
    assert_eq!(
        varp(engine, client.pid, "macro_event"),
        800 + 5 + 9 * 11,
        "the claw at 14,12"
    );
    // Arrived at local 6,17, beside Molly.
    (told, (x - 6, z - 17))
}

/// Opens the door from Molly's room; what was said.
#[cfg(rev = "647")]
fn twin_door(
    engine: &mut Engine,
    client: &mut HarnessClient,
    origin: (u16, u16),
) -> talk::Conversation {
    client.op_loc(
        1,
        origin.0 + TWIN_DOOR.0,
        origin.1 + TWIN_DOOR.1,
        TypeId::from_int(TWIN_DOOR_LOC),
    );
    talk::converse(engine, client, &[], 15)
}

/// Uses the control panel: the controls (interface 240) in the side panel.
#[cfg(rev = "647")]
fn twin_panel(engine: &mut Engine, client: &mut HarnessClient, origin: (u16, u16)) {
    client.op_loc(
        1,
        origin.0 + TWIN_PANEL.0,
        origin.1 + TWIN_PANEL.1,
        TypeId::from_int(TWIN_PANEL_LOC),
    );
    ticks(engine, client, 10);
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(240),
        "the claw's controls"
    );
}

/// Moves the claw from local `from` to local `to`, a click a tick: Left east,
/// Right west, Up south, Down north.
#[cfg(rev = "647")]
fn twin_claw_to(client: &mut HarnessClient, engine: &mut Engine, from: (u16, u16), to: (u16, u16)) {
    let (mut x, mut z) = from;
    while (x, z) != to {
        let button = if to.0 > x {
            x += 1;
            "interface_240:observer_repaint_1"
        } else if to.0 < x {
            x -= 1;
            "interface_240:com_32"
        } else if to.1 < z {
            z -= 1;
            "interface_240:com_29"
        } else {
            z += 1;
            "interface_240:com_30"
        };
        button1(client, com(button), -1, -1);
        ticks(engine, client, 1);
    }
}

#[cfg(rev = "647")]
fn twin_grab(engine: &mut Engine, client: &mut HarnessClient) -> talk::Conversation {
    button1(
        client,
        com("interface_240:grab_evil_twin_grab_button_action"),
        -1,
        -1,
    );
    talk::converse(engine, client, &[], 20)
}

#[cfg(rev = "647")]
#[test]
fn molly_s_twin_caught_with_the_claw_brings_a_gift() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "clawmaster");
        cheat(&mut client, EVIL_TWIN);
        let (told, origin) = twin_arrive(engine, &mut client, &["Yes please."]);
        // Its song, as square 29_80's music.
        assert!(
            told.messages
                .iter()
                .any(|m| m == "<col=ff0000>You have unlocked a new music track: Head to Head."),
            "{:?}",
            told.messages
        );
        for line in [
            "Yes please. I mean, it's always best to be prepared, right?",
            "To move the claw's current location, click on the direction you want it to move in, as indicated on the right hand panel.",
            "When you see someone on top of the glowing mark, then hit the button on the right hand panel, as this will send the claw down to pick them up.",
            "Yes, that covers everything. Thanks!",
        ] {
            assert!(told.said(line), "{line}: {:?}", told.texts);
        }
        let (molly_nid, molly_type) = molly(engine);
        let pen = suspects(engine, &mut client, origin);
        assert_eq!(pen.len(), 5, "five suspects: {pen:?}");
        let colour = (molly_type - 3892) % 4;
        assert!(
            pen.iter().all(|&(t, _, _)| (t - 3852) % 4 == colour),
            "all in Molly's colour: {molly_type}, {pen:?}"
        );
        let twin = molly_type - 40;
        let &(_, tx, tz) = pen
            .iter()
            .find(|&&(t, _, _)| t == twin)
            .unwrap_or_else(|| panic!("the twin, {twin}, among {pen:?}"));

        // Into the control room; the door back stays shut until she's caught.
        twin_door(engine, &mut client, origin);
        let (x, _, _) = coord(engine, client.pid);
        assert_eq!(x - origin.0, 9, "in the control room");
        let back = twin_door(engine, &mut client, origin);
        assert!(
            back.said("You need to finish grabbing my twin before you come back through!"),
            "{:?}",
            back.texts
        );
        assert_eq!(coord(engine, client.pid).0 - origin.0, 9, "still there");

        // Grab on a suspect herself, over the railing.
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.base_type.raw() == twin)
            .map(|n| n.npc.uid.nid())
            .unwrap();
        client.op_npc(1, nid);
        let said = talk::converse(engine, &mut client, &[], 30);
        assert!(
            said.said("You need to use the control panel to use the claw!"),
            "{:?}",
            said.texts
        );

        // Then the panel: walking towards a suspect closes its controls.
        twin_panel(engine, &mut client, origin);
        twin_claw_to(&mut client, engine, TWIN_CLAW, (tx, tz));
        let place = (tx - 9) + (tz - 3) * 11;
        assert_eq!(varp(engine, client.pid, "macro_event"), 800 + place as i32);
        let caught = twin_grab(engine, &mut client);
        for m in [
            "You caught the Evil twin!",
            "Congratulations! You caught the evil twin.",
        ] {
            assert!(
                caught.messages.iter().any(|x| x == m),
                "{m}: {:?}",
                caught.messages
            );
        }
        for line in [
            "Well done! You managed to catch my sister!",
            "Come next door and talk to me.",
        ] {
            assert!(caught.said(line), "{line}: {:?}", caught.texts);
        }
        assert_eq!(varp(engine, client.pid, "macro_event"), 1200);
        let caged = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.base_type.raw() == twin)
            .map(|n| n.npc.pathing.coord)
            .unwrap();
        assert_eq!(
            (caged.x() - origin.0, caged.z() - origin.1),
            (10, 4),
            "in the cage"
        );

        // Back to Molly: thanks, home and a gift.
        twin_door(engine, &mut client, origin);
        assert_eq!(coord(engine, client.pid).0 - origin.0, 8, "in Molly's room");
        talk::talk_to(&mut client, molly_nid);
        let said = talk::converse(engine, &mut client, &[], 30);
        for line in [
            "Well, I've managed to get her into the cage.",
            "Fantastic! For so many years I've had to put up with her and now she's locked up for good.",
            "Thank you for all your help. Take this as a reward.",
        ] {
            assert!(said.said(line), "{line}: {:?}", said.texts);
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
fn two_misses_with_molly_s_claw_send_the_player_away() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "butterfingers");
        cheat(&mut client, EVIL_TWIN);
        let (told, origin) = twin_arrive(engine, &mut client, &["No thanks."]);
        assert!(
            told.said("No, thanks. I should be able to work it out."),
            "{:?}",
            told.texts
        );
        let pen = suspects(engine, &mut client, origin);
        // A tile of the pen with nobody on it.
        let empty = (9..=19u16)
            .flat_map(|x| (6..=12u16).map(move |z| (x, z)))
            .find(|&(x, z)| !pen.iter().any(|&(_, px, pz)| (px, pz) == (x, z)))
            .unwrap();
        twin_door(engine, &mut client, origin);
        twin_panel(engine, &mut client, origin);
        twin_claw_to(&mut client, engine, TWIN_CLAW, empty);
        let first = twin_grab(engine, &mut client);
        assert!(
            first.texts.is_empty(),
            "nothing said at the first: {:?}",
            first.texts
        );
        let place = (empty.0 - 9) + (empty.1 - 3) * 11;
        assert_eq!(
            varp(engine, client.pid, "macro_event"),
            1000 + place as i32,
            "one miss"
        );
        let second = twin_grab(engine, &mut client);
        assert!(
            second.said("Such incompetence! I should never have asked a baboon like you to do a complex task like this! Get out of my sight!"),
            "{:?}",
            second.texts
        );
        assert!(
            second.said("Err, sorry. I seem to have messed it up a little."),
            "{:?}",
            second.texts
        );
        ticks(engine, &mut client, 6);
        let (x, _, z) = coord(engine, client.pid);
        assert_ne!((x / 64, z / 64), (29, 80), "sent away");
        assert!(
            x.abs_diff(origin.0) > 64 || z.abs_diff(origin.1) > 64,
            "out of the rooms: at {x},{z}"
        );
        assert_eq!(varp(engine, client.pid, "macro_event"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn a_log_out_in_molly_s_rooms_starts_the_event_again() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // A relog, or a world restart, in the rooms' copy: the copy's exit is
        // Molly's room in the square, and %macro_event, which is not saved, is 0.
        engine.harness_reset();
        let mut client = engine
            .harness_login_saved_at(
                "twinwatcher",
                rs_grid::CoordGrid::new(29 * 64 + 6, 0, 80 * 64 + 17),
                None,
            )
            .expect("login");
        let (_, origin) = twin_arrive(engine, &mut client, &["No thanks."]);
        twin_door(engine, &mut client, origin);
        assert_eq!(
            coord(engine, client.pid).0 - origin.0,
            9,
            "in the control room"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

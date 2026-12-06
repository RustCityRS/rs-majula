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

/// 2011's Pinball (macro_event_pinball.rs2): `~macro_event 13`.
#[cfg(rev = "647")]
const PINBALL: &str = "~macro_event 13";

/// The arena, map square 30_78's south-west corner, and its five posts.
#[cfg(rev = "647")]
const ARENA: (u16, u16) = (30 * 64, 78 * 64);
#[cfg(rev = "647")]
const POSTS: [(u16, u16); 5] = [(47, 54), (49, 57), (52, 58), (55, 57), (57, 54)];

/// Varp 727's varbits: the post with rings (1-5), the score and complete.
#[cfg(rev = "647")]
fn pinball(engine: &Engine, pid: u16) -> (usize, i32, i32) {
    let v = varp(engine, pid, "macro_pinball_var");
    (((v >> 1) & 15) as usize, (v >> 9) & 1023, (v >> 19) & 1)
}

/// Every text the client was sent over `n` ticks.
#[cfg(rev = "647")]
fn texts(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..n {
        engine.cycle();
        out.extend(
            talk::settexts(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

/// Tags post `post` (1-5): the glowing loc if it has rings, else the plain.
#[cfg(rev = "647")]
fn tag(engine: &mut Engine, client: &mut HarnessClient, post: usize) -> Vec<String> {
    let (current, _, _) = pinball(engine, client.pid);
    let id = 15000 + 2 * (post as i32 - 1) + i32::from(post != current);
    let (x, z) = POSTS[post - 1];
    client.op_loc(1, ARENA.0 + x, ARENA.1 + z, TypeId::from_int(id));
    texts(engine, client, 12)
}

#[cfg(rev = "647")]
#[test]
fn pinball_takes_ten_tags_of_the_glowing_post_then_lets_the_player_out_with_a_gift() {
    runner::on_loaded_engine(|engine| {
        let mut client = developer(engine, "wizard");
        cheat(&mut client, PINBALL);
        let arrival = talk::converse(engine, &mut client, &[], 20);
        assert_eq!(
            mapsquare(engine, client.pid),
            (30, 78),
            "{:?}",
            arrival.texts
        );
        for line in [
            "The rules of the game are quite simple.",
            "Don't tag the ones that do not have rings around the",
            "See you later!",
            "Wait, I didn't ask to play this game!",
        ] {
            assert!(arrival.said(line), "{line}: {:?}", arrival.texts);
        }
        assert!(
            arrival.said("Tag the post with the <col=0000ff>flashing rings</col>."),
            "{:?}",
            arrival.texts
        );
        // Its song, unlocked as the game starts.
        assert!(
            arrival
                .messages
                .iter()
                .any(|m| m == "<col=ff0000>You have unlocked a new music track: Pinball Wizard."),
            "{:?}",
            arrival.messages
        );
        assert_eq!(pinball(engine, client.pid).1, 0);
        for score in 1..=10 {
            let (current, _, _) = pinball(engine, client.pid);
            assert!((1..=5).contains(&current), "a post has rings");
            let said = tag(engine, &mut client, current);
            assert_eq!(pinball(engine, client.pid).1, score, "{said:?}");
            if score < 10 {
                assert!(
                    said.iter()
                        .any(|s| s == "Well done! Now tag the next post."),
                    "{said:?}"
                );
            } else {
                assert!(
                    said.iter()
                        .any(|s| s == "Congratulations - you can now leave the arena."),
                    "{said:?}"
                );
            }
        }
        assert_eq!(pinball(engine, client.pid).2, 1);
        client.op_loc(1, ARENA.0 + 51, ARENA.1 + 44, TypeId::from_int(15010));
        ticks(engine, &mut client, 25);
        let (x, _, z) = coord(engine, client.pid);
        assert!(
            x.abs_diff(HOME.0) <= 2 && z.abs_diff(HOME.1) <= 2,
            "back where they were: at {x},{z}"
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
        assert_eq!(varp(engine, client.pid, "macro_pinball_var"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn pinball_resets_the_score_on_a_post_without_rings_and_keeps_the_player_in() {
    runner::on_loaded_engine(|engine| {
        let mut client = developer(engine, "tilter");
        cheat(&mut client, PINBALL);
        talk::converse(engine, &mut client, &[], 20);
        let (current, _, _) = pinball(engine, client.pid);
        tag(engine, &mut client, current);
        assert_eq!(pinball(engine, client.pid).1, 1);
        let (current, _, _) = pinball(engine, client.pid);
        let wrong = current % 5 + 1;
        let said = tag(engine, &mut client, wrong);
        assert_eq!(pinball(engine, client.pid).1, 0, "{said:?}");
        let (current, _, _) = pinball(engine, client.pid);
        tag(engine, &mut client, current);
        assert_eq!(pinball(engine, client.pid).1, 1);
        // Leaving before ten points: back among the posts, with none.
        client.op_loc(1, ARENA.0 + 51, ARENA.1 + 44, TypeId::from_int(15010));
        ticks(engine, &mut client, 25);
        assert_eq!(mapsquare(engine, client.pid), (30, 78));
        assert_eq!(pinball(engine, client.pid).1, 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn pinball_keeps_the_game_over_a_log_out() {
    runner::on_loaded_engine(|engine| {
        // Varp 727 is saved, as 2011 kept the game (jbvD7_HZBbQ @ 2:55-2:58).
        let id = engine
            .cache
            .varps
            .get_by_debugname("macro_pinball_var")
            .unwrap()
            .id;
        assert_eq!(
            engine.cache.varps.get_by_id(id).unwrap().scope,
            rs_pack::cache::varp::VarPlayerScope::Perm
        );
        let mut client = developer(engine, "tilter");
        cheat(&mut client, PINBALL);
        talk::converse(engine, &mut client, &[], 20);
        for _ in 0..2 {
            let (current, _, _) = pinball(engine, client.pid);
            tag(engine, &mut client, current);
        }
        assert_eq!(pinball(engine, client.pid).1, 2);
        // Logged out and in again: the score, and the game, go on.
        cheat(&mut client, "~macro_event_relog");
        let said = texts(engine, &mut client, 5);
        assert_eq!(pinball(engine, client.pid).1, 2, "{said:?}");
        assert!(
            said.iter()
                .any(|t| t == "Well done! Now tag the next post."),
            "{said:?}"
        );
        let (current, _, _) = pinball(engine, client.pid);
        tag(engine, &mut client, current);
        assert_eq!(pinball(engine, client.pid).1, 3);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn a_saved_pinball_game_ends_if_the_player_is_not_in_the_arena() {
    runner::on_loaded_engine(|engine| {
        let mut client = developer(engine, "wanderer");
        cheat(&mut client, PINBALL);
        talk::converse(engine, &mut client, &[], 20);
        // Out of the arena some other way (a staff teleport), then a relog.
        engine.harness_telejump(client.pid, 3222, 0, 3218);
        ticks(engine, &mut client, 3);
        cheat(&mut client, "~macro_event_relog");
        ticks(engine, &mut client, 5);
        assert_eq!(varp(engine, client.pid, "macro_pinball_var"), 0);
        assert_eq!(mapsquare(engine, client.pid), (50, 50));
        assert!(engine.script_errors.take().is_empty());
    });
}

/// 2011's random events that take a player off the world map, each by the tile its event puts
/// them on: the Sandwich lady's café, Pinball, Prison Pete's prison, the Freaky Forester's
/// clearing, the Drill Demon's camp and Evil Bob's island. Their squares are in
/// `maps/free2play_server.csv`, which says why each is free-to-play.
#[cfg(rev = "647")]
const ARENAS: [(&str, &str); 6] = [
    ("the Sandwich lady", "0_29_80_59_6"),
    ("Pinball", "0_30_78_52_51"),
    ("Prison Pete", "0_32_69_34_50"),
    ("the Freaky Forester", "0_40_74_39_37"),
    ("the Drill Demon", "0_49_75_28_18"),
    ("Evil Bob", "0_53_74_29_41"),
];

/// Each of [`ARENAS`] takes a player teleported there, on a free world too, where none of their
/// squares is in free2play.csv, and the player can walk there.
#[cfg(rev = "647")]
#[test]
fn each_random_event_s_arena_takes_a_player_who_can_walk_there() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "arenas");
        for (event, tile) in ARENAS {
            let parts: Vec<u16> = tile.split('_').map(|p| p.parse().unwrap()).collect();
            let (x, z) = ((parts[1] << 6) + parts[3], (parts[2] << 6) + parts[4]);
            cheat(&mut client, &format!("~tele {tile}"));
            let said = ticks(engine, &mut client, 2);
            assert_eq!(
                coord(engine, client.pid),
                (x, 0, z),
                "{event}: on {tile}; said {said:?}"
            );
            let (to_x, to_z) =
                rs_test::world::beside(0, x, z).unwrap_or_else(|| panic!("{event}: a tile beside"));
            client.move_gameclick(to_x, to_z);
            let said = ticks(engine, &mut client, 3);
            assert_eq!(
                coord(engine, client.pid),
                (to_x, 0, to_z),
                "{event}: walked a step; said {said:?}"
            );
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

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
#[cfg(rev = "647")]
use rs_protocol::network::game::server_prot::ServerProt;
#[cfg(since_647)]
use rs_test::names::BACKPACK;
#[cfg(since_647)]
use rs_test::names::com;
use rs_test::runner;
#[cfg(rev = "647")]
use rs_test::talk;
#[cfg(rev = "647")]
use rs_util::Nid;
use rs_util::Pid;
use rs_ver::TypeId;
use rs_vm::ops::test::forget_calls;

// This suite runs in both test binaries: `crate::MEMBERS` says whether its worlds are
// members' worlds. tests/free/main.rs runs it on a free-to-play world, as World 1 runs
// (`--members false`).

/// `ame_rewards:com_15`, the layer the gift's choices are drawn on.
#[cfg(since_647)]
fn gift_choices() -> i32 {
    com("ame_rewards:menu")
}

/// `ame_rewards:accept`, the layer the Confirm button of the chosen reward is
/// drawn on, in the component slot of its choice.
#[cfg(rev = "647")]
fn gift_confirm() -> i32 {
    com("ame_rewards:accept")
}

/// Chooses reward `slot` as 2011's two clicks do: Choose only marks it on the
/// client (nothing is given, the gift stays and the screen stays open), then
/// Confirm gives it. 742 is not era-checked and gives it on the Choose click.
#[cfg(rev = "647")]
fn pick_reward(engine: &mut Engine, client: &mut HarnessClient, slot: i32) {
    pick_reward_of(engine, client, slot, GIFT);
}

/// `pick_reward` for a gift of obj `held`.
#[cfg(rev = "647")]
fn pick_reward_of(engine: &mut Engine, client: &mut HarnessClient, slot: i32, held: &str) {
    let gift = obj(engine, held);
    button1(client, gift_choices(), slot * 7, -1);
    let said = ticks(engine, client, 2);
    assert!(
        !said.iter().any(|m| m == "Enjoy your gift.")
            && inv(engine, client.pid, "inv")
                .iter()
                .flatten()
                .any(|&(o, _)| o == gift),
        "Choose gives nothing; said {said:?}"
    );
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(202),
        "the screen stays open"
    );
    button1(client, gift_confirm(), slot, -1);
}

#[cfg(all(since_647, not(rev = "647")))]
fn pick_reward(engine: &mut Engine, client: &mut HarnessClient, slot: i32) {
    pick_reward_of(engine, client, slot, GIFT);
}

#[cfg(all(since_647, not(rev = "647")))]
fn pick_reward_of(_engine: &mut Engine, client: &mut HarnessClient, slot: i32, _held: &str) {
    button1(client, gift_choices(), slot * 7, -1);
}

/// The Random event gift a solved event gives: 2011's is obj 14664
/// (`ame_reward_item`, the 2011 wiki's value 100), 6183 being the frog token
/// that the 2009 update converted (random_event_gift.rs2). 742 is not
/// era-checked and keeps 6183.
#[cfg(rev = "647")]
const GIFT: &str = "ame_reward_item";
#[cfg(all(since_647, not(rev = "647")))]
const GIFT: &str = "macro_frog_token";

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

fn varp(engine: &Engine, pid: Pid, name: &str) -> i32 {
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

fn coord(engine: &Engine, pid: Pid) -> (u16, u8, u16) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// `(obj, count)` in each slot of the player's `inv`.
fn inv(engine: &Engine, pid: Pid, name: &str) -> Vec<Option<(TypeId, u32)>> {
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
    engine.tick();
    engine.harness_telejump(client.pid, HOME.0, 0, HOME.1);
    // Past 289's "during combat" window (`%lastcombat` + 8 ticks), which a
    // fresh world's clock is still inside.
    for _ in 0..12 {
        engine.tick();
    }
    client.packets();
    forget_calls();
    client
}

/// A second developer beside the one [`developer`] logged in, on the same world.
#[cfg(rev = "647")]
/// Logs `pid` out and in again. The test set the staff level after the login, so the
/// engine never counted it; drop it first or the log out would count one too few.
#[cfg(rev = "647")]
fn relog(engine: &mut Engine, pid: Pid, name: &str) -> HarnessClient {
    engine.harness_player_mut(pid).unwrap().staff_mod_level = StaffModLevel::Normal;
    engine.harness_relog(pid, name).expect("relog")
}

#[cfg(rev = "647")]
fn second_pinball_player(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = engine.harness_login_returning(name).expect("login");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Maintainer;
    engine.tick();
    engine.harness_telejump(client.pid, HOME.0, 0, HOME.1);
    for _ in 0..12 {
        engine.tick();
    }
    client.packets();
    client
}

fn cheat(client: &mut HarnessClient, input: &str) {
    client.client_cheat(input);
}

#[cfg(since_647)]
fn button1(client: &mut HarnessClient, com: i32, slot: i32, obj: i32) {
    client.if_button(1, com, slot as u16, TypeId::from_int(obj));
}

/// Advances `n` ticks; the game messages said meanwhile.
fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn mapsquare(engine: &Engine, pid: Pid) -> (u16, u16) {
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

/// What 2011's Mime event shows (recording vt02eG04yIM, 20 December 2010):
/// the Mysterious Old Man's challenge, "Watch the Mime." / "See what emote he
/// performs." in the chatbox while the Mime performs (cache 786's
/// tutorial_text, 372, whose lines RSBot reads for "Watch"), and "Correct!"
/// after a right answer; and no arrival message in the chat.
#[cfg(rev = "647")]
#[test]
fn the_mime_says_watch_the_mime_and_correct_as_2011_did() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "watcher");
        cheat(&mut client, "~macro_event 7");
        let npc_int = engine.cache.varns.get_by_debugname("npc_int").unwrap().id;
        let mut texts: Vec<String> = Vec::new();
        let mut messages: Vec<String> = Vec::new();
        let mut watch_box = false;
        let mut answered = false;
        for _ in 0..200 {
            engine.tick();
            let packets = client.packets();
            texts.extend(talk::settexts(&packets).into_iter().map(|(_, t)| t));
            messages.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, t)| t),
            );
            let Some(player) = engine.harness_player(client.pid) else {
                break;
            };
            if player.is_interface_open(372) && texts.iter().any(|t| t == "Watch the Mime.") {
                watch_box = true;
            }
            if !answered && player.is_interface_open(188) {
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
                answered = true;
            }
            if answered && texts.iter().any(|t| t == "Correct!") {
                break;
            }
        }
        let joined = texts.join(" ");
        assert!(
            joined.contains("Here's a little challenge for you:")
                && joined.contains("Copy the Mime's performance, then you'll be released."),
            "the old man's challenge: {texts:?}"
        );
        assert!(watch_box, "Watch the Mime. in tutorial_text: {texts:?}");
        assert!(
            texts.iter().any(|t| t == "See what emote he performs."),
            "{texts:?}"
        );
        assert!(texts.iter().any(|t| t == "Correct!"), "{texts:?}");
        assert!(
            !messages
                .iter()
                .any(|m| m.starts_with("You need to copy the mime's")),
            "no arrival message: {messages:?}"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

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
        let gift = obj(engine, GIFT);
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
    #[cfg_attr(not(rev = "647"), allow(unused_variables))]
    let said = ticks(engine, client, 2);
    #[cfg(rev = "647")]
    assert!(
        said.iter()
            .any(|m| m == "You've received a random event gift!"),
        "said {said:?}"
    );
    let said = open_held(engine, client, GIFT);
    #[cfg(rev = "647")]
    assert!(
        said.iter().any(|m| m == "The box slowly opens..."),
        "said {said:?}"
    );
    said
}

#[cfg(since_647)]
fn open_held(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Vec<String> {
    let gift = obj(engine, name);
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
        assert!((2..=12).contains(&rewards), "{rewards} rewards");

        // The first plain reward offered (not the lamp, whose Genie speaks, nor
        // the mystery box): its choice is its slot (the category).
        let slot = (0..26)
            .position(|i| choices[i].is_some() && i != 10 && i != 25)
            .unwrap();
        let (reward, count) = choices[slot].unwrap();
        let gift = obj(engine, GIFT);
        pick_reward(engine, &mut client, slot as i32);
        let said = ticks(engine, &mut client, 2);
        assert!(
            said.iter().any(|m| m == "Enjoy your gift."),
            "said {said:?}"
        );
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
        pick_reward(engine, &mut client, 26);
        #[cfg_attr(not(rev = "647"), allow(unused_variables))]
        let said = ticks(engine, &mut client, 2);
        // Dec 2010 recording vt02eG04yIM: a game message, no "Enjoy your gift.".
        #[cfg(rev = "647")]
        assert!(
            said.iter()
                .any(|m| m.starts_with("You can now use the ") && m.ends_with(" emote!"))
                && !said.iter().any(|m| m == "Enjoy your gift."),
            "said {said:?}"
        );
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
            engine.tick();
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

/// A frog token that the 2009 update turned into a gift (6183) still opens
/// and is used up when a reward is chosen; a new gift is 14664 (2011 wiki,
/// Random event gift: "The converted gifts can be withdrawn and restored at
/// will").
#[cfg(rev = "647")]
#[test]
fn a_converted_frog_token_opens_as_a_gift_too() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "frogkeeper");
        let token = obj(engine, "macro_frog_token");
        let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&backpack)
            .unwrap()
            .set(0, token, 1);
        let said = open_held(engine, &mut client, "macro_frog_token");
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(202),
            "ame_rewards opens; said {said:?}"
        );
        let choices = inv(engine, client.pid, "macro_certer");
        let slot = (0..26)
            .position(|i| choices[i].is_some() && i != 10 && i != 25)
            .unwrap();
        pick_reward_of(engine, &mut client, slot as i32, "macro_frog_token");
        let said = ticks(engine, &mut client, 2);
        assert!(
            said.iter().any(|m| m == "Enjoy your gift."),
            "said {said:?}"
        );
        assert!(
            !inv(engine, client.pid, "inv")
                .iter()
                .flatten()
                .any(|&(o, _)| o == token),
            "the token is used up"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Like `developer`, but logging in at `x`,`z` on level 0, as a player who
/// logged out there.
#[cfg(rev = "647")]
fn developer_at(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Maintainer;
    for _ in 0..14 {
        engine.tick();
    }
    client.packets();
    forget_calls();
    client
}

/// Puts `name` in choice `slot` of the open gift, as its fill might have.
#[cfg(rev = "647")]
fn offer(engine: &mut Engine, pid: Pid, slot: u16, name: &str) {
    let o = obj(engine, name);
    let id = engine
        .cache
        .invs
        .get_by_debugname("macro_certer")
        .unwrap()
        .id;
    engine
        .harness_player_mut(pid)
        .unwrap()
        .invs
        .get_mut(&id)
        .expect("macro_certer, made when the gift opened")
        .set(slot, o, 1);
}

/// 2011's XP item is a lamp, and the Genie brings it: recording
/// QJQxD2dJT_k (26 June 2010), at the Confirm of "XP item: Lamp".
#[cfg(rev = "647")]
#[test]
fn a_gift_s_xp_item_is_a_lamp_that_the_genie_brings() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "wisher");
        open_gift(engine, &mut client);
        offer(engine, client.pid, 10, "macro_genilamp");
        pick_reward(engine, &mut client, 10);
        ticks(engine, &mut client, 1);
        let lamp = obj(engine, "macro_genilamp");
        assert!(
            inv(engine, client.pid, "inv")
                .iter()
                .flatten()
                .any(|&(o, _)| o == lamp),
            "the lamp is in the backpack at once"
        );
        let genie = engine.cache.npcs.get_by_debugname("macro_geni").unwrap().id;
        let genies = |engine: &Engine| {
            engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .filter(|n| n.npc.base_type == genie)
                .count()
        };
        assert_eq!(genies(engine), 1, "the Genie stands by the player");
        ticks(engine, &mut client, 6);
        assert_eq!(genies(engine), 0, "and leaves");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// "XP item: XP lamp" and "Surprise: Mystery box" are among the choices a
/// gift offers (recording LOm7RqevNTk, 8 May 2011).
#[cfg(rev = "647")]
#[test]
fn a_gift_offers_the_lamp_and_the_mystery_box_among_its_choices() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "browser");
        open_gift(engine, &mut client);
        let (mut lamp, mut mystery) = (false, false);
        for _ in 0..80 {
            let choices = inv(engine, client.pid, "macro_certer");
            lamp |= choices[10].is_some();
            mystery |= choices[25].is_some();
            if lamp && mystery {
                break;
            }
            engine.harness_close_modal(client.pid);
            ticks(engine, &mut client, 1);
            open_held(engine, &mut client, GIFT);
        }
        assert!(lamp && mystery, "lamp {lamp}, mystery box {mystery}");
    });
}

/// The Surprise is a Mystery box, which opens to a reward with the message
/// of recording HZuLWxRZvJw (23 October 2010).
#[cfg(rev = "647")]
#[test]
fn a_gift_s_surprise_is_a_mystery_box_that_opens_to_a_reward() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "gambler");
        open_gift(engine, &mut client);
        offer(engine, client.pid, 25, "macro_quiz_mystery_box");
        pick_reward(engine, &mut client, 25);
        ticks(engine, &mut client, 1);
        let pid = client.pid;
        let held = |engine: &Engine| -> Vec<(TypeId, u32)> {
            inv(engine, pid, "inv").into_iter().flatten().collect()
        };
        let boxed = obj(engine, "macro_quiz_mystery_box");
        assert!(held(engine).iter().any(|&(o, _)| o == boxed), "the box");
        let before = held(engine).len();
        let said = open_held(engine, &mut client, "macro_quiz_mystery_box");
        let found: Vec<&String> = said
            .iter()
            .filter(|m| m.starts_with("Inside the box you find "))
            .collect();
        assert_eq!(found.len(), 1, "said {said:?}");
        assert!(
            found[0].ends_with("! Excellent!")
                || found[0].ends_with("! Better luck next time!")
                || found[0].ends_with(" coins! Well, it could have been worse."),
            "{}",
            found[0]
        );
        let after = held(engine);
        assert!(!after.iter().any(|&(o, _)| o == boxed), "the box is opened");
        assert!(after.len() >= before, "and its reward is in the backpack");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// "If you have a full inventory upon completing the random event, the gift
/// will appear on the ground beneath you" (2011 wiki, Random event gift).
#[cfg(rev = "647")]
#[test]
fn a_gift_for_a_full_backpack_lies_on_the_ground() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "packrat");
        let logs = obj(engine, "logs");
        let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for slot in 0..28 {
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .invs
                .get_mut(&backpack)
                .unwrap()
                .set(slot, logs, 1);
        }
        cheat(&mut client, "~macro_event_gift 7");
        let said = ticks(engine, &mut client, 2);
        assert!(
            said.iter()
                .any(|m| m == "A random event gift has been placed on the ground for you to take!"),
            "said {said:?}"
        );
        let gift = obj(engine, GIFT);
        assert!(
            !inv(engine, client.pid, "inv")
                .iter()
                .flatten()
                .any(|&(o, _)| o == gift),
            "it is not in the backpack"
        );
        let (x, y, z) = coord(engine, client.pid);
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        assert!(
            engine.zones.find_obj(x, y, z, gift, Some(me)).is_some(),
            "it lies beneath the player"
        );
    });
}

/// "...he or she might end up finding themselves atop the Wizard's Tower or
/// Ice Mountain" (2011 wiki, Random events, revid 549062): Ice Mountain is
/// among the places a failed event sends a player, a walkable tile by the
/// Oracle on its northern peak.
#[cfg(rev = "647")]
#[test]
fn a_failed_event_can_send_a_player_atop_ice_mountain() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "ignorer");
        let oracle = (3013u16, 3501u16);
        assert!(
            !rsmod::is_flagged(oracle.0, oracle.1 - 2, 0, 0x100 | 0x200000),
            "the tile two south of the Oracle is walkable"
        );
        let mut atop = false;
        for _ in 0..400 {
            cheat(&mut client, "~macro_event_fail");
            ticks(engine, &mut client, 4);
            let (x, y, z) = coord(engine, client.pid);
            if y == 0 && x.abs_diff(oracle.0) <= 4 && z.abs_diff(oracle.1) <= 4 {
                atop = true;
                break;
            }
            engine.harness_telejump(client.pid, HOME.0, 0, HOME.1);
            ticks(engine, &mut client, 1);
        }
        assert!(atop, "sent atop Ice Mountain");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// A walkable tile with room around it in the squares `(x0..=x1, z0..=z1)`.
#[cfg(rev = "647")]
fn open_ground(squares: (u16, u16, u16, u16)) -> (u16, u8, u16) {
    for level in 0..4u8 {
        for x in squares.0 * 64 + 3..(squares.1 + 1) * 64 - 3 {
            for z in squares.2 * 64 + 3..(squares.3 + 1) * 64 - 3 {
                let clear = (0..25u16).all(|i| {
                    !rsmod::is_flagged(x + i % 5 - 2, z + i / 5 - 2, level, 0x100 | 0x200000)
                });
                if clear {
                    return (x, level, z);
                }
            }
        }
    }
    panic!("no open ground in {squares:?}");
}

/// "Random events can't appear in certain locations" (2011 wiki, Random
/// events, revid 549062): the God Wars Dungeon and Kuradal's Dungeon.
#[cfg(rev = "647")]
#[test]
fn the_god_wars_dungeon_and_kuradal_s_dungeon_have_no_random_events() {
    // Both dungeons are members' squares, which a free world does not load (free2play.csv):
    // no free player stands in them, so the free binary has nothing to check here.
    if !crate::MEMBERS {
        return;
    }
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "delver");
        for (name, squares) in [("godwars", (44, 45, 82, 83)), ("kuradal", (26, 27, 82, 83))] {
            let (x, y, z) = open_ground(squares);
            engine.harness_telejump(client.pid, x, y, z);
            ticks(engine, &mut client, 2);
            cheat(&mut client, "~macro_event 7");
            let said = ticks(engine, &mut client, 8);
            assert_eq!(
                coord(engine, client.pid),
                (x, y, z),
                "{name}: no event takes the player; said {said:?}"
            );
        }
    });
}

/// A player who logs in on the Mime's stage is in his event: `%macro_event`
/// is not saved, and the stage is where the roll must not bring a second.
#[cfg(rev = "647")]
#[test]
fn logging_in_on_the_mime_s_stage_brings_no_second_event() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer_at(engine, "relogger", 31 * 64 + 24, 74 * 64 + 28);
        assert_eq!(mapsquare(engine, client.pid), (31, 74), "on the stage");
        assert_eq!(varp(engine, client.pid, "macro_event"), 7, "in the Mime");
        cheat(&mut client, "~macro_event 8");
        let said = ticks(engine, &mut client, 8);
        assert_eq!(
            mapsquare(engine, client.pid),
            (31, 74),
            "the Maze does not take a player off the stage; said {said:?}"
        );
    });
}

/// 2011's random events that take a player off the world map, each by the tile its event puts
/// them on: the Sandwich lady's café, Pinball, Prison Pete's prison, the Freaky Forester's
/// clearing, the Drill Demon's camp, Evil Bob's island and the Quiz Master's room (level 1).
/// Their squares are in `maps/free2play_server.csv`, which says why each is free-to-play.
#[cfg(rev = "647")]
const ARENAS: [(&str, &str); 9] = [
    // Her event's copy is of this cafe.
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

/// 2011's Drill Demon (macro_event_drill_demon.rs2): `~macro_event 10`.
#[cfg(rev = "647")]
const DRILL_DEMON: &str = "~macro_event 10";

/// The exercise on post `post` (1-4): cache 786's varbits
/// macro_drilldemon_post_1-4, bits 0-2, 3-5, 6-8, 9-11 of varp macro_transmit.
#[cfg(rev = "647")]
fn drill_sign(engine: &Engine, pid: Pid, post: i32) -> i32 {
    (varp(engine, pid, "macro_transmit") >> (3 * (post - 1))) & 7
}

/// (exercises done, the exercise ordered), from %macro_event
/// (`2000 + done * 4 + ordered - 1`).
#[cfg(rev = "647")]
fn drill_state(engine: &Engine, pid: Pid) -> (i32, i32) {
    let v = varp(engine, pid, "macro_event");
    assert!(v >= 2000, "in the drill: macro_event {v}");
    ((v - 2000) / 4, (v - 2000) % 4 + 1)
}

/// Use on mat `mat` (1-4): barrack_mat_1-4, map square 49_75 at x 24, 26,
/// 28, 30 and z 19.
#[cfg(rev = "647")]
fn use_mat(engine: &mut Engine, client: &mut HarnessClient, mat: i32) -> talk::Conversation {
    let loc = 10076 + mat - 1;
    let x = 49 * 64 + 24 + 2 * (mat as u16 - 1);
    client.op_loc(1, x, 75 * 64 + 19, TypeId::from_int(loc));
    talk::converse(engine, client, &[], 40)
}

/// 2011's Sandwich lady (macro_event_sandwich_lady.rs2): `~macro_event 9`.
#[cfg(rev = "647")]
const SANDWICH_LADY: &str = "~macro_event 9";

/// Where the copy of her cafe has the player arrive, its exit portal (cache 786
/// loc 11373) and her place, from the copy's south-west corner.
#[cfg(rev = "647")]
const CAFE_ARRIVAL: (u16, u16) = (11, 6);

#[cfg(rev = "647")]
const CAFE_PORTAL: (i32, u16, u16) = (11373, 13, 6);

#[cfg(rev = "647")]
const CAFE_LADY: (u16, u16) = (9, 9);

/// Copies of the map start here, east of all of it.
#[cfg(rev = "647")]
const COPIES_X: u16 = 6400;

/// Every `macro_sandwich_lady_multi` (npc 8630): where she stands.
#[cfg(rev = "647")]
fn cafe_ladies(engine: &Engine) -> Vec<(u16, u16)> {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.base_type.raw() == 8630)
        .map(|n| (n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
        .collect()
}

/// The south-west corner of the copy `pid` has just arrived in.
#[cfg(rev = "647")]
fn cafe_corner(engine: &Engine, pid: Pid) -> (u16, u16) {
    let (x, _, z) = coord(engine, pid);
    (x - CAFE_ARRIVAL.0, z - CAFE_ARRIVAL.1)
}

/// Another player beside [`developer`]'s, in the same world.
#[cfg(rev = "647")]
fn another_developer(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = engine.harness_login_returning(name).expect("login");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Maintainer;
    engine.harness_telejump(client.pid, HOME.0, 0, HOME.1);
    ticks(engine, &mut client, 13);
    client
}

/// Takes back what [`another_developer`] gave, for a test that outlasts the
/// player's connection timeout: the world counts its staff as they log in and
/// out, so one made staff in between can't be logged out.
#[cfg(rev = "647")]
fn no_longer_staff(engine: &mut Engine, pid: Pid) {
    engine.harness_player_mut(pid).unwrap().staff_mod_level = StaffModLevel::Normal;
}

/// The tray's slot of the food she offered, from %macro_event
/// (`1000 + order * 7 + food`, the order a Lehmer code over her 7 foods);
/// and one slot with another food.
#[cfg(rev = "647")]
fn sandwich_slots(engine: &Engine, pid: Pid) -> (u16, u16) {
    let v = varp(engine, pid, "macro_event");
    assert!(v >= 1000, "she waits for a choice: macro_event {v}");
    let food = (v - 1000) % 7;
    let mut order = (v - 1000) / 7;
    let mut free: Vec<i32> = (0..7).collect();
    let mut slots = Vec::new();
    for left in (1..=7).rev() {
        slots.push(free.remove((order % left) as usize));
        order /= left;
    }
    let right = slots.iter().position(|&f| f == food).unwrap() as u16;
    (right, (right + 1) % 7)
}

/// `sandwich_tray:button_<slot>` (297:10, 12, 14, ... 22).
#[cfg(rev = "647")]
fn tray_button(slot: u16) -> i32 {
    (297 << 16) | (10 + 2 * slot as i32)
}

/// Whether the backpack holds an obj named "Random event gift" (6183 or
/// 2011's 14664, random_event_gift.rs2).
#[cfg(rev = "647")]
fn holds_a_gift(engine: &Engine, pid: Pid) -> bool {
    inv(engine, pid, "inv").iter().flatten().any(|&(o, _)| {
        engine
            .cache
            .objs
            .get_by_id(o)
            .and_then(|t| t.name.clone())
            .as_deref()
            == Some("Random event gift")
    })
}

#[cfg(rev = "647")]
fn to_the_cafe(engine: &mut Engine, client: &mut HarnessClient) -> talk::Conversation {
    cheat(client, SANDWICH_LADY);
    let conversation = talk::converse(engine, client, &[], 20);
    let (x, level, z) = coord(engine, client.pid);
    assert!(
        x >= COPIES_X && level == 0,
        "in a copy of her cafe, not the map's: at {x},{level},{z}; {conversation:?}"
    );
    conversation
}

/// Recording hW9Roy98FIc (28 August 2010) @ 0:24-1:15: another player, with an
/// event of their own, is in the same cafe. She is there once, and stays put.
#[cfg(rev = "647")]
#[test]
fn players_share_the_sandwich_lady_s_cafe_until_the_last_one_leaves() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut first = developer(engine, "firstbite");
        to_the_cafe(engine, &mut first);
        no_longer_staff(engine, first.pid);
        let corner = cafe_corner(engine, first.pid);
        let lady = (corner.0 + CAFE_LADY.0, corner.1 + CAFE_LADY.1);
        assert_eq!(cafe_ladies(engine), [lady]);
        ticks(engine, &mut first, 20);

        let mut second = another_developer(engine, "secondbite");
        to_the_cafe(engine, &mut second);
        no_longer_staff(engine, second.pid);
        assert_eq!(cafe_corner(engine, second.pid), corner, "the same cafe");
        assert_eq!(cafe_ladies(engine), [lady], "one lady, where she was");

        // The first leaves: the second still has the cafe.
        engine.harness_telejump(first.pid, HOME.0, 0, HOME.1);
        ticks(engine, &mut first, 5);
        assert_eq!(cafe_ladies(engine), [lady], "the second's still there");

        // Both gone: the cafe goes, and the next player gets one with a lady.
        engine.harness_telejump(second.pid, HOME.0, 0, HOME.1);
        ticks(engine, &mut second, 5);
        assert_eq!(cafe_ladies(engine), [], "no one is left in it");
        let mut third = another_developer(engine, "thirdbite");
        to_the_cafe(engine, &mut third);
        let corner = cafe_corner(engine, third.pid);
        assert_eq!(
            cafe_ladies(engine),
            [(corner.0 + CAFE_LADY.0, corner.1 + CAFE_LADY.1)]
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn the_sandwich_lady_takes_a_player_to_her_cafe_and_the_food_she_offered_brings_a_gift() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "peckish");
        let arrival = to_the_cafe(engine, &mut client);
        let corner = cafe_corner(engine, client.pid);
        assert!(
            arrival.said("I'm sure you're a busy boy, but you look hungry. I tell you what -"),
            "{:?}",
            arrival.texts
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(297),
            "the tray opens after her line"
        );
        let (right, _) = sandwich_slots(engine, client.pid);
        button1(&mut client, tray_button(right), -1, -1);
        let after = talk::converse(engine, &mut client, &[], 20);
        assert!(
            after.said("That's right. Enjoy your snack, dearie."),
            "{:?}",
            after.texts
        );
        assert!(after.said("Thanks! Can I go now?"), "{:?}", after.texts);
        assert!(
            after.said("The exit portal's just over there."),
            "{:?}",
            after.texts
        );
        let held = inv(engine, client.pid, "inv");
        let foods: Vec<TypeId> = [
            "baguette",
            "triangle_sandwich",
            "square_sandwich",
            "roll",
            "meat_pie",
            "donut",
            "chocolate_bar",
        ]
        .iter()
        .map(|n| obj(engine, n))
        .collect();
        assert!(
            held.iter().flatten().any(|(o, _)| foods.contains(o)),
            "the food she offered"
        );

        let (loc, x, z) = CAFE_PORTAL;
        client.op_loc(1, corner.0 + x, corner.1 + z, TypeId::from_int(loc));
        let said = ticks(engine, &mut client, 12);
        let (hx, _, hz) = coord(engine, client.pid);
        assert!(
            hx.abs_diff(HOME.0) <= 2 && hz.abs_diff(HOME.1) <= 2,
            "back where they were: at {hx},{hz}; said {said:?}"
        );
        assert!(
            holds_a_gift(engine, client.pid),
            "a Random event gift; said {said:?}"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn another_food_from_the_sandwich_lady_s_tray_sends_the_player_away_with_nothing() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "picky");
        to_the_cafe(engine, &mut client);
        let (_, wrong) = sandwich_slots(engine, client.pid);
        button1(&mut client, tray_button(wrong), -1, -1);
        ticks(engine, &mut client, 8);
        let (x, _, z) = coord(engine, client.pid);
        assert!(x < COPIES_X, "out of the cafe: at {x},{z}");
        assert!(!holds_a_gift(engine, client.pid), "no gift");
        assert_eq!(varp(engine, client.pid, "macro_event"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn the_drill_demon_orders_five_exercises_and_then_gives_a_gift() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "private");
        cheat(&mut client, DRILL_DEMON);
        let arrival = talk::converse(engine, &mut client, &[], 20);
        assert_eq!(
            mapsquare(engine, client.pid),
            (49, 75),
            "{:?}",
            arrival.texts
        );
        assert!(
            arrival.said("You can get back to your business in a minute, private."),
            "{:?}",
            arrival.texts
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(148),
            "the order box"
        );
        assert!(
            arrival
                .texts
                .iter()
                .any(|t| t.starts_with("Go to <col=800000>this mat</col> and ")),
            "{:?}",
            arrival.texts
        );
        let mut said = Vec::new();
        for n in 0..5 {
            let (done, ordered) = drill_state(engine, client.pid);
            assert_eq!(done, n, "exercises done; said {said:?}");
            let mut signs: Vec<i32> = (1..=4).map(|p| drill_sign(engine, client.pid, p)).collect();
            let mat = signs
                .iter()
                .position(|&s| s == ordered)
                .expect("a sign for the order") as i32
                + 1;
            signs.sort();
            assert_eq!(signs, vec![1, 2, 3, 4], "one sign each");
            let c = use_mat(engine, &mut client, mat);
            said.extend(c.texts);
            if n < 4 {
                assert_eq!(mapsquare(engine, client.pid), (49, 75));
            }
        }
        ticks(engine, &mut client, 4);
        assert!(
            said.iter()
                .any(|t| t.contains("Well I'll be, you actually did it, private.")),
            "{said:?}"
        );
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
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn the_drill_demon_s_wrong_mat_earns_a_worm_and_does_not_count() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "worm");
        cheat(&mut client, DRILL_DEMON);
        talk::converse(engine, &mut client, &[], 20);
        let (_, ordered) = drill_state(engine, client.pid);
        let wrong = (1..=4)
            .find(|&p| drill_sign(engine, client.pid, p) != ordered)
            .unwrap();
        let c = use_mat(engine, &mut client, wrong);
        assert!(
            c.said("Wrong mat, worm! Look at the signs on the posts next time, and use the right mat for the exercise you're supposed to be doing."),
            "{:?}",
            c.texts
        );
        assert_eq!(drill_state(engine, client.pid).0, 0, "it does not count");
        assert_eq!(mapsquare(engine, client.pid), (49, 75));
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Does the five exercises the Drill Demon orders, from where the drill is.
#[cfg(rev = "647")]
fn drill_to_the_end(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..5 {
        let (_, ordered) = drill_state(engine, client.pid);
        let mat = (1..=4)
            .find(|&p| drill_sign(engine, client.pid, p) == ordered)
            .expect("a sign for the order");
        said.extend(use_mat(engine, client, mat).texts);
    }
    said.extend(ticks(engine, client, 4));
    said
}

#[cfg(rev = "647")]
#[test]
fn a_log_out_in_the_drill_demon_s_yard_starts_the_drill_again() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // A relog, or a world restart, in the yard: the saved tile is there,
        // and %macro_event, which is not saved, is 0.
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning_at("deserter", 49 * 64 + 28, 75 * 64 + 18)
            .expect("login");
        let told = talk::converse(engine, &mut client, &[], 30);
        assert_eq!(mapsquare(engine, client.pid), (49, 75));
        assert_eq!(drill_state(engine, client.pid).0, 0, "{:?}", told.texts);
        assert!(
            told.texts
                .iter()
                .any(|t| t.starts_with("Go to <col=800000>this mat</col> and ")),
            "the order again: {:?}",
            told.texts
        );
        let said = drill_to_the_end(engine, &mut client);
        assert!(
            said.iter()
                .any(|t| t.contains("Well I'll be, you actually did it, private.")),
            "{said:?}"
        );
        assert_ne!(mapsquare(engine, client.pid), (49, 75), "out of the yard");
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
        assert!(engine.script_errors.take().is_empty());
    });
}

/// 2011's Freaky Forester (macro_event_freaky_forester.rs2): `~macro_event 11`.
#[cfg(rev = "647")]
const FREAKY_FORESTER: &str = "~macro_event 11";

/// The pheasants by tail feathers (cache 786 npcs; their tail model 8840-8843).
#[cfg(rev = "647")]
const PHEASANTS: [[u16; 2]; 4] = [[4277, 7445], [7446, 13246], [13247, 13248], [13249, 13250]];

/// The nid of a pheasant with `tails` tail feathers, or with any other count.
#[cfg(rev = "647")]
fn pheasant(engine: &Engine, tails: usize, matching: bool) -> Nid {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let id = n.npc.uid.id().raw() as u16;
            let is = PHEASANTS[tails - 1].contains(&id);
            PHEASANTS.iter().flatten().any(|&p| p == id) && is == matching
        })
        .map(|n| n.npc.uid.nid())
        .expect("a pheasant")
}

#[cfg(rev = "647")]
fn freaky_forester_tails(engine: &Engine, pid: Pid) -> usize {
    let v = varp(engine, pid, "macro_event");
    assert!((201..=204).contains(&v), "hunting: macro_event {v}");
    (v - 200) as usize
}

/// Attacks pheasant `nid` and takes its meat from where it died; what the
/// forester said meanwhile.
#[cfg(rev = "647")]
fn kill_and_take(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> talk::Conversation {
    client.op_npc(2, nid);
    let mut last = None;
    let mut out = talk::Conversation::default();
    for _ in 0..30 {
        if let Some(n) = engine.get_npc(nid) {
            last = Some((n.npc.pathing.coord.x(), n.npc.pathing.coord.z()));
        }
        let c = talk::converse(engine, client, &[], 1);
        out.texts.extend(c.texts);
        if engine.get_npc(nid).is_none() {
            break;
        }
    }
    let c = talk::converse(engine, client, &[], 10);
    out.texts.extend(c.texts);
    let (x, z) = last.expect("the pheasant was seen");
    let receiver = engine.harness_player(client.pid).unwrap().uid.username37();
    let meat = ["raw_macro_pheasant_good", "raw_macro_pheasant_bad"].map(|n| obj(engine, n));
    let found = (x - 3..=x + 3)
        .flat_map(|x| (z - 3..=z + 3).map(move |z| (x, z)))
        .flat_map(|(x, z)| meat.map(|m| (x, z, m)))
        .find(|&(x, z, m)| engine.zones.find_obj(x, 0, z, m, Some(receiver)).is_some());
    let (x, z, m) = found.expect("the raw pheasant on the ground");
    client.op_obj(3, x, z, m);
    ticks(engine, client, 12);
    out
}

#[cfg(rev = "647")]
#[test]
fn the_freaky_forester_wants_the_pheasant_he_names_and_gives_a_gift() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "hunter");
        cheat(&mut client, FREAKY_FORESTER);
        let arrival = talk::converse(engine, &mut client, &[], 20);
        assert_eq!(
            mapsquare(engine, client.pid),
            (40, 74),
            "{:?}",
            arrival.texts
        );
        assert!(
            arrival.said("Thank you for coming, ") && arrival.said("I won't keep you long."),
            "{:?}",
            arrival.texts
        );
        assert!(arrival.said("So what do you want?"), "{:?}", arrival.texts);
        let tails = freaky_forester_tails(engine, client.pid);
        let name = ["one", "two", "three", "four"][tails - 1];
        assert!(
            arrival.said(&format!("Can you kill a {name}-tailed pheasant, please?")),
            "{:?}",
            arrival.texts
        );

        let nid = pheasant(engine, tails, true);
        let kill = kill_and_take(engine, &mut client, nid);
        assert!(
            kill.said("Collect the raw pheasant and bring it to me, please."),
            "{:?}",
            kill.texts
        );
        let good = obj(engine, "raw_macro_pheasant_good");
        assert!(
            inv(engine, client.pid, "inv")
                .iter()
                .flatten()
                .any(|&(o, _)| o == good),
            "the right raw pheasant"
        );
        let forester = engine
            .cache
            .npcs
            .get_by_debugname("freaky_forester")
            .unwrap()
            .id;
        let fid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == forester)
            .map(|n| n.npc.uid.nid())
            .expect("the forester");
        talk::talk_to(&mut client, fid);
        let done = talk::converse(engine, &mut client, &[], 30);
        assert!(done.said("that's correct. Thank you."), "{:?}", done.texts);
        client.op_loc(1, 40 * 64 + 52, 74 * 64 + 40, TypeId::from_int(15645));
        let said = ticks(engine, &mut client, 20);
        let (x, _, z) = coord(engine, client.pid);
        assert!(
            x.abs_diff(HOME.0) <= 2 && z.abs_diff(HOME.1) <= 2,
            "back where they were: at {x},{z}; said {said:?}"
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
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn the_freaky_forester_sends_away_a_player_with_the_wrong_pheasant() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "poacher");
        cheat(&mut client, FREAKY_FORESTER);
        talk::converse(engine, &mut client, &[], 20);
        let tails = freaky_forester_tails(engine, client.pid);
        let nid = pheasant(engine, tails, false);
        kill_and_take(engine, &mut client, nid);
        let bad = obj(engine, "raw_macro_pheasant_bad");
        assert!(
            inv(engine, client.pid, "inv")
                .iter()
                .flatten()
                .any(|&(o, _)| o == bad),
            "the wrong raw pheasant"
        );
        let forester = engine
            .cache
            .npcs
            .get_by_debugname("freaky_forester")
            .unwrap()
            .id;
        let fid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == forester)
            .map(|n| n.npc.uid.nid())
            .expect("the forester");
        talk::talk_to(&mut client, fid);
        ticks(engine, &mut client, 20);
        assert_ne!(mapsquare(engine, client.pid), (40, 74), "sent away");
        assert_eq!(varp(engine, client.pid, "macro_event"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// 2011's Evil Bob (macro_event_evil_bob.rs2): `~macro_event 12`.
#[cfg(rev = "647")]
const EVIL_BOB: &str = "~macro_event 12";

/// Evil Bob's island, map square 53_74's south-west corner.
#[cfg(rev = "647")]
const ISLAND: (u16, u16) = (53 * 64, 74 * 64);

/// A fishing spot (loc 8986) on each statue's beach: south, east, north, west.
#[cfg(rev = "647")]
const SPOTS: [(u16, u16); 4] = [(28, 28), (47, 40), (30, 55), (14, 38)];

#[cfg(rev = "647")]
fn nid_of(engine: &Engine, name: &str) -> Nid {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("no {name}"))
}

#[cfg(rev = "647")]
fn slot_of(engine: &Engine, pid: Pid, obj: TypeId) -> u16 {
    inv(engine, pid, "inv")
        .iter()
        .position(|s| s.is_some_and(|(o, _)| o == obj))
        .unwrap_or_else(|| panic!("no {obj:?} in the backpack")) as u16
}

#[cfg(rev = "647")]
fn holds(engine: &Engine, pid: Pid, name: &str) -> bool {
    let o = obj(engine, name);
    inv(engine, pid, "inv")
        .iter()
        .flatten()
        .any(|&(i, _)| i == o)
}

/// The statue (1-4) whose spots hold Bob's fish, and the fish he still wants.
#[cfg(rev = "647")]
fn evil_bob_state(engine: &Engine, pid: Pid) -> (usize, i32) {
    let v = varp(engine, pid, "macro_event") - 300;
    assert!(
        (0..200).contains(&v),
        "on the island: macro_event {}",
        v + 300
    );
    ((v % 10) as usize, (v / 10) % 10)
}

/// Arrives on the island and hears the Servant; returns what was said.
#[cfg(rev = "647")]
fn evil_bob_arrive(
    engine: &mut Engine,
    client: &mut HarnessClient,
) -> (talk::Conversation, talk::Conversation) {
    cheat(client, EVIL_BOB);
    let arrival = talk::converse(engine, client, &[], 20);
    // The recording's two messages, in order.
    let welcome = arrival
        .messages
        .iter()
        .position(|m| m == "Welcome to ScapeRune.");
    let song = arrival
        .messages
        .iter()
        .position(|m| m == "<col=ff0000>You have unlocked a new music track: Evil Bob's Island.");
    assert!(
        welcome.is_some() && song > welcome,
        "{:?}",
        arrival.messages
    );
    let servant = nid_of(engine, "macro_evil_bob_female_servant");
    talk::talk_to(client, servant);
    let told = talk::converse(engine, client, &[], 40);
    (arrival, told)
}

/// Advances the engine until the player holds one of `names` (at most `max` ticks); the
/// game messages said. The statue is random, so the walks vary in length.
#[cfg(rev = "647")]
fn evil_bob_wait(
    engine: &mut Engine,
    client: &mut HarnessClient,
    names: &[&str],
    max: usize,
) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..max {
        said.extend(ticks(engine, client, 1));
        if names.iter().any(|n| holds(engine, client.pid, n)) {
            break;
        }
    }
    said
}

/// Takes a net from the beach by statue `statue`.
#[cfg(rev = "647")]
fn take_net(engine: &mut Engine, client: &mut HarnessClient, statue: usize) {
    let net = obj(engine, "evil_bob_net");
    let receiver = engine.harness_player(client.pid).unwrap().uid.username37();
    let (sx, sz) = [(29, 31), (42, 41), (30, 50), (18, 40)][statue - 1];
    let (x, z) = (sx + ISLAND.0 - 3..=sx + ISLAND.0 + 3)
        .flat_map(|x| (sz + ISLAND.1 - 3..=sz + ISLAND.1 + 3).map(move |z| (x, z)))
        .find(|&(x, z)| {
            engine
                .zones
                .find_obj(x, 0, z, net, Some(receiver))
                .is_some()
        })
        .expect("a net by the statue");
    client.op_obj(3, x, z, net);
    evil_bob_wait(engine, client, &["evil_bob_net"], 80);
    assert!(
        holds(engine, client.pid, "evil_bob_net"),
        "took the net by statue {statue}: at {:?}",
        coord(engine, client.pid)
    );
}

/// Nets a fish at statue `statue`'s spot and uncooks it at the pot.
#[cfg(rev = "647")]
fn catch_and_uncook(engine: &mut Engine, client: &mut HarnessClient, statue: usize) -> Vec<String> {
    let (x, z) = SPOTS[statue - 1];
    client.op_loc(1, ISLAND.0 + x, ISLAND.1 + z, TypeId::from_int(8986));
    let cooked = [
        "evil_bob_cooked_fish_correct",
        "evil_bob_cooked_fish_incorrect",
    ];
    let mut said = evil_bob_wait(engine, client, &cooked, 120);
    let cooked = cooked
        .into_iter()
        .find(|n| holds(engine, client.pid, n))
        .unwrap_or_else(|| {
            panic!(
                "a fish-like thing from statue {statue}'s spot: at {:?}; {said:?}",
                coord(engine, client.pid)
            )
        });
    let o = obj(engine, cooked);
    let slot = slot_of(engine, client.pid, o);
    client.op_loc_t(
        ISLAND.0 + 30,
        ISLAND.1 + 38,
        TypeId::from_int(8985),
        BACKPACK,
        slot,
        o,
    );
    said.extend(evil_bob_wait(
        engine,
        client,
        &[
            "evil_bob_uncooked_fish_correct",
            "evil_bob_uncooked_fish_incorrect",
        ],
        120,
    ));
    said
}

/// Uses the raw fish-like thing on Evil Bob; what was said.
#[cfg(rev = "647")]
fn feed_bob(engine: &mut Engine, client: &mut HarnessClient) -> talk::Conversation {
    let raw = [
        "evil_bob_uncooked_fish_correct",
        "evil_bob_uncooked_fish_incorrect",
    ]
    .into_iter()
    .find(|n| holds(engine, client.pid, n))
    .expect("a raw fish-like thing");
    let o = obj(engine, raw);
    let slot = slot_of(engine, client.pid, o);
    let bob = nid_of(engine, "macro_evil_bob_island");
    client.op_npc_t(bob, BACKPACK, slot, o);
    // The walk from the pot comes first; converse stops once the talk ends.
    talk::converse(engine, client, &[], 60)
}

#[cfg(rev = "647")]
#[test]
fn evil_bob_takes_a_player_to_his_island_and_sleeps_on_the_right_fish() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "slave");
        let (arrival, told) = evil_bob_arrive(engine, &mut client);
        assert_eq!(
            mapsquare(engine, client.pid),
            (53, 74),
            "{:?}",
            arrival.texts
        );
        for line in [
            "This is my island in ScapeRune.",
            "Now you are my slave!",
            "I am not a slave, I am a free man!",
            "My other slave will tell you what to do.",
        ] {
            assert!(arrival.said(line), "{line}: {:?}", arrival.texts);
        }
        for line in [
            "I need help, I've been kidnapped by an evil cat!",
            "he'll kill us all!",
            "There must be something I can do!",
            "give him the f-f-f-fish he likes",
            "L-l-look b-b-b-by that statue!",
            "You'll need a fishing net.",
        ] {
            assert!(told.said(line), "{line}: {:?}", told.texts);
        }
        let (statue, wanted) = evil_bob_state(engine, client.pid);
        assert_eq!(wanted, 1);
        // The statue's view (clientscripts 2114-2115, recording N0OaCs61f6Q
        // @ 0:34-0:37): once ame_evilbob_start (679) is set the camera runs
        // from behind the player out to stand before the statue, looking past
        // it to the sea; never from the player's tile down at that tile.
        let (sx, sz) = [(29, 31), (42, 41), (30, 50), (18, 40)][statue - 1];
        let (sx, sz) = (i32::from(ISLAND.0 + sx), i32::from(ISLAND.1 + sz));
        let varcs = rs_test::server::varcs(&told.packets);
        let varc = |id: u16| {
            let v = varcs
                .iter()
                .rev()
                .find(|(i, _)| *i == id)
                .unwrap_or_else(|| panic!("varc {id}: {varcs:?}"))
                .1;
            (v >> 14 & 0x3fff, v & 0x3fff)
        };
        let (moveto1, moveto2, lookat1, lookat2) = (varc(675), varc(676), varc(677), varc(678));
        assert_ne!(moveto1, lookat1, "the camera looks along, not down");
        let to_statue = |(x, z): (i32, i32)| (sx - x).abs().max((sz - z).abs());
        assert!(
            to_statue(moveto1) > to_statue(lookat1),
            "starts behind the player"
        );
        assert!(
            (3..=8).contains(&to_statue(moveto2)),
            "ends before the statue: {moveto2:?}"
        );
        assert!(
            (1..=4).contains(&to_statue(lookat2)) && to_statue(moveto2) < to_statue(moveto1),
            "looks past the statue: {lookat2:?}"
        );
        assert!(varcs.contains(&(679, 1)), "start: {varcs:?}");
        take_net(engine, &mut client, statue);
        let said = catch_and_uncook(engine, &mut client, statue);
        assert!(
            said.iter().any(|s| s == "You cast out your net..."),
            "{said:?}"
        );
        assert!(
            holds(engine, client.pid, "evil_bob_uncooked_fish_correct"),
            "{said:?}"
        );
        let fed = feed_bob(engine, &mut client);
        for line in [
            "Here, I've brought you some fish.",
            "that's...mmm... delicious.",
            "Now, let me take...a little...catnap.",
        ] {
            assert!(fed.said(line), "{line}: {:?}", fed.texts);
        }
        let servant = nid_of(engine, "macro_evil_bob_female_servant");
        talk::talk_to(&mut client, servant);
        let bye = talk::converse(engine, &mut client, &["But I love you!"], 30);
        assert!(bye.said("Come? Come where?"), "{:?}", bye.texts);
        assert!(bye.said("Our love can never be, sweet "), "{:?}", bye.texts);
        client.op_loc(1, ISLAND.0 + 27, ISLAND.1 + 41, TypeId::from_int(8987));
        let home = talk::converse(engine, &mut client, &[], 30);
        let (x, _, z) = coord(engine, client.pid);
        assert!(
            x.abs_diff(HOME.0) <= 2 && z.abs_diff(HOME.1) <= 2,
            "back where they were: at {x},{z}; {:?}",
            home.texts
        );
        // 2011's raspberry emote at the sleeping Bob (seq 2110, carried four
        // times by PLAYER_INFO's anim block).
        let raspberry = 2110u16.to_be_bytes().repeat(4);
        assert!(
            home.packets
                .iter()
                .any(|(op, body)| *op == ServerProt::PlayerInfo as u16
                    && body.windows(8).any(|w| w == raspberry)),
            "the raspberry emote on the way out"
        );
        assert!(
            home.said("Now what was that all about?"),
            "{:?}",
            home.texts
        );
        assert!(!holds(engine, client.pid, "evil_bob_net"), "the net stays");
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
fn evil_bob_wants_one_more_fish_for_each_wrong_one() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "fisher");
        evil_bob_arrive(engine, &mut client);
        let (statue, _) = evil_bob_state(engine, client.pid);
        let wrong = statue % 4 + 1;
        take_net(engine, &mut client, statue);
        catch_and_uncook(engine, &mut client, wrong);
        assert!(holds(
            engine,
            client.pid,
            "evil_bob_uncooked_fish_incorrect"
        ));
        let fed = feed_bob(engine, &mut client);
        assert!(
            fed.said("What was that? That was absolutely disgusting!"),
            "{:?}",
            fed.texts
        );
        assert!(
            fed.said("I can help you find the fish he wants."),
            "{:?}",
            fed.texts
        );
        assert_eq!(evil_bob_state(engine, client.pid), (statue, 2));
        catch_and_uncook(engine, &mut client, statue);
        let fed = feed_bob(engine, &mut client);
        assert!(fed.said("But I'm still hungry."), "{:?}", fed.texts);
        assert_eq!(evil_bob_state(engine, client.pid), (statue, 1));
        // The portal does nothing until he sleeps.
        client.op_loc(1, ISLAND.0 + 27, ISLAND.1 + 41, TypeId::from_int(8987));
        ticks(engine, &mut client, 10);
        assert_eq!(mapsquare(engine, client.pid), (53, 74));
        assert!(engine.script_errors.take().is_empty());
    });
}

/// 2011's Pinball (macro_event_pinball.rs2): `~macro_event 13`.
#[cfg(rev = "647")]
const PINBALL: &str = "~macro_event 13";

/// The arena's start tile in map square 30_78's local tiles: each player's copy of the arena
/// is that square's 40-63, so a tile of the square is the copy's by the player's start tile.
#[cfg(rev = "647")]
const START: (u16, u16) = (52, 51);

#[cfg(rev = "647")]
thread_local! {
    /// The copy's tile for the square's 0,0, set by [`mark`].
    static ARENA: std::cell::Cell<(u16, u16)> = const { std::cell::Cell::new((0, 0)) };
}

/// Notes where the player's copy of the arena is: they stand on its start tile.
#[cfg(rev = "647")]
fn mark(engine: &Engine, pid: Pid) -> (u16, u16) {
    let (x, level, z) = coord(engine, pid);
    assert_eq!(level, 0);
    assert_ne!(
        (x / 64, z / 64),
        (30, 78),
        "a copy of the arena, not the square"
    );
    let base = (x - START.0, z - START.1);
    ARENA.with(|a| a.set(base));
    base
}

/// The copy's tile for the square's local tile `x`, `z`.
#[cfg(rev = "647")]
fn at(x: u16, z: u16) -> (u16, u16) {
    let (bx, bz) = ARENA.with(|a| a.get());
    (bx + x, bz + z)
}

/// The posts that have rings in the copy marked, by number (1-5), read off the world.
#[cfg(rev = "647")]
fn ringed(engine: &Engine) -> Vec<usize> {
    ringed_in(engine, ARENA.with(|a| a.get()))
}

/// The posts with rings in the arena whose square's 0,0 is `base`.
#[cfg(rev = "647")]
fn ringed_in(engine: &Engine, base: (u16, u16)) -> Vec<usize> {
    (1..=5)
        .filter(|&post| {
            let (x, z) = POSTS[post - 1];
            let (x, z) = (base.0 + x, base.1 + z);
            engine.zones.zone(x, 0, z).is_some_and(|zone| {
                zone.get_loc(x, z, TypeId::from_int(15000 + 2 * (post as i32 - 1)))
                    .is_some()
            })
        })
        .collect()
}

#[cfg(rev = "647")]
const POSTS: [(u16, u16); 5] = [(47, 54), (49, 57), (52, 58), (55, 57), (57, 54)];

/// Varp 727's varbits: the post with rings (1-5), the score and complete.
#[cfg(rev = "647")]
fn pinball(engine: &Engine, pid: Pid) -> (usize, i32, i32) {
    let v = varp(engine, pid, "macro_pinball_var");
    (((v >> 1) & 15) as usize, (v >> 9) & 1023, (v >> 19) & 1)
}

/// Every text the client was sent over `n` ticks.
#[cfg(rev = "647")]
fn texts(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..n {
        engine.tick();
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
    let (x, z) = at(x, z);
    client.op_loc(1, x, z, TypeId::from_int(id));
    texts(engine, client, 12)
}

#[cfg(rev = "647")]
#[test]
fn pinball_takes_ten_tags_of_the_glowing_post_then_lets_the_player_out_with_a_gift() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "wizard");
        cheat(&mut client, PINBALL);
        let arrival = talk::converse(engine, &mut client, &[], 20);
        mark(engine, client.pid);
        assert_eq!(ringed(engine).len(), 1, "one post with rings");
        assert_eq!(
            ringed(engine),
            [pinball(engine, client.pid).0],
            "the post the varp names"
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
        let (x, z) = at(51, 44);
        client.op_loc(1, x, z, TypeId::from_int(15010));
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

/// Starting the game again leaves exactly one post with rings: the first game's copy is the
/// player's own and gone, and the square's own posts are never touched.
#[cfg(rev = "647")]
#[test]
fn pinball_started_again_leaves_exactly_one_post_with_rings() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "restarter");
        cheat(&mut client, PINBALL);
        talk::converse(engine, &mut client, &[], 20);
        mark(engine, client.pid);
        assert_eq!(ringed(engine).len(), 1);
        for _ in 0..3 {
            let (current, _, _) = pinball(engine, client.pid);
            tag(engine, &mut client, current);
        }
        cheat(&mut client, PINBALL);
        talk::converse(engine, &mut client, &[], 20);
        let base = mark(engine, client.pid);
        assert_eq!(ringed_in(engine, base).len(), 1, "one post with rings");
        assert_eq!(
            ringed_in(engine, base),
            [pinball(engine, client.pid).0],
            "the post the varp names"
        );
        assert!(
            ringed_in(engine, (30 * 64, 78 * 64)).is_empty(),
            "the square's own posts are plain"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Two players in the arena each see only their own post with rings.
#[cfg(rev = "647")]
#[test]
fn two_pinball_players_each_see_only_their_own_ring() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut one = developer(engine, "pinone");
        let mut two = second_pinball_player(engine, "pintwo");
        one.packets();
        cheat(&mut one, PINBALL);
        talk::converse(engine, &mut one, &[], 20);
        let base_one = mark(engine, one.pid);
        cheat(&mut two, PINBALL);
        talk::converse(engine, &mut two, &[], 20);
        let base_two = mark(engine, two.pid);
        assert_ne!(base_one, base_two, "two copies");
        assert_eq!(
            ringed_in(engine, base_one),
            [pinball(engine, one.pid).0],
            "one's ring"
        );
        assert_eq!(
            ringed_in(engine, base_two),
            [pinball(engine, two.pid).0],
            "two's ring"
        );
        // One tags on: two's post stays.
        let before = ringed_in(engine, base_two);
        ARENA.with(|a| a.set(base_one));
        let (current, _, _) = pinball(engine, one.pid);
        tag(engine, &mut one, current);
        assert_eq!(pinball(engine, one.pid).1, 1);
        assert_eq!(ringed_in(engine, base_one).len(), 1);
        assert_eq!(ringed_in(engine, base_two), before, "two's ring unmoved");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The side tabs the arena leaves, and some of those it shuts.
#[cfg(rev = "647")]
fn assert_arena_tabs(engine: &Engine, pid: Pid, shut: bool) {
    let player = engine.harness_player(pid).unwrap();
    for name in [
        "combat_side",
        "task_side",
        "stats",
        "questlist_v4",
        "inventory",
        "wornitems",
        "prayer",
        "magic",
        "options",
        "emotes",
        "notes",
    ] {
        let open = player.is_interface_open(rs_test::names::iface(name));
        assert_eq!(open, !shut, "{name} open");
    }
    for name in ["friends2", "friendschat", "clan_chat", "music_v3"] {
        let open = player.is_interface_open(rs_test::names::iface(name));
        assert!(open, "{name} open");
    }
}

/// Runs `n` ticks and gives every MINIMAP_TOGGLE they sent.
#[cfg(rev = "647")]
fn minimap_over(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..n {
        engine.tick();
        out.extend(rs_test::server::minimap_states(&client.packets()));
    }
    out
}

/// Recording jbvD7_HZBbQ (18 May 2011): from 0:30 to its end the minimap is
/// black, the top row of tabs is bare and the Friends List shows; so too after
/// the log in at 2:58.
#[cfg(rev = "647")]
#[test]
fn pinball_blacks_out_the_minimap_and_shuts_the_side_tabs() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "wizard");
        assert_arena_tabs(engine, client.pid, false);
        cheat(&mut client, PINBALL);
        let arrival = talk::converse(engine, &mut client, &[], 20);
        assert_eq!(rs_test::server::minimap_states(&arrival.packets), [2]);
        mark(engine, client.pid);
        assert_arena_tabs(engine, client.pid, true);
        // A log in opens every tab, then the arena shuts them again.
        let mut client = relog(engine, client.pid, "wizard");
        assert_eq!(minimap_over(engine, &mut client, 5), [2]);
        mark(engine, client.pid);
        assert_arena_tabs(engine, client.pid, true);
        // Turned back by the trolls: still in the arena.
        let (x, z) = at(51, 44);
        client.op_loc(1, x, z, TypeId::from_int(15010));
        assert!(minimap_over(engine, &mut client, 25).is_empty());
        assert_arena_tabs(engine, client.pid, true);
        // Out, after ten points: all back.
        for _ in 0..10 {
            let (current, _, _) = pinball(engine, client.pid);
            tag(engine, &mut client, current);
        }
        let (x, z) = at(51, 44);
        client.op_loc(1, x, z, TypeId::from_int(15010));
        assert_eq!(minimap_over(engine, &mut client, 25), [0]);
        assert_arena_tabs(engine, client.pid, false);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn pinball_resets_the_score_on_a_post_without_rings_and_keeps_the_player_in() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "tilter");
        cheat(&mut client, PINBALL);
        talk::converse(engine, &mut client, &[], 20);
        mark(engine, client.pid);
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
        let (x, z) = at(51, 44);
        client.op_loc(1, x, z, TypeId::from_int(15010));
        ticks(engine, &mut client, 25);
        assert_eq!(
            coord(engine, client.pid),
            (at(START.0, START.1).0, 0, at(START.0, START.1).1),
            "back on the start tile"
        );
        assert_eq!(pinball(engine, client.pid).1, 0);
        assert_eq!(ringed(engine).len(), 1, "one post with rings");
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn pinball_keeps_the_game_over_a_log_out() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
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
        mark(engine, client.pid);
        for _ in 0..2 {
            let (current, _, _) = pinball(engine, client.pid);
            tag(engine, &mut client, current);
        }
        assert_eq!(pinball(engine, client.pid).1, 2);
        let current_post = pinball(engine, client.pid).0;
        assert_eq!(ringed(engine), [current_post]);
        // Logged out and in again: the score, and the game, go on.
        let mut client = relog(engine, client.pid, "tilter");
        let said = texts(engine, &mut client, 5);
        mark(engine, client.pid);
        assert_eq!(pinball(engine, client.pid).1, 2, "{said:?}");
        assert_eq!(ringed(engine), [current_post], "the post with rings kept");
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
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "wanderer");
        cheat(&mut client, PINBALL);
        talk::converse(engine, &mut client, &[], 20);
        mark(engine, client.pid);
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

/// 2011's Prison Pete (macro_event_prison_pete.rs2): `~macro_event 14`.
#[cfg(rev = "647")]
const PRISON: &str = "~macro_event 14";

/// The prison, map square 32_69's south-west corner.
#[cfg(rev = "647")]
const CELL: (u16, u16) = (32 * 64, 69 * 64);

/// The balloon animals by shape (1-4): npcs 11232-11235.
#[cfg(rev = "647")]
const BALLOONS: [&str; 4] = [
    "balloon_animal",
    "balloon_animal_11233",
    "balloon_animal_11234",
    "balloon_animal_11235",
];

/// The shape (1-4) the lever showed, from %macro_event (600 + shape + 5 if
/// the key held is right), and varbit macro_transmitted (right keys).
#[cfg(rev = "647")]
fn prison(engine: &Engine, pid: Pid) -> (usize, bool, i32) {
    let v = varp(engine, pid, "macro_event") - 600;
    assert!((0..10).contains(&v), "in the cell: macro_event {}", v + 600);
    let right = (varp(engine, pid, "swansong_temp") >> 5) & 7;
    ((v % 5) as usize, v >= 5, right)
}

/// A balloon animal of `shape`, or of any other if `!matching`; one popped
/// stays in the npc list, inactive, until it respawns.
#[cfg(rev = "647")]
fn balloon(engine: &Engine, shape: usize, matching: bool) -> Nid {
    let ids: Vec<_> = BALLOONS
        .iter()
        .map(|n| engine.cache.npcs.get_by_debugname(n).unwrap().id)
        .collect();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let id = n.npc.uid.id();
            n.npc.active && ids.contains(&id) && (id == ids[shape - 1]) == matching
        })
        .map(|n| n.npc.uid.nid())
        .expect("a balloon animal")
}

/// Pulls the lever and returns the shape it shows, checking the picture.
#[cfg(rev = "647")]
fn pull_lever(engine: &mut Engine, client: &mut HarnessClient) -> usize {
    client.op_loc(1, CELL.0 + 35, CELL.1 + 44, TypeId::from_int(10817));
    let mut packets = Vec::new();
    for _ in 0..15 {
        engine.tick();
        packets.extend(client.packets());
    }
    let (shape, _, _) = prison(engine, client.pid);
    assert!((1..=4).contains(&shape), "the lever picked a shape");
    let models = rs_test::server::models(&packets);
    assert!(
        models.iter().any(|&(_, m)| m == 10748 + shape as i32),
        "the lever shows model {}: {models:?}",
        10748 + shape
    );
    shape
}

#[cfg(rev = "647")]
fn pete_nid(engine: &Engine) -> Nid {
    let id = engine
        .cache
        .npcs
        .get_by_debugname("prison_pete")
        .unwrap()
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| n.npc.uid.nid())
        .expect("Prison Pete")
}

/// Pops a balloon and gives its key to Pete; what he said.
#[cfg(rev = "647")]
fn pop_and_return(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> talk::Conversation {
    client.op_npc(1, nid);
    let popped = talk::converse(engine, client, &[], 50);
    assert!(
        popped.said("Great, now you've got a key!"),
        "{:?}",
        popped.texts
    );
    let key = obj(engine, "prisonpete_key");
    let slot = inv(engine, client.pid, "inv")
        .iter()
        .position(|s| s.is_some_and(|(o, _)| o == key))
        .expect("a prison key");
    // The key's Return (iop1) walks the player to Pete.
    button1(client, BACKPACK, slot as i32, key.raw() as i32);
    talk::converse(engine, client, &[], 60)
}

#[cfg(rev = "647")]
#[test]
fn prison_pete_lets_a_player_out_after_three_right_keys_with_a_gift() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "inmate");
        cheat(&mut client, PRISON);
        let arrival = ticks(engine, &mut client, 10);
        assert_eq!(mapsquare(engine, client.pid), (32, 69), "{arrival:?}");
        assert!(
            arrival.iter().any(|m| m == "Welcome to ScapeRune."),
            "{arrival:?}"
        );
        // Its song (cache 786's hint: "during the Prison Pete random event."),
        // from the prison square's music.
        assert!(
            arrival
                .iter()
                .any(|m| m == "<col=ff0000>You have unlocked a new music track: In the Clink."),
            "{arrival:?}"
        );
        let pete = pete_nid(engine);
        talk::talk_to(&mut client, pete);
        let told = talk::converse(engine, &mut client, &["What is this place?"], 40);
        for line in [
            "This is ScapeRune's prison.",
            "I can't be held captive by a cat!",
            "if you pull the big lever",
            "they'll let you out in 3 minutes",
        ] {
            assert!(told.said(line), "{line}: {:?}", told.texts);
        }
        for keys in 1..=3 {
            let shape = pull_lever(engine, &mut client);
            let nid = balloon(engine, shape, true);
            let tried = pop_and_return(engine, &mut client, nid);
            assert!(
                tried.said("I'll see if it's the right one..."),
                "{:?}",
                tried.texts
            );
            assert_eq!(prison(engine, client.pid).2, keys);
            if keys < 3 {
                assert!(
                    tried.said("Hooray, you got the right one!"),
                    "{:?}",
                    tried.texts
                );
            }
        }
        client.op_loc(1, CELL.0 + 38, CELL.1 + 43, TypeId::from_int(11177 + 1));
        let home = ticks(engine, &mut client, 25);
        let (x, _, z) = coord(engine, client.pid);
        assert!(
            x.abs_diff(HOME.0) <= 2 && z.abs_diff(HOME.1) <= 2,
            "back where they were: at {x},{z}; {home:?}"
        );
        assert!(
            home.iter().any(|m| m == "Welcome back to RuneScape."),
            "{home:?}"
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
fn prison_pete_starts_again_after_a_wrong_key() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "convict");
        cheat(&mut client, PRISON);
        ticks(engine, &mut client, 10);
        let shape = pull_lever(engine, &mut client);
        let nid = balloon(engine, shape, true);
        pop_and_return(engine, &mut client, nid);
        assert_eq!(prison(engine, client.pid).2, 1);
        let shape = pull_lever(engine, &mut client);
        let nid = balloon(engine, shape, false);
        let tried = pop_and_return(engine, &mut client, nid);
        assert!(
            tried.said("Aww, that was the wrong key!"),
            "{:?}",
            tried.texts
        );
        assert_eq!(prison(engine, client.pid).2, 0, "three locks again");
        // The door stays shut.
        client.op_loc(1, CELL.0 + 37, CELL.1 + 43, TypeId::from_int(11177));
        ticks(engine, &mut client, 10);
        assert_eq!(mapsquare(engine, client.pid), (32, 69));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn a_log_out_in_prison_pete_s_cell_keeps_the_player_in_it() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // A relog, or a world restart, in the cell: the saved tile is there,
        // and %macro_event, which is not saved, is 0.
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning_at("lifer", CELL.0 + 35, CELL.1 + 48)
            .expect("login");
        let said = ticks(engine, &mut client, 10);
        assert_eq!(mapsquare(engine, client.pid), (32, 69));
        assert_eq!(
            prison(engine, client.pid),
            (0, false, 0),
            "the cell: {said:?}"
        );
        assert!(
            !said.iter().any(|m| m.contains("strangely weakened")),
            "{said:?}"
        );
        // The lever, the balloons and Pete answer again.
        let shape = pull_lever(engine, &mut client);
        let nid = balloon(engine, shape, true);
        let tried = pop_and_return(engine, &mut client, nid);
        assert!(
            tried.said("Hooray, you got the right one!"),
            "{:?}",
            tried.texts
        );
        assert_eq!(prison(engine, client.pid).2, 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn prison_pete_s_prison_weakens_a_player_back_after_more_than_fifteen_minutes_out() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = developer(engine, "absconder");
        cheat(&mut client, PRISON);
        ticks(engine, &mut client, 10);
        let levels = |engine: &Engine, pid: Pid| engine.harness_player(pid).unwrap().stats.levels;
        let before = levels(engine, client.pid);
        // A lever pulled, then back after 14 minutes (not 15: a minute may
        // turn over meanwhile): in the cell again, started again, as strong
        // as before.
        pull_lever(engine, &mut client);
        cheat(&mut client, "~prison_pete_relog 14");
        let said = ticks(engine, &mut client, 5);
        assert!(engine.script_errors.take().is_empty());
        assert!(!said.iter().any(|m| m.contains("weakened")), "{said:?}");
        assert_eq!(levels(engine, client.pid), before);
        assert_eq!(prison(engine, client.pid), (0, false, 0), "started again");
        assert_eq!(varp(engine, client.pid, "prison_pete_logout"), 0);
        // Back after 17, more than 15: every stat but Hitpoints at zero.
        cheat(&mut client, "~prison_pete_relog 17");
        let said = ticks(engine, &mut client, 5);
        assert!(
            said.iter()
                .any(|m| m == "Your time in prison leaves you strangely weakened."),
            "{said:?}"
        );
        let after = levels(engine, client.pid);
        for (stat, &level) in after.iter().enumerate().take(25) {
            if stat == 3 {
                assert_eq!(level, before[3], "Hitpoints kept");
            } else {
                assert_eq!(level, 0, "stat {stat}");
            }
        }
        assert_eq!(mapsquare(engine, client.pid), (32, 69));
        assert_eq!(prison(engine, client.pid), (0, false, 0));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
use rs_inv::{Inventory, StackMode};

/// Of [`ARENAS`], those whose tile holds the player: the Quiz Master's
/// contestant's spot is a pen of inviswalls (cache 786's map) with no step out.
#[cfg(rev = "647")]
const HELD: [&str; 1] = ["the Quiz Master"];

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

/// Advances `n` ticks; what was said and the packets.
#[cfg(rev = "647")]
fn run(
    engine: &mut Engine,
    client: &mut HarnessClient,
    n: usize,
) -> (Vec<String>, Vec<(u16, Vec<u8>)>) {
    let mut said = Vec::new();
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.tick();
        let p = client.packets();
        said.extend(HarnessClient::game_messages(&p).into_iter().map(|(_, t)| t));
        packets.extend(p);
    }
    (said, packets)
}

/// Leo's npc index.
#[cfg(rev = "647")]
fn leo(engine: &Engine) -> Nid {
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
fn coffin_slot(engine: &Engine, pid: Pid, obj: u16) -> u16 {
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
fn molly(engine: &Engine) -> (Nid, u32) {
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
                // A walk another suspect is blocking would go on later.
                active.npc.pathing.clear_waypoints();
            }
        }
    };
    // Twice: one who was mid-step has her place set again.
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

        // Grab on a suspect herself, over the railing: the one furthest from it, as the twin may
        // have wandered into its corner, out of sight.
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| (3852..=3871).contains(&n.npc.base_type.raw()))
            .min_by_key(|n| n.npc.pathing.coord.z())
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

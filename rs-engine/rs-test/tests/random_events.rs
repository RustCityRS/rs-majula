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

/// A frog token that the 2009 update turned into a gift (6183) still opens
/// and is used up when a reward is chosen; a new gift is 14664 (2011 wiki,
/// Random event gift: "The converted gifts can be withdrawn and restored at
/// will").
#[cfg(rev = "647")]
#[test]
fn a_converted_frog_token_opens_as_a_gift_too() {
    runner::on_loaded_engine(|engine| {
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
        engine.cycle();
    }
    client.packets();
    forget_calls();
    client
}

/// Puts `name` in choice `slot` of the open gift, as its fill might have.
#[cfg(rev = "647")]
fn offer(engine: &mut Engine, pid: u16, slot: u16, name: &str) {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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


#[cfg(rev = "647")]
use rs_test::talk;

/// 2011's Drill Demon (macro_event_drill_demon.rs2): `~macro_event 10`.
#[cfg(rev = "647")]
const DRILL_DEMON: &str = "~macro_event 10";

/// The exercise on post `post` (1-4): cache 786's varbits
/// macro_drilldemon_post_1-4, bits 0-2, 3-5, 6-8, 9-11 of varp macro_transmit.
#[cfg(rev = "647")]
fn drill_sign(engine: &Engine, pid: u16, post: i32) -> i32 {
    (varp(engine, pid, "macro_transmit") >> (3 * (post - 1))) & 7
}

/// (exercises done, the exercise ordered), from %macro_event
/// (`2000 + done * 4 + ordered - 1`).
#[cfg(rev = "647")]
fn drill_state(engine: &Engine, pid: u16) -> (i32, i32) {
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

/// Her cafe's exit portal (cache 786 loc 11373, map square 29_80 at 61,6).
#[cfg(rev = "647")]
const CAFE_PORTAL: (i32, u16, u16) = (11373, 29 * 64 + 61, 80 * 64 + 6);

/// The tray's slot of the food she offered, from %macro_event
/// (`1000 + order * 7 + food`, the order a Lehmer code over her 7 foods);

/// and one slot with another food.
#[cfg(rev = "647")]
fn sandwich_slots(engine: &Engine, pid: u16) -> (u16, u16) {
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
fn holds_a_gift(engine: &Engine, pid: u16) -> bool {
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
    assert_eq!(
        mapsquare(engine, client.pid),
        (29, 80),
        "in her cafe; {conversation:?}"
    );
    conversation
}

#[cfg(rev = "647")]
#[test]
fn the_sandwich_lady_takes_a_player_to_her_cafe_and_the_food_she_offered_brings_a_gift() {
    runner::on_loaded_engine(|engine| {
        let mut client = developer(engine, "peckish");
        let arrival = to_the_cafe(engine, &mut client);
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
        client.op_loc(1, x, z, TypeId::from_int(loc));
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
    runner::on_loaded_engine(|engine| {
        let mut client = developer(engine, "picky");
        to_the_cafe(engine, &mut client);
        let (_, wrong) = sandwich_slots(engine, client.pid);
        button1(&mut client, tray_button(wrong), -1, -1);
        ticks(engine, &mut client, 8);
        let square = mapsquare(engine, client.pid);
        assert_ne!(square, (29, 80), "out of the cafe");
        assert!(!holds_a_gift(engine, client.pid), "no gift");
        assert_eq!(varp(engine, client.pid, "macro_event"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn the_drill_demon_orders_five_exercises_and_then_gives_a_gift() {
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
fn pheasant(engine: &Engine, tails: usize, matching: bool) -> u16 {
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
fn freaky_forester_tails(engine: &Engine, pid: u16) -> usize {
    let v = varp(engine, pid, "macro_event");
    assert!((201..=204).contains(&v), "hunting: macro_event {v}");
    (v - 200) as usize
}

/// Attacks pheasant `nid` and takes its meat from where it died; what the
/// forester said meanwhile.
#[cfg(rev = "647")]
fn kill_and_take(engine: &mut Engine, client: &mut HarnessClient, nid: u16) -> talk::Conversation {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
fn nid_of(engine: &Engine, name: &str) -> u16 {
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
fn slot_of(engine: &Engine, pid: u16, obj: TypeId) -> u16 {
    inv(engine, pid, "inv")
        .iter()
        .position(|s| s.is_some_and(|(o, _)| o == obj))
        .unwrap_or_else(|| panic!("no {obj:?} in the backpack")) as u16
}

#[cfg(rev = "647")]
fn holds(engine: &Engine, pid: u16, name: &str) -> bool {
    let o = obj(engine, name);
    inv(engine, pid, "inv")
        .iter()
        .flatten()
        .any(|&(i, _)| i == o)
}

/// The statue (1-4) whose spots hold Bob's fish, and the fish he still wants.
#[cfg(rev = "647")]
fn evil_bob_state(engine: &Engine, pid: u16) -> (usize, i32) {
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

/// Cycles until the player holds one of `names` (at most `max` ticks); the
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
    runner::on_loaded_engine(|engine| {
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
        // The statue's view (clientscripts 2114-2115): the camera ends looking
        // at that statue once ame_evilbob_start (679) is set.
        let (sx, sz) = [(29, 31), (42, 41), (30, 50), (18, 40)][statue - 1];
        let packed = i32::from(ISLAND.0 + sx) << 14 | i32::from(ISLAND.1 + sz);
        let varcs = rs_test::server::varcs(&told.packets);
        assert!(varcs.contains(&(678, packed)), "lookat2: {varcs:?}");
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
    runner::on_loaded_engine(|engine| {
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
fn prison(engine: &Engine, pid: u16) -> (usize, bool, i32) {
    let v = varp(engine, pid, "macro_event") - 600;
    assert!((0..10).contains(&v), "in the cell: macro_event {}", v + 600);
    let right = (varp(engine, pid, "swansong_temp") >> 5) & 7;
    ((v % 5) as usize, v >= 5, right)
}

/// A balloon animal of `shape`, or of any other if `!matching`; one popped
/// stays in the npc list, inactive, until it respawns.
#[cfg(rev = "647")]
fn balloon(engine: &Engine, shape: usize, matching: bool) -> u16 {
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
        engine.cycle();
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
fn pete_nid(engine: &Engine) -> u16 {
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
fn pop_and_return(engine: &mut Engine, client: &mut HarnessClient, nid: u16) -> talk::Conversation {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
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
    runner::on_loaded_engine(|engine| {
        let mut client = developer(engine, "absconder");
        cheat(&mut client, PRISON);
        ticks(engine, &mut client, 10);
        let levels = |engine: &Engine, pid: u16| engine.harness_player(pid).unwrap().stats.levels;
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
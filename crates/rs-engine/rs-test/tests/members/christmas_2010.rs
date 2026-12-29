//! The 2010 Christmas event, O' Little Town of Daemonheim (20 December 2010 to 4 January 2011).
//!
//! Sources: runescape.wiki, 2010 Christmas event (rev 4264177, 10 May 2011) and Heimland Games
//! (rev 3789249, 23 January 2011); the December 2010 recordings kNWXMLSPGRY, o4yadAB8e34,
//! 4D-YpghblE8, TkqhvoTBRQY and Y9shPWZbF2M; cache 786's locs, npcs and varbits.
//!
//! `%xmas10_main`: 0 not started, 1 to 5 the furthest room of the dungeon, 40 Salty caught, 45 finished.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::{BACKPACK, com, iface};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

// This suite runs in both test binaries: `crate::MEMBERS` says whether its worlds are
// members' worlds. tests/free/main.rs runs it on a free-to-play world, as World 1 runs
// (`--members false`).

const NO_SLOT: u16 = 0xFFFF;
const MAIN: u16 = 8671;
const EMOTE: u16 = 8688;
const THORVAR: (u16, u16) = (3445, 3699);
const DAEMONHEIM: (u16, u16) = (3445, 3694);
const LAND_OF_SNOW: (u16, u16) = (2704, 5727);
const ROOM1: (u16, u16) = (2847, 5770);
const ROOM2: (u16, u16) = (2847, 5793);
const ROOM3: (u16, u16) = (2783, 5771);
const ROOM4: (u16, u16) = (2910, 5769);
const ROOM5: (u16, u16) = (2910, 5795);

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn bit(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    let bit = engine.cache.varpbits.get_by_id(TypeId::new(id)).unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let value = player.vars.get(bit.basevar).as_int() as u32;
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    ((value >> bit.start_bit) & ((1u64 << width) - 1) as u32) as i32
}

fn set_bit(engine: &mut Engine, client: &HarnessClient, id: u16, to: u32) {
    let bit = engine.cache.varpbits.get_by_id(TypeId::new(id)).unwrap();
    let (base, start) = (bit.basevar, bit.start_bit);
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    let mask = (((1u64 << width) - 1) as u32) << start;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let value = player.vars.get(base).as_int() as u32;
    let value = (value & !mask) | (to << start);
    player.vars.set(base, VarValue::Int(value as i32));
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let coord = engine.harness_player(client.pid).unwrap().pathing.coord;
    (coord.x(), coord.z())
}

/// Logs in at `tile`, the event at `main`.
fn login(engine: &mut Engine, name: &str, tile: (u16, u16), main: u32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    set_bit(engine, &client, MAIN, main);
    engine.harness_telejump(client.pid, tile.0, 0, tile.1);
    ticks(engine, &mut client, 3);
    client
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) -> TypeId {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, o, count);
    o
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(o)
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<(u16, Vec<u8>)> {
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.tick();
        packets.extend(client.packets());
    }
    packets
}

fn said(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// Whether one of `lines` holds `needle`.
#[track_caller]
fn assert_said(lines: &[String], needle: &str) {
    assert!(
        lines.iter().any(|t| t.contains(needle)),
        "{needle}: {lines:?}"
    );
}

/// Whether `packets` animate a player with `seq`, which goes out once for each of four speeds.
fn animated(packets: &[(u16, Vec<u8>)], seq: u16) -> bool {
    let anim = seq.to_be_bytes().repeat(4);
    packets
        .iter()
        .any(|(_, body)| body.windows(anim.len()).any(|w| w == anim))
}

/// The glow of an icicle in `packets`, by its seq.
fn glows(packets: &[(u16, Vec<u8>)]) -> Vec<u16> {
    (15092..=15097u16)
        .filter(|seq| {
            packets
                .iter()
                .any(|(_, body)| body.windows(2).any(|w| w == seq.to_le_bytes()))
        })
        .collect()
}

/// Clicks `op` of the loc `name` at `tile`, and what follows for `n` ticks.
fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    tile: (u16, u16),
    n: usize,
) -> Vec<(u16, Vec<u8>)> {
    let loc = ty(engine, "loc", name);
    client.op_loc(1, tile.0, tile.1, loc);
    ticks(engine, client, n)
}

fn npc_at(engine: &Engine, name: &str) -> Option<(Nid, (u16, u16))> {
    let id = ty(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let coord = n.npc.pathing.coord;
            (n.npc.uid.nid(), (coord.x(), coord.z()))
        })
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, _) = npc_at(engine, name).unwrap_or_else(|| panic!("no npc {name}"));
    talk_to(client, nid);
    let c = converse(engine, client, choices, 300);
    assert_eq!(c.unanswered, None);
    c
}

fn open(engine: &Engine, client: &HarnessClient, name: &str) -> bool {
    let player = engine.harness_player(client.pid).unwrap();
    player.is_interface_open(iface(name))
}

fn errors() -> u64 {
    counters::get(&COUNTERS.script_errors)
}

/// Thorvar: told what happened, the start window, the bag and the bucket, then the dungeon.
#[test]
fn thorvar_starts_it() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasa", (THORVAR.0, THORVAR.1 - 2), 0);
        let (nid, stands) = npc_at(engine, "xmas10_thorvar").unwrap();
        assert_eq!(stands, THORVAR);
        talk_to(&mut client, nid);
        let c = converse(
            engine,
            &mut client,
            &[
                "You look familiar",
                "You're Santa",
                "You don't look",
                "What's happened?",
                "But you're wearing",
                "What kind",
                "Why don't you just",
            ],
            300,
        );
        assert_eq!(c.unanswered, None);
        assert!(
            c.said("No, I'm a Fremennik! Can't you see my hat?"),
            "{:?}",
            c.texts
        );
        assert!(open(engine, &client, "quest_intro"));
        assert_eq!(bit(engine, &client, MAIN), 0);

        client.if_button(1, com("quest_intro:startyes_layer"), NO_SLOT, TypeId::NULL);
        let c = converse(engine, &mut client, &["Yes."], 300);
        assert_eq!(c.unanswered, None);
        assert!(c.said("When you need it...you'll know."), "{:?}", c.texts);
        ticks(engine, &mut client, 8);
        assert_eq!(bit(engine, &client, MAIN), 1);
        assert_eq!(total(engine, &client, "xmas10_bag"), 1);
        assert_eq!(total(engine, &client, "xmas10_bucket"), 1);
        assert_eq!(at(engine, &client), ROOM1);
        assert_eq!(errors(), before);
    });
}

/// "No" in the start window leaves it unstarted.
#[test]
fn thorvar_refused() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "xmasb", (THORVAR.0, THORVAR.1 - 2), 0);
        talk(
            engine,
            &mut client,
            "xmas10_thorvar",
            &[
                "Did I hear",
                "So, you",
                "What has this",
                "Is there anything",
            ],
        );
        assert!(open(engine, &client, "quest_intro"));
        client.if_button(1, com("quest_intro:startno_layer"), NO_SLOT, TypeId::NULL);
        ticks(engine, &mut client, 3);
        assert!(!open(engine, &client, "quest_intro"));
        assert_eq!(bit(engine, &client, MAIN), 0);
        assert_eq!(total(engine, &client, "xmas10_bag"), 0);
    });
}

/// Salty brought back: the souvenir, the hat, the emote, the games and the scroll, once.
#[test]
fn thorvar_rewards() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasc", (THORVAR.0, THORVAR.1 - 2), 40);
        give(engine, &client, 0, "xmas10_bag_trinket", 1);
        give(engine, &client, 1, "xmas10_bucket_crab", 1);
        let c = talk(
            engine,
            &mut client,
            "xmas10_thorvar",
            &[
                "Usually items",
                "Why do you sound",
                "I also have",
                "Yes, please!",
            ],
        );
        for line in [
            "Ho ho ho no! These are perfectly safe.",
            "Hmmm, a bit like you.",
            "You unlock the Snowman Dance emote.",
            "You unlock the Freeze emote.",
            "You unlock the Dramatic Point emote.",
        ] {
            assert!(c.said(line), "{line}: {:?}", c.texts);
        }
        assert!(c.said("A happy ending again!"), "{:?}", c.texts);
        ticks(engine, &mut client, 10);
        assert_eq!(bit(engine, &client, MAIN), 45);
        assert_eq!(bit(engine, &client, EMOTE), 1);
        for (name, n) in [
            ("xmas10_bag_trinket", 0),
            ("xmas10_bucket_crab", 0),
            ("xmas10_snowman_cannon", 1),
            ("xmas10_salty_claws_hat", 1),
        ] {
            assert_eq!(total(engine, &client, name), n, "{name}");
        }
        assert_eq!(at(engine, &client), LAND_OF_SNOW);
        assert!(open(engine, &client, "questscroll_ver3"));

        engine.harness_close_modal(client.pid);
        engine.harness_telejump(client.pid, THORVAR.0, 0, THORVAR.1 - 2);
        ticks(engine, &mut client, 4);
        talk(engine, &mut client, "xmas10_thorvar", &["No, thank you."]);
        assert!(!open(engine, &client, "questscroll_ver3"));
        assert_eq!(total(engine, &client, "xmas10_salty_claws_hat"), 1);
        assert_eq!(errors(), before);
    });
}

/// The four cupboards: to Daemonheim until the dungeon is done, then to the games, whose
/// cupboard leads back to the one used.
#[test]
fn cupboards() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        for (tile, exit) in [
            ((3219, 3214), (3221, 3214)),
            ((2963, 3387), (2965, 3387)),
            ((3075, 3252), (3077, 3252)),
            ((3207, 3434), (3209, 3434)),
        ] {
            let mut client = login(engine, "xmasd", exit, 0);
            click(engine, &mut client, "xmas10_portal", tile, 12);
            assert_eq!(at(engine, &client), DAEMONHEIM, "{tile:?}");

            let mut client = login(engine, "xmasd", exit, 45);
            click(engine, &mut client, "xmas10_portal", tile, 12);
            assert_eq!(at(engine, &client), LAND_OF_SNOW, "{tile:?}");
            click(engine, &mut client, "xmas10_portal", (2702, 5727), 12);
            assert_eq!(at(engine, &client), exit, "{tile:?}");
        }
        assert_eq!(errors(), before);
    });
}

/// The holiday event icon beside each cupboard: the minimap's mark.
#[test]
fn icons() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        engine.tick();
        let icon = ty(engine, "loc", "holiday_event_icon");
        for (x, z, angle) in [
            (3220, 3215, 3),
            (2964, 3387, 3),
            (3076, 3252, 0),
            (3208, 3434, 3),
        ] {
            let zone = engine.zones.zone(x, 0, z).unwrap();
            let idx = zone.get_loc(x, z, icon);
            let loc = &zone.locs[idx.unwrap_or_else(|| panic!("no icon at {x},{z}"))];
            assert_eq!(loc.angle() as u8, angle, "{x},{z}");
        }
    });
}

/// Beside each cupboard stand a Fremennik man and a Fremennik woman.
#[test]
fn fremenniks() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        // Varrock's two come from Lumbridge's script, on the first tick.
        engine.tick();
        engine.tick();
        for name in ["xmas10_fremennik_man", "xmas10_fremennik_woman"] {
            let id = ty(engine, "npc", name);
            let n = engine.npc_list.npcs.iter().flatten();
            assert_eq!(n.filter(|n| n.npc.uid.id() == id).count(), 4, "{name}");
        }
    });
}

/// The six icicles of room 1, 1 to 6.
const ICICLES: [(u16, u16); 6] = [
    (2816 + 27, 5760 + 21),
    (2816 + 28, 5760 + 24),
    (2816 + 31, 5760 + 18),
    (2816 + 34, 5760 + 22),
    (2816 + 34, 5760 + 25),
    (2816 + 36, 5760 + 21),
];

/// The glow of each icicle: yellow, green, red, purple, blue and orange.
const GLOWS: [u16; 6] = [15093, 15097, 15092, 15094, 15096, 15095];

/// What the view and the icicles do for `n` ticks: (tick, "move z height", "look z height",
/// "reset", "all" or the icicle that glows).
fn show(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<(usize, String)> {
    let mut seen = Vec::new();
    for tick in 0..n {
        let p = ticks(engine, client, 1);
        let area = &engine.harness_player(client.pid).unwrap().build_area;
        let z = i32::from(area.origin.zone_origin_z()) - 5760;
        for (_, at, height, _, _) in server::cam_movetos(&p) {
            seen.push((tick, format!("move {} {height}", i32::from(at) + z)));
        }
        for (_, at, height, _, _) in server::cam_lookats(&p) {
            seen.push((tick, format!("look {} {height}", i32::from(at) + z)));
        }
        if p.iter().any(|(op, _)| *op == ServerProt::CamReset as u16) {
            seen.push((tick, "reset".into()));
        }
        match glows(&p)[..] {
            [] => {}
            [one] => seen.push((
                tick,
                format!("{}", GLOWS.iter().position(|g| *g == one).unwrap() + 1),
            )),
            ref all => {
                assert_eq!(all.len(), 6);
                seen.push((tick, "all".into()));
            }
        }
    }
    seen
}

/// The sequence shown, its ticks counted from the first of `seen`: the whole room in view, all
/// six icicles, then one at a time, then the player again.
#[track_caller]
fn assert_shown(seen: &[(usize, String)], order: &[i32], all: usize) {
    let mut want: Vec<(usize, String)> = vec![(all, "all".into())];
    for (i, icicle) in order.iter().enumerate() {
        want.push((all + 7 + 4 * i, icicle.to_string()));
    }
    want.push((all + 7 + 4 * order.len(), "reset".into()));
    let got: Vec<_> = seen
        .iter()
        .filter(|(_, what)| !what.contains(' '))
        .map(|(t, what)| (t - seen[0].0, what.clone()))
        .collect();
    assert_eq!(got, want, "{seen:?}");
    let views: Vec<_> = seen.iter().map(|(_, what)| what.as_str()).collect();
    for view in ["move 11 1000", "look 22 100"] {
        assert!(views.contains(&view), "{view}: {seen:?}");
    }
}

/// Room 1: the sequence shows itself on the way in; four, five, then six icicles in that order;
/// a wrong one starts it again; each melts an icicle off the door, in view; the door wants the
/// three rounds and the snowman's accessories.
#[test]
fn room1() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmase", ROOM1, 1);
        let door = (2816 + 31, 5760 + 30);
        let switch = (2816 + 31, 5760 + 22);
        let order = |engine: &Engine, client: &HarnessClient, n: usize| -> Vec<i32> {
            (0..n as u16)
                .map(|i| bit(engine, client, 8681 + i))
                .collect()
        };
        client.move_gameclick(2816 + 31, 5760 + 17);
        let seen = show(engine, &mut client, 45);
        assert_shown(&seen, &order(engine, &client, 4), 5);

        let p = click(
            engine,
            &mut client,
            "xmas10_icicle_room_door_multi",
            door,
            25,
        );
        assert_said(&said(&p), "The door is blocked.");
        let p = click(engine, &mut client, "xmas10_icicle_switch", switch, 50);
        assert_said(&said(&p), "The sequence is reset.");
        for round in 0..3usize {
            assert_eq!(bit(engine, &client, 8680), 1, "round {round}");
            let order = order(engine, &client, 4 + round);
            assert!(order.iter().all(|i| (1..=6).contains(i)), "{order:?}");
            if round == 0 {
                let wrong = (1..=6).find(|i| *i != order[0]).unwrap();
                let wrong = ICICLES[wrong as usize - 1];
                let p = click(engine, &mut client, "xmas10_icicle", wrong, 15);
                assert_said(
                    &said(&p),
                    "The icicle cracks. You must restart the sequence.",
                );
                assert!(glows(&p).is_empty());
                let shake = 15091u16.to_le_bytes();
                assert!(
                    p.iter()
                        .any(|(_, body)| body.windows(2).any(|w| w == shake)),
                    "the icicle shakes"
                );
            }
            for icicle in &order[..3 + round] {
                let tile = ICICLES[*icicle as usize - 1];
                let p = click(engine, &mut client, "xmas10_icicle", tile, 15);
                assert_eq!(glows(&p), [GLOWS[*icicle as usize - 1]], "icicle {icicle}");
                assert!(animated(&p, 547), "human_opendoor");
            }
            let last = order[3 + round];
            let tile = ICICLES[last as usize - 1];
            let loc = ty(engine, "loc", "xmas10_icicle");
            client.op_loc(1, tile.0, tile.1, loc);
            let seen = show(engine, &mut client, 70);
            assert_eq!(bit(engine, &client, 8689), round as i32 + 1);
            // The tap's own glow, then the door.
            assert_eq!(seen[0].1, last.to_string(), "{seen:?}");
            let seen = &seen[1..];
            assert_eq!(seen[0].1, "move 22 650", "{seen:?}");
            assert_eq!(seen[1].1, "look 30 120", "{seen:?}");
            if round < 2 {
                let order: Vec<i32> = (0..5 + round as u16)
                    .map(|i| bit(engine, &client, 8681 + i))
                    .collect();
                assert_shown(seen, &order, 15);
            } else {
                let rest: Vec<_> = seen[2..]
                    .iter()
                    .map(|(t, what)| (t - seen[0].0, what.as_str()))
                    .collect();
                assert_eq!(rest, [(8, "reset"), (9, "all")]);
            }
        }
        let p = click(
            engine,
            &mut client,
            "xmas10_icicle_room_door_multi",
            door,
            45,
        );
        assert_said(&said(&p), "You feel like you're forgetting something.");
        let accs = ty(engine, "loc", "xmas10_snowman_accs_loc");
        client.op_loc(1, 2816 + 29, 5760 + 16, accs);
        converse(engine, &mut client, &[], 40);
        assert_eq!(bit(engine, &client, 8676), 1);

        // The cutscene plays the first time only.
        let loc = ty(engine, "loc", "xmas10_icicle_room_door_multi");
        client.op_loc(1, door.0, door.1, loc);
        converse(engine, &mut client, &["Go to the next room."], 40);
        ticks(engine, &mut client, 40);
        assert_eq!(at(engine, &client), ROOM2);
        assert!(open(engine, &client, "xmas10_snowangel_fixedscreen"));
        assert!(!open(engine, &client, "multi2"), "the door's menu closes");
        assert_eq!(bit(engine, &client, MAIN), 2);
        // Then she sees whoever stands in her sight.
        engine.harness_telejump(client.pid, 2816 + 30, 0, 5760 + 46);
        let mut caught = false;
        for _ in 0..40 {
            ticks(engine, &mut client, 1);
            caught |= at(engine, &client) == ROOM2;
        }
        assert!(caught, "not caught after the door");
        assert_eq!(errors(), before);
    });
}

/// The switch restarts the sequence before it is shown, and it is shown once.
#[test]
fn room1_switch_before_the_first_sequence() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "xmasq", (2816 + 31, 5760 + 15), 1);
        client.move_gameclick(2816 + 31, 5760 + 16);
        ticks(engine, &mut client, 2);
        let switch = ty(engine, "loc", "xmas10_icicle_switch");
        engine.harness_telejump(client.pid, 2816 + 31, 0, 5760 + 21);
        client.op_loc(1, 2816 + 31, 5760 + 22, switch);
        let seen = show(engine, &mut client, 60);
        let all = seen.iter().filter(|(_, what)| what == "all").count();
        assert_eq!(all, 1, "{seen:?}");
    });
}

/// Back to Thorvar part-way: the bag and bucket again, then the furthest room; no followers.
#[test]
fn thorvar_again() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        for (main, room) in [(1, ROOM1), (2, ROOM2), (3, ROOM3), (4, ROOM4), (5, ROOM5)] {
            let mut client = login(engine, "xmasr", (THORVAR.0, THORVAR.1 - 2), main);
            give(engine, &client, 0, "xmas10_bag", 1);
            give(engine, &client, 1, "xmas10_bucket", 1);
            let c = talk(engine, &mut client, "xmas10_thorvar", &["Yes."]);
            assert!(c.said("Back so soon?"), "{:?}", c.texts);
            // Before she looks, in room 2.
            assert_eq!(at(engine, &client), room, "{main}");
        }
        assert_eq!(errors(), before);
    });
}

/// Room 2: she sends whoever she sees back to its start; touched, she leads on.
#[test]
fn room2() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasf", (2816 + 30, 5760 + 46), 1);
        let mut caught = false;
        let mut lines = Vec::new();
        let mut spots = Vec::new();
        set_recording(true);
        forget_calls();
        for _ in 0..40 {
            let p = ticks(engine, &mut client, 1);
            lines.extend(said(&p));
            spots.extend(calls_for("spotanim_pl"));
            forget_calls();
            caught |= at(engine, &client) == ROOM2;
        }
        set_recording(false);
        assert!(caught, "stood in her sight for 40 ticks: {lines:?}");
        // Sent back by the standard teleport: kNWXMLSPGRY, 326.9-327.6 s.
        for name in ["teleport_modern", "teleport_land_modern"] {
            let id = engine
                .cache
                .spotanims
                .get_by_debugname(name)
                .unwrap()
                .id
                .int();
            let named = |s: &String| {
                s.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|part| part == id.to_string() || part == name)
            };
            assert!(spots.iter().any(named), "{name}: {spots:?}");
        }

        let (nid, _) = npc_at(engine, "xmas10_snow_angel").unwrap();
        let mut reached = false;
        for _ in 0..20 {
            engine.harness_telejump(client.pid, 2816 + 31, 0, 5760 + 47);
            client.op_npc(1, nid);
            ticks(engine, &mut client, 10);
            if at(engine, &client) == ROOM3 {
                reached = true;
                break;
            }
        }
        assert!(reached, "she was never touched");
        ticks(engine, &mut client, 3);
        assert!(!open(engine, &client, "xmas10_snowangel_fixedscreen"));
        assert_eq!(bit(engine, &client, MAIN), 3);
        assert_eq!(errors(), before);
    });
}

/// Slides for `n` ticks, pressing each button as the seal comes to its tile.
fn steer(
    engine: &mut Engine,
    client: &mut HarnessClient,
    overlay: &str,
    presses: &[(u16, &str)],
    n: usize,
    along: impl Fn((u16, u16)) -> u16,
) {
    let mut next = 0;
    for _ in 0..n {
        ticks(engine, client, 1);
        if let Some(&(tile, way)) = presses.get(next) {
            if along(at(engine, client)) == tile {
                let button = com(&format!("{overlay}:{way}"));
                client.if_button(1, button, NO_SLOT, TypeId::NULL);
                next += 1;
            }
        }
    }
}

/// Room 3: no ice without the trinket; the first slide teaches the emote; the slide ends in a
/// portal, on to room 4 or back.
#[test]
fn room3() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasg", ROOM3, 1);
        give(engine, &client, 0, "xmas10_bag", 1);
        let start = (2752 + 30, 5760 + 15);
        let p = click(engine, &mut client, "xmas10_seal_start", start, 15);
        assert_said(&said(&p), "This ice looks too thin to hold your weight.");
        let amulet = ty(engine, "loc", "xmas10_seal_amulet_loc");
        client.op_loc(1, 2752 + 31, 5760 + 12, amulet);
        converse(engine, &mut client, &[], 40);
        assert_eq!(total(engine, &client, "xmas10_bag_trinket"), 1);

        // Straight on ends in a blue portal.
        let mut slide = |engine: &mut Engine, presses: &[(u16, &str)]| {
            let p = click(engine, &mut client, "xmas10_seal_start", start, 6);
            // Fixed mode (the harness's) steers from xmas10_seal_scoring's wider layer, as the
            // steering interface's own button row is cropped there; resizable keeps steering.
            assert!(open(engine, &client, "xmas10_seal_scoring"));
            assert!(!open(engine, &client, "xmas10_steering"));
            assert!(transmogrified(engine, &client));
            assert_eq!(
                stance(engine, &client),
                Some(1933),
                "a seal moves as the seals do"
            );
            let lines = said(&p);
            steer(
                engine,
                &mut client,
                "xmas10_seal_scoring",
                presses,
                70,
                |t| t.1 - 5760,
            );
            (at(engine, &client), lines)
        };
        let (end, lines) = slide(engine, &[]);
        assert_eq!(end, ROOM3);
        assert!(lines.iter().any(|t| t.contains("seal")), "{lines:?}");
        // Right of one, then left again before the next.
        let on = [
            (21, "right"),
            (22, "straight"),
            (29, "left"),
            (30, "straight"),
        ];
        let (end, _) = slide(engine, &on);
        assert_eq!(end, ROOM4);
        assert_eq!(stance(engine, &client), Some(1426), "back on two feet");
        assert_eq!(bit(engine, &client, EMOTE), 1);
        assert!(!open(engine, &client, "xmas10_seal_scoring"));
        assert_eq!(bit(engine, &client, MAIN), 4);
        assert_eq!(errors(), before);
    });
}

/// Room 4: in each set one portal leads on; the door wants the snowmaker and the skates.
#[test]
fn room4() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmash", ROOM4, 1);
        for (i, (z, west)) in [(17u16, 27u16), (21, 25), (25, 27), (29, 25)]
            .iter()
            .enumerate()
        {
            let mut through = 0;
            for place in 0..4u16 {
                let x = 2880 + west + 3 * place;
                let mut led = false;
                let mut right = false;
                // A wrong hole's random tile can be the hole's own tile: only that is tried again.
                for _ in 0..5 {
                    engine.harness_telejump(client.pid, x, 0, 5760 + z - 1);
                    ticks(engine, &mut client, 2);
                    click(
                        engine,
                        &mut client,
                        "xmas10_ice_wall_hole",
                        (x, 5760 + z),
                        3,
                    );
                    // No fade: the jump comes at once.
                    assert_ne!(
                        at(engine, &client),
                        (x, 5760 + z - 1),
                        "z {z} place {place}"
                    );
                    ticks(engine, &mut client, 9);
                    right = bit(engine, &client, 8692 + i as u16) == i32::from(place) + 1;
                    led = at(engine, &client) == (x, 5760 + z);
                    if right || !led {
                        break;
                    }
                }
                assert_eq!(led, right, "z {z} place {place}");
                through += usize::from(led);
            }
            assert_eq!(through, 1, "z {z}");
        }
        for (name, x, z, to) in [
            ("xmas10_snow_maker_loc", 25u16, 23u16, 8678),
            ("xmas10_skates_loc", 36, 27, 8679),
        ] {
            engine.harness_telejump(client.pid, 2880 + x, 0, 5760 + z + 1);
            ticks(engine, &mut client, 2);
            let loc = ty(engine, "loc", name);
            client.op_loc(1, 2880 + x, 5760 + z, loc);
            converse(engine, &mut client, &[], 40);
            assert_eq!(bit(engine, &client, to), 1, "{name}");
        }
        engine.harness_telejump(client.pid, 2880 + 30, 0, 5760 + 32);
        ticks(engine, &mut client, 2);
        let door = ty(engine, "loc", "xmas10_icewall_room_door_closed");
        client.op_loc(1, 2880 + 30, 5760 + 34, door);
        let menu = converse(engine, &mut client, &["Go to the next room."], 60);
        // The menu stays up until the memory's box takes its place.
        let mut seen = converse(engine, &mut client, &[], 60);
        for _ in 0..20 {
            if seen.said("When you need it") {
                break;
            }
            seen = converse(engine, &mut client, &[], 60);
        }
        assert!(
            menu.said("When you need it") || seen.said("When you need it"),
            "{} {:?} {:?} {:?}",
            errors() - before,
            at(engine, &client),
            menu.texts,
            seen.texts
        );
        ticks(engine, &mut client, 40);
        assert_eq!(
            at(engine, &client),
            ROOM5,
            "{} {:?} {:?} {:?} {:?}",
            errors() - before,
            menu.texts,
            menu.unanswered,
            seen.texts,
            seen.unanswered
        );
        assert!(menu.said("You remember the advice") || seen.said("You remember the advice"));
        assert!(open(engine, &client, "xmas10_salty_health"));
        assert_eq!(bit(engine, &client, MAIN), 5);
        assert_eq!(errors(), before);
    });
}

/// Room 5: Salty scooped from the hole he is up at until he is caught.
#[test]
fn room5() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasi", ROOM5, 1);
        give(engine, &client, 0, "xmas10_bucket", 1);
        ticks(engine, &mut client, 3);
        let mut grabs = 0;
        for _ in 0..600 {
            ticks(engine, &mut client, 1);
            if bit(engine, &client, MAIN) == 40 {
                break;
            }
            let pos = bit(engine, &client, 8691);
            if pos == 15 || bit(engine, &client, 8682) == 1 {
                continue;
            }
            let name = format!("xmas10_fishing_spot{}", pos + 1);
            let Some((nid, (x, z))) = npc_at(engine, &name) else {
                panic!("no {name}, {:?}", ty(engine, "npc", &name));
            };
            let rim = (2880 + 30, 5760 + 41);
            engine.harness_telejump(client.pid, rim.0, 0, rim.1);
            ticks(engine, &mut client, 1);
            client.op_npc(1, nid);
            for _ in 0..9 {
                let p = ticks(engine, &mut client, 1);
                if bit(engine, &client, 8682) == 1 {
                    grabs += 1;
                    assert!(animated(&p, 895), "human_fillbucket_sandpit");
                    let me = at(engine, &client);
                    let off = me.0.abs_diff(x) + me.1.abs_diff(z);
                    assert_eq!(off, 1, "{me:?} {name}");
                    break;
                }
            }
            if bit(engine, &client, MAIN) == 40 {
                break;
            }
            // With Salty gone, off the ice.
            while bit(engine, &client, 8691) != 15 {
                ticks(engine, &mut client, 1);
            }
            ticks(engine, &mut client, 10);
            let me = at(engine, &client);
            assert!(
                !(2904..=2917).contains(&me.0) || !(5802..=5812).contains(&me.1),
                "{me:?}"
            );
        }
        assert!((4..=6).contains(&grabs), "{grabs} grabs");
        assert_eq!(bit(engine, &client, MAIN), 40);
        let c = converse(engine, &mut client, &[], 60);
        assert!(c.said("That crab will have my fingers"), "{:?}", c.texts);
        assert_eq!(total(engine, &client, "xmas10_bucket"), 0);
        assert_eq!(total(engine, &client, "xmas10_bucket_crab"), 1);
        assert_eq!(at(engine, &client), DAEMONHEIM);
        ticks(engine, &mut client, 2);
        assert_eq!(
            stance(engine, &client),
            Some(1426),
            "skating after the room"
        );
        assert_eq!(errors(), before);
    });
}

/// The Seal of Approval emote, locked and then learnt.
#[test]
fn seal_of_approval() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasj", (3221, 3218), 0);
        for (known, seen) in [(0u32, false), (1, true)] {
            set_bit(engine, &client, EMOTE, known);
            client.if_button(1, com("emotes:emote_seal"), NO_SLOT, TypeId::NULL);
            let mut seal = false;
            for _ in 0..12 {
                ticks(engine, &mut client, 1);
                seal |= engine.harness_player(client.pid).unwrap().pathing.coord.x() != 3221;
                seal |= transmogrified(engine, &client);
            }
            assert_eq!(seal, seen, "known {known}");
            assert!(!transmogrified(engine, &client));
        }
        assert_eq!(errors(), before);
    });
}

/// The souvenir's Snowsplosion.
#[test]
fn snowsplosion() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmask", (3221, 3218), 45);
        let cannon = give(engine, &client, 0, "xmas10_snowman_cannon", 1);
        client.if_button(1, BACKPACK, 0, cannon);
        ticks(engine, &mut client, 2);
        assert!(transmogrified(engine, &client));
        ticks(engine, &mut client, 6);
        assert!(!transmogrified(engine, &client));
        assert_eq!(errors(), before);
    });
}

/// Diango gives back the hat and the souvenir to those who had them and have them no more.
#[test]
fn diango_returns_lost_items() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let items = com("diango_iface:items");
        let hat = ty(engine, "obj", "xmas10_salty_claws_hat");
        let cannon = ty(engine, "obj", "xmas10_snowman_cannon");
        let sack = ty(engine, "inv", "diango_hols_sack");
        let (nid, (x, z)) = npc_at(engine, "aprilfoolshorsesalesman").expect("no Diango");

        for (main, held, offered) in [
            (40, None, vec![]),
            (45, None, vec![hat, cannon]),
            (45, Some("xmas10_salty_claws_hat"), vec![cannon]),
        ] {
            let mut client = login(engine, "xmasl", (x - 1, z), main);
            if let Some(name) = held {
                give(engine, &client, 5, name, 1);
            }
            client.op_npc(4, nid);
            ticks(engine, &mut client, 6);
            assert!(open(engine, &client, "diango_iface"), "{main} {held:?}");
            let player = engine.harness_player(client.pid).unwrap();
            let inv = player.invs.get(&sack).unwrap();
            for (slot, obj) in offered.iter().enumerate() {
                assert_eq!(
                    inv.get(slot as u16).map(|i| i.obj),
                    Some(*obj),
                    "{main} {held:?}"
                );
            }
            assert_eq!(inv.get(offered.len() as u16).map(|i| i.obj), None);

            if offered.len() == 2 {
                for slot in 0..28 {
                    give(engine, &client, slot, "bucket_empty", 1);
                }
                client.if_button(1, items, 0, hat);
                let p = ticks(engine, &mut client, 1);
                assert_said(
                    &said(&p),
                    "You don't have sufficient room in your inventory to take this item.",
                );
                let inv = ty(engine, "inv", "inv");
                let player = engine.harness_player_mut(client.pid).unwrap();
                player.invs.get_mut(&inv).unwrap().clear();
            }
            for obj in &offered {
                client.if_button(1, items, 0, *obj);
                ticks(engine, &mut client, 1);
            }
            let want = u32::from(main == 45);
            assert_eq!(total(engine, &client, "xmas10_salty_claws_hat"), want);
            assert_eq!(total(engine, &client, "xmas10_snowman_cannon"), want);
            client.if_button(1, items, 0, hat);
            ticks(engine, &mut client, 1);
            assert_eq!(total(engine, &client, "xmas10_salty_claws_hat"), want);
        }
        assert_eq!(errors(), before);
    });
}

/// The worn hat's Dance; any other hat has none.
#[test]
fn hat_dance() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        for (name, dances) in [("xmas10_salty_claws_hat", true), ("bronze_med_helm", false)] {
            let mut client = login(engine, "xmasm", (3221, 3218), 45);
            let obj = ty(engine, "obj", name);
            let worn = ty(engine, "inv", "worn");
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.invs.get_mut(&worn).unwrap().set(0, obj, 1);
            client.if_button(2, com("wornitems:hat"), NO_SLOT, TypeId::NULL);
            let packets = ticks(engine, &mut client, 2);
            assert_eq!(animated(&packets, 329), dances, "{name}");
        }
        assert_eq!(errors(), before);
    });
}

/// A snowball on one of the Games' snowmen (iMmfQGzuJ7w, 318-372 s).
#[test]
fn snowman_add() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasn", (2688 + 18, 5696 + 36), 45);
        give(engine, &client, 0, "xmas07_snowball", 2);
        ticks(engine, &mut client, 2);
        let p = click(
            engine,
            &mut client,
            "xmas07_snowman_basic_stage01",
            (2688 + 19, 5696 + 36),
            4,
        );
        assert_said(&said(&p), "You add some snow to the snowman.");
        assert_eq!(total(engine, &client, "xmas07_snowball"), 1);
        assert_eq!(errors(), before);
    });
}

/// The Heimland Games: the two gates, the seals' score, and a snowball's throw.
#[test]
fn games() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasl", (2688 + 50, 5696 + 29), 45);
        set_bit(engine, &client, 8677, 1);
        click(
            engine,
            &mut client,
            "xmas10_gate_to_seal_sliding",
            (2688 + 51, 5696 + 28),
            6,
        );
        assert_eq!(at(engine, &client), (2752 + 10, 5696 + 33));
        ticks(engine, &mut client, 3);
        assert!(open(engine, &client, "xmas10_seal_scoring"));
        // Straight on ends in a blue portal; steered round them, on the green one for 10.
        let on = [(44, "right"), (45, "straight")];
        for (presses, score) in [(&[][..], 0), (&on[..], 10)] {
            engine.harness_telejump(client.pid, 2752 + 14, 0, 5696 + 17);
            ticks(engine, &mut client, 2);
            let start = (2752 + 15, 5696 + 17);
            click(engine, &mut client, "xmas10_seal_start", start, 4);
            let x = |t: (u16, u16)| t.0 - 2752;
            steer(engine, &mut client, "xmas10_seal_scoring", presses, 60, x);
            assert_eq!(at(engine, &client), (2752 + 12, 5696 + 31));
            assert_eq!(bit(engine, &client, 8699), score);
        }
        client.if_button(
            1,
            com("xmas10_seal_scoring:reset_mid"),
            NO_SLOT,
            TypeId::NULL,
        );
        ticks(engine, &mut client, 2);
        assert_eq!(bit(engine, &client, 8699), 0);
        click(
            engine,
            &mut client,
            "xmas10_gate_to_competition_grounds",
            (2752 + 8, 5696 + 32),
            12,
        );
        assert_eq!(at(engine, &client), (2688 + 50, 5696 + 29));
        ticks(engine, &mut client, 3);
        assert!(!open(engine, &client, "xmas10_seal_scoring"));
        assert_eq!(errors(), before);
    });
}

/// Snowballs: collected three ticks apart, thrown by the overlay's button for a point.
#[test]
fn snowballs() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        let mut client = login(engine, "xmasm", (2688 + 22, 5696 + 21), 45);
        ticks(engine, &mut client, 3);
        assert!(open(engine, &client, "xmas10_snowball"));
        let p = click(
            engine,
            &mut client,
            "xmas07_snow_mound",
            (2688 + 22, 5696 + 20),
            20,
        );
        assert_said(&said(&p), "You begin to collect snowballs.");
        let once = said(&p);
        let once = once
            .iter()
            .filter(|t| t.contains("You collect a ball of snow."));
        assert_eq!(once.count(), 1);
        let had = total(engine, &client, "xmas07_snowball");
        assert!(had >= 4, "{had}");

        let mut other = engine.harness_login_returning("xmasn").expect("login");
        engine.tick();
        engine.harness_telejump(other.pid, 2688 + 22, 0, 5696 + 23);
        ticks(engine, &mut client, 3);
        let had = total(engine, &client, "xmas07_snowball");
        client.op_player_t(
            other.pid,
            com("xmas10_snowball:throw_operation"),
            NO_SLOT,
            TypeId::NULL,
        );
        let p = ticks(engine, &mut client, 6);
        assert_said(&said(&p), "You throw a snowball.");
        assert!(!said(&p).iter().any(|t| t.contains("pelt")));
        assert_eq!(bit(engine, &client, 8696), 1);
        assert_eq!(total(engine, &client, "xmas07_snowball"), had - 1);
        other.packets();

        // A full inventory, and the last one.
        for slot in 0..28 {
            give(engine, &client, slot, "bucket_empty", 1);
        }
        let mound = (2688 + 22, 5696 + 20);
        let p = click(engine, &mut client, "xmas07_snow_mound", mound, 12);
        assert_said(&said(&p), "collect any snow.");
        assert_said(&said(&p), "You have no more space for snowballs.");
        give(engine, &client, 0, "xmas07_snowball", 1);
        client.op_player_t(
            other.pid,
            com("xmas10_snowball:throw_operation"),
            NO_SLOT,
            TypeId::NULL,
        );
        let p = ticks(engine, &mut client, 6);
        assert_said(&said(&p), "You have run out of snowballs.");
        assert_eq!(errors(), before);
    });
}

/// The woman by the cupboard, and the games' guests.
#[test]
fn guests() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let before = errors();
        for (name, choices, line) in [
            (
                "xmas10_fremennik_woman",
                &["What are", "How do I", "That's all"][..],
                "take a step through the cupboard.",
            ),
            ("xmas10_bentnoze", &[][..], "What you want?"),
            (
                "xmas10_amik_varze",
                &[][..],
                "A terrible...hic...mishdeed has occurred here today.",
            ),
            (
                "xmas10_rewards_trader",
                &["What's wrong?"][..],
                "I...uh...Christmas?",
            ),
        ] {
            let (_, (x, z)) = npc_at(engine, name).unwrap_or_else(|| panic!("no {name}"));
            let mut client = login(engine, "xmass", (x, z), 45);
            let c = talk(engine, &mut client, name, choices);
            assert!(c.said(line), "{name}: {:?}", c.texts);
        }
        assert_eq!(errors(), before);
    });
}

/// The way a free player walks to Thorvar, out of the Wilderness.
#[test]
fn walk_from_the_wilderness() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "xmaso", (3369, 3615), 0);
        for (x, z) in [
            (3380, 3616),
            (3390, 3620),
            (3398, 3638),
            (3418, 3641),
            (3420, 3656),
            (3432, 3656),
            (3442, 3664),
            (3441, 3678),
            (3432, 3681),
            (3432, 3690),
            DAEMONHEIM,
        ] {
            client.move_gameclick(x, z);
            ticks(engine, &mut client, 30);
            assert_eq!(at(engine, &client), (x, z));
        }
    });
}

/// The rooms' overlays open in the fixed screen's overlay too.
#[test]
fn scoring_leaves_with_the_player() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "xmasp", (2752 + 12, 5696 + 33), 45);
        ticks(engine, &mut client, 3);
        assert!(open(engine, &client, "xmas10_seal_scoring"));
        engine.harness_telejump(client.pid, 3221, 0, 3218);
        let p = ticks(engine, &mut client, 4);
        assert!(!open(engine, &client, "xmas10_seal_scoring"));
        assert!(!server::closes(&p).is_empty());
    });
}

/// The base animation set the player's appearance sends.
fn stance(engine: &Engine, client: &HarnessClient) -> Option<u16> {
    let player = engine.harness_player(client.pid).unwrap();
    player.info.readyanim.map(|bas| bas.g2())
}

fn transmogrified(engine: &Engine, client: &HarnessClient) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .transmog
        .is_some()
}

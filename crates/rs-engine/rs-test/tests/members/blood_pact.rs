//! The Blood Pact at May 2011 (cache 786): the free-to-play quest under Lumbridge Church
//! (quests/quest_bloodpact).
//!
//! - The quest's varp, lumbcat_base, is saved (cache 786 gives it no scope; quest config 172
//!   counts lumbcat_quest, bits 0-5, from 10 to 60).
//! - Xenia (multinpc 9633 by the church) starts it with the 2011 lines.
//! - The catacombs are each player's own copy of map square 60_86 until the quest is done (the
//!   2011 wiki, The Blood Pact, rev 557205, 3 May 2011: the cutscene, and "If you log out and
//!   back in during the quest, you would appear at the entrance"); after it, the static square.
//! - The three cultists fall to their defeated forms (npcs 9625, 9627, 9629) and drop their
//!   weapons; the winch drops the spear walls; Reese's tomb door; untying Ilona ends the quest
//!   outside with 1 quest point and 100 xp in Attack, Strength, Defence, Ranged and Magic.
//! - Destroying a weapon says "You can get another from Xenia in Lumbridge." (2011 wiki, Kayle's
//!   sling, rev 539459, 17 April 2011, and a 2 July 2011 recording).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_grid::CoordGrid;
use rs_pack::ParamValue;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_protocol::network::game::zone_prot::ZoneProt;
use rs_test::life;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{Conversation, converse, converse_to, converse_until, talk_to};
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

static TURN: Mutex<()> = Mutex::new(());

/// Xenia by the church (n50_49.jm2: 0 44 62) and the catacomb entrance (l50_49.jm2: 0 47 61).
const XENIA: (u16, u16) = (3244, 3198);
const ENTRANCE: (u16, u16) = (3247, 3197);
/// The tile the quest puts a player back on outside (Void's, unconfirmed: 0_50_49_46_62).
const OUTSIDE: (u16, u16) = (3246, 3198);
/// Square 60_86's south-west tile.
const SQUARE: (u16, u16) = (60 * 64, 86 * 64);

/// The varclient that raises a Task's popup.
const POPUP: u16 = 1425;

/// The interface that fades the view in from black.
const FADE_FROM_BLACK: u16 = 170;

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const STRENGTH: usize = 2;
const HITPOINTS: usize = 3;
const RANGED: usize = 4;
const MAGIC: usize = 6;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "seq" => engine.cache.seqs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "lumbcat_base") & 0x3F
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "lumbcat_base");
    let old = varp(engine, client, "lumbcat_base");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !0x3F) | stage));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in with the quest at `stage`, standing beside Xenia.
fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    let (x, z) = beside(XENIA.0, 0, XENIA.1);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, &mut client, 3);
    client
}

/// The npc of one of these types nearest the player: (nid, x, level, z).
fn npc(engine: &Engine, client: &HarnessClient, names: &[&str]) -> Option<(Nid, u16, u8, u16)> {
    let want: Vec<TypeId> = names.iter().map(|n| id(engine, "npc", n)).collect();
    let (px, _, pz) = at(engine, client);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| want.contains(&n.npc.uid.id()))
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .min_by_key(|&(_, x, _, z)| x.abs_diff(px) as u32 + z.abs_diff(pz) as u32)
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    who: &[&str],
    choices: &[&str],
) -> Conversation {
    let (nid, ..) = npc(engine, client, who).unwrap_or_else(|| panic!("{who:?} spawned"));
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

/// Answers every dialogue box, taking `choices` in turn, for up to `rounds` x 20 ticks, until
/// `done`: a cutscene's boxes come with waits between them.
fn play(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
    rounds: usize,
    done: impl Fn(&Engine, &HarnessClient, &Conversation) -> bool,
) -> Conversation {
    let mut all = Conversation::default();
    let mut left: Vec<&str> = choices.to_vec();
    for _ in 0..rounds {
        client.send(ClientProt::NoTimeout, &[]);
        let t = converse(engine, client, &left, 20);
        // A choice taken shows twice: on the menu and as the player's line.
        left.retain(|c| t.texts.iter().filter(|s| s.trim().starts_with(*c)).count() < 2);
        all.texts.extend(t.texts);
        all.messages.extend(t.messages);
        all.packets.extend(t.packets);
        all.unanswered = t.unanswered;
        if done(engine, client, &all) {
            break;
        }
    }
    all
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

/// The source tile under the player, if the player is in a region.
fn source(engine: &Engine, client: &HarnessClient) -> Option<(u16, u8, u16)> {
    let (x, y, z) = at(engine, client);
    engine
        .regions
        .source(CoordGrid::new(x, y, z))
        .map(|c| (c.x(), c.y(), c.z()))
}

/// The region tile of square 60_86's local tile (lx, lz), for a player in the copy.
fn local(engine: &Engine, client: &HarnessClient, lx: u16, lz: u16) -> (u16, u16) {
    let (x, _, z) = at(engine, client);
    let (sx, _, sz) = source(engine, client).expect("in the catacombs copy");
    (x - (sx - SQUARE.0) + lx, z - (sz - SQUARE.1) + lz)
}

/// Climbs down the entrance and plays whatever follows until `done`.
fn enter(
    engine: &mut Engine,
    client: &mut HarnessClient,
    rounds: usize,
    done: impl Fn(&Engine, &HarnessClient, &Conversation) -> bool,
) -> Conversation {
    let loc = id(engine, "loc", "catacomb_entrance");
    client.op_loc(1, ENTRANCE.0, ENTRANCE.1, loc);
    play(engine, client, &[], rounds, done)
}

fn in_square(src: Option<(u16, u8, u16)>) -> bool {
    src.is_some_and(|(x, _, z)| x / 64 == 60 && z / 64 == 86)
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

#[test]
fn the_quest_varp_is_saved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let v = engine.cache.varps.get_by_debugname("lumbcat_base").unwrap();
        assert_eq!(v.scope, VarPlayerScope::Perm);
    });
}

/// %varplayerbit_6913, the quest marked on the map: bits 0-8 of varplayer_1593 (cache 786).
fn marked(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "varplayer_1593") & 0x1FF
}

/// Clicks a component of the quest-start window and plays every box after it.
fn window(engine: &mut Engine, client: &mut HarnessClient, component: &str) -> Conversation {
    client.if_button(1, com(component), 0xFFFF, TypeId::NULL);
    let t = converse(engine, client, &[], 60);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

/// Talks Xenia through to the quest-start window (F 2011-03-08 @106 s, I 2011-04-18 @27 s,
/// G 2011-05-20 @84 s): it opens on "I'll help you." before the player says it.
fn to_the_window(engine: &mut Engine, client: &mut HarnessClient) {
    let t = talk(
        engine,
        client,
        &["lumbcat_xenia_at_entrance", "xenia_11476"],
        &["What do you need help with?", "I'll help you."],
    );
    says(&t, &["I'm glad you've come by. I need some help."]);
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(178),
        "Xenia opens the quest-start window; {:?}",
        t.texts
    );
    assert_eq!(stage(engine, client), 0, "not started before Yes");
}

#[test]
fn xenia_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_starter", 0);
        to_the_window(engine, &mut client);
        let t = window(engine, &mut client, "quest_intro:startyes_layer");
        says(
            &t,
            &[
                "I'll help you.",
                "I knew you would!",
                "We've got no time to lose. You head down the stairs, and I'll follow.",
            ],
        );
        assert!(
            t.messages.is_empty(),
            "ticked, nothing is said: {:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), 10);
        // Struct_968's param_847, The Blood Pact's quest-list id; mapelement_932 shows while
        // %varplayerbit_6913 = 170 and lumbcat_quest is 1-59 (cache 786).
        assert_eq!(
            marked(engine, &client),
            170,
            "Mark on map, ticked, marks it"
        );
        no_script_errors(engine, "start");
    });
}

#[test]
fn unticked_mark_on_map_marks_nothing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_unmarked", 0);
        to_the_window(engine, &mut client);
        window(engine, &mut client, "quest_intro:objective_set");
        let t = window(engine, &mut client, "quest_intro:startyes_layer");
        assert!(
            t.messages
                .iter()
                .any(|m| m == "The quest area marking has been cleared."),
            "Ernest the Chicken 2011-05-04, 38.1 s: {:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), 10);
        assert_eq!(marked(engine, &client), 0);
        no_script_errors(engine, "start unmarked");
    });
}

#[test]
fn no_leaves_the_quest_unstarted() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_declined", 0);
        to_the_window(engine, &mut client);
        window(engine, &mut client, "quest_intro:startno_layer");
        assert!(
            !engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(178)
        );
        assert_eq!(stage(engine, &client), 0);
        assert_eq!(marked(engine, &client), 0);
        no_script_errors(engine, "decline");
    });
}

/// The cutscene as G (mnW-_66CABo, 2011-05-20) @92-118 has it: the four walk in from the
/// hall's door (Ilona to 37,37, Kayle to 36,31) before Reese's first line, under a camera on
/// 36,42 that looks at 37,36 (solved from K, 6DmJ0a_hqDk, 2011-03-18, @53.9); the player is in
/// none of its frames, so behind the chamber's wall, and beside Xenia on 37,23 after it (K
/// @79.5-81); the Kayle that guards the hall is not there yet. The music track The
/// Pact unlocks after Xenia's guard line (A, 1_PcjadyUpU, @55.2 then @56), not during; the
/// cutscene ends at stage 11 and the wound waits for the player to walk on.
#[test]
fn the_entrance_plays_the_cutscene_in_a_copy_of_the_catacombs() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_cutscene", 10);
        let loc = id(engine, "loc", "catacomb_entrance");
        client.op_loc(1, ENTRANCE.0, ENTRANCE.1, loc);
        let first = converse_until(engine, &mut client, "Come on, Kayle!", 60);
        assert!(first.said("Come on, Kayle!"), "{:?}", first.texts);
        assert!(
            in_square(source(engine, &client)),
            "{:?}",
            at(engine, &client)
        );
        let unlocked = |m: &[String]| {
            m.iter()
                .any(|m| m.contains("unlocked a new music track: The Pact"))
        };
        assert!(
            !unlocked(&first.messages),
            "not during: {:?}",
            first.messages
        );
        let (_, ix, _, iz) = npc(engine, &client, &["lumbcat_prisoner_cutscene"]).expect("Ilona");
        assert_eq!((ix, iz), local(engine, &client, 37, 37), "Ilona walked in");
        let (_, kx, _, kz) = npc(engine, &client, &["kayle_9639"]).expect("Kayle");
        assert_eq!((kx, kz), local(engine, &client, 36, 31), "Kayle walked in");
        let (px, _, pz) = at(engine, &client);
        assert_eq!((px, pz), local(engine, &client, 39, 23), "out of shot");
        // Who faces whom, line by line (G, mnW-_66CABo, 2011-05-20, @101-114.6).
        let faces = |engine: &Engine, client: &HarnessClient, want: &[(&str, (u16, u16))]| {
            for &(name, (lx, lz)) in want {
                let id = id(engine, "npc", name);
                let (x, z) = local(engine, client, lx, lz);
                let facing = engine
                    .npc_list
                    .npcs
                    .iter()
                    .flatten()
                    .filter(|n| n.npc.uid.id() == id)
                    .map(|n| n.npc.facing())
                    .next();
                assert_eq!(
                    facing,
                    Some(Some((CoordGrid::fine(x, 1), CoordGrid::fine(z, 1)))),
                    "{name} faces {lx},{lz}"
                );
            }
        };
        let (reese, kayle) = ("reese_9637", "kayle_9639");
        let (caitlin, ilona) = ("caitlin_9638", "lumbcat_prisoner_cutscene");
        faces(
            engine,
            &client,
            &[
                (reese, (36, 31)),
                (kayle, (36, 32)),
                (caitlin, (38, 37)),
                (ilona, (37, 38)),
            ],
        );
        assert!(npc(engine, &client, &["kayle"]).is_none(), "one Kayle only");
        let origin = engine.harness_player(client.pid).unwrap().build_area.origin;
        let shot = |x: u16, z: u16| {
            let (x, z) = local(engine, &client, x, z);
            (
                (x - origin.zone_origin_x()) as u8,
                (z - origin.zone_origin_z()) as u8,
            )
        };
        let ((mx, mz), (lx, lz)) = (shot(36, 42), shot(37, 36));
        assert_eq!(
            server::cam_movetos(&first.packets),
            [(mx, mz, 320, 232, 100)]
        );
        assert_eq!(server::cam_lookats(&first.packets), [(lx, lz, 0, 232, 100)]);
        // What each line turns them to, and what stays as it was.
        let mut lines = Conversation::default();
        for (line, want) in [
            (
                "We made a blood pact, Kayle!",
                vec![(reese, (36, 35)), (caitlin, (38, 37))],
            ),
            (
                "Do we have to take this idiot?",
                vec![(caitlin, (37, 36)), (reese, (36, 35)), (kayle, (37, 36))],
            ),
            ("Yes! The blood pact!", vec![(reese, (38, 36))]),
            ("Shut up!", vec![(reese, (37, 37)), (caitlin, (37, 36))]),
            ("Kayle, you stay here.", vec![(reese, (36, 35))]),
            (
                "You, come on.",
                vec![(reese, (37, 37)), (kayle, (37, 36)), (ilona, (37, 38))],
            ),
        ] {
            let t = converse_until(engine, &mut client, line, 60);
            assert!(t.said(line), "{line}: {:?}", t.texts);
            faces(engine, &client, &want);
            lines.texts.extend(t.texts);
            lines.messages.extend(t.messages);
        }
        says(
            &lines,
            &["We made a blood pact, Kayle! The three of us are in this all the way."],
        );
        assert!(
            !unlocked(&lines.messages),
            "not during: {:?}",
            lines.messages
        );
        let t = play(engine, &mut client, &[], 20, |e, c, t| {
            stage(e, c) == 11 && t.said("Looks like there's a guard in the room ahead.")
        });
        says(&t, &["Looks like there's a guard in the room ahead."]);
        assert!(
            unlocked(&t.messages),
            "after the guard line: {:?}",
            t.messages
        );
        assert_eq!(server::of(&t.packets, ServerProt::CamReset).count(), 1);
        let (px, _, pz) = at(engine, &client);
        assert_eq!((px, pz), local(engine, &client, 37, 23));
        let (_, xx, _, xz) = npc(engine, &client, &["xenia"]).expect("Xenia");
        assert_eq!((xx, xz), local(engine, &client, 37, 22));
        assert!(npc(engine, &client, &["kayle"]).is_some(), "on guard");
        settle(engine, &mut client, 5);
        assert_eq!(
            stage(engine, &client),
            11,
            "no wound before the player walks on"
        );
        assert!(
            npc(
                engine,
                &client,
                &["lumbcat_prisoner_cutscene", "kayle_9639"]
            )
            .is_none()
        );
        no_script_errors(engine, "cutscene");
    });
}

/// With no Kayle to find there is no stone to wait for, and the wound still comes.
#[test]
fn xenia_is_wounded_with_no_kayle_to_find() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_no_kayle", 11);
        enter(engine, &mut client, 10, |_, _, t| {
            t.said("Looks like there's a guard in the room ahead.")
        });
        let (nid, ..) = npc(engine, &client, &["kayle"]).expect("Kayle");
        engine.remove_npc(nid);
        let (x, z) = local(engine, &client, 37, 27);
        engine.harness_telejump(client.pid, x, 1, z);
        let t = play(engine, &mut client, &[], 5, |e, c, t| {
            stage(e, c) == 12 && t.said("I'll follow you")
        });
        says(&t, &["Ah..."]);
        assert_eq!(stage(engine, &client), 12);
        no_script_errors(engine, "no Kayle");
    });
}

/// Two squares out of the front chamber Kayle shoots Xenia for 1 (2011 wiki, The Blood Pact,
/// rev 557205; Kayle, rev 539455); G @127.4-132: the fade, then the player beside her in the
/// front chamber and "Ah...".
#[test]
fn walking_on_gets_xenia_wounded() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_wound", 11);
        enter(engine, &mut client, 10, |_, _, t| {
            t.said("Looks like there's a guard in the room ahead.")
        });
        assert!(in_square(source(engine, &client)));
        assert_eq!(stage(engine, &client), 11);
        set_recording(true);
        forget_calls();
        // She follows him to the hall's first row, two squares out (G @124-127.4).
        let (x, z) = local(engine, &client, 37, 27);
        engine.harness_telejump(client.pid, x, 1, z);
        let t = play(engine, &mut client, &[], 5, |e, c, t| {
            stage(e, c) == 12 && t.said("I'll follow you")
        });
        let damage = calls_for("npc_damage");
        let moves = calls_for("npc_anim");
        set_recording(false);
        // G @127.4-127.9: she flinches with the hitmark (human_unarmed_def), and is the wounded
        // Xenia only after the fade.
        assert!(moves.contains(&"425,0".to_string()), "{moves:?}");
        assert!(npc(engine, &client, &["xenia"]).is_none());
        assert!(npc(engine, &client, &["xenia_9636"]).is_some());
        // The ranged mark (hitmark 1), from his stone.
        assert!(damage.iter().any(|d| d == "1,1"), "{damage:?}");
        assert!(
            t.packets.iter().any(|(_, body)| body.windows(10).any(|w| {
                w[0] == ZoneProt::MapProjAnim as u8 && w[6..10] == [0x0b, 0x12, 40, 36]
            })),
            "Kayle's stone"
        );
        says(
            &t,
            &["Ah...", "It looks like I'm too old for this after all."],
        );
        assert_eq!(stage(engine, &client), 12);
        let (px, py, pz) = at(engine, &client);
        assert_eq!((px, py, pz), {
            let (x, z) = local(engine, &client, 36, 25);
            (x, 1, z)
        });
        no_script_errors(engine, "wound");
    });
}

/// After the cutscene Xenia walks behind the player (the sources' transcript; G @124-126).
#[test]
fn xenia_follows_into_the_catacombs() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_follow", 11);
        enter(engine, &mut client, 10, |_, _, t| {
            t.said("Looks like there's a guard in the room ahead.")
        });
        let (x, z) = local(engine, &client, 37, 26);
        engine.harness_telejump(client.pid, x, 1, z);
        settle(engine, &mut client, 8);
        // Upright (G @124-127.3): the wounded stance, xenia_9636's, comes with the wound.
        assert!(npc(engine, &client, &["xenia_9636"]).is_none());
        let (nid, nx, _, nz) = npc(engine, &client, &["xenia"]).expect("Xenia");
        assert!(
            nx.abs_diff(x) + nz.abs_diff(z) <= 2,
            "beside him: {nx},{nz}"
        );
        assert_eq!(stage(engine, &client), 11, "the doorway is one square out");
        talk_to(&mut client, nid);
        let t = converse_until(
            engine,
            &mut client,
            "The first cultist is using a ranged",
            40,
        );
        says(&t, &["The first cultist is using a ranged weapon"]);
        no_script_errors(engine, "Xenia follows");
    });
}

#[test]
fn kayle_falls_and_drops_his_sling() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_kayle", 12);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            for s in [ATTACK, STRENGTH, DEFENCE] {
                p.stats.levels[s] = 99;
                p.stats.base_levels[s] = 99;
            }
        }
        let (nid, kx, ky, kz) = npc(engine, &client, &["kayle"]).expect("Kayle");
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        let (bx, bz) = beside(kx, ky, kz);
        engine.harness_telejump(client.pid, bx, ky, bz);
        settle(engine, &mut client, 2);
        set_recording(true);
        forget_calls();
        client.op_npc(2, nid);
        for _ in 0..60 {
            client.send(ClientProt::NoTimeout, &[]);
            // Nothing read: his line opens as he falls.
            engine.tick();
            if npc(engine, &client, &["lumbcat_ranger_defeated"]).is_some() {
                break;
            }
        }
        assert!(
            npc(engine, &client, &["lumbcat_ranger_defeated"]).is_some(),
            "Kayle is down"
        );
        assert_eq!(stage(engine, &client), 20);
        // G @155.2-156.1: he goes down on his knees; no block under the hit.
        let moves = calls_for("npc_anim");
        assert!(moves.contains(&"12855,0".to_string()), "{moves:?}");
        assert!(!blocked(&moves), "{moves:?}");
        forget_calls();

        // G (mnW-_66CABo, 2011-05-20) @155: his first line opens by itself.
        let t = play(
            engine,
            &mut client,
            &["No. Just give me your stuff and get out of here."],
            6,
            |_, _, t| t.said("I think the second cultist was using magic."),
        );
        says(
            &t,
            &[
                "Are - are you going to kill me?",
                "I don't think that cultist will be any more trouble.",
            ],
        );
        // G @164.4: spared, he gets up.
        let moves = calls_for("npc_anim");
        set_recording(false);
        assert!(moves.contains(&"12856,0".to_string()), "{moves:?}");
        assert!(!moves.contains(&"12880,0".to_string()), "{moves:?}");
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 25);
        // G @170: TASK COMPLETE, after her second line.
        assert!(server::varcs(&t.packets).contains(&(POPUP, 3525)));
        // She has walked up to the player (F, trnXcXDKn6Y, 2011-03-08, @268-272).
        let (_, xx, _, xz) = npc(engine, &client, &["xenia_9636"]).expect("Xenia");
        let (px, _, pz) = at(engine, &client);
        assert!(
            xx.abs_diff(px) <= 6 && xz.abs_diff(pz) <= 6,
            "Xenia at {xx},{xz}, the player at {px},{pz}"
        );
        assert!(npc(engine, &client, &["lumbcat_ranger_defeated"]).is_none());
        // Only the sling is left (G @172: "Take Kayle's sling / 2 more options").
        let lies = |e: &mut Engine, c: &mut HarnessClient, name: &str| {
            let obj = id(e, "obj", name);
            c.op_obj(3, kx, kz, obj);
            for _ in 0..10 {
                c.send(ClientProt::NoTimeout, &[]);
                settle(e, c, 1);
            }
            held(e, c, name)
        };
        assert_eq!(lies(engine, &mut client, "lumbcat_bow"), 1);
        for name in ["bronze_arrow", "bones"] {
            assert_eq!(lies(engine, &mut client, name), 0, "{name}");
        }
        no_script_errors(engine, "Kayle");
    });
}

#[test]
fn the_winch_opens_the_spear_walls() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_winch", 30);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        let winch = local(engine, &client, 31, 30);
        let (x, z) = local(engine, &client, 31, 31);
        engine.harness_telejump(client.pid, x, 1, z);
        settle(engine, &mut client, 2);
        let loc = id(engine, "loc", "winch_48791");
        client.op_loc(1, winch.0, winch.1, loc);
        let t = play(engine, &mut client, &[], 3, |e, c, _| stage(e, c) == 35);
        says(&t, &["You operate the winch. The gates creak open."]);
        assert_eq!(stage(engine, &client), 35);
        // G (mnW-_66CABo, 2011-05-20) @222: TASK COMPLETE as the gates drop; then out by the east
        // gate, in by the west one (@224-227), and up to Caitlin (@228), who is dealt with only now.
        assert!(server::varcs(&t.packets).contains(&(POPUP, 3528)));
        let (nid, cx, _, cz) =
            npc(engine, &client, &["lumbcat_mage_defeated"]).expect("Caitlin waits, defeated");
        talk_to(&mut client, nid);
        let t = play(
            engine,
            &mut client,
            &["Time for you to die!"],
            8,
            |_, _, t| t.said("I think the third cultist was a melee fighter."),
        );
        says(
            &t,
            &[
                "What are you waiting for? Finish me!",
                "I heard you killed the second cultist.",
                "I think the third cultist was a melee fighter.",
            ],
        );
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 40);
        let (px, _, pz) = at(engine, &client);
        assert!(
            px.abs_diff(cx) <= 2 && pz.abs_diff(cz) <= 2,
            "the player walked round to her: {px},{pz}"
        );
        no_script_errors(engine, "winch");
    });
}

#[test]
fn reese_waits_behind_the_tomb_door() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_door", 40);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        let door = local(engine, &client, 26, 23);
        let (x, z) = local(engine, &client, 26, 24);
        engine.harness_telejump(client.pid, x, 0, z);
        settle(engine, &mut client, 2);
        let loc = id(engine, "loc", "lumbcat_catacombs_tomb_door");
        client.op_loc(1, door.0, door.1, loc);
        let t = play(engine, &mut client, &[], 6, |_, _, t| {
            t.said("Who are you? What are you doing here?")
        });
        says(
            &t,
            &[
                "The potion is complete. Where are they? The whole group should be present.",
                "Who are you? What are you doing here?",
            ],
        );
        no_script_errors(engine, "door");
    });
}

#[test]
fn untying_ilona_ends_the_quest_outside() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_untie", 52);
        let qp = varp(engine, &client, "qp");
        let xp = |e: &Engine, c: &HarnessClient| {
            let p = e.harness_player(c.pid).unwrap();
            [ATTACK, STRENGTH, DEFENCE, RANGED, MAGIC].map(|s| p.stats.xp[s])
        };
        let before = xp(engine, &client);
        // The quest area marked from the quest-start window (%varplayerbit_6913).
        let v = id(engine, "varp", "varplayer_1593");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(v.g2(), VarValue::Int(170));
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        let (nid, ix, iy, iz) = npc(engine, &client, &["lumbcat_prisoner_tied"]).expect("Ilona");
        let (bx, bz) = beside(ix, iy, iz);
        engine.harness_telejump(client.pid, bx, iy, bz);
        settle(engine, &mut client, 2);
        client.op_npc(1, nid);
        let t = play(
            engine,
            &mut client,
            &["It was nothing.", "I think I'll go now."],
            30,
            |e, c, _| stage(e, c) == 60,
        );
        settle(engine, &mut client, 3);
        says(
            &t,
            &[
                "Gods...Saradomin...We're out.",
                "You should keep the cultists' weapons as a reward.",
            ],
        );
        assert_eq!(stage(engine, &client), 60);
        // The quest area's map mark (struct_968's param_847) goes with the quest.
        assert_eq!(
            varp(engine, &client, "varplayer_1593") & 0x1FF,
            0,
            "the map mark"
        );
        // G (mnW-_66CABo, 2011-05-20) @422.9-424.3 and F (trnXcXDKn6Y, 2011-03-08) @685-690: the
        // Task "The Blood Pact" (346) comes once the scroll is closed.
        let open = watch(engine, &mut client, 10);
        for seen in [&t.packets, &open.packets] {
            assert!(
                !server::varcs(seen).contains(&(POPUP, 346)),
                "the Task waits for the scroll"
            );
        }
        engine.harness_close_modal(client.pid);
        let closed = watch(engine, &mut client, 10);
        assert!(
            server::varcs(&closed.packets).contains(&(POPUP, 346)),
            "the Task after the scroll"
        );
        // G (mnW-_66CABo, 2011-05-20) @416: the scroll's heading and rewards; no arrow or rune
        // boxes by May 2011. Each scroll line is its own text.
        for line in [
            "You have completed The Blood Pact.",
            "Kayle's sling, Caitlin's staff,",
            "and Reese's sword.",
            "100 Attack, Strength,",
            "Defence, Ranged and Magic XP",
            "Access to the Lumbridge",
            "Catacombs dungeon.",
        ] {
            assert!(
                t.texts.iter().any(|s| s.contains(line)),
                "the 2011 scroll shows {line:?}; set {:?}",
                t.texts
            );
        }
        assert_eq!(source(engine, &client), None);
        let (x, y, z) = at(engine, &client);
        assert_eq!(y, 0);
        assert!(
            x.abs_diff(OUTSIDE.0) <= 4 && z.abs_diff(OUTSIDE.1) <= 4,
            "{x},{z}"
        );
        assert_eq!(varp(engine, &client, "qp"), qp + 1);
        let after = xp(engine, &client);
        for i in 0..5 {
            assert_eq!(after[i] - before[i], 1000, "100 xp in skill {i}");
        }
        no_script_errors(engine, "untie");
    });
}

#[test]
fn after_the_quest_the_entrance_goes_to_the_static_catacombs() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_after", 60);
        enter(engine, &mut client, 2, |e, c, _| at(e, c).1 == 1);
        assert_eq!(at(engine, &client), (3877, 1, 5528));
        assert_eq!(source(engine, &client), None);
        no_script_errors(engine, "after");
    });
}

#[test]
fn the_sling_says_where_to_get_another() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_destroyer", 60);
        give(engine, &client, 0, "lumbcat_bow", 1);
        // Destroy is iop5, the backpack's button 8.
        let sling = id(engine, "obj", "lumbcat_bow");
        client.if_button(8, BACKPACK, 0, sling);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.tick();
            texts.extend(server::settexts(&client.packets()));
        }
        let line = "You can get another from Xenia in Lumbridge.";
        assert!(
            texts
                .iter()
                .any(|(c, t)| *c == com("confirm_destroy:destroy_message") && t == line),
            "{texts:?}"
        );
        no_script_errors(engine, "destroy");
    });
}

/// Whether npc `nid` is turned to the player (its face entity is the player's, pid + 32768).
fn turned_to_player(engine: &Engine, client: &HarnessClient, nid: Nid) -> bool {
    engine.get_npc(nid).unwrap().npc.info.face_entity == Some(client.pid.raw() + 32768)
}

/// The one Xenia or cultist spoken to turns to the player for the talk, as ~chatnpc does
/// (P 2011-03-09 @494-501: Xenia and the player face each other through the wound lines).
#[test]
fn xenia_and_the_cultists_turn_to_the_player_when_spoken_to() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_facing", 0);
        let (nid, ..) = npc(
            engine,
            &client,
            &["lumbcat_xenia_at_entrance", "xenia_11476"],
        )
        .expect("Xenia");
        talk_to(&mut client, nid);
        let t = converse_until(engine, &mut client, "I'm glad you've come by", 60);
        assert!(t.said("I'm glad you've come by"), "{:?}", t.texts);
        assert!(
            turned_to_player(engine, &client, nid),
            "Xenia turns to the player"
        );

        set_stage(engine, &client, 20);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        let (nid, kx, ky, kz) =
            npc(engine, &client, &["lumbcat_ranger_defeated"]).expect("Kayle, defeated");
        let (bx, bz) = beside(kx, ky, kz);
        engine.harness_telejump(client.pid, bx, ky, bz);
        settle(engine, &mut client, 2);
        talk_to(&mut client, nid);
        let t = converse_until(engine, &mut client, "Are - are you going to kill me?", 60);
        assert!(t.said("Are - are you going to kill me?"), "{:?}", t.texts);
        assert!(
            turned_to_player(engine, &client, nid),
            "Kayle turns to the player"
        );
        no_script_errors(engine, "facing");
    });
}

/// Whether an npc in `npc_anim`'s recorded calls blocked: human_unarmedblock, human_unarmed_def, or
/// nothing at all (-1), which would cut short whatever it was doing. The calls are the whole
/// world's; some npcs elsewhere fidget at delays 0 and 40, which no block here has.
fn blocked(moves: &[String]) -> bool {
    moves.iter().any(|m| match m.split_once(',') {
        Some((seq, delay)) => ["424", "425", "-1"].contains(&seq) && !["0", "40"].contains(&delay),
        None => false,
    })
}

/// An int param of an npc type.
fn npc_param(engine: &Engine, npc: &str, param: &str) -> Option<i32> {
    let p = engine.cache.params.get_by_debugname(param).unwrap().id;
    let t = engine.cache.npcs.get_by_debugname(npc).unwrap();
    match t.params.as_deref().and_then(|ps| ps.get(&p)) {
        Some(ParamValue::Int(v)) => Some(*v),
        _ => None,
    }
}

/// skill_combat's npc max hit at level 1: effective level 1 + 9 = 10, then
/// (10 * (bonus + 64) + 320) / 64 (~combat_stat, ~combat_maxhit).
fn max_hit_at_level_1(bonus: i32) -> i32 {
    (10 * (bonus + 64) + 320) / 64
}

/// The cultists' stats from the 2011 wiki: Kayle (rev 539455, 17 April 2011) 20 life points,
/// max hit 10; Reese (rev 549728, 21 May 2011) 20 life points, max hit 31, attack speed 7.
/// Their levels have no source and stay at 1, so the max hits come from the bonuses.
#[test]
fn kayle_and_reese_hit_as_hard_as_2011s_wiki_says() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        for name in ["kayle", "caitlin", "reese_9624"] {
            let t = engine.cache.npcs.get_by_debugname(name).unwrap();
            assert_eq!(t.hitpoints, 20, "{name}: 20 life points");
        }
        let kayle = npc_param(engine, "kayle", "rangebonus").unwrap_or(0);
        assert_eq!(max_hit_at_level_1(kayle), 10, "Kayle's max hit");
        let reese = npc_param(engine, "reese_9624", "strengthbonus").unwrap_or(0);
        assert_eq!(max_hit_at_level_1(reese), 31, "Reese's max hit");
        assert_eq!(
            npc_param(engine, "reese_9624", "attackrate"),
            Some(7),
            "Reese's attack speed"
        );
        // K (https://www.youtube.com/watch?v=6DmJ0a_hqDk): 2.41 s between Kayle's hits.
        assert_eq!(
            npc_param(engine, "kayle", "attackrate"),
            Some(4),
            "Kayle's attack speed"
        );
    });
}

/// Caitlin's Wind Rush hits at most 3 (2011 wiki, Caitlin, rev 524288, 17 April 2011): the
/// player fights her and every hit taken is 3 or less.
#[test]
fn caitlin_hits_no_more_than_3() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_caitlin", 25);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        let (nid, cx, cy, cz) = npc(engine, &client, &["caitlin"]).expect("Caitlin");
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
        let (bx, bz) = beside(cx, cy, cz);
        engine.harness_telejump(client.pid, bx, cy, bz);
        settle(engine, &mut client, 10);
        set_recording(true);
        forget_calls();
        client.op_npc(2, nid);
        let mut hits = Vec::new();
        for tick in 0..100 {
            engine.tick();
            client.packets();
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            // Only Caitlin fights this player.
            for hit in calls_for("damage") {
                hits.push(hit.split(',').nth(1).unwrap().parse::<i32>().unwrap());
            }
            forget_calls();
        }
        set_recording(false);
        assert!(
            hits.iter().any(|&h| h > 0),
            "Caitlin landed a hit: {hits:?}"
        );
        assert!(hits.iter().all(|&h| h <= 3), "no hit over 3: {hits:?}");
    });
}

/// The 2011 examines: Kayle's sling (rev 539459, 17 April 2011), Kayle (rev 539455), Caitlin
/// (rev 524288, 17 April 2011), Reese (rev 549728, 21 May 2011).
#[test]
fn the_sling_and_the_cultists_examine_as_in_2011() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let sling = engine.cache.objs.get_by_debugname("lumbcat_bow").unwrap();
        assert_eq!(sling.desc.as_deref(), Some("A brightly coloured sling."));
        for (name, desc) in [
            ("kayle", "He holds his sling a little nervously."),
            ("caitlin", "A cruel-looking wizard."),
            (
                "reese_9624",
                "It looks like he's scarred his face deliberately.",
            ),
        ] {
            let t = engine.cache.npcs.get_by_debugname(name).unwrap();
            assert_eq!(t.desc.as_deref(), Some(desc), "{name}");
        }
    });
}

/// Into Caitlin's room with the quest at 25 (Kayle dealt with), standing at local 29,34 across
/// the chasm from her: G (mnW-_66CABo, 2011-05-20) @195.5 has the player at x28-30 there.
fn across_from_caitlin(engine: &mut Engine, name: &str) -> (HarnessClient, Nid) {
    let mut client = login(engine, name, 25);
    give(engine, &client, 0, "lumbcat_bow", 1);
    {
        let p = engine.harness_player_mut(client.pid).unwrap();
        p.stats.levels[RANGED] = 99;
        p.stats.base_levels[RANGED] = 99;
    }
    enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
    assert!(in_square(source(engine, &client)));
    let (x, z) = local(engine, &client, 29, 34);
    engine.harness_telejump(client.pid, x, 1, z);
    settle(engine, &mut client, 2);
    let (nid, ..) = npc(engine, &client, &["caitlin"]).expect("Caitlin");
    engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
    (client, nid)
}

/// Kayle's sling needs no ammunition and reaches Caitlin across the chasm (2011 wiki, Kayle's
/// sling, rev 539459, 17 April 2011; T: "you will not be able to get within melee distance"):
/// the player stays put and shoots, with no "I can't reach that!".
#[test]
fn the_sling_reaches_caitlin_across_the_chasm() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = across_from_caitlin(engine, "bp_sling");
        let sling = id(engine, "obj", "lumbcat_bow");
        client.if_button(2, BACKPACK, 0, sling);
        settle(engine, &mut client, 2);
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        assert!(
            engine
                .harness_player(client.pid)
                .and_then(|p| p.invs.get(&worn))
                .is_some_and(|w| w.has_at(3, sling)),
            "the sling is wielded"
        );
        let stood = at(engine, &client);
        set_recording(true);
        forget_calls();
        client.op_npc(2, nid);
        let mut messages = Vec::new();
        for tick in 0..30 {
            engine.tick();
            let packets = client.packets();
            messages.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, t)| t),
            );
            if tick % 10 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        let shots = calls_for("npc_damage");
        let throws = calls_for("anim");
        let moves = calls_for("npc_anim");
        set_recording(false);
        // G @200.6-201.2: the sling's own throw.
        assert!(throws.contains(&"14867".to_string()), "{throws:?}");
        // F @312.95-314.1: Caitlin's cast; P @542.0-542.4: hits leave her unmoved, and do not cut
        // the cast short.
        assert!(moves.contains(&"14221,0".to_string()), "{moves:?}");
        assert!(!blocked(&moves), "{moves:?}");
        assert!(
            messages.iter().all(|m| !m.contains("reach that")),
            "{messages:?}"
        );
        assert_eq!(
            at(engine, &client),
            stood,
            "the player shoots from where he stands"
        );
        assert!(!shots.is_empty(), "Caitlin is shot: {messages:?}");
        no_script_errors(engine, "sling");
    });
}

/// Caitlin attacks on her own (2011 wiki, Caitlin, rev 524288, 17 April 2011: "aggressive =
/// Yes", "attacks the player from across a small chasm with magic"; G @195.5).
#[test]
fn caitlin_attacks_a_player_across_the_chasm() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = across_from_caitlin(engine, "bp_caitlin_hunts");
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Magic as usize] = 99;
        set_recording(true);
        forget_calls();
        for tick in 0..40 {
            engine.tick();
            client.packets();
            if tick % 10 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        let hits = calls_for("damage");
        set_recording(false);
        assert!(!hits.is_empty(), "Caitlin casts at the player unprovoked");
        no_script_errors(engine, "Caitlin hunts");
    });
}

/// One tick at a time, for `ticks`: the game messages and packets seen.
fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut out = Conversation::default();
    for tick in 0..ticks {
        if tick % 10 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
        let packets = client.packets();
        out.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
        out.packets.extend(packets);
    }
    out
}

/// Outside with Ilona, the fade-in's screen closes by itself under her first line; left open, it
/// stays over the view until the player logs out (black in the client's software renderer).
#[test]
fn the_fade_after_untying_ilona_closes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_fade", 52);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        let (nid, ix, iy, iz) = npc(engine, &client, &["lumbcat_prisoner_tied"]).expect("Ilona");
        let (bx, bz) = beside(ix, iy, iz);
        engine.harness_telejump(client.pid, bx, iy, bz);
        settle(engine, &mut client, 2);
        client.op_npc(1, nid);
        // When the fade opened, and where; when that slot was last closed.
        let (mut opened, mut closed) = (None, None);
        for tick in 0..20 {
            let t = watch(engine, &mut client, 1);
            for (sub, com, _) in server::sub_kinds(&t.packets) {
                if sub == FADE_FROM_BLACK {
                    opened = Some((tick, com));
                }
            }
            if let Some((at, com)) = opened {
                if tick > at && server::closes(&t.packets).contains(&com) {
                    closed = Some(tick);
                }
            }
        }
        let (at, _) = opened.expect("the fade in opens");
        assert_eq!(
            closed,
            Some(at + 3),
            "the fade in, opened on tick {at}, closes"
        );
        no_script_errors(engine, "the fade");
    });
}

/// Kayle's throws (seq 14867) while `ticks` pass; every other npc's animations are logged too.
fn kayle_swings(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> usize {
    forget_calls();
    set_recording(true);
    watch(engine, client, ticks);
    let swings = calls_for("npc_anim")
        .iter()
        .filter(|a| a.starts_with("14867,"))
        .count();
    set_recording(false);
    swings
}

/// Kayle attacks the player who enters his hall, and only there (2011 wiki, Kayle, "aggressive =
/// Yes"; he attacks on entering the next chamber). The hall's first row is local z27: the wall is
/// on z26 and the doorway at 37,26 (cache 786, l60_86/m60_86). G (mnW-_66CABo, 2011-05-20)
/// @141.5 and P (boTundvanB4, 2011-03-09) @505.8 have him arm as the player comes through it.
#[test]
fn kayle_attacks_from_the_hall() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_kayle_hunts", 12);
        // Auto retaliate off (%option_nodef, varp 172): else a hit walks the player back in to him.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(172, VarValue::Int(1));
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        for round in ["first", "again"] {
            let (x, z) = local(engine, &client, 37, 26);
            engine.harness_telejump(client.pid, x, 1, z);
            settle(engine, &mut client, 8);
            assert_eq!(
                kayle_swings(engine, &mut client, 12),
                0,
                "{round}: in the doorway he does nothing"
            );
            engine.harness_telejump(client.pid, x, 1, z + 1);
            assert!(
                kayle_swings(engine, &mut client, 20) >= 2,
                "{round}: one step on, he attacks"
            );
        }
        let (kx, kz) = local(engine, &client, 37, 39);
        let (_, x, _, z) = npc(engine, &client, &["kayle"]).expect("Kayle");
        assert_eq!((x, z), (kx, kz), "he holds his place");
        no_script_errors(engine, "Kayle hunts");
    });
}

/// Kayle's throw: seq 14867 (his own block, 14863-14867), and spotanim 2834, the stone, from him to
/// the player (cache 786; seen in flight on LZPtFiPXWLk, 2011-07-02, 112.4-112.7 s). Nothing plays
/// at the launch (113.7-114.1 s) or on the hit (112.8-113.4 s). At five tiles the stone leaves at
/// cycle 35 and lands at 65, and the hit comes with it, two ticks on.
#[test]
fn kayle_slings_a_stone() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_kayle_stone", 12);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        let (x, z) = local(engine, &client, 37, 34);
        engine.harness_telejump(client.pid, x, 1, z);
        // dx, dz, then past the target: the spotanim, heights 40 and 36, cycles 35 to 65, angle 15.
        let stone = |body: &[u8]| {
            body.windows(14).any(|w| {
                w[0] == ZoneProt::MapProjAnim as u8
                    && w[2] == 0
                    && w[3] == -5i8 as u8
                    && w[6..8] == 2834u16.to_be_bytes()
                    && w[8..13] == [40, 36, 0, 35, 0]
                    && w[13] == 65
            })
        };
        let mut thrown = None;
        let mut hit = None;
        let mut throws = 0;
        // The whole world's npcs are in the log: a gfx of Kayle's would come at every throw.
        let mut at_throw: Option<Vec<String>> = None;
        for tick in 0..16 {
            forget_calls();
            set_recording(true);
            let seen = watch(engine, &mut client, 1);
            if thrown.is_none() && seen.packets.iter().any(|(_, body)| stone(body)) {
                thrown = Some(tick);
            }
            if thrown.is_some() && hit.is_none() && !calls_for("damage").is_empty() {
                hit = Some(tick);
            }
            if calls_for("npc_anim").contains(&"14867,0".to_string()) {
                throws += 1;
                let now = calls_for("spotanim_npc");
                at_throw = Some(match at_throw {
                    None => now,
                    Some(was) => was.into_iter().filter(|g| now.contains(g)).collect(),
                });
            }
            assert!(
                calls_for("spotanim_pl").is_empty(),
                "nothing on the hit: {:?}",
                calls_for("spotanim_pl")
            );
            set_recording(false);
        }
        let thrown = thrown.expect("the stone flies");
        assert!(throws >= 3, "{throws} throws");
        assert_eq!(at_throw, Some(Vec::new()), "nothing at the launch");
        assert_eq!(
            hit.expect("the hit") - thrown,
            2,
            "it lands as the stone does"
        );
        no_script_errors(engine, "Kayle's stone");
    });
}

/// Not before Xenia is wounded: the cutscene's end walks nobody into his slings.
#[test]
fn kayle_waits_until_xenia_is_wounded() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_kayle_waits", 11);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        let (x, z) = local(engine, &client, 37, 28);
        engine.harness_telejump(client.pid, x, 1, z);
        play(engine, &mut client, &[], 5, |e, c, t| {
            stage(e, c) == 12 && t.said("I'll follow you")
        });
        assert_eq!(stage(engine, &client), 12);
        settle(engine, &mut client, 8);
        assert_eq!(kayle_swings(engine, &mut client, 12), 0, "left by the door");
        let (x, z) = local(engine, &client, 37, 27);
        engine.harness_telejump(client.pid, x, 1, z);
        assert!(
            kayle_swings(engine, &mut client, 20) >= 2,
            "and now he attacks"
        );
        no_script_errors(engine, "Kayle waits");
    });
}

/// P (boTundvanB4, 2011-03-09) @545: "You can't operate the winch while you are under attack.",
/// with Caitlin already down.
#[test]
fn the_winch_is_refused_right_after_the_fight() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = across_from_caitlin(engine, "bp_winch_busy");
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Magic as usize] = 99;
        set_recording(true);
        forget_calls();
        for _ in 0..60 {
            watch(engine, &mut client, 1);
            if !calls_for("damage").is_empty() {
                break;
            }
        }
        set_recording(false);
        set_stage(engine, &client, 30);
        let winch = local(engine, &client, 31, 30);
        let (x, z) = local(engine, &client, 31, 31);
        engine.harness_telejump(client.pid, x, 1, z);
        let loc = id(engine, "loc", "winch_48791");
        client.op_loc(1, winch.0, winch.1, loc);
        let t = watch(engine, &mut client, 7);
        assert!(
            t.messages
                .iter()
                .any(|m| m == "You can't operate the winch while you are under attack."),
            "{:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), 30);
        no_script_errors(engine, "winch refused");
    });
}

/// G (mnW-_66CABo, 2011-05-20) @317: "Your health is low!" as a hit takes the player below 40 of
/// 100 life points, once; hits above that line bring nothing.
#[test]
fn a_cultist_s_hit_warns_of_low_health_once() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let low = "Your health is low! Run away from your attacker and speak to Xenia.";
        let (mut client, nid) = across_from_caitlin(engine, "bp_low");
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Magic as usize] = 99;
        let lp = id(engine, "varp", "varplayer_1240");
        let warned = |e: &mut Engine, c: &mut HarnessClient, from: i32| {
            // Life points are bits 1 to 15 of the varp.
            // To the first hit, and held there until it lands: life points come back too.
            let mut said = 0;
            for _ in 0..60 {
                let old = varp(e, c, "varplayer_1240");
                e.harness_player_mut(c.pid)
                    .unwrap()
                    .vars
                    .set(lp.g2(), VarValue::Int((old & !0xFFFE) | from << 1));
                let t = watch(e, c, 1);
                said += t.messages.iter().filter(|m| *m == low).count();
                if ((varp(e, c, "varplayer_1240") >> 1) & 0x7FFF) < from {
                    return said;
                }
            }
            panic!("{from}: Caitlin hit nothing");
        };
        assert_eq!(warned(engine, &mut client, 90), 0);
        assert_eq!(warned(engine, &mut client, 41), 1);
        assert_eq!(warned(engine, &mut client, 40), 0);
        assert_eq!(warned(engine, &mut client, 30), 0);
        no_script_errors(engine, "low health");
    });
}

/// The Tasks 371 "Just Can't Get the Staff" and 374 "Reach Out and Touch Someone": G
/// (mnW-_66CABo, 2011-05-20) @246 on wielding Caitlin's staff; F (trnXcXDKn6Y, 2011-03-08) @290
/// on wielding Kayle's sling.
#[test]
fn wielding_the_cultists_weapons_completes_their_tasks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_tasks", 40);
        for (obj, bit, task) in [("lumbcat_bow", 18, 374), ("lumbcat_staff", 15, 371)] {
            let done = |e: &Engine, c: &HarnessClient| varp(e, c, "varplayer_1956") >> bit & 1;
            assert_eq!(done(engine, &client), 0, "{obj}");
            give(engine, &client, 0, obj, 1);
            let o = id(engine, "obj", obj);
            client.if_button(2, BACKPACK, 0, o);
            let t = watch(engine, &mut client, 3);
            assert_eq!(done(engine, &client), 1, "{obj}");
            assert!(server::varcs(&t.packets).contains(&(POPUP, task)), "{obj}");
        }
        no_script_errors(engine, "weapon tasks");
    });
}

/// The quest's melee weapons swing and block as weapons, not fists: Reese's sword has "the same
/// stats as an Iron sword" and "attacks of a shortsword" (2011 wiki, rev 4156083, 16 April 2011);
/// Caitlin's staff swings and blocks as the staff of air does (MkImnul3Qk8, 2010-03-27,
/// @36.9-39.4).
#[test]
fn reeses_sword_and_caitlins_staff_are_not_fists() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        for (name, obj, param, swing, block) in [
            (
                "bp_sword",
                "lumbcat_sword",
                "stabattack_anim",
                "human_sword_stab",
                "human_sword_def",
            ),
            (
                "bp_staff",
                "lumbcat_staff",
                "crushattack_anim",
                "human_stafforb_pummel",
                "human_stafforb_block",
            ),
        ] {
            let seq = |e: &Engine, s: &str| id(e, "seq", s).index() as i32;
            let o = id(engine, "obj", obj);
            for (p, s) in [(param, swing), ("defend_anim", block)] {
                let p = engine.cache.params.get_by_debugname(p).unwrap().id;
                let objs = engine.cache.objs.get_by_debugname(obj).unwrap();
                let got = objs.params.as_deref().and_then(|ps| ps.get(&p));
                assert!(
                    matches!(got, Some(ParamValue::Int(v)) if *v == seq(engine, s)),
                    "{obj}: {got:?}, not {s}"
                );
            }
            let mut client = login(engine, name, 60);
            give(engine, &client, 0, obj, 1);
            client.if_button(2, BACKPACK, 0, o);
            settle(engine, &mut client, 2);
            // A cow of the Lumbridge field, alive for the whole fight.
            let cow = id(engine, "npc", "cow_12362");
            let (nid, x, z) = engine
                .npc_list
                .npcs
                .iter()
                .flatten()
                .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
                .find(|(_, id, c)| *id == cow && (3256..3265).contains(&c.x()))
                .map(|(nid, _, c)| (nid, c.x(), c.z()))
                .expect("a cow");
            engine.harness_telejump(client.pid, x - 2, 0, z);
            settle(engine, &mut client, 3);
            engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
            set_recording(true);
            forget_calls();
            client.op_npc(2, nid);
            settle(engine, &mut client, 20);
            let played = calls_for("anim");
            set_recording(false);
            let plays = |s: &str| played.contains(&seq(engine, s).to_string());
            assert!(plays(swing), "{obj} swings: {played:?}");
            assert!(
                !plays("human_unarmedpunch") && !plays("human_unarmedkick"),
                "{obj} never punches: {played:?}"
            );
        }
        no_script_errors(engine, "the cultists' weapons");
    });
}

/// Through the tomb door and the talk: Reese has been told to fight, the player at the door.
fn through_the_tomb_door(engine: &mut Engine, client: &mut HarnessClient) -> Nid {
    enter(engine, client, 3, |e, c, _| source(e, c).is_some());
    let door = local(engine, client, 26, 23);
    let (x, z) = local(engine, client, 26, 24);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 2);
    let loc = id(engine, "loc", "lumbcat_catacombs_tomb_door");
    client.op_loc(1, door.0, door.1, loc);
    play(
        engine,
        client,
        &["I'm your worst nightmare, Zamorakian scum!"],
        8,
        |e, c, _| stage(e, c) == 45,
    );
    npc(engine, client, &["reese_9624"])
        .expect("Reese fights")
        .0
}

/// Auto retaliate off (%option_nodef), before he swings: the player would kill him.
fn no_retaliation(engine: &mut Engine, client: &HarnessClient) {
    let nodef = id(engine, "varp", "option_nodef");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(nodef.g2(), VarValue::Int(1));
}

/// How often Reese swings in `ticks`, the player doing nothing, and the furthest north he stands
/// (local z). The player is kept alive.
fn reese_swings(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> (usize, u16) {
    let (mut north, floor) = (0, local(engine, client, 0, 0).1);
    set_recording(true);
    forget_calls();
    for _ in 0..ticks {
        let p = engine.harness_player_mut(client.pid).unwrap();
        p.stats.levels[HITPOINTS] = 99;
        p.stats.base_levels[HITPOINTS] = 99;
        // 647 takes hits off %life_points (damage.rs2), not the hitpoints level: keep them full, or
        // a run of high rolls kills the player and Reese rightly stops.
        life::set(p, 99 * life::SCALE);
        client.send(ClientProt::NoTimeout, &[]);
        watch(engine, client, 1);
        north = north.max(npc(engine, client, &["reese_9624"]).unwrap().3 - floor);
    }
    let swings = calls_for("npc_anim")
        .iter()
        .filter(|a| *a == "390,0")
        .count();
    set_recording(false);
    (swings, north)
}

/// K (6DmJ0a_hqDk, 2011-03-18) @227.8-229.5 and M (LZPtFiPXWLk, 2011-07-02) @286-287: his last
/// line closed, Reese walks out to the doorway (local 26,23) and fights a player who has done
/// nothing. G (mnW-_66CABo, 2011-05-20) @338.4-340: he does not follow one who runs off, and goes
/// back to his place; @369-370, the player back from Xenia, he comes out again before he is hit.
#[test]
fn reese_starts_the_fight() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_rfight", 40);
        no_retaliation(engine, &client);
        through_the_tomb_door(engine, &mut client);
        let (swings, north) = reese_swings(engine, &mut client, 30);
        assert!(swings >= 3, "{swings} swings at the door");
        assert_eq!(north, 23, "he fights from the doorway");
        // Run off: he stays in, and is at his place again.
        let to = |e: &mut Engine, c: &mut HarnessClient, lx, lz| {
            let (x, z) = local(e, c, lx, lz);
            e.harness_telejump(c.pid, x, 0, z);
            settle(e, c, 1);
        };
        to(engine, &mut client, 26, 27);
        let (swings, north) = reese_swings(engine, &mut client, 40);
        assert_eq!(swings, 0, "out of his reach");
        assert!(north <= 23, "he left the doorway: {north}");
        // An npc with no target turns for home on one tick in eight, by chance.
        let home = local(engine, &client, 25, 21);
        let mut at = (0, 0);
        for _ in 0..200 {
            let (_, x, _, z) = npc(engine, &client, &["reese_9624"]).unwrap();
            at = (x, z);
            if at == home {
                break;
            }
            client.send(ClientProt::NoTimeout, &[]);
            watch(engine, &mut client, 1);
        }
        assert_eq!(at, home, "back at his place");
        // And back, unprovoked.
        to(engine, &mut client, 26, 24);
        let (swings, _) = reese_swings(engine, &mut client, 30);
        assert!(swings >= 3, "{swings} swings on coming back");
        no_script_errors(engine, "Reese's fight");
    });
}

/// The same after leaving the catacombs mid-fight and coming in again.
#[test]
fn reese_fights_on_after_a_new_start() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_ragain", 45);
        no_retaliation(engine, &client);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        let (x, z) = local(engine, &client, 26, 24);
        engine.harness_telejump(client.pid, x, 0, z);
        settle(engine, &mut client, 1);
        let (swings, _) = reese_swings(engine, &mut client, 30);
        assert!(swings >= 3, "{swings} swings");
        no_script_errors(engine, "Reese again");
    });
}

/// Past the tomb door and through the fight: Reese is down on his knees. K (6DmJ0a_hqDk,
/// 2011-03-18) @243.9-244.3 has him drop; nothing blocks the hit (K @235.0-235.75). The calls are
/// being recorded when this returns.
fn reese_down(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client_ = login(engine, name, 40);
    let client = &mut client_;
    {
        let p = engine.harness_player_mut(client.pid).unwrap();
        for s in [ATTACK, STRENGTH, DEFENCE] {
            p.stats.levels[s] = 99;
            p.stats.base_levels[s] = 99;
        }
    }
    let nid = through_the_tomb_door(engine, client);
    engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
    set_recording(true);
    forget_calls();
    client.op_npc(2, nid);
    for _ in 0..60 {
        if stage(engine, client) == 50 {
            break;
        }
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        let _ = at(engine, client);
    }
    assert_eq!(stage(engine, client), 50);
    let moves = calls_for("npc_anim");
    assert!(moves.contains(&"12851,0".to_string()), "{moves:?}");
    assert!(!blocked(&moves), "{moves:?}");
    client_
}

/// Reese, killed: G (mnW-_66CABo, 2011-05-20) @370-381. His line opens by itself; the player
/// strikes; Ilona calls out with the tomb still whole, and it breaks under her line.
#[test]
fn the_tomb_breaks_while_ilona_calls_out() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = reese_down(engine, "bp_reese");
        let broken = id(engine, "loc", "lumbcat_catacombs_tomb_broken").to_string();
        set_recording(true);
        forget_calls();
        let help = "Help! Untie me so we can get out of here!";
        // Twice: he takes three ticks to die, with no box open.
        for _ in 0..2 {
            let t = converse_to(
                engine,
                &mut client,
                &["Time for you to die!"],
                Some(help),
                80,
            );
            if t.said(help) {
                break;
            }
        }
        // G @376.7-378.2: on his knees, struck, he rises and collapses.
        let moves = calls_for("npc_anim");
        assert!(moves.contains(&"12878,0".to_string()), "{moves:?}");
        assert!(!moves.contains(&"12852,0".to_string()), "{moves:?}");
        let broke = || calls_for("loc_change").contains(&broken);
        assert!(!broke(), "the tomb is whole yet");
        let t = watch(engine, &mut client, 5);
        assert!(broke(), "the tomb breaks under her line");
        set_recording(false);
        assert!(!server::varcs(&t.packets).contains(&(POPUP, 3527)));
        let t = converse(engine, &mut client, &[], 20);
        assert!(server::varcs(&t.packets).contains(&(POPUP, 3527)));
        no_script_errors(engine, "Reese");
    });
}

/// Spared, Reese gets up, drinks and dies: M (LZPtFiPXWLk, 2011-07-02) @317.5-324.2 and P
/// (boTundvanB4, 2011-03-09) @625.6-632.4. The rise is two ticks and the drink nine, and only then
/// is he gone, with Ilona's line.
#[test]
fn reese_spared_gets_up_and_drinks_poison() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = reese_down(engine, "bp_reese_spared");
        let choice = "I'm not killing you. Give me your stuff and get out of here.";
        let (mut up, mut drinks, mut gone) = (None, None, None);
        forget_calls();
        let mut texts = Vec::new();
        for tick in 0..200 {
            client.send(ClientProt::NoTimeout, &[]);
            let t = converse(engine, &mut client, &[choice], 1);
            texts.extend(t.texts);
            let moves = calls_for("npc_anim");
            if up.is_none() && moves.contains(&"12852,0".to_string()) {
                up = Some(tick);
            }
            if drinks.is_none() && moves.contains(&"12857,0".to_string()) {
                drinks = Some(tick);
            }
            if npc(engine, &client, &["lumbcat_warrior_defeated"]).is_none() {
                gone = Some(tick);
                break;
            }
        }
        set_recording(false);
        let up = up.unwrap_or_else(|| panic!("he gets up: {texts:?}"));
        let drinks = drinks.expect("he drinks");
        let gone = gone.expect("he dies");
        assert_eq!((drinks - up, gone - drinks), (2, 9));
        let line = "Help! Quickly! Untie me so we can get out of here!";
        if !texts.iter().any(|t| t.contains(line)) {
            says(&converse_until(engine, &mut client, line, 20), &[line]);
        }
        no_script_errors(engine, "Reese spared");
    });
}

/// The ways out that the other tests leave: Kayle killed on his knees, and Caitlin spared, who gets
/// up (Kayle's rise: G, mnW-_66CABo, 2011-05-20, @164.4; hers is its pair by the pose it starts from).
#[test]
fn the_kneeling_cultists_die_or_get_up() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_kneel", 20);
        for (at_stage, name, choice, want, done) in [
            (
                20,
                "lumbcat_ranger_defeated",
                "Yes. Now die!",
                "12880,0",
                25,
            ),
            (
                35,
                "lumbcat_mage_defeated",
                "I'm not killing you. Just give me your stuff and get out of here.",
                "12854,0",
                40,
            ),
        ] {
            if at_stage == 35 {
                client = login(engine, "bp_kneel2", at_stage);
            }
            enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
            let (nid, x, y, z) = npc(engine, &client, &[name]).expect(name);
            let (bx, bz) = beside(x, y, z);
            engine.harness_telejump(client.pid, bx, y, bz);
            settle(engine, &mut client, 2);
            set_recording(true);
            forget_calls();
            talk_to(&mut client, nid);
            play(engine, &mut client, &[choice], 8, |e, c, _| {
                stage(e, c) == done && npc(e, c, &[name]).is_none()
            });
            let moves = calls_for("npc_anim");
            set_recording(false);
            assert_eq!(stage(engine, &client), done, "{name}");
            assert!(moves.contains(&want.to_string()), "{name}: {moves:?}");
            no_script_errors(engine, name);
        }
    });
}

/// Reese swings his sword (human_sword_slash: K, 6DmJ0a_hqDk, 2011-03-18, @233.8-239.5).
#[test]
fn reese_slashes_with_his_sword() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        assert_eq!(npc_param(engine, "reese_9624", "attack_anim"), Some(390));
    });
}

/// Walks to square 60_86's local tile (lx, lz) by clicking it, as a player does.
fn walk(engine: &mut Engine, client: &mut HarnessClient, lx: u16, lz: u16) {
    let (x, z) = local(engine, client, lx, lz);
    client.move_gameclick(x, z);
    for _ in 0..40 {
        client.send(ClientProt::NoTimeout, &[]);
        settle(engine, client, 1);
        let (ax, _, az) = at(engine, client);
        if (ax, az) == (x, z) {
            return;
        }
    }
    let here = source(engine, client).map(|(x, y, z)| (x - SQUARE.0, y, z - SQUARE.1));
    panic!("walking to {lx},{lz}, stuck at {here:?}");
}

/// Attacks `nid`, again whenever the player has stopped, until the quest is at `want`.
fn fight(engine: &mut Engine, client: &mut HarnessClient, nid: Nid, want: i32) {
    for tick in 0..240 {
        if stage(engine, client) >= want {
            return;
        }
        if tick % 12 == 0 {
            client.op_npc(2, nid);
        }
        client.send(ClientProt::NoTimeout, &[]);
        // One tick, with nothing read: what opens as he falls is left for the next talk.
        engine.tick();
    }
    panic!("still at {} in the fight for {want}", stage(engine, client));
}

/// Takes the weapon lying at (x, z) off the floor (G @172: "Take Kayle's sling") and wields it.
fn take_and_wield(engine: &mut Engine, client: &mut HarnessClient, name: &str, x: u16, z: u16) {
    let obj = id(engine, "obj", name);
    assert_eq!(held(engine, client, name), 0, "{name} is on the floor");
    client.op_obj(3, x, z, obj);
    for _ in 0..40 {
        client.send(ClientProt::NoTimeout, &[]);
        settle(engine, client, 1);
        if held(engine, client, name) == 1 {
            break;
        }
    }
    assert_eq!(held(engine, client, name), 1, "{name} taken");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let slot = {
        let p = engine.harness_player(client.pid).unwrap();
        (0..28)
            .find(|&s| p.invs[&inv].has_at(s, obj))
            .expect("its slot")
    };
    client.if_button(2, BACKPACK, slot, obj);
    settle(engine, client, 3);
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let p = engine.harness_player(client.pid).unwrap();
    assert!(p.invs[&worn].has_at(3, obj), "{name} wielded");
}

/// The quest from Xenia to the reward as a player plays it: every step is a click, a walk or a
/// dialogue answer. Only the player's combat stats are given. The order is G's
/// (mnW-_66CABo, 2011-05-20): Caitlin falls @211.5, the winch @217-222, round to her @224-228.
#[test]
fn the_whole_quest_is_played_by_walking_and_clicking() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_whole", 0);
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            for s in [ATTACK, STRENGTH, DEFENCE, RANGED, MAGIC] {
                p.stats.levels[s] = 99;
                p.stats.base_levels[s] = 99;
            }
        }
        to_the_window(engine, &mut client);
        window(engine, &mut client, "quest_intro:startyes_layer");
        assert_eq!(stage(engine, &client), 10);

        // Down, the cutscene, and on into the hall: Xenia is wounded.
        enter(engine, &mut client, 60, |_, _, t| {
            t.said("Looks like there's a guard in the room ahead.")
        });
        settle(engine, &mut client, 2);
        walk(engine, &mut client, 37, 27);
        let t = play(engine, &mut client, &[], 20, |_, _, t| {
            t.said("The first cultist is using a ranged weapon") && t.unanswered.is_some()
        });
        says(&t, &["Ah..."]);
        assert_eq!(stage(engine, &client), 12);

        // Kayle. Walking on shuts her menu.
        walk(engine, &mut client, 37, 30);
        let (nid, kx, _, kz) = npc(engine, &client, &["kayle"]).expect("Kayle");
        fight(engine, &mut client, nid, 20);
        let t = play(
            engine,
            &mut client,
            &["No. Just give me your stuff and get out of here."],
            10,
            |_, _, t| t.said("I think the second cultist was using magic."),
        );
        says(&t, &["Are - are you going to kill me?"]);
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 25);
        take_and_wield(engine, &mut client, "lumbcat_bow", kx, kz);

        // Caitlin, shot across the chasm.
        walk(engine, &mut client, 33, 39);
        walk(engine, &mut client, 31, 39);
        walk(engine, &mut client, 29, 34);
        let (nid, cx, _, cz) = npc(engine, &client, &["caitlin"]).expect("Caitlin");
        set_recording(true);
        forget_calls();
        fight(engine, &mut client, nid, 30);
        // G @210.8-211.7: down on her knees.
        let moves = calls_for("npc_anim");
        assert!(moves.contains(&"12853,0".to_string()), "{moves:?}");
        // Out of combat, then the winch, which lets the player round to her.
        watch(engine, &mut client, 10);
        let winch = local(engine, &client, 31, 30);
        let loc = id(engine, "loc", "winch_48791");
        client.op_loc(1, winch.0, winch.1, loc);
        let t = play(engine, &mut client, &[], 3, |_, _, t| {
            t.said("You operate the winch. The gates creak open.")
        });
        says(&t, &["You operate the winch. The gates creak open."]);
        assert_eq!(stage(engine, &client), 35);
        walk(engine, &mut client, 30, 28);
        walk(engine, &mut client, 30, 25);
        walk(engine, &mut client, 22, 25);
        walk(engine, &mut client, 22, 29);
        let (nid, ..) = npc(engine, &client, &["lumbcat_mage_defeated"]).expect("Caitlin, down");
        set_recording(true);
        forget_calls();
        talk_to(&mut client, nid);
        play(
            engine,
            &mut client,
            &["Time for you to die!"],
            12,
            |_, _, t| t.said("I think the third cultist was a melee fighter."),
        );
        // G @235.3-236.8: struck on her knees, she collapses.
        let moves = calls_for("npc_anim");
        assert!(moves.contains(&"12882,0".to_string()), "{moves:?}");
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 40);
        take_and_wield(engine, &mut client, "lumbcat_staff", cx, cz);

        // The stairs at the end of her room; Xenia stops him first (J @368, M @232).
        let stairs = local(engine, &client, 18, 29);
        let loc = id(engine, "loc", "lumbcat_grand_stairs_top");
        for answer in ["Stay where you are.", "Go downstairs anyway."] {
            client.op_loc(1, stairs.0, stairs.1, loc);
            let t = play(engine, &mut client, &[answer], 4, |_, _, t| {
                t.said("Come back here and I can help you.") && t.unanswered.is_none()
            });
            says(&t, &["The last cultist is a melee fighter"]);
            settle(engine, &mut client, 3);
            assert_eq!(
                at(engine, &client).1,
                u8::from(answer.starts_with("Stay")),
                "{answer}"
            );
        }

        // The tomb, Reese and Ilona.
        walk(engine, &mut client, 23, 25);
        let door = local(engine, &client, 26, 23);
        let loc = id(engine, "loc", "lumbcat_catacombs_tomb_door");
        client.op_loc(1, door.0, door.1, loc);
        play(
            engine,
            &mut client,
            &["I'm your worst nightmare, Zamorakian scum!"],
            12,
            |e, c, _| stage(e, c) == 45,
        );
        assert_eq!(stage(engine, &client), 45);
        let (nid, ..) = npc(engine, &client, &["reese_9624"]).expect("Reese fights");
        fight(engine, &mut client, nid, 50);
        let t = play(
            engine,
            &mut client,
            &["Time for you to die!"],
            10,
            |_, _, t| t.said("Help! Untie me so we can get out of here!"),
        );
        says(&t, &["You've beaten me, adventurer."]);
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 52);
        let (nid, ..) = npc(engine, &client, &["lumbcat_prisoner_tied"]).expect("Ilona");
        client.op_npc(1, nid);
        let t = play(
            engine,
            &mut client,
            &["It was nothing.", "I think I'll go now."],
            30,
            |e, c, _| stage(e, c) == 60,
        );
        says(&t, &["Gods...Saradomin...We're out."]);
        assert_eq!(stage(engine, &client), 60);
        assert_eq!(source(engine, &client), None);
        no_script_errors(engine, "the whole quest");
    });
}

/// 2011 wiki, The Blood Pact, rev 557205 (3 May 2011): "If you log out and back in during the
/// quest, you would appear at the entrance". From there the way in is open again.
#[test]
fn a_relog_in_the_catacombs_comes_back_at_the_entrance() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_relog", 30);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        walk(engine, &mut client, 37, 29);
        let mut client = engine
            .harness_relog(client.pid, "bp_relog")
            .expect("login again");
        settle(engine, &mut client, 5);
        assert_eq!(at(engine, &client), (OUTSIDE.0, 0, OUTSIDE.1));
        assert_eq!(stage(engine, &client), 30, "the quest as it was");
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)), "in again");
        assert!(npc(engine, &client, &["lumbcat_mage_defeated"]).is_some());
        no_script_errors(engine, "relog");
    });
}

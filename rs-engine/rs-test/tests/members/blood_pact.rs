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

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_grid::CoordGrid;
use rs_pack::ParamValue;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{Conversation, converse, converse_until, talk_to};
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

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const STRENGTH: usize = 2;
const RANGED: usize = 4;
const MAGIC: usize = 6;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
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
        engine.cycle();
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
fn npc(engine: &Engine, client: &HarnessClient, names: &[&str]) -> Option<(u16, u16, u8, u16)> {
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
/// hall's door (Ilona to 37,34, Kayle to 36,28) before Reese's first line; the music track The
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
        assert_eq!((ix, iz), local(engine, &client, 37, 34), "Ilona walked in");
        let (_, kx, _, kz) = npc(engine, &client, &["kayle_9639"]).expect("Kayle");
        assert_eq!((kx, kz), local(engine, &client, 36, 28), "Kayle walked in");
        let t = play(engine, &mut client, &[], 20, |e, c, t| {
            stage(e, c) == 11 && t.said("Looks like there's a guard in the room ahead.")
        });
        says(
            &t,
            &[
                "We made a blood pact, Kayle! The three of us are in this all the way.",
                "Kayle, you stay here. Guard the door.",
                "Looks like there's a guard in the room ahead.",
            ],
        );
        assert!(
            unlocked(&t.messages),
            "after the guard line: {:?}",
            t.messages
        );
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
        let (x, z) = local(engine, &client, 37, 28);
        engine.harness_telejump(client.pid, x, 1, z);
        let t = play(engine, &mut client, &[], 5, |e, c, t| {
            stage(e, c) == 12 && t.said("I'll follow you")
        });
        let damage = calls_for("npc_damage");
        set_recording(false);
        assert!(damage.iter().any(|d| d.ends_with(",1")), "{damage:?}");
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
        client.op_npc(2, nid);
        for _ in 0..60 {
            client.send(ClientProt::NoTimeout, &[]);
            settle(engine, &mut client, 1);
            if npc(engine, &client, &["lumbcat_ranger_defeated"]).is_some() {
                break;
            }
        }
        assert!(
            npc(engine, &client, &["lumbcat_ranger_defeated"]).is_some(),
            "Kayle is down"
        );
        assert_eq!(stage(engine, &client), 20);

        let t = talk(
            engine,
            &mut client,
            &["lumbcat_ranger_defeated"],
            &["No. Just give me your stuff and get out of here."],
        );
        says(&t, &["Are - are you going to kill me?"]);
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 25);
        let sling = id(engine, "obj", "lumbcat_bow");
        client.op_obj(3, kx, kz, sling);
        for _ in 0..10 {
            client.send(ClientProt::NoTimeout, &[]);
            settle(engine, &mut client, 1);
        }
        assert_eq!(held(engine, &client, "lumbcat_bow"), 1);
        // Spared, he still leaves his "always drops" (2011 wiki, Kayle, rev 539455, 17 April
        // 2011): bones and 50 bronze arrows beside the sling.
        for (name, count) in [("bronze_arrow", 50), ("bones", 1)] {
            let obj = id(engine, "obj", name);
            client.op_obj(3, kx, kz, obj);
            for _ in 0..5 {
                client.send(ClientProt::NoTimeout, &[]);
                settle(engine, &mut client, 1);
            }
            assert_eq!(held(engine, &client, name), count, "{name}");
        }
        no_script_errors(engine, "Kayle");
    });
}

#[test]
fn the_winch_opens_the_spear_walls() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_winch", 35);
        enter(engine, &mut client, 3, |e, c, _| source(e, c).is_some());
        assert!(in_square(source(engine, &client)));
        let winch = local(engine, &client, 31, 30);
        let (x, z) = local(engine, &client, 31, 31);
        engine.harness_telejump(client.pid, x, 1, z);
        settle(engine, &mut client, 2);
        let loc = id(engine, "loc", "winch_48791");
        client.op_loc(1, winch.0, winch.1, loc);
        let t = play(engine, &mut client, &[], 3, |e, c, _| stage(e, c) == 40);
        says(&t, &["You operate the winch. The gates creak open."]);
        assert_eq!(stage(engine, &client), 40);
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
            engine.cycle();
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
fn turned_to_player(engine: &Engine, client: &HarnessClient, nid: u16) -> bool {
    engine.get_npc(nid).unwrap().npc.info.face_entity == Some(client.pid + 32768)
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
            engine.cycle();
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
fn across_from_caitlin(engine: &mut Engine, name: &str) -> (HarnessClient, u16) {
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
            engine.cycle();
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
        set_recording(false);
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
            engine.cycle();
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

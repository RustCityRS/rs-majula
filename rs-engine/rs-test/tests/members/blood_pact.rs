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
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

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

#[test]
fn xenia_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_starter", 0);
        let t = talk(
            engine,
            &mut client,
            &["lumbcat_xenia_at_entrance", "xenia_11476"],
            &["What do you need help with?", "I'll help you."],
        );
        says(
            &t,
            &[
                "I'm glad you've come by. I need some help.",
                "I knew you would!",
            ],
        );
        assert_eq!(stage(engine, &client), 10);
        no_script_errors(engine, "start");
    });
}

#[test]
fn the_entrance_plays_the_cutscene_in_a_copy_of_the_catacombs() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "bp_cutscene", 10);
        let t = enter(engine, &mut client, 20, |e, c, _| stage(e, c) == 12);
        says(
            &t,
            &[
                "We made a blood pact, Kayle! The three of us are in this all the way.",
                "Kayle, you stay here. Guard the door.",
            ],
        );
        assert_eq!(stage(engine, &client), 12);
        assert!(
            in_square(source(engine, &client)),
            "{:?}",
            at(engine, &client)
        );
        no_script_errors(engine, "cutscene");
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

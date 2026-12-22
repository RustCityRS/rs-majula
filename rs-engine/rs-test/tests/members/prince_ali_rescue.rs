//! Prince Ali Rescue at 647 (`quests/quest_prince`, `areas/area_draynor`,
//! `areas/area_alkharid`): every way through each of its npcs' Talk-to at the
//! stages that change what they say, and Aggie's 2011 skin paste, which takes
//! no flour (2011 wiki, Skin paste).

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
#[cfg(since_647)]
use rs_test::talk::explore;
use rs_test::talk::{converse, talk_to};
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

/// A spawn of npc `name`: its nid, and a tile beside it that one step from
/// the npc reaches, so no wall stands between (npcs wander).
fn beside(engine: &Engine, name: &str) -> (Nid, u16, u8, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id;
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
        .find(|&(dx, dz)| {
            rsmod::can_travel(y, nx, nz, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    nx.wrapping_add_signed(dx as i16),
                    nz.wrapping_add_signed(dz as i16),
                    y,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                nx.wrapping_add_signed(dx as i16),
                nz.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or_else(|| panic!("a tile beside {name} at {nx},{nz}"));
    (nid, sx, y, sz)
}

/// Logs in beside `npc` with %princequest at `stage` and %prince_keystatus at
/// `key`, and talks to it.
fn visit(engine: &mut Engine, npc: &str, stage: i32, key: i32) -> HarnessClient {
    let quest = varp(engine, "princequest");
    let keystatus = varp(engine, "prince_keystatus");
    engine.harness_reset();
    let mut client: HarnessClient = engine
        .harness_login_returning("ali_visitor")
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    let (nid, x, y, z) = beside(engine, npc);
    // Draynor jail's guards hunt every player; a swing on the talk tick turns it into a fight.
    world::calm(engine, x, z, 12);
    engine.harness_telejump(client.pid, x, y, z);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(quest, VarValue::Int(stage));
    player.vars.set(keystatus, VarValue::Int(key));
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    talk_to(&mut client, nid);
    client
}

/// Explores every branch of `npc`'s Talk-to at `stage`, and checks each said
/// something and no script failed.
#[cfg(since_647)]
fn every_branch(engine: &mut Engine, npc: &str, stage: i32, key: i32) {
    let _ = engine.script_errors.take();
    let branches = explore(engine, |engine| visit(engine, npc, stage, key), 48);
    let errors: Vec<String> = engine
        .script_errors
        .take()
        .into_iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(
        errors.is_empty(),
        "{npc} at %princequest={stage}: {errors:?}"
    );
    assert!(!branches.is_empty());
    for branch in &branches {
        assert!(
            !branch.conversation.texts.is_empty(),
            "{npc} at %princequest={stage}, path {:?}: nothing said ({:?})",
            branch.path,
            branch.conversation.messages
        );
    }
}

/// Each npc before the quest, at the stages its lines turn on, and after it.
/// One test per npc, so they run in parallel.
#[cfg(since_647)]
fn answers_every_branch(npc: &'static str, stages: &'static [i32]) {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(move |engine| {
        for &stage in stages {
            every_branch(engine, npc, stage, 0);
        }
        // Osman and Leela with the key made, and claimed.
        if npc == "npc_5282" || npc == "leela_child" {
            for key in [1, 2] {
                every_branch(engine, npc, 20, key);
            }
        }
    });
}

#[cfg(since_647)]
#[test]
fn hassan_answers_every_branch() {
    answers_every_branch("hassan", &[0, 10, 20, 30, 110]);
}

/// Osman is 2011's multi-npc 5282, shown as osman (924).
#[cfg(since_647)]
#[test]
fn osman_answers_every_branch() {
    answers_every_branch("npc_5282", &[0, 10, 20, 30, 110]);
}

#[cfg(since_647)]
#[test]
fn leela_answers_every_branch() {
    answers_every_branch("leela_child", &[0, 20, 30, 40, 110]);
}

#[cfg(since_647)]
#[test]
fn ned_answers_every_branch() {
    answers_every_branch("ned", &[0, 20, 110]);
}

#[cfg(since_647)]
#[test]
fn aggie_answers_every_branch() {
    answers_every_branch("aggie", &[0, 20]);
}

#[cfg(since_647)]
#[test]
fn joe_answers_every_branch() {
    answers_every_branch("joe_916", &[0, 30, 40]);
}

/// Once tied up (50 on), Keli only shouts over her head and sets her guard on
/// the player (2011 wiki, Prince Ali Rescue): no dialogue.
#[cfg(since_647)]
#[test]
fn lady_keli_answers_every_branch() {
    answers_every_branch("lady_keli", &[0, 20, 30]);
}

#[cfg(since_647)]
#[test]
fn prince_ali_answers_every_branch() {
    answers_every_branch("prince_ali", &[0, 50]);
}

#[cfg(since_647)]
#[test]
fn jailguard_answers_every_branch() {
    answers_every_branch("jailguard", &[0]);
}

#[cfg(since_647)]
#[test]
fn borderguard_answers_every_branch() {
    answers_every_branch("borderguard1", &[0, 110]);
}

/// 2011's skin paste is ash, water and redberries: Aggie makes it with no
/// pot of flour (2011 wiki, Skin paste and Aggie).
/// 2011's rescue opener is "Prince, I come to rescue you." (2011 recordings
/// ZO3Fg8GlItE 2011-01-05 and I7lbQxahe_w 2011-04-22).
#[cfg(before_742)]
#[cfg(since_647)]
#[test]
fn prince_ali_hears_the_2011_rescue_line() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        // 50: ^prince_tied_keli, the only stage he is rescued at.
        let mut client = visit(engine, "prince_ali", 50, 0);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(
            talk.said("Prince, I come to rescue you."),
            "{:?}",
            talk.texts
        );
    });
}

#[test]
fn aggie_mixes_skin_paste_without_flour() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let (ashes, berries, water, paste) = (
            obj(engine, "ashes"),
            obj(engine, "redberries"),
            obj(engine, "bucket_water"),
            obj(engine, "skinpaste"),
        );
        let _ = engine.script_errors.take();
        let mut client = visit(engine, "aggie", 20, 0);
        let player = engine.harness_player_mut(client.pid).unwrap();
        let pack = player.invs.get_mut(&backpack).unwrap();
        pack.set(0, ashes, 1);
        pack.set(1, berries, 1);
        pack.set(2, water, 1);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Could you think of a way to make skin paste?",
                "Yes please. Mix me some skin paste.",
            ],
            300,
        );
        assert_eq!(talk.unanswered, None, "{:?}", talk.texts);
        assert!(
            talk.said("You hand the ash, water and redberries to Aggie."),
            "{:?}",
            talk.texts
        );
        let pack = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&backpack)
            .unwrap();
        assert_eq!(pack.total(paste), 1);
        for o in [ashes, berries, water] {
            assert_eq!(pack.total(o), 0, "Aggie keeps {o}");
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// 2011's Make-dyes (cache 786 op3; the 2011-04-22 recording, YouTube I7lbQxahe_w,
/// 186.8-191.2s): a menu titled "What dye do you want Aggie to make for you?" with each dye's
/// price, "Could you make me some yellow dye, please?", and the dye at once.
#[test]
fn aggie_makes_dyes_from_her_2011_menu() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let (coins, onion, yellow) = (
            obj(engine, "coins"),
            obj(engine, "onion"),
            obj(engine, "yellowdye"),
        );
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient =
            engine.harness_login_returning("aggie_dyes").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        let (nid, x, y, z) = beside(engine, "aggie");
        engine.harness_telejump(client.pid, x, y, z);
        let pack = engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&backpack)
            .unwrap();
        pack.set(0, coins, 5);
        pack.set(1, onion, 2);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        client.op_npc(3, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Yellow dye (requires 5 coins and 2 onions)."],
            200,
        );
        assert_eq!(talk.unanswered, None, "{:?}", talk.texts);
        for line in [
            "What dye do you want Aggie to make for you?",
            "Red dye (requires 5 coins and 3 lots of redberries).",
            "Blue dye (requires 5 coins and 2 woad leaves).",
            "Could you make me some yellow dye, please?",
            "You hand the onions and payment to Aggie. Aggie produces a yellow bottle and hands it to you.",
        ] {
            assert!(talk.said(line), "2011 shows {line:?}; {:?}", talk.texts);
        }
        let pack = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&backpack)
            .unwrap();
        assert_eq!(pack.total(yellow), 1, "the yellow dye");
        assert_eq!((pack.total(coins), pack.total(onion)), (0, 0), "paid");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Ned's 2011 menus (2011-04-22 recording, YouTube I7lbQxahe_w, 209.7-219.4s): the first is
/// titled "Choose an option:", the decline reads "No thanks, Ned, I don't need any.", and the
/// wool menu offers "How about some sort of a wig?".
#[test]
fn ned_offers_2011s_menus() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let mut client = visit(engine, "ned", 20, 0);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Ned, could you make other things from wool?",
                "How about some sort of a wig?",
            ],
            200,
        );
        assert_eq!(talk.unanswered, None, "{:?}", talk.texts);
        for line in [
            "Choose an option:",
            "No thanks, Ned, I don't need any.",
            "I am sure I can. What are you thinking of?",
            "How about some sort of a wig?",
            "Well... That's an interesting thought. Yes, I think I could do something. Give me 3 balls of wool and I might be able to do it.",
        ] {
            assert!(talk.said(line), "2011 shows {line:?}; {:?}", talk.texts);
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// 742's jail: Prince Ali's cell door is its cache's `cell_door` (loc 3436) on 289's tile
/// (maps/l48_50.jm2 51,43, its north edge). 647's jail is build 645's, with 289's `alidoor`
/// (tests/draynor_647.rs).
#[cfg(since_742)]
const ALI_DOOR: (u16, u16) = (3123, 3243);
#[cfg(since_742)]
const ALI_CORRIDOR: (u16, u16) = (3123, 3244);
#[cfg(since_742)]
const ALI_CELL: (u16, u16) = (3123, 3243);

#[cfg(since_742)]
fn cell_door_said(
    engine: &mut Engine,
    client: &mut HarnessClient,
    key: Option<u16>,
    at: (u16, u16),
) -> Vec<String> {
    let loc = engine
        .cache
        .locs
        .get_by_debugname("cell_door")
        .expect("loc.pack names cell_door")
        .id;
    match key {
        Some(slot) => client.op_loc_t(
            at.0,
            at.1,
            loc,
            rs_test::names::BACKPACK,
            slot,
            obj(engine, "princeskey"),
        ),
        None => client.op_loc(1, at.0, at.1, loc),
    }
    let mut said = Vec::new();
    for _ in 0..8 {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

#[cfg(since_742)]
fn coord_of(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// 289's alidoor rules on 2011's door: locked from the corridor; the bronze key opens it only once
/// Lady Keli is tied up; from inside it opens without a key.
#[cfg(since_742)]
#[test]
fn the_cell_door_opens_with_the_key_once_keli_is_gone() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let quest = varp(engine, "princequest");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let key = obj(engine, "princeskey");
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("ali_door").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        world::calm(engine, ALI_CORRIDOR.0, ALI_CORRIDOR.1, 12);
        engine.harness_telejump(client.pid, ALI_CORRIDOR.0, 0, ALI_CORRIDOR.1);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(quest, VarValue::Int(40));
        player.invs.get_mut(&inv).unwrap().set(0, key, 1);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();

        let said = cell_door_said(engine, &mut client, None, ALI_DOOR);
        assert!(said.iter().any(|m| m == "The door is locked."), "{said:?}");
        assert_eq!(coord_of(engine, &client), ALI_CORRIDOR);

        // Joe is drunk but Keli still stands guard.
        let said = cell_door_said(engine, &mut client, Some(0), ALI_DOOR);
        assert!(
            said.iter().any(
                |m| m == "You'd better get rid of Lady Keli before trying to go through there."
            ),
            "{said:?}"
        );
        assert_eq!(coord_of(engine, &client), ALI_CORRIDOR);

        // Keli tied up with a rope (quest_prince.rs2's [opnpcu,lady_keli] deletes her).
        let rope = obj(engine, "rope");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(1, rope, 1);
        let (nid, x, y, z) = beside(engine, "lady_keli");
        engine.harness_telejump(client.pid, x, y, z);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        client.op_npc_t(nid, rs_test::names::BACKPACK, 1, rope);
        let t = converse(engine, &mut client, &[], 60);
        assert!(
            t.said("You overpower Keli, tie her up, and put her in a cupboard."),
            "{:?}",
            t.texts
        );
        engine.harness_telejump(client.pid, ALI_CORRIDOR.0, 0, ALI_CORRIDOR.1);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        let said = cell_door_said(engine, &mut client, Some(0), ALI_DOOR);
        assert!(said.iter().any(|m| m == "You unlock the door."), "{said:?}");
        assert_eq!(coord_of(engine, &client), ALI_CELL, "into the cell");

        // Out again needs no key.
        for _ in 0..4 {
            engine.cycle();
        }
        client.packets();
        let _ = cell_door_said(engine, &mut client, None, ALI_DOOR);
        assert_eq!(coord_of(engine, &client), ALI_CORRIDOR, "back out");
        assert!(engine.script_errors.take().is_empty());
    });
}

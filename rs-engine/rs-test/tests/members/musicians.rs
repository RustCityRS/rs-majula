//! The resting musicians (general/scripts/musician.rs2): Talk-to's every
//! branch, the ghostly piper without a ghostspeak amulet, Listen-to's rest by
//! the music, the run orb's Rest, and what ends a rest.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::{converse, explore, talk_to};
use rs_ver::TypeId;

/// The run orb's background (topstat_run:run_background, 750:1).
const RUN_ORB: i32 = (750 << 16) | 1;
const NO_SLOT: u16 = 0xFFFF;

/// The nearest spawn of npc `name`: its nid, and a walkable tile beside it.
fn beside(engine: &Engine, name: &str) -> (u16, u16, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {name}"));
    (nid, sx, sz)
}

fn varp(engine: &Engine, name: &str) -> u16 {
    engine.cache.varps.get_by_debugname(name).unwrap().id.g2()
}

fn option_run(engine: &Engine, client: &HarnessClient) -> i32 {
    let id = varp(engine, "option_run");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

/// A fresh player standing beside `npc`, settled.
fn at(engine: &mut Engine, npc: &str) -> (HarnessClient, u16) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("musician_listener")
        .expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    let (nid, x, z) = beside(engine, npc);
    engine.harness_telejump(client.pid, x, 0, z);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn cycles(engine: &mut Engine, n: usize) {
    for _ in 0..n {
        engine.cycle();
    }
}

/// Run energy gained over `ticks` ticks, from empty.
fn gain(engine: &mut Engine, client: &HarnessClient, ticks: usize) -> i32 {
    engine.harness_player_mut(client.pid).unwrap().runenergy = 0;
    cycles(engine, ticks);
    engine.harness_player(client.pid).unwrap().runenergy as i32
}

/// Talk-to on the Lumbridge castle musician opens with 2011's menu, and
/// "Who are you?" gets the musician's answer.
#[test]
fn talk_to_the_musician_says_who_he_is() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at(engine, "rest_musician_lumbridge_castle");
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &["Who are you?"], 60);
        assert!(said.said("Me? I'm a musician!"), "{:?}", said.texts);
        assert!(
            said.said("selling oil extracted from snakes"),
            "{:?}",
            said.texts
        );
    });
}

/// Every branch of every musician's Talk-to says something, with no script
/// error.
#[test]
fn every_musician_answers_every_branch() {
    runner::on_loaded_engine(|engine| {
        for npc in [
            "rest_musician_lumbridge_castle",
            "rest_musician_draynor",
            "rest_musician_wilderness_west",
            "goblin_musician",
            "elf_musician",
        ] {
            let _ = engine.script_errors.take();
            let branches = explore(
                engine,
                |engine| {
                    let (mut client, nid) = at(engine, npc);
                    talk_to(&mut client, nid);
                    client
                },
                24,
            );
            let errors: Vec<String> = engine
                .script_errors
                .take()
                .into_iter()
                .map(|e| format!("{e:?}"))
                .collect();
            assert!(errors.is_empty(), "{npc}: {errors:?}");
            assert!(branches.len() > 1, "{npc}: no menu");
            for branch in &branches {
                assert!(
                    !branch.conversation.texts.is_empty(),
                    "{npc}, path {:?}: nothing said",
                    branch.path
                );
            }
        }
    });
}

/// Without a ghostspeak amulet the ghostly piper only moans.
#[test]
fn the_ghostly_piper_moans_without_ghostspeak() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at(engine, "rest_musician_wilderness_north");
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &[], 40);
        assert!(said.said("Woo, wooo. Woooo."), "{:?}", said.texts);
    });
}

/// Listen-to sits the player down by the music (%option_run 4), and run
/// energy comes back faster than plain rest (3), which beats standing.
#[test]
fn listening_rests_faster_than_resting() {
    runner::on_loaded_engine(|engine| {
        let (client, _) = at(engine, "rest_musician_lumbridge_castle");
        let standing = gain(engine, &client, 50);

        let (mut client2, nid) = at(engine, "rest_musician_lumbridge_castle");
        client2.op_npc(3, nid);
        cycles(engine, 3);
        assert_eq!(option_run(engine, &client2), 4);
        let musician = gain(engine, &client2, 50);

        // The orb's Rest, well away from any musician.
        let (mut client3, _) = at(engine, "rest_musician_lumbridge_castle");
        let p = engine.harness_player(client3.pid).unwrap().pathing.coord;
        engine.harness_telejump(client3.pid, p.x() + 8, 0, p.z());
        cycles(engine, 2);
        client3.if_button(2, RUN_ORB, NO_SLOT, TypeId::NULL);
        cycles(engine, 2);
        assert_eq!(option_run(engine, &client3), 3);
        let rest = gain(engine, &client3, 50);

        assert!(rest > standing, "rest {rest} vs standing {standing}");
        assert!(musician > rest, "musician {musician} vs rest {rest}");
    });
}

/// Walking ends the rest and gives the run orb back its mode; clicking the
/// orb's toggle while resting does nothing.
#[test]
fn walking_ends_the_rest() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at(engine, "rest_musician_lumbridge_castle");
        client.op_npc(3, nid);
        cycles(engine, 3);
        assert_eq!(option_run(engine, &client), 4);

        client.if_button(1, RUN_ORB, NO_SLOT, TypeId::NULL);
        cycles(engine, 2);
        assert_eq!(
            option_run(engine, &client),
            4,
            "the toggle does nothing while resting"
        );

        let p = engine.harness_player(client.pid).unwrap().pathing.coord;
        client.move_gameclick(p.x() + 3, p.z());
        cycles(engine, 4);
        assert_eq!(option_run(engine, &client), 0);
        let before = engine.harness_player(client.pid).unwrap().runenergy;
        cycles(engine, 10);
        let after = engine.harness_player(client.pid).unwrap().runenergy;
        // Plain standing regen at agility 1 is 8 a tick: no rest bonus left.
        assert!(after - before <= 80, "{before} -> {after}");
    });
}

/// Talking to the musician does not end the rest (Rest, revid 549877,
/// 2011-04-29: "you can't do anything else while you're resting, other than
/// talk").
#[test]
fn talking_keeps_the_rest() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at(engine, "rest_musician_lumbridge_castle");
        client.op_npc(3, nid);
        cycles(engine, 3);
        assert_eq!(option_run(engine, &client), 4);
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &["Who are you?"], 60);
        assert!(said.said("Me? I'm a musician!"), "{:?}", said.texts);
        assert_eq!(option_run(engine, &client), 4, "talking ended the rest");
    });
}

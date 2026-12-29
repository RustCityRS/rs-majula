//! The resting musicians (general/scripts/musician.rs2): Talk-to's every
//! branch, the ghostly piper without a ghostspeak amulet, Listen-to's rest by
//! the music, the run orb's Rest, and what ends a rest.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_grid::CoordGrid;
use rs_test::runner;
use rs_test::talk::{converse, explore, talk_to};
use rs_ver::TypeId;

/// The run orb's background (topstat_run:run_background, 750:1).
const RUN_ORB: i32 = (750 << 16) | 1;
const NO_SLOT: u16 = 0xFFFF;

/// The nearest spawn of npc `name`: its nid, and a walkable tile beside it.
fn beside(engine: &Engine, name: &str) -> (Nid, u16, u16) {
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
fn at(engine: &mut Engine, npc: &str) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("musician_listener")
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let (nid, x, z) = beside(engine, npc);
    engine.harness_telejump(client.pid, x, 0, z);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn cycles(engine: &mut Engine, n: usize) {
    for _ in 0..n {
        engine.tick();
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

/// Ten ticks' rest gives ten times the tick's total, however much the engine's
/// own regen adds on top of it: here up to 20 a tick more than it does.
#[test]
fn a_rest_gives_its_total_whatever_the_engine_adds() {
    runner::on_loaded_engine(|engine| {
        for extra in [20, 7, 0] {
            let (mut client, nid) = at(engine, "rest_musician_lumbridge_castle");
            let pid = client.pid;
            engine.harness_player_mut(pid).unwrap().runenergy = 0;
            client.op_npc(3, nid);
            let energy = |engine: &Engine| i32::from(engine.harness_player(pid).unwrap().runenergy);
            let tick = |engine: &mut Engine| {
                engine.tick();
                engine.harness_player_mut(pid).unwrap().runenergy += extra;
            };
            let mut before = energy(engine);
            for _ in 0..6 {
                tick(engine);
                let now = energy(engine);
                assert!(now - before <= 228 + 50, "jumped {before} -> {now}");
                before = now;
            }
            assert_eq!(option_run(engine, &client), 4);
            for _ in 0..10 {
                tick(engine);
            }
            // 228 a tick by a musician at agility 1.
            assert_eq!(energy(engine) - before, 2280, "extra {extra}");

            // Energy lost while resting isn't given back.
            engine.harness_player_mut(pid).unwrap().runenergy = 0;
            engine.tick();
            assert!(energy(engine) <= 228 + 50, "{}", energy(engine));

            // Standing up, he gets the engine's regen alone.
            let p = coord(engine, &client);
            client.move_gameclick(p.x() + 3, p.z());
            let before = energy(engine);
            engine.tick();
            assert!(energy(engine) - before <= 50, "{before}");
        }
    });
}

/// Run energy stops at 100%.
#[test]
fn a_rest_stops_at_full_energy() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at(engine, "rest_musician_lumbridge_castle");
        engine.harness_player_mut(client.pid).unwrap().runenergy = 9_000;
        client.op_npc(3, nid);
        cycles(engine, 12);
        assert_eq!(option_run(engine, &client), 4);
        assert_eq!(engine.harness_player(client.pid).unwrap().runenergy, 10_000);
    });
}

/// The render anims (BAS) a seated player has (musician.rs2's rest_start).
const SEATED: [u16; 3] = [1549, 1550, 1551];

/// The seqs that stand him up from them.
const STAND_UPS: [&str; 3] = ["5748", "11788", "2921"];

fn seated(engine: &Engine, client: &HarnessClient) -> bool {
    let info = &engine.harness_player(client.pid).unwrap().info;
    info.readyanim.is_some_and(|bas| SEATED.contains(&bas.g2()))
}

fn coord(engine: &Engine, client: &HarnessClient) -> CoordGrid {
    engine.harness_player(client.pid).unwrap().pathing.coord
}

/// Cycles until the player leaves `from`, and checks that he was seated until
/// then and stood, with the orb back at `orb`, on the tick of the first step.
fn stands_on_the_first_step(
    engine: &mut Engine,
    client: &HarnessClient,
    from: CoordGrid,
    orb: i32,
) {
    for _ in 0..4 {
        assert!(seated(engine, client), "stood before he moved");
        engine.tick();
        if coord(engine, client) != from {
            assert_eq!(option_run(engine, client), orb, "the orb still rests");
            assert!(!seated(engine, client), "he walks in the seated pose");
            return;
        }
    }
    panic!("he never set off");
}

/// A click to walk stands the player up where he sits, with the pose's
/// standing-up seq on a tick with no step (a step would cut it off at once),
/// and he sets off the tick after and arrives where he clicked: a recording of
/// 2009-06-13 (5RgtBEdrWkk, 123.2-125.2 s).
#[test]
fn a_walk_stands_him_up_a_tick_before_the_first_step() {
    runner::on_loaded_engine(|engine| {
        for orb in [0, 1] {
            let (mut client, nid) = at(engine, "rest_musician_lumbridge_castle");
            if orb == 1 {
                engine.harness_player_mut(client.pid).unwrap().runenergy = 10_000;
                client.if_button(1, RUN_ORB, NO_SLOT, TypeId::NULL);
                cycles(engine, 2);
            }
            assert_eq!(option_run(engine, &client), orb);
            client.op_npc(3, nid);
            cycles(engine, 4);
            assert_eq!(option_run(engine, &client), 4);

            let from = coord(engine, &client);
            let there = [(4, 0), (-4, 0), (0, 4), (0, -4)]
                .into_iter()
                .map(|(dx, dz)| {
                    (
                        from.x().wrapping_add_signed(dx),
                        from.z().wrapping_add_signed(dz),
                    )
                })
                .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
                .expect("a walkable tile 4 squares off");
            set_recording(true);
            forget_calls();
            client.move_gameclick(there.0, there.1);
            cycles(engine, 1);
            assert_eq!(coord(engine, &client), from, "he rises on the spot");
            let anims = calls_for("anim");
            assert!(
                anims.len() == 1 && STAND_UPS.contains(&anims[0].as_str()),
                "the standing-up seq: {anims:?}"
            );
            assert_eq!(option_run(engine, &client), orb, "the orb still rests");
            assert!(!seated(engine, &client));
            cycles(engine, 1);
            assert_ne!(coord(engine, &client), from, "he sets off the tick after");
            cycles(engine, 12);
            let now = coord(engine, &client);
            assert_eq!((now.x(), now.z()), there, "he arrives where he clicked");
            assert_eq!(option_run(engine, &client), orb);
            assert!(!seated(engine, &client));
        }
    });
}

/// Listen-to stops 3 squares off, and Talk-to from there, which has to walk,
/// ends the rest on its first step too.
#[test]
fn listen_to_stops_three_squares_off_and_an_op_that_walks_stands_him_up() {
    runner::on_loaded_engine(|engine| {
        let mut tried = 0;
        for (dx, dz) in [(7, 0), (-7, 0), (0, 7), (0, -7)] {
            let (mut client, nid) = at(engine, "rest_musician_lumbridge_castle");
            let npc = engine.npc_list.npcs[nid.index()].as_ref().unwrap();
            let m = npc.npc.pathing.coord;
            let (x, z) = (m.x().wrapping_add_signed(dx), m.z().wrapping_add_signed(dz));
            if rsmod::is_flagged(x, z, 0, 0x100 | 0x200000) {
                continue;
            }
            engine.harness_telejump(client.pid, x, 0, z);
            cycles(engine, 3);
            client.op_npc(3, nid);
            let mut waited = 0;
            while option_run(engine, &client) != 4 && waited < 30 {
                engine.tick();
                waited += 1;
            }
            assert!(waited < 30, "({dx}, {dz}): never sat down");
            let from = coord(engine, &client);
            let off = m.x().abs_diff(from.x()).max(m.z().abs_diff(from.z()));
            assert_eq!(off, 3, "({dx}, {dz})");

            cycles(engine, 2);
            talk_to(&mut client, nid);
            stands_on_the_first_step(engine, &client, from, 0);
            tried += 1;
        }
        assert!(tried >= 2, "only {tried} directions are open");
    });
}

/// Being moved off the square (a teleport) ends the rest, and a click on the
/// player's own square doesn't.
#[test]
fn a_teleport_ends_the_rest_and_his_own_square_does_not() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = at(engine, "rest_musician_lumbridge_castle");
        client.op_npc(3, nid);
        cycles(engine, 4);
        let from = coord(engine, &client);
        client.move_gameclick(from.x(), from.z());
        cycles(engine, 3);
        assert_eq!(option_run(engine, &client), 4);
        assert!(seated(engine, &client));

        engine.harness_telejump(client.pid, 3222, 0, 3218);
        cycles(engine, 2);
        assert_eq!(option_run(engine, &client), 0);
        assert!(!seated(engine, &client));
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
        // Nor does it leave a mark that a later tick takes for a walk.
        for _ in 0..2 {
            talk_to(&mut client, nid);
            cycles(engine, 3);
            assert_eq!(option_run(engine, &client), 4, "talking ended the rest");
            assert!(seated(engine, &client));
        }
    });
}

// ── What else ends a rest ──────────────────────────────────────────────────

use rs_test::names::BACKPACK;
#[cfg(before_742)]
use rs_test::names::com;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

/// A walkable tile beside the tile (x, z).
fn next_to(x: u16, z: u16) -> (u16, u16) {
    [(0, -1), (0, 1), (1, 0), (-1, 0)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside it")
}

/// A fresh player on (x, z), resting alone by the run orb.
fn resting_on(engine: &mut Engine, x: u16, z: u16) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("musician_listener")
        .expect("login");
    cycles(engine, 10);
    engine.harness_telejump(client.pid, x, 0, z);
    cycles(engine, 3);
    client.if_button(2, RUN_ORB, NO_SLOT, TypeId::NULL);
    cycles(engine, 4);
    client.packets();
    assert_eq!(option_run(engine, &client), 3, "he is resting");
    assert!(seated(engine, &client));
    client
}

fn rested_through(engine: &Engine, client: &HarnessClient) -> bool {
    option_run(engine, client) >= 3 && seated(engine, client)
}

fn stood_up(engine: &Engine, client: &HarnessClient) -> bool {
    option_run(engine, client) < 3 && !seated(engine, client)
}

/// A teleport leaves no seated animation playing at the new square: the last
/// anim the player is given is the clearing one.
#[test]
fn a_teleport_clears_the_seated_animation() {
    runner::on_loaded_engine(|engine| {
        let client = resting_on(engine, 3222, 3218);
        set_recording(true);
        forget_calls();
        engine.harness_telejump(client.pid, 3200, 0, 3200);
        cycles(engine, 4);
        assert!(stood_up(engine, &client));
        assert_eq!(
            calls_for("anim").last().map(String::as_str),
            Some("-1"),
            "{:?}",
            calls_for("anim")
        );
    });
}

/// A teleport spell keeps its own animations: its landing anim is the last.
#[cfg(before_742)]
#[test]
fn a_teleport_spell_keeps_its_landing_animation() {
    runner::on_loaded_engine(|engine| {
        let mut client = resting_on(engine, 3222, 3218);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let runes = [("firerune", 1), ("airrune", 3), ("lawrune", 1)];
        let ids: Vec<_> = runes
            .iter()
            .map(|(n, _)| engine.cache.objs.get_by_debugname(n).unwrap().id)
            .collect();
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[6] = 25;
        player.stats.levels[6] = 25;
        let backpack = player.invs.get_mut(&inv).unwrap();
        for (slot, (&obj, (_, n))) in ids.iter().zip(&runes).enumerate() {
            backpack.set(slot as u16, obj, *n);
        }
        cycles(engine, 1);
        set_recording(true);
        forget_calls();
        client.if_button(1, com("magic:sb12"), u16::MAX, TypeId::NULL);
        cycles(engine, 12);
        let at = coord(engine, &client);
        assert!(at.x() > 3000 && at.z() > 3400, "he did not teleport: {at:?}");
        assert!(stood_up(engine, &client), "{:?}", calls_for("anim"));
        let anims = calls_for("anim");
        assert_ne!(anims.last().map(String::as_str), Some("-1"), "{anims:?}");
    });
}

/// Attacking an adjacent npc ends the rest.
#[test]
fn attacking_ends_the_rest() {
    runner::on_loaded_engine(|engine| {
        let (nid, x, z) = beside(engine, "man");
        let mut client = resting_on(engine, x, z);
        client.op_npc(2, nid);
        cycles(engine, 4);
        assert!(stood_up(engine, &client), "attack: rested through");
    });
}

/// Climbing an adjacent ladder ends the rest.
#[test]
fn climbing_ends_the_rest() {
    runner::on_loaded_engine(|engine| {
        let (x, z) = next_to(3539, 3543);
        let mut client = resting_on(engine, x, z);
        let ladder = engine.cache.locs.get_by_debugname("ladder").unwrap().id;
        client.op_loc(1, 3539, 3543, ladder);
        cycles(engine, 6);
        assert_eq!(coord(engine, &client).y(), 1, "he did not climb");
        assert!(stood_up(engine, &client), "ladder: rested through");
    });
}

/// Taking the stairs ends the rest.
#[test]
fn taking_the_stairs_ends_the_rest() {
    runner::on_loaded_engine(|engine| {
        let (x, z) = next_to(3230, 3205);
        let mut client = resting_on(engine, x, z);
        let stairs = engine.cache.locs.get_by_debugname("stairs_45483").unwrap().id;
        client.op_loc(1, 3230, 3205, stairs);
        cycles(engine, 6);
        assert_ne!(coord(engine, &client).y(), 0, "he did not climb");
        assert!(stood_up(engine, &client), "stairs: rested through");
    });
}

/// Opening an adjacent door ends the rest.
#[test]
fn opening_a_door_ends_the_rest() {
    runner::on_loaded_engine(|engine| {
        let (x, z) = next_to(3207, 3217);
        let mut client = resting_on(engine, x, z);
        let door = engine
            .cache
            .locs
            .get_by_debugname("hundred_lumbridge_door")
            .unwrap()
            .id;
        forget_calls();
        client.op_loc(1, 3207, 3217, door);
        cycles(engine, 4);
        assert!(!calls_for("loc_change").is_empty(), "the door did not open");
        assert!(stood_up(engine, &client), "door: rested through");
    });
}

/// Taking an item from the square he sits on ends the rest.
#[test]
fn taking_an_item_ends_the_rest() {
    runner::on_loaded_engine(|engine| {
        let mut client = resting_on(engine, 3222, 3218);
        let bones = engine.cache.objs.get_by_debugname("bones").unwrap().id;
        engine.harness_add_obj(3222, 0, 3218, bones, 1);
        cycles(engine, 1);
        client.op_obj(3, 3222, 3218, bones);
        cycles(engine, 4);
        assert!(stood_up(engine, &client), "take: rested through");
    });
}

/// Using an inventory item ends the rest (Rest 549877: anything but talking).
/// Every backpack op goes through ~handle_inv_button, which ends it.
#[test]
fn using_an_item_ends_the_rest() {
    runner::on_loaded_engine(|engine| {
        let mut client = resting_on(engine, 3222, 3218);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let bones = engine.cache.objs.get_by_debugname("bones").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, bones, 1);
        cycles(engine, 1);
        // Examining one does not.
        client.if_button(10, BACKPACK, 0, bones);
        cycles(engine, 2);
        assert!(rested_through(engine, &client), "examine ended the rest");
        client.if_button(1, BACKPACK, 0, bones);
        cycles(engine, 4);
        assert!(stood_up(engine, &client), "item: rested through");
    });
}

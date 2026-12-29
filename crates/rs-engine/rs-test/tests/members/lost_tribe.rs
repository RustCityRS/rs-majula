//! The Lost Tribe at 647 (`quests/quest_lost_tribe`): Sigmund starts it in the Lumbridge
//! castle once Goblin Diplomacy and Rune Mysteries are done and Mining 17, Agility 13 and
//! Thieving 13 are met; the quest is %lost_tribe, varp 465 bits 0-10. Lines from the
//! wiki transcript (oldid 6655700).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// A spawn of npc `name`: its nid, and a tile beside it one step from it reaches.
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

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(465)
        .as_int()
        & 0x7ff
}

fn setup(engine: &mut Engine, name: &str, ready: bool) -> (HarnessClient, Nid) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let (nid, x, y, z) = beside(engine, "lost_tribe_sigmund");
    engine.harness_telejump(client.pid, x, y, z);
    if ready {
        let player = engine.harness_player_mut(client.pid).unwrap();
        let gobdip = player.vars.get(62).as_int();
        player.vars.set(62, VarValue::Int((gobdip & !0x3f) | 6));
        player.vars.set(63, VarValue::Int(6));
        for stat in [14usize, 16, 17] {
            player.stats.levels[stat] = 60;
            player.stats.base_levels[stat] = 60;
            player.stats.xp[stat] = 273_742;
        }
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

#[test]
fn lost_tribe_starts_with_sigmund() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = setup(engine, "lost_tribe_a", true);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Do you have any quests for me?"],
            400,
        );
        assert!(
            talk.said("There was recently some damage to the castle cellar"),
            "{:?}",
            talk.texts
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(178),
            "the quest-start window is open; {:?}",
            talk.texts
        );
        client.if_button(1, (178 << 16) | 73, 0xFFFF, TypeId::NULL);
        let after = converse(engine, &mut client, &[], 12);
        assert_eq!(
            stage(engine, &client),
            1,
            "{:?} then {:?}; raw {} open {} errors {}",
            talk.texts,
            after.texts,
            engine
                .harness_player(client.pid)
                .unwrap()
                .vars
                .get(465)
                .as_int(),
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(178),
            rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors)
        );
    });
}

#[test]
fn lost_tribe_refuses_without_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = setup(engine, "lost_tribe_b", false);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Do you have any quests for me?"],
            400,
        );
        assert!(
            talk.said("You do not meet all of the requirements"),
            "{:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn lost_tribe_completes_with_the_treaty() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("lost_tribe_c").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        let (nid, x, y, z) = beside(engine, "lost_tribe_mistag");
        engine.harness_telejump(client.pid, x, y, z);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let treaty = engine.cache.objs.get_by_debugname("lost_tribe_treaty").unwrap().id;
        let ring = engine.cache.objs.get_by_debugname("ring_of_life").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        let raw = player.vars.get(465).as_int();
        player.vars.set(465, VarValue::Int((raw & !0x7ff) | 9));
        player.invs.get_mut(&inv).unwrap().set(0, treaty, 1);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 400);
        assert!(talk.said("I have a peace treaty from the Duke"), "{:?}", talk.texts);
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(stage(engine, &client), 11, "{:?}", talk.texts);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.invs.get(&inv).unwrap().total(ring), 1);
        assert_eq!(player.invs.get(&inv).unwrap().total(treaty), 0);
    });
}

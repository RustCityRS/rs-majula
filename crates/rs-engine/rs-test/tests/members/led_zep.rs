//! Enlightened Journey (led_zep), talked through as the client does: Auguste
//! (zep_piccard, npc 5049, Entrana) ends it after the flight with a bomber
//! jacket, a bomber cap and four skills' xp (rs-majula-spec 647/quests/led_zep.toml).

#![cfg(since_530)]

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

const AUGUSTE: u16 = 5049;
const MAGIC: usize = 6;

/// A player beside Auguste, with Imp Catcher at `stage` and `objs` carried.
fn visitor(engine: &mut Engine, stage: i32, objs: &[&str]) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning("zep_flyer").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == TypeId::new(AUGUSTE))
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("Auguste is spawned");
    // One step from Auguste, so no wall stands between (he wanders).
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    0,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a walkable tile beside Auguste");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let varp = engine.cache.varps.get_by_debugname("zep_var").unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<TypeId> = objs
        .iter()
        .map(|o| engine.cache.objs.get_by_debugname(o).unwrap().id)
        .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(varp.g2(), VarValue::Int(stage));
    let backpack = player.invs.get_mut(&inv).unwrap();
    for (slot, id) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, 1);
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("zep_var").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

const FARMING: usize = 19;
const CRAFTING: usize = 12;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;

#[test]
fn auguste_refuses_a_player_under_the_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0, &[]);
        talk_to(&mut client, nid);
        let _ = converse(engine, &mut client, &["I'd like to know more.", "Yes."], 40);
        assert_eq!(stage(engine, &client), 0, "not started without the levels");
    });
}

#[test]
fn auguste_rewards_the_flown_balloon() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 35, &[]);
        let before: Vec<i32> = [CRAFTING, FARMING, WOODCUTTING, FIREMAKING]
            .iter()
            .map(|&i| engine.harness_player(client.pid).unwrap().stats.xp[i] as i32)
            .collect();
        talk_to(&mut client, nid);
        let _ = converse(engine, &mut client, &[], 80);
        for _ in 0..20 {
            engine.tick();
        }
        assert_eq!(stage(engine, &client), 200, "Enlightened Journey complete");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        let id = |o: &str| engine.cache.objs.get_by_debugname(o).unwrap().id;
        assert_eq!(backpack.total(id("zep_bomber_jacket")) as i64, 1, "jacket");
        assert_eq!(backpack.total(id("zep_bomber_cap")) as i64, 1, "cap");
        for (k, (i, want)) in [
            (CRAFTING, 20000),
            (FARMING, 30000),
            (WOODCUTTING, 15000),
            (FIREMAKING, 40000),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                player.stats.xp[i] as i32 - before[k],
                want,
                "xp of stat {i}, in tenths"
            );
        }
    });
}

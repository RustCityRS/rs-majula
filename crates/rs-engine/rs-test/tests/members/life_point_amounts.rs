//! Amounts that were still in 289's hitpoints, on 647's life points (ten to a hitpoint). Every
//! amount is checked for smallness by `rs-pack`'s `small_damage_647`; these play two of them.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::PlayerStat;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::converse;
use rs_ver::TypeId;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// A player with `points` life points at (x, z).
fn player_at(engine: &mut Engine, name: &str, (x, z): (u16, u16), points: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    engine.harness_telejump(client.pid, x, 0, z);
    for _ in 0..3 {
        engine.tick();
    }
    life::set(engine.harness_player_mut(client.pid).unwrap(), points);
    client.packets();
    client
}

/// 100 life points, or half of what is left below 150 (2011 wiki, Shilo Village, revid 553209).
#[test]
fn dropping_the_locating_crystal_costs_a_hundred_life_points_or_half() {
    runner::on_loaded_engine(|engine| {
        for (name, before, lost) in [("crystal_whole", 990, 100), ("crystal_half", 120, 60)] {
            let mut client = player_at(engine, name, (3222, 3219), before);
            let crystal = id(engine, "obj", "zqcrystal");
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .invs
                .get_mut(&inv)
                .unwrap()
                .set(0, crystal, 1);
            client.if_button(8, BACKPACK, 0, crystal);
            converse(engine, &mut client, &["Yes I am sure."], 12);
            let took = before - life::get(engine, client.pid);
            // A life point of regeneration may land in between.
            assert!(
                (took - lost).abs() <= 2,
                "{name}: {took} life points, not {lost}"
            );
        }
    });
}

/// 289 fills the hitpoints at the statuette; here that is the life points, not the level.
#[test]
fn the_elid_statuette_fills_the_life_points() {
    /// The plinth of 53_45 at 34,50 and the tile beside it.
    const PLINTH: (u16, u16) = (3426, 2930);
    runner::on_loaded_engine(|engine| {
        let at = rs_test::world::beside(0, PLINTH.0, PLINTH.1).expect("a tile beside the plinth");
        let mut client = player_at(engine, "elid_pray", at, 5);
        let v = id(engine, "varp", "elid_main");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(v.g2(), VarValue::Int(60));
        engine.tick();
        let hitpoints = PlayerStat::Hitpoints as usize;
        let level = engine.harness_player(client.pid).unwrap().stats.base_levels[hitpoints];
        let plinth = id(engine, "loc", "elid_statuette_multiloc");
        client.op_loc(1, PLINTH.0, PLINTH.1, plinth);
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(life::get(engine, client.pid), i32::from(level) * 10);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(
            player.stats.levels[hitpoints], level,
            "the level is not raised"
        );
    });
}

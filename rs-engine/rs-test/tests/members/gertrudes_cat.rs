//! Gertrude's Cat at 2011 (rev 647): searching the crates for the kitten.
//!
//! Sources: 289's quest_fluffs (Gertrude's Cat, the sardine step picks a crate
//! and the search finds the kitten); the crates are 647 locs (gertrudeempty_crate,
//! l51_54.jm2), so the search is on the loc. The crate coordinates are a pick
//! of 647 crate locs (listed in the PR for Tyler).

#![cfg(all(since_647, before_742))]

use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_ver::TypeId;

/// Crate loc at square 51_54, tile 40 44.
const CRATE: (u16, u16) = (3304, 3500);
const OTHER: (u16, u16) = (3310, 3498);

fn ty(engine: &rs_engine::Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn kittens(engine: &mut rs_engine::Engine, name: &str, stage: i32, crate_xz: (u16, u16)) -> bool {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let packed = (i32::from(CRATE.0) << 14) | i32::from(CRATE.1);
    for (v, val) in [("fluffs", stage), ("fluffs_crate", packed)] {
        let id = ty(engine, "varp", v);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(id.g2(), VarValue::Int(val));
    }
    engine.cycle();
    client.packets();
    engine.harness_telejump(client.pid, crate_xz.0 + 1, 0, crate_xz.1);
    for _ in 0..2 {
        engine.cycle();
    }
    client.packets();
    let l = ty(engine, "loc", "gertrudeempty_crate");
    client.op_loc(1, crate_xz.0, crate_xz.1, l);
    let mut pk = Vec::new();
    for _ in 0..16 {
        engine.cycle();
        pk.extend(client.packets());
    }
    let said: Vec<String> = rs_engine::harness::HarnessClient::game_messages(&pk)
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    let pl = engine.harness_player(client.pid).unwrap();
    eprintln!("DIAG {name} said={said:?} pos={:?}", pl.pathing.coord);
    let o = ty(engine, "obj", "gertrudekittens");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
        > 0
}

/// The sardine step's crate holds the kitten; any other crate is empty.
#[test]
fn crate_search_finds_kitten_only_in_the_chosen_crate() {
    runner::on_loaded_engine(|engine| {
        assert!(kittens(engine, "gc_hit", 4, CRATE), "chosen crate");
        assert!(!kittens(engine, "gc_miss", 4, OTHER), "other crate");
        assert!(!kittens(engine, "gc_early", 3, CRATE), "before the sardine");
    });
}

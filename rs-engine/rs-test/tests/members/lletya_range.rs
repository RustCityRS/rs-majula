//! Lletya's two ranges cook (2011 wiki, Lletya, rev 540923: "the two ranges"). Their loc,
//! `elf_village_range`, had no cooking category in cache 786's data, so a raw fish used
//! on one did nothing.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use std::fs;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

/// A loc's id by its name in the rev's `pack/loc.pack`.
fn loc_id(name: &str) -> u16 {
    let pack = format!(
        "{}/../../{}/pack/loc.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    fs::read_to_string(pack)
        .expect("loc.pack")
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == name))
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("no loc {name}"))
}

/// Lletya's ranges (`elf_village_range`, 0_36_49_36_19 and _24 on level 1): three raw
/// shrimps used on each are cooked or burnt, as on any range.
#[test]
fn lletya_s_ranges_cook() {
    runner::on_loaded_engine(|engine| {
        let shrimps = obj(engine, "raw_shrimp");
        let cooked = obj(engine, "shrimp");
        let burnt = obj(engine, "burntfish1");
        let range = TypeId::from(loc_id("elf_village_range"));
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for z in [3155u16, 3160] {
            // The range is used from whichever open tile beside it the player's walk
            // arrives on: the first of these that cooks proves the loc cooks.
            let mut tried = Vec::new();
            let mut done = false;
            for dz in [0i32, 1, -1] {
                for dx in [3i32, 2, -1, -2, 1] {
                    let (x, tz) = ((2340 + dx) as u16, (z as i32 + dz) as u16);
                    if rsmod::is_flagged(x, tz, 1, 0x100 | 0x200000) {
                        continue;
                    }
                    engine.harness_reset();
                    let mut client = engine.harness_login_returning("lletya").expect("login");
                    engine.cycle();
                    engine.harness_telejump(client.pid, x, 1, tz);
                    let player = engine.harness_player_mut(client.pid).unwrap();
                    player.invs.get_mut(&inv).unwrap().set(0, shrimps, 1);
                    engine.cycle();
                    client.packets();
                    client.op_loc_t(2340, z, range, BACKPACK, 0, shrimps);
                    let mut said = Vec::new();
                    for _ in 0..12 {
                        engine.cycle();
                        said.extend(
                            HarnessClient::game_messages(&client.packets())
                                .into_iter()
                                .map(|(_, t)| t),
                        );
                    }
                    let backpack = engine
                        .harness_player(client.pid)
                        .unwrap()
                        .invs
                        .get(&inv)
                        .unwrap();
                    if backpack.total(shrimps) == 0 {
                        assert_eq!(backpack.total(cooked) + backpack.total(burnt), 1);
                        done = true;
                        break;
                    }
                    tried.push((x, tz, said));
                }
                if done {
                    break;
                }
            }
            assert!(done, "no tile beside the range at z={z} cooked: {tried:?}");
        }
    });
}

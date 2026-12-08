//! Dorgesh-Kaan's two kitchen ranges cook, and a raw rocktail cooks on them.
//!
//! - The south side of Dorgesh-Kaan hosts a range (2011 wiki, Dorgesh-Kaan, rev 528790,
//!   2011-05-13). Cache 786's two `dorgesh_cooking_range1` and `dorgesh_cooking_range2`
//!   locs, named "Range", stand in that kitchen (0_42_82_48_28 and 0_42_82_48_25) and had
//!   no cooking category, so a raw fish used on one did nothing.
//! - Rocktail cooks at Cooking 93 for 225 experience, and burns on a fire or range at every
//!   level but stops burning at 95 in cooking gauntlets (2011 wiki, Cooking, rev 526447, and
//!   Cooking/Burn level, rev 526485); its row's burn chances are void-634's (gap fill).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use std::fs;

const COOKING: usize = 7;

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

/// The hands slot of the `worn` inventory.
const HANDS: u16 = 9;

/// What a rocktail cooked into: the messages said, the (raw, cooked, burnt) rocktails held
/// after, the experience gained and the tile that reached the range.
struct Cooking {
    said: Vec<String>,
    held: (u32, u32, u32),
    xp: i32,
    tile: (u16, u16),
}

/// A raw rocktail used on the range `name` at (x, z) by a player of Cooking `level`, in cooking
/// gauntlets or not, from the first open tile beside it that gets to it. A refusal leaves the rocktail raw, so a case that expects one names the tile `from`.
fn cook_rocktail(
    engine: &mut Engine,
    name: &str,
    at: (u16, u16),
    level: u16,
    gauntlets: bool,
    from: Option<(u16, u16)>,
) -> Cooking {
    let raw = obj(engine, "lrc_rocktail_raw");
    let cooked = obj(engine, "lrc_rocktail_cooked");
    let burnt = obj(engine, "lrc_rocktail_burnt");
    let range = TypeId::from(loc_id(name));
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let gloves = obj(engine, "gauntlets_of_cooking");
    let mut tried = Vec::new();
    for dz in [0i32, 1, -1, 2, -2] {
        for dx in [-1i32, 2, -2, 1] {
            let (x, z) = ((at.0 as i32 + dx) as u16, (at.1 as i32 + dz) as u16);
            if rsmod::is_flagged(x, z, 0, 0x100 | 0x200000)
                || from.is_some_and(|tile| tile != (x, z))
            {
                continue;
            }
            engine.harness_reset();
            let mut client = engine.harness_login_returning("dorgesh").expect("login");
            engine.cycle();
            engine.harness_telejump(client.pid, x, 0, z);
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[COOKING] = level;
            player.stats.base_levels[COOKING] = level;
            player.invs.get_mut(&inv).unwrap().set(0, raw, 1);
            if gauntlets {
                player.invs.get_mut(&worn).unwrap().set(HANDS, gloves, 1);
            }
            let xp = player.stats.xp[COOKING];
            engine.cycle();
            client.packets();
            client.op_loc_t(at.0, at.1, range, BACKPACK, 0, raw);
            let mut said = Vec::new();
            for _ in 0..12 {
                engine.cycle();
                said.extend(
                    HarnessClient::game_messages(&client.packets())
                        .into_iter()
                        .map(|(_, t)| t),
                );
            }
            let player = engine.harness_player(client.pid).unwrap();
            let backpack = player.invs.get(&inv).unwrap();
            let held = (
                backpack.total(raw),
                backpack.total(cooked),
                backpack.total(burnt),
            );
            if held.0 == 0 || from == Some((x, z)) {
                return Cooking {
                    said,
                    held,
                    xp: player.stats.xp[COOKING] - xp,
                    tile: (x, z),
                };
            }
            tried.push((x, z, said));
        }
    }
    panic!("no tile beside {name} reached it: {tried:?}");
}

/// Both of the kitchen's ranges: a Cooking 99 player in cooking gauntlets cooks a raw rocktail
/// into a rocktail, never a burnt one, for 225 experience; without them it is cooked or burnt
/// (a rocktail burns at every level); at 92 it stays raw.
#[test]
fn dorgesh_kaan_s_ranges_cook_a_rocktail() {
    runner::on_loaded_engine(|engine| {
        for (name, at) in [
            ("dorgesh_cooking_range1", (2736u16, 5276u16)),
            ("dorgesh_cooking_range2", (2736, 5273)),
        ] {
            let done = cook_rocktail(engine, name, at, 99, true, None);
            let tile = done.tile;
            assert_eq!(done.held, (0, 1, 0), "{name} in gauntlets: {:?}", done.said);
            assert_eq!(done.xp, 2250, "{name}");

            let done = cook_rocktail(engine, name, at, 99, false, Some(tile));
            let (raw, cooked, burnt) = done.held;
            assert_eq!(raw, 0, "{name}: {:?}", done.said);
            assert_eq!(cooked + burnt, 1, "{name}: {:?}", done.said);
            assert_eq!(done.xp, 2250 * cooked as i32, "{name}: {:?}", done.said);

            let done = cook_rocktail(engine, name, at, 92, true, Some(tile));
            assert_eq!(done.held, (1, 0, 0), "{name} at 92: {:?}", done.said);
            assert_eq!(done.xp, 0, "{name} at 92");
        }
    });
}

//! 2011's town wells fill a bucket. The 2011 wiki ("Well" rev 561074, 2011-02-16) lists the free
//! ones: Al Kharid, Edgeville, Musa Point, Rimmington, Varrock (south-east), southern Falador and
//! Gunnarsgrunn ("Barbarian Village" rev 520770: "On 15 February 2011, Gunnarsgrunn got a water
//! source (well)"). A well fills a bucket through `[oplocu,_well]`, so each needs `category=well`.
//! Four are penguin-spy multilocs (`peng_spy_multi_well_*`, `loc_43096`), which show another well
//! loc: that one carries the category. 742 shows Rimmington's as `well_71861`, and places
//! `well_54639` where 647 has `fai_varrock_well` (3323,3396) and `well` (3161,3220).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;

/// Each well: its loc as placed, its tile, and where it is.
#[cfg(before_742)]
const WELLS: &[(&str, u16, u16, &str)] = &[
    (
        "peng_spy_multi_well_1_varr",
        3270,
        3406,
        "Varrock, south-east",
    ),
    ("fai_varrock_well", 3323, 3396, "east of Varrock"),
    ("peng_spy_multi_well_5_fala", 2985, 3314, "southern Falador"),
    ("well_5086", 3075, 3424, "Gunnarsgrunn"),
    ("loc_43096", 2956, 3212, "Rimmington"),
    ("peng_spy_multi_well_3_musa", 2916, 3142, "Musa Point"),
    ("fai_alkh_well", 3289, 3181, "Al Kharid"),
    ("well_26945", 3083, 3500, "Edgeville"),
];
#[cfg(since_742)]
const WELLS: &[(&str, u16, u16, &str)] = &[
    (
        "peng_spy_multi_well_1_varr",
        3270,
        3406,
        "Varrock, south-east",
    ),
    ("well_54639", 3323, 3396, "east of Varrock"),
    ("well_54639", 3161, 3220, "west of Lumbridge"),
    ("peng_spy_multi_well_5_fala", 2985, 3314, "southern Falador"),
    ("well_5086", 3075, 3424, "Gunnarsgrunn"),
    ("loc_43096", 2956, 3205, "Rimmington"),
    ("peng_spy_multi_well_3_musa", 2916, 3142, "Musa Point"),
    ("well_26945", 3083, 3500, "Edgeville"),
];

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

/// A walkable tile near `(x, z)`, nearest first.
fn beside(x: u16, z: u16) -> (u16, u16) {
    for r in 1..=3i16 {
        for dx in -r..=r {
            for dz in -r..=r {
                if dx.abs() != r && dz.abs() != r {
                    continue;
                }
                let (tx, tz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if !rsmod::is_flagged(tx, tz, 0, 0x100 | 0x200000) {
                    return (tx, tz);
                }
            }
        }
    }
    panic!("no walkable tile near {x},{z}");
}

/// Uses an empty bucket on the well and returns whether it came back full, with what the game said.
fn fill_at(engine: &mut Engine, (loc, x, z): (&str, u16, u16)) -> (bool, Vec<String>) {
    let bucket = obj(engine, "bucket_empty");
    let water = obj(engine, "bucket_water");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let loc = engine
        .cache
        .locs
        .get_by_debugname(loc)
        .unwrap_or_else(|| panic!("no loc {loc}"))
        .id;
    engine.harness_reset();
    let mut client = engine.harness_login_returning("wellwisher").expect("login");
    engine.cycle();
    let (sx, sz) = beside(x, z);
    engine.harness_telejump(client.pid, sx, 0, sz);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(0, bucket, 1);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    client.op_loc_t(x, z, loc, BACKPACK, 0, bucket);
    let mut said = Vec::new();
    for _ in 0..30 {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
        let player = engine.harness_player(client.pid).unwrap();
        if player.invs.get(&inv).unwrap().total(water) > 0 {
            return (true, said);
        }
    }
    (false, said)
}

#[test]
fn the_free_town_wells_of_2011_fill_a_bucket() {
    runner::on_loaded_engine(|engine| {
        let mut dry = Vec::new();
        for &(loc, x, z, place) in WELLS {
            let (filled, said) = fill_at(engine, (loc, x, z));
            if !filled {
                dry.push(format!("{place} ({loc} at {x},{z}): {said:?}"));
            } else {
                assert!(
                    said.iter()
                        .any(|m| m == "You fill the bucket from the well."),
                    "{place}: {said:?}"
                );
            }
        }
        assert!(dry.is_empty(), "wells that don't fill a bucket: {dry:#?}");
    });
}

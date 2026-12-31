//! Doors, gates, ladders, stairs, stiles, webs and portals that are placed on
//! the 2011 map and had no handler: each op answered "Nothing interesting
//! happens.". A player clicks a sample of every kind and something happens:
//! the loc swings or is cut, or the player ends up somewhere else.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_ver::TypeId;
use std::fs;

const ATTACK: usize = 0;
const MAGIC: usize = 6;

/// Loc name, level, x, z (from the `maps/l*.jm2` placements).
const WAYS: [(&str, u8, u16, u16); 43] = [
    ("door_45849", 0, 3245, 3501),
    ("door_45849", 0, 3273, 3429),
    ("door_45851", 0, 3273, 3428),
    ("di1_sewer_gate_left_closed", 0, 3104, 9909),
    ("di1_sewer_gate_right_closed", 0, 3104, 9910),
    ("gate_45852", 0, 3312, 3331),
    ("gate_45853", 0, 3312, 3332),
    ("gate_24369", 0, 2934, 3320),
    ("gate_24370", 0, 2933, 3320),
    ("fai_falador_castledoubledoorl", 0, 2965, 3338),
    ("edge_door_l", 0, 3101, 3509),
    ("edge_jail_wall_door_l", 0, 3112, 3514),
    (
        "area_ardougne_outdoor_fence_gate_left_closed",
        0,
        2634,
        3361,
    ),
    (
        "area_ardougne_outdoor_fence_gate_right_closed",
        0,
        2634,
        3360,
    ),
    ("area_ardougne_door1_closed_reverse", 0, 2573, 3271),
    ("magicguild_door_l", 0, 2584, 3088),
    ("magicguild_door_r", 0, 2584, 3087),
    ("ladder_24918", 0, 3478, 3500),
    ("ladder_24919", 1, 3478, 3500),
    ("ship_ladder_no_approach", 0, 2682, 3267),
    ("ship_laddertop_no_approach", 1, 2682, 3267),
    ("canafis_spiralstairs", 0, 3501, 3475),
    ("staircase_24926", 1, 3501, 3476),
    ("farming_style", 0, 3043, 3305),
    ("area_ardougne_outdoor_fence_style", 0, 2638, 3350),
    ("bigweb_slashable", 0, 2565, 3124),
    ("wiztowerportal", 2, 2596, 3087),
    ("darkwizportal", 2, 2590, 3081),
    ("thormacportal", 2, 2584, 3087),
    ("dragonkinginlever", 0, 3067, 10252),
    ("dragonkingoutlever", 0, 2273, 4680),
    ("di1_sewer_gate_member_right_closed", 0, 3131, 9918),
    ("di1_sewer_gate_member_left_closed", 0, 3132, 9918),
    ("fai_falador_double_door_l", 2, 2960, 3335),
    ("fai_falador_double_door_r", 2, 2959, 3335),
    ("fai_barbarian_large_doubledoor_l", 0, 3078, 3435),
    ("fai_barbarian_large_doubledoor_r", 0, 3079, 3435),
    ("door_4487", 0, 3428, 3535),
    ("door_4490", 0, 3429, 3535),
    ("slayer_dungeon_exit", 0, 2809, 10001),
    ("kalphite_burrow_exit", 2, 3483, 9510),
    ("kalphite_chamber_exit", 0, 3508, 9494),
    ("di2_bigweb_slashable", 0, 2654, 9766),
];

fn content(file: &str) -> String {
    let path = format!(
        "{}/../../../{}/{file}",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn id_of(pack: &str, name: &str) -> u16 {
    content(pack)
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == name))
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("647 has no {name} in {pack}"))
}

fn loc_here(engine: &Engine, id: u16, level: u8, x: u16, z: u16) -> bool {
    engine
        .zones
        .zone(x, level, z)
        .and_then(|zone| zone.get_loc(x, z, TypeId::from(id)))
        .is_some()
}

/// Clicks `op` on the loc from the tile (`x`+dx, `z`+dz). `Ok` when the loc
/// left its tile (swung), the player crossed it (a stile) or ended up far away
/// or on another level, or a web asked for a blade.
fn click_from(
    engine: &mut Engine,
    way: (&str, u8, u16, u16),
    (dx, dz): (i16, i16),
) -> Result<(), String> {
    let (name, level, x, z) = way;
    let loc = id_of("pack/loc.pack", name);
    engine.harness_reset();
    let mut client = engine.harness_login_returning("opener").expect("login");
    engine.tick();
    engine.harness_add_xp(client.pid, MAGIC, 20_000_000);
    let (sx, sz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
    engine.harness_telejump(client.pid, sx, level, sz);
    for _ in 0..4 {
        engine.tick();
    }
    client.packets();
    assert!(
        loc_here(engine, loc, level, x, z),
        "{name} is not at {level},{x},{z}"
    );
    client.op_loc(1, x, z, TypeId::new(loc));
    let mut said = Vec::new();
    for _ in 0..12 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
        if said.iter().any(|m| m == "Nothing interesting happens.") {
            return Err(format!("{said:?}"));
        }
        let c = engine
            .harness_player(client.pid)
            .expect("player")
            .pathing
            .coord;
        let moved = (c.x(), c.y(), c.z()) != (sx, level, sz);
        let swung = !loc_here(engine, loc, level, x, z);
        // Walking up to the loc is no answer: a move counts when it leaves the
        // neighbourhood or changes level, and on a stile when it crosses over.
        let far = c.y() != level || c.x().abs_diff(x) > 2 || c.z().abs_diff(z) > 2;
        let side = |px: u16, pz: u16| (px.cmp(&x), pz.cmp(&z));
        let crossed = name.ends_with("style")
            && (dx, dz) != (0, 0)
            && side(c.x(), c.z()) == (side(sx, sz).0.reverse(), side(sx, sz).1.reverse());
        let asked = said
            .iter()
            .any(|m| m == "Only a sharp blade can cut through this sticky web.");
        if swung || crossed || asked || (moved && far) {
            return Ok(());
        }
    }
    Err(format!("nothing happened; said {said:?}"))
}

#[test]
fn a_sample_of_every_way_that_was_dead_answers_the_player() {
    runner::on_loaded_engine(|engine| {
        let mut failures = Vec::new();
        for way in WAYS {
            let tries = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)];
            let mut why = Vec::new();
            if !tries
                .iter()
                .any(|&from| match click_from(engine, way, from) {
                    Ok(()) => true,
                    Err(e) => {
                        why.push(format!("from {from:?} {e}"));
                        false
                    }
                })
            {
                failures.push(format!("{way:?}: {}", why.join("; ")));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    });
}

/// The player's x after clicking the Warriors' Guild door from the street.
fn x_after_guild_door(engine: &mut Engine, attack_xp: i32) -> u16 {
    let door = id_of("pack/loc.pack", "door_15653");
    engine.harness_reset();
    let mut client = engine.harness_login_returning("opener").expect("login");
    engine.tick();
    engine.harness_add_xp(client.pid, ATTACK, attack_xp);
    engine.harness_telejump(client.pid, 2877, 0, 3542);
    for _ in 0..4 {
        engine.tick();
    }
    client.op_loc(1, 2877, 3542, TypeId::new(door));
    for _ in 0..12 {
        engine.tick();
    }
    engine
        .harness_player(client.pid)
        .expect("player")
        .pathing
        .coord
        .x()
}

#[test]
fn the_warriors_guild_door_opens_only_to_warriors() {
    runner::on_loaded_engine(|engine| {
        assert_eq!(x_after_guild_door(engine, 0), 2877, "a new player got in");
        // Attack 99 (13,034,431 xp; the harness counts in tenths).
        assert!(
            x_after_guild_door(engine, 140_000_000) < 2877,
            "99 Attack was kept out"
        );
    });
}

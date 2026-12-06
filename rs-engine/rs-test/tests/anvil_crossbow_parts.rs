//! The crossbow bolts, limbs and nails 2011's anvil adds to 289's.
//!
//! Cache 786's anvil interface (smithing_new, 300) has a slot for each: the
//! 2011 wiki (Unfinished bolts, Crossbow limbs, Nails, and each product's own
//! page, before 2011-05-23) gives their levels, the ten bolts, the pair of
//! limbs and the fifteen nails a bar makes, and the xp a bar pays.
//!
//! A bar used on Lumbridge's anvil (OPLOCT) opens the interface with each
//! product in its slot; a slot's Make 1 or Make All (IF_BUTTON1) smiths it.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_ver::TypeId;
use std::sync::Mutex;

const SMITHING: usize = 13;
const NONE: u16 = 0xFFFF;
/// Lumbridge's anvil, 2011's (loc 12692).
const ANVIL: (u16, u16, u16) = (12692, 3229, 3254);

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let item = obj(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(item)
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// The xp, in tenths, that makes level `level` (the 2011 table: the sum of
/// floor(l + 300 * 2^(l / 7)) / 4).
fn xp_for_level(level: u16) -> i32 {
    let mut points = 0.0_f64;
    for l in 1..level {
        points += (f64::from(l) + 300.0 * 2.0_f64.powf(f64::from(l) / 7.0)).floor();
    }
    ((points / 4.0).floor() as i32) * 10
}

/// Logs a smith in beside the anvil with a hammer, three of each of `bars`
/// and Smithing `level`.
fn arrive(engine: &mut Engine, name: &str, bars: &[&str], level: u16) -> HarnessClient {
    let hammer = obj(engine, "hammer");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let (sx, sz) = [(0, -1), (-1, 0), (0, 1), (1, 0), (-1, -1), (1, 1)]
        .into_iter()
        .map(|(dx, dz)| {
            (
                ANVIL.1.wrapping_add_signed(dx),
                ANVIL.2.wrapping_add_signed(dz),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the anvil");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let bars: Vec<TypeId> = bars.iter().map(|b| obj(engine, b)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    let backpack = player.invs.get_mut(&inv).unwrap();
    backpack.set(0, hammer, 1);
    for (i, bar) in bars.iter().enumerate() {
        for n in 0..3 {
            backpack.set(1 + (i * 3 + n) as u16, *bar, 1);
        }
    }
    // The level's own xp too: the first xp paid recalculates the level from it.
    player.stats.levels[SMITHING] = level;
    player.stats.base_levels[SMITHING] = level;
    player.stats.xp[SMITHING] = xp_for_level(level);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    client
}

/// Uses a `bar` from the backpack on the anvil and returns what the server
/// sent while the interface opened.
fn bar_on_anvil(engine: &mut Engine, client: &mut HarnessClient, bar: &str) -> Vec<(u16, Vec<u8>)> {
    let bar = obj(engine, bar);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    let backpack = player.invs.get(&inv).unwrap();
    let slot = (0..28)
        .find(|&s| backpack.get(s).is_some_and(|o| o.obj == bar))
        .expect("a bar in the backpack");
    client.op_loc_t(
        ANVIL.1,
        ANVIL.2,
        TypeId::from_int(ANVIL.0 as i32),
        BACKPACK,
        slot,
        bar,
    );
    let mut sent = Vec::new();
    for _ in 0..10 {
        engine.cycle();
        sent.extend(client.packets());
        if engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(300)
        {
            break;
        }
    }
    sent
}

#[test]
fn every_bar_shows_bolts_limbs_and_nails_in_their_slots() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = arrive(engine, "anvilslots", &BARS.map(|b| b.0), 99);
        for (bar, bolts, limbs, nails) in BARS {
            let sent = bar_on_anvil(engine, &mut client, bar);
            let player = engine.harness_player(client.pid).unwrap();
            assert!(player.is_interface_open(300), "{bar}: the anvil opens");
            let objects = server::objects(&sent);
            for (slot, product) in [
                ("smith_bolts_pic", bolts),
                ("smith_limbs_pic", limbs),
                ("smith_nails_pic", nails),
            ] {
                let slot_com = com(&format!("smithing_new:{slot}"));
                let item = obj(engine, product).g2() as i32;
                assert!(
                    objects.contains(&(slot_com, item)),
                    "{bar}: {product} in {slot}; sent {objects:?}"
                );
            }
            let hidden = server::hides(&sent);
            for slot in ["smith_bolts", "smith_limbs", "smith_nails"] {
                let slot_com = com(&format!("smithing_new:{slot}"));
                assert!(
                    hidden.contains(&(slot_com, false)),
                    "{bar}: {slot} is shown; hides {hidden:?}"
                );
            }
            // Close the anvil for the next bar.
            client.if_button(1, com("smithing_new:closebutton"), NONE, TypeId::NULL);
            ticks(engine, &mut client, 2);
        }
    });
}

/// Each bar with the product of its bolts, limbs and nails slots.
const BARS: [(&str, &str, &str, &str); 6] = [
    (
        "bronze_bar",
        "xbows_crossbow_bolts_bronze_unfeathered",
        "xbows_crossbow_limbs_bronze",
        "nails_bronze",
    ),
    (
        "iron_bar",
        "xbows_crossbow_bolts_iron_unfeathered",
        "xbows_crossbow_limbs_iron",
        "nails_iron",
    ),
    (
        "steel_bar",
        "xbows_crossbow_bolts_steel_unfeathered",
        "xbows_crossbow_limbs_steel",
        "nails",
    ),
    (
        "mithril_bar",
        "xbows_crossbow_bolts_mithril_unfeathered",
        "xbows_crossbow_limbs_mithril",
        "nails_mithril",
    ),
    (
        "adamantite_bar",
        "xbows_crossbow_bolts_adamantite_unfeathered",
        "xbows_crossbow_limbs_adamantite",
        "nails_adamant",
    ),
    (
        "runite_bar",
        "xbows_crossbow_bolts_runite_unfeathered",
        "xbows_crossbow_limbs_runite",
        "nails_rune",
    ),
];

/// Make 1 of each slot from each bar pays the wiki's xp for the bar (12.5,
/// 25, 37.5, 50, 62.5 and 75) and gives ten bolts, a pair of limbs and
/// fifteen nails. The levels each needs are checked by the #testscript labels in
/// smithing.rs2, against the same table.
#[test]
fn bars_make_ten_bolts_a_pair_of_limbs_and_fifteen_nails() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = arrive(engine, "anvilmake", &BARS.map(|b| b.0), 99);
        let xp_per_bar = [125, 250, 375, 500, 625, 750];
        for ((bar, bolts, limbs, nails), xp_bar) in BARS.into_iter().zip(xp_per_bar) {
            for (slot, product, count) in [
                ("smith_bolts", bolts, 10),
                ("smith_limbs", limbs, 1),
                ("smith_nails", nails, 15),
            ] {
                // Steel's nails are 289's row, which a steel bar makes 15 of in
                // another pull request (#84).
                if product == "nails" {
                    continue;
                }
                bar_on_anvil(engine, &mut client, bar);
                let before = total(engine, &client, product);
                let xp = engine.harness_player(client.pid).unwrap().stats.xp[SMITHING];
                client.if_button(
                    1,
                    com(&format!("smithing_new:{slot}_1")),
                    NONE,
                    TypeId::NULL,
                );
                let said = ticks(engine, &mut client, 8);
                let player = engine.harness_player(client.pid).unwrap();
                assert_eq!(
                    total(engine, &client, product) - before,
                    count,
                    "{product} from {bar}; said {said:?}"
                );
                assert_eq!(player.stats.xp[SMITHING] - xp, xp_bar, "{product}'s xp");
            }
        }
    });
}

/// A level short smiths nothing: bronze bolts need 3.
#[test]
fn a_level_short_of_the_wiki_s_makes_nothing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = arrive(engine, "anvilshort", &["bronze_bar"], 2);
        bar_on_anvil(engine, &mut client, "bronze_bar");
        client.if_button(1, com("smithing_new:smith_bolts_1"), NONE, TypeId::NULL);
        ticks(engine, &mut client, 8);
        assert_eq!(
            total(engine, &client, "xbows_crossbow_bolts_bronze_unfeathered"),
            0
        );
        assert_eq!(total(engine, &client, "bronze_bar"), 3);
    });
}

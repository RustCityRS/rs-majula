//! The free-to-play general stores at May 2011.
//!
//! 2011's general stores hold a bowl, a cake tin and (in most of them) a
//! newcomer map and a security book, with base stocks of 30 empty pots and
//! buckets and 10 of the rest. 289's stores held 2 to 5 of seven items.
//!
//! Sources, in `_unpack/all.inv` beside each store: the 2011 wiki mirror's
//! store pages and `General store` rev 533954 (2011-04-17).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_test::runner;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

const SHOP: u16 = 620;
const STOCK: i32 = 620 << 16 | 25;
const SLOT_COMPONENTS: i32 = 6;

/// A store's staples in its 2011 slot order: the object and its base stock.
const STAPLES: [(&str, u16); 9] = [
    ("pot_empty", 30),
    ("jug_empty", 10),
    ("shears", 10),
    ("bucket_empty", 30),
    ("bowl_empty", 10),
    ("cake_tin", 10),
    ("tinderbox", 10),
    ("chisel", 10),
    ("hammer", 10),
];
const MAP_AND_BOOK: [(&str, u16); 2] = [("newcomer_map", 10), ("sos_security_book", 10)];

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("{kind} {name}"))
}

/// A store's base stock, in slot order, from its inventory type.
fn base_stock(engine: &Engine, inv: &str) -> Vec<(String, u16)> {
    let ty = engine
        .cache
        .invs
        .get_by_debugname(inv)
        .unwrap_or_else(|| panic!("inv {inv}"));
    let objs = ty.stockobj.as_deref().unwrap_or_default();
    let counts = ty.stockcount.as_deref().unwrap_or_default();
    objs.iter()
        .zip(counts)
        .map(|(o, c)| {
            (
                engine
                    .cache
                    .objs
                    .get_by_id(*o)
                    .unwrap()
                    .debugname
                    .to_string(),
                *c,
            )
        })
        .collect()
}

fn stock(items: &[(&str, u16)]) -> Vec<(String, u16)> {
    items.iter().map(|(o, c)| (o.to_string(), *c)).collect()
}

/// Each F2P general store's stock at 2011: the wiki's counts, and which stores
/// held a newcomer map and a security book.
#[test]
fn the_f2p_general_stores_hold_2011_s_stock() {
    runner::on_loaded_engine(|engine| {
        let full: Vec<(&str, u16)> = STAPLES.iter().chain(&MAP_AND_BOOK).copied().collect();
        for (inv, store) in [
            ("generalshop1", "Lumbridge"),
            ("generalshop2", "Varrock"),
            ("generalshop3", "Al Kharid"),
            ("generalshop4", "Falador"),
            ("generalshop5", "Edgeville"),
            ("generalshop6", "Rimmington"),
        ] {
            assert_eq!(base_stock(engine, inv), stock(&full), "{store}'s stock");
        }
        for (inv, store) in [
            ("generaldwarf", "Dwarven Mine"),
            ("generalshop7", "Karamja"),
        ] {
            assert_eq!(base_stock(engine, inv), stock(&STAPLES), "{store}'s stock");
        }
    });
}

/// The Lumbridge General Store sells a cake tin and a security book: Trade on
/// the shopkeeper, then Buy 1 on each.
#[test]
fn the_lumbridge_general_store_sells_a_cake_tin_and_a_security_book() {
    runner::on_loaded_engine(|engine| {
        let keeper = id(engine, "npc", "generalshopkeeper1");
        let (nid, x, y, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == keeper)
            .map(|n| {
                let c = n.npc.pathing.coord;
                (n.npc.uid.nid(), c.x(), c.y(), c.z())
            })
            .expect("the shopkeeper spawned");
        engine.harness_reset();
        let mut client = engine.harness_login_returning("lumbuyer").expect("login");
        engine.cycle();
        // Stand on a free tile the keeper could step to.
        let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .find(|&(dx, dz)| {
                rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal)
                    && !rsmod::is_flagged(
                        x.wrapping_add_signed(dx as i16),
                        z.wrapping_add_signed(dz as i16),
                        y,
                        0x100 | 0x200000,
                    )
            })
            .map(|(dx, dz)| {
                (
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                )
            })
            .expect("a tile beside the shopkeeper");
        engine.harness_telejump(client.pid, sx, y, sz);
        let inv = id(engine, "inv", "inv");
        let coins = id(engine, "obj", "coins");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, coins, 1_000);
        engine.cycle();
        client.packets();

        client.op_npc(3, nid);
        for _ in 0..20 {
            engine.cycle();
            client.packets();
            if engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SHOP)
            {
                engine.cycle();
                client.packets();
                break;
            }
        }
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SHOP),
            "Trade opens the shop"
        );

        let pid = client.pid;
        let total = |engine: &Engine, inv_name: &str, obj: &str| -> u32 {
            let inv = id(engine, "inv", inv_name);
            let obj = id(engine, "obj", obj);
            let player = engine.harness_player(pid).unwrap();
            player
                .invs
                .get(&inv)
                .or_else(|| engine.invs.get(&inv))
                .map_or(0, |i| i.total(obj))
        };
        // Slots 5 and 10 (0-based, as the shop draws them): the cake tin and the security book.
        for (slot, obj) in [(5, "cake_tin"), (10, "sos_security_book")] {
            client.if_button(2, STOCK, (slot * SLOT_COMPONENTS) as u16, TypeId::NULL);
            for _ in 0..2 {
                engine.cycle();
                client.packets();
            }
            assert_eq!(total(engine, "inv", obj), 1, "bought one {obj}");
            assert_eq!(total(engine, "generalshop1", obj), 9, "{obj} left in stock");
        }
    });
}

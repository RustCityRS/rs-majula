//! Lumbridge at May 2011: Hank's Fishing Shop.
//!
//! Sources: the 2011 wiki mirror's `Hank's Fishing Shop` rev 536539
//! (2011-04-10), in `_unpack/all.inv` beside `fishingshop_lum`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_test::runner;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

const SHOP: u16 = 620;
const STOCK: i32 = 620 << 16 | 25;
const SLOT_COMPONENTS: i32 = 6;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("{kind} {name}"))
}

/// Hank's stock in the wiki's order: the object and its base stock.
const HANK: [(&str, u16); 14] = [
    ("net", 5),
    ("fishing_rod", 10),
    ("fly_fishing_rod", 10),
    ("crayfish_cage", 10),
    ("fishing_bait", 1000),
    ("feather", 1000),
    ("raw_shrimp", 0),
    ("raw_sardine", 0),
    ("raw_herring", 0),
    ("raw_anchovies", 0),
    ("raw_trout", 0),
    ("raw_pike", 0),
    ("raw_salmon", 0),
    ("raw_crayfish", 0),
];

#[test]
fn hank_s_fishing_shop_holds_2011_s_stock() {
    runner::on_loaded_engine(|engine| {
        let ty = engine
            .cache
            .invs
            .get_by_debugname("fishingshop_lum")
            .expect("inv fishingshop_lum");
        let objs = ty.stockobj.as_deref().unwrap_or_default();
        let counts = ty.stockcount.as_deref().unwrap_or_default();
        let got: Vec<(String, u16)> = objs
            .iter()
            .zip(counts)
            .map(|(o, c)| {
                (
                    engine.cache.objs.get_by_id(*o).unwrap().debugname.to_string(),
                    *c,
                )
            })
            .collect();
        let want: Vec<(String, u16)> = HANK.iter().map(|(o, c)| (o.to_string(), *c)).collect();
        assert_eq!(got, want);
    });
}

/// Trade on Hank, then Buy 1 of the fishing rod.
#[test]
fn hank_sells_a_fishing_rod() {
    runner::on_loaded_engine(|engine| {
        let keeper = id(engine, "npc", "lum_fish_shopkeeper");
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
            .expect("Hank spawned");
        engine.harness_reset();
        let mut client = engine.harness_login_returning("lumhank").expect("login");
        engine.cycle();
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
            .expect("a tile beside Hank");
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
            engine
                .harness_player(pid)
                .unwrap()
                .invs
                .get(&inv)
                .or_else(|| engine.invs.get(&inv))
                .map_or(0, |i| i.total(obj))
        };
        client.if_button(2, STOCK, (1 * SLOT_COMPONENTS) as u16, TypeId::NULL);
        for _ in 0..2 {
            engine.cycle();
            client.packets();
        }
        assert_eq!(total(engine, "inv", "fishing_rod"), 1, "bought a rod");
        assert_eq!(total(engine, "fishingshop_lum", "fishing_rod"), 9);
    });
}

//! The four farming shops (2011 wiki "Farming shop" rev 4162039) and filling
//! and emptying sacks and baskets (wiki "Basket" rev 4168799, "Empty sack"
//! rev 4169034; KB article 1876).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::com;
use rs_test::runner;
use rs_test::server;
use rs_util::Nid;
use rs_ver::TypeId;

const SHOP: u16 = 620;
const STOCK: i32 = 620 << 16 | 25;
const BACKPACK: i32 = 149 << 16;
const SIDE_BACKPACK: i32 = 621 << 16;
const NONE: u16 = 0xFFFF;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn count(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname(inv).expect("inv").id;
    let o = obj(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    player
        .invs
        .get(&inv)
        .or_else(|| engine.invs.get(&inv))
        .map_or(0, |i| i.total(o))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<(u16, Vec<u8>)> {
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.tick();
        packets.extend(client.packets());
    }
    packets
}

fn text(packets: &[(u16, Vec<u8>)]) -> String {
    server::settexts(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join(" ")
        .replace("<br>", " ")
}

fn hold(engine: &mut Engine, client: &HarnessClient, items: &[(&str, u32)]) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let objs: Vec<(TypeId, u32)> = items.iter().map(|(o, n)| (obj(engine, o), *n)).collect();
    let backpack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, (o, n)) in (0..).zip(objs) {
        backpack.set(slot, o, n);
    }
}

/// A player beside `keeper`, holding `items`.
fn beside(
    engine: &mut Engine,
    keeper: &str,
    name: &str,
    items: &[(&str, u32)],
) -> (HarnessClient, Nid) {
    let id = engine.cache.npcs.get_by_debugname(keeper).expect("npc").id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{keeper} spawned"));
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, x, 0, z);
    hold(engine, &client, items);
    ticks(engine, &mut client, 2);
    (client, nid)
}

fn open(engine: &Engine, client: &HarnessClient) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(SHOP)
}

fn until_shop(engine: &mut Engine, client: &mut HarnessClient, keeper: &str) -> String {
    let mut packets = Vec::new();
    for _ in 0..10 {
        packets.extend(ticks(engine, client, 1));
        if open(engine, client) {
            packets.extend(ticks(engine, client, 1));
            break;
        }
    }
    assert!(open(engine, client), "{keeper}: the shop opens");
    text(&packets)
}

const KEEPERS: [(&str, &str, &str); 4] = [
    (
        "farming_shopkeeper_1",
        "farming_shop_1",
        "Sarah's Farming Shop",
    ),
    (
        "farming_shopkeeper_2",
        "farming_shop_2",
        "Vanessa's Farming Shop",
    ),
    (
        "farming_shopkeeper_3",
        "farming_shop_3",
        "Richard's Farming Shop",
    ),
    (
        "farming_shopkeeper_4",
        "farming_shop_4",
        "Alice's Farming Shop",
    ),
];

#[test]
fn each_keeper_trades_2011_s_stock() {
    runner::on_loaded_engine(|engine| {
        for (n, (keeper, stock, title)) in KEEPERS.into_iter().enumerate() {
            let (mut client, nid) =
                beside(engine, keeper, &format!("farmbuy{n}"), &[("coins", 1000)]);
            client.op_npc(3, nid);
            let titled = until_shop(engine, &mut client, keeper);
            assert!(titled.contains(title), "{title}: {titled}");
            for (name, base) in [
                ("basket_empty", 10),
                ("shop_pack_basket_empty", 1),
                ("bucket_compost", 300),
                ("sack_empty", 10),
                ("shop_pack_sack_empty", 1),
                ("plant_cure", 10),
                ("plantpot_compost", 100),
                ("rake", 10),
                ("secateurs", 10),
                ("dibber", 10),
                ("spade", 10),
                ("gardening_trowel", 10),
                ("bucket_empty", 100),
                ("watering_can_0", 30),
                ("goml_minor_nature_amulet_8", 10),
                ("potato", 0),
                ("wildblood_hops", 0),
            ] {
                assert_eq!(count(engine, &client, stock, name), base, "{stock} {name}");
            }
            // Slot 7 is the rake at 6, slot 9 the dibber at 6 (six components a slot).
            client.if_button(2, STOCK, 7 * 6, TypeId::NULL);
            ticks(engine, &mut client, 1);
            assert_eq!(count(engine, &client, "inv", "rake"), 1);
            assert_eq!(count(engine, &client, "inv", "coins"), 994);
            client.if_button(2, STOCK, 9 * 6, TypeId::NULL);
            ticks(engine, &mut client, 1);
            assert_eq!(count(engine, &client, "inv", "dibber"), 1);
            assert_eq!(count(engine, &client, "inv", "coins"), 988);
        }
    });
}

/// The shops buy crops at 70% of their value: a potato (16) for 11.
#[test]
fn a_keeper_buys_crops() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, KEEPERS[0].0, "farmsell", &[("potato", 1)]);
        client.op_npc(3, nid);
        until_shop(engine, &mut client, KEEPERS[0].0);
        let potato = obj(engine, "potato");
        // Sell 1.
        client.if_button(2, SIDE_BACKPACK, 0, potato);
        ticks(engine, &mut client, 1);
        assert_eq!(count(engine, &client, "inv", "coins"), 11);
        assert_eq!(count(engine, &client, "farming_shop_1", "potato"), 1);
    });
}

/// The keepers' Talk-to (RuneScape wiki transcripts).
#[test]
fn the_keepers_talk() {
    runner::on_loaded_engine(|engine| {
        for (n, (keeper, _, _)) in KEEPERS.into_iter().enumerate() {
            let (mut client, nid) = beside(engine, keeper, &format!("farmtalk{n}"), &[]);
            client.op_npc(1, nid);
            let said = text(&ticks(engine, &mut client, 5));
            assert!(
                said.contains("Hello. How can I help you?"),
                "{keeper}: {said}"
            );
            client.resume_pausebutton(com("npcchat1:npcchat1next"), NONE);
            let said = text(&ticks(engine, &mut client, 3));
            assert!(
                said.contains("Can you give me any farming advice?"),
                "{said}"
            );
            // Sarah has a fourth option, her loom.
            let (advice, shop) = if n == 0 {
                assert!(said.contains("how to use the loom?"), "{said}");
                ("multi4:multi4b", "multi4:multi4a")
            } else {
                ("multi3:multi3b", "multi3:multi3a")
            };
            client.resume_pausebutton(com(advice), NONE);
            let mut said = text(&ticks(engine, &mut client, 3));
            if n != 1 {
                client.resume_pausebutton(com("chat1:chat1next"), NONE);
                said = text(&ticks(engine, &mut client, 3));
            }
            assert!(said.contains("Yes - ask a gardener."), "{keeper}: {said}");

            client.op_npc(1, nid);
            ticks(engine, &mut client, 5);
            client.resume_pausebutton(com("npcchat1:npcchat1next"), NONE);
            ticks(engine, &mut client, 3);
            client.resume_pausebutton(com(shop), NONE);
            until_shop(engine, &mut client, keeper);
        }
    });
}

/// A backpack click: `op` 1 is the item's first option.
fn click(engine: &mut Engine, client: &mut HarnessClient, op: u8, slot: u16, name: &str) {
    let o = obj(engine, name);
    client.if_button(op, BACKPACK, slot, o);
    ticks(engine, client, 2);
}

fn alone(engine: &mut Engine, name: &str, items: &[(&str, u32)]) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, 3221, 0, 3219);
    hold(engine, &client, items);
    ticks(engine, &mut client, 2);
    client
}

#[test]
fn a_basket_fills_gives_one_back_and_empties() {
    runner::on_loaded_engine(|engine| {
        let mut items = vec![("basket_empty", 1)];
        items.extend([("cooking_apple", 1); 7]);
        let mut client = alone(engine, "basketeer", &items);
        click(engine, &mut client, 1, 0, "basket_empty");
        assert_eq!(count(engine, &client, "inv", "basket_apple_5"), 1);
        assert_eq!(count(engine, &client, "inv", "cooking_apple"), 2);
        click(engine, &mut client, 2, 0, "basket_apple_5");
        assert_eq!(count(engine, &client, "inv", "basket_apple_4"), 1);
        assert_eq!(count(engine, &client, "inv", "cooking_apple"), 3);
        click(engine, &mut client, 3, 0, "basket_apple_4");
        assert_eq!(count(engine, &client, "inv", "basket_empty"), 1);
        assert_eq!(count(engine, &client, "inv", "cooking_apple"), 7);
    });
}

/// Cabbages go in first, then onions, then potatoes; a full backpack empties
/// only as far as it has room.
#[test]
fn a_sack_fills_in_order_and_empties_what_fits() {
    runner::on_loaded_engine(|engine| {
        let mut items = vec![("sack_empty", 1), ("potato", 1), ("cabbage", 1)];
        items.extend([("onion", 1); 2]);
        let mut client = alone(engine, "sacker", &items);
        click(engine, &mut client, 1, 0, "sack_empty");
        assert_eq!(count(engine, &client, "inv", "sack_cabbage_1"), 1);
        click(engine, &mut client, 2, 0, "sack_cabbage_1");
        assert_eq!(count(engine, &client, "inv", "sack_empty"), 1);
        assert_eq!(count(engine, &client, "inv", "cabbage"), 1);

        let mut items = vec![("sack_potato_10", 1)];
        items.extend([("coins", 1)]);
        items.extend([("bucket_empty", 1); 23]);
        let mut client = alone(engine, "fullsacker", &items);
        click(engine, &mut client, 3, 0, "sack_potato_10");
        assert_eq!(count(engine, &client, "inv", "potato"), 3);
        assert_eq!(count(engine, &client, "inv", "sack_potato_7"), 1);
    });
}

#[test]
fn a_pack_opens_into_fifty_noted() {
    runner::on_loaded_engine(|engine| {
        let mut client = alone(
            engine,
            "packer",
            &[("shop_pack_basket_empty", 2), ("shop_pack_sack_empty", 3)],
        );
        click(engine, &mut client, 1, 0, "shop_pack_basket_empty");
        assert_eq!(count(engine, &client, "inv", "cert_basket_empty"), 50);
        assert_eq!(count(engine, &client, "inv", "shop_pack_basket_empty"), 1);
        click(engine, &mut client, 2, 1, "shop_pack_sack_empty");
        assert_eq!(count(engine, &client, "inv", "cert_sack_empty"), 150);
        assert_eq!(count(engine, &client, "inv", "shop_pack_sack_empty"), 0);
    });
}

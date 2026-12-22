//! 289's shops on 2011's shop interface.
//!
//! Trade (OPNPC3, `p1_alt3(ctrl) p2_alt2(npc)`) on Bob in Lumbridge opens
//! 2011's shop (`shop_template`, 620) and its backpack panel
//! (`shop_template_side`, 621). The client draws the stock itself
//! (clientscript 2716) from the inventory varp 118 names -- Bob's is 2011's
//! inventory 1, 289's `axeshop` -- and prices each slot from its base stock
//! (varcs 946-985). The stock's ops reach the server as IF_BUTTON on 620:25,
//! the slot being the first of six components the client draws it with; the
//! backpack's as IF_BUTTON on 621:0.
//!
//! - Opening sends the shop's varp, its stock and base stocks, its title and
//!   the backpack grid (clientscript 150).
//! - A buy costs 2011's price: the item's value at the shop's base stock, and
//!   130% of it with none left (clientscript 2720).
//! - A sale pays 289's: Bob's 60% less 2% for each one he holds over his
//!   base.
//! - Closed, the shop stops going to the client; reopened, it goes whole.

#![cfg(all(since_530, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::server;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

const SHOP: u16 = 620;
#[cfg(since_647)]
const SIDE: u16 = 621;
const STOCK: i32 = 620 << 16 | 25;
const BACKPACK: i32 = 621 << 16;
#[cfg(since_647)]
const TITLE: i32 = 620 << 16 | 20;
#[cfg(since_647)]
const SHOP_VARP: u16 = 118;
/// The steel axe's name: 2011 renamed it.
#[cfg(all(since_530, before_647))]
const STEEL_AXE: &str = "Steel axe";
#[cfg(since_647)]
const STEEL_AXE: &str = "Steel hatchet";
#[cfg(since_647)]
const BASE_VARC: u16 = 946;
#[cfg(since_647)]
const SLOT_COMPONENTS: i32 = 6;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("{kind} {name}"))
}

fn count(engine: &Engine, pid: Pid, inv: &str, obj: &str) -> u32 {
    let inv = id(engine, "inv", inv);
    let obj = id(engine, "obj", obj);
    let player = engine.harness_player(pid).unwrap();
    player
        .invs
        .get(&inv)
        .or_else(|| engine.invs.get(&inv))
        .map_or(0, |i| i.total(obj))
}

fn cost(engine: &Engine, obj: &str) -> u32 {
    let obj = id(engine, "obj", obj);
    engine.cache.objs.get_by_id(obj).unwrap().cost as u32
}

/// A player beside Bob holding `items`, his shop not yet open.
fn customer(engine: &mut Engine, name: &str, items: &[(&str, u32)]) -> (HarnessClient, Nid) {
    customer_of(engine, "bob", name, items)
}

/// A player beside `keeper` holding `items`.
fn customer_of(
    engine: &mut Engine,
    keeper: &str,
    name: &str,
    items: &[(&str, u32)],
) -> (HarnessClient, Nid) {
    let keeper_id = id(engine, "npc", keeper);
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
        .find(|(_, id, _)| *id == keeper_id)
        .map(|(nid, _, c)| (nid, c.x(), c.z()))
        .unwrap_or_else(|| panic!("{keeper} spawned"));
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    // Beside the keeper, on a tile he can step to: a counter or a wall is no place to stand.
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    0,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or((x + 1, z));
    engine.harness_telejump(client.pid, sx, 0, sz);
    let inv = id(engine, "inv", "inv");
    let objs: Vec<(TypeId, u32)> = items
        .iter()
        .map(|(o, n)| (id(engine, "obj", o), *n))
        .collect();
    let backpack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, (obj, n)) in objs.into_iter().enumerate() {
        backpack.set(slot as u16, obj, n);
    }
    engine.cycle();
    client.packets();
    (client, nid)
}

/// Trade on Bob; the packets until his shop is open.
fn trade(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> Vec<(u16, Vec<u8>)> {
    trade_op(engine, client, nid, 3)
}

/// The keeper's op that opens his shop, and the packets until it is open.
fn trade_op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    op: u8,
) -> Vec<(u16, Vec<u8>)> {
    client.op_npc(op, nid);
    let mut packets = Vec::new();
    for _ in 0..10 {
        engine.cycle();
        packets.extend(client.packets());
        if engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(SHOP)
        {
            engine.cycle();
            packets.extend(client.packets());
            break;
        }
    }
    packets
}

fn button(client: &mut HarnessClient, prot: ClientProt, com: i32, slot: i32) {
    let op = match prot {
        ClientProt::IfButton1 => 1,
        ClientProt::IfButton2 => 2,
        _ => unreachable!(),
    };
    client.if_button(op, com, slot as u16, TypeId::NULL);
}

/// A click on the side panel's slot: there the client's slot component carries the obj
/// (interface_inv_draw_slot_big's cc_setobject), so the click names it.
fn side_button(
    engine: &Engine,
    client: &mut HarnessClient,
    prot: ClientProt,
    slot: i32,
    obj: &str,
) {
    let op = match prot {
        ClientProt::IfButton1 => 1,
        ClientProt::IfButton2 => 2,
        _ => unreachable!(),
    };
    client.if_button(op, BACKPACK, slot as u16, id(engine, "obj", obj));
}

/// The game messages over `ticks`.
fn said(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// The inventory ids UPDATE_INV_FULL sent (`p2 inv`).
fn invs_sent(packets: &[(u16, Vec<u8>)]) -> Vec<u16> {
    server::invs(packets).iter().map(|i| i.inv as u16).collect()
}

#[cfg(since_647)]
#[test]
fn trade_on_bob_opens_his_axes_on_2011_s_shop() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = customer(engine, "axebuyer", &[]);
        let packets = trade(engine, &mut client, nid);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.is_interface_open(SHOP), "the shop");
        assert!(player.is_interface_open(SIDE), "its backpack panel");
        // 2011's overlay over the tabs is permanent (type 1): the client's
        // close button leaves it to the server, whose close brings the tabs
        // back. The shop itself is a modal (type 0).
        let kinds: Vec<(u16, u8)> = player.subs.open.values().copied().collect();
        assert!(
            kinds.contains(&(SIDE, 1)),
            "the panel opens as type 1: {kinds:?}"
        );
        assert!(
            kinds.contains(&(SHOP, 0)),
            "the shop opens as type 0: {kinds:?}"
        );

        let axeshop = id(engine, "inv", "axeshop");
        assert_eq!(
            axeshop,
            TypeId::new(1),
            "289's axeshop is 2011's inventory 1"
        );
        assert!(
            server::varps(&packets).contains(&(SHOP_VARP, axeshop.int())),
            "varp 118 names the shop's inventory"
        );
        assert!(
            invs_sent(&packets).contains(&axeshop.g2()),
            "the stock goes to the client"
        );
        // Bob's base stock, slot by slot.
        let bases: Vec<(u16, i32)> = server::varcs(&packets)
            .into_iter()
            .filter(|(v, _)| (BASE_VARC..BASE_VARC + 40).contains(v))
            .collect();
        assert_eq!(bases.len(), 40, "every slot's base stock");
        assert_eq!(
            bases[..8].iter().map(|(_, b)| *b).collect::<Vec<_>>(),
            [5, 10, 5, 3, 5, 2, 1, 0],
            "289's stock counts as each slot's base"
        );
        let titled = server::settexts(&packets)
            .iter()
            .any(|(com, text)| *com == TITLE && text.starts_with("Bob's Brilliant Axes."));
        assert!(titled, "289's title on 2011's");
        assert!(
            server::scripts(&packets).iter().any(|(s, _)| *s == 150),
            "the backpack grid (clientscript 150)"
        );
    });
}

/// 2011's personalised shops (2011 wiki "Shop" rev 553252: "Every store's stock is unique to each
/// player. When a player buys or sells items to a shop, the quantity available to other players
/// remains unchanged"; "Update:Personalised Shops", 2 September 2009: "the stock (and price) goes up
/// and down as you buy and sell"). Two players at Bob's: one buying his only mithril battleaxe leaves
/// the other's, and a bronze axe one of them buys comes back in their own shop only.
#[cfg(since_647)]
#[test]
fn each_player_has_their_own_stock_at_bob_s() {
    runner::on_loaded_engine(|engine| {
        let coins = 100_000;
        let keeper = id(engine, "npc", "bob");
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == keeper)
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                )
            })
            .expect("Bob spawned");
        engine.harness_reset();
        let inv = id(engine, "inv", "inv");
        let coin = id(engine, "obj", "coins");
        let login = |engine: &mut Engine, name: &str| {
            let mut client = engine.harness_login_returning(name).expect("login");
            engine.cycle();
            engine.harness_telejump(client.pid, x + 1, 0, z);
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.invs.get_mut(&inv).unwrap().set(0, coin, coins);
            engine.cycle();
            client.packets();
            client
        };
        let mut first = login(engine, "firstshopper");
        let mut second = login(engine, "secondshopper");
        // Slot 6 is Bob's one mithril battleaxe; slot 1 his ten bronze axes (restocking every 100 ticks).
        let mithril = 6 * SLOT_COMPONENTS;
        let bronze = SLOT_COMPONENTS;

        // The first buys the mithril battleaxe: their shop has none left.
        trade(engine, &mut first, nid);
        button(&mut first, ClientProt::IfButton2, STOCK, mithril);
        said(engine, &mut first, 1);
        assert_eq!(count(engine, first.pid, "inv", "mithril_battleaxe"), 1);
        assert_eq!(count(engine, first.pid, "axeshop", "mithril_battleaxe"), 0);

        // The second's shop still has it, and their buying it leaves the first's as it was.
        trade(engine, &mut second, nid);
        assert_eq!(
            count(engine, second.pid, "axeshop", "mithril_battleaxe"),
            1,
            "the second player's own stock"
        );
        button(&mut second, ClientProt::IfButton2, STOCK, mithril);
        said(engine, &mut second, 1);
        assert_eq!(count(engine, second.pid, "inv", "mithril_battleaxe"), 1);
        assert_eq!(count(engine, second.pid, "axeshop", "mithril_battleaxe"), 0);
        assert_eq!(count(engine, first.pid, "axeshop", "mithril_battleaxe"), 0);

        // A bronze axe the first buys comes back in their shop within 100 ticks; the second's stays whole.
        button(&mut first, ClientProt::IfButton2, STOCK, bronze);
        said(engine, &mut first, 1);
        assert_eq!(count(engine, first.pid, "axeshop", "bronze_axe"), 9);
        assert_eq!(count(engine, second.pid, "axeshop", "bronze_axe"), 10);
        let mut back = false;
        for tick in 0..101 {
            // The client's keep-alive, as the 2011 client sends it: over 100 silent ticks would log
            // both players out (TIMEOUT_NO_RESPONSE, phases/logout.rs).
            if tick % 20 == 19 {
                first.send(ClientProt::NoTimeout, &[]);
                second.send(ClientProt::NoTimeout, &[]);
            }
            engine.cycle();
            first.packets();
            second.packets();
            if count(engine, first.pid, "axeshop", "bronze_axe") == 10 {
                back = true;
                break;
            }
        }
        assert!(back, "the first player's bronze axe restocks");
        assert_eq!(count(engine, second.pid, "axeshop", "bronze_axe"), 10);
    });
}

#[cfg(since_647)]
#[test]
fn a_buy_costs_2011_s_price_by_the_shop_s_stock() {
    runner::on_loaded_engine(|engine| {
        let coins = 100_000;
        let (mut client, nid) = customer(engine, "axebuyer2", &[("coins", coins)]);
        trade(engine, &mut client, nid);
        // Slot 6: one mithril battleaxe, Bob's base stock of them.
        let slot6 = 6 * SLOT_COMPONENTS;
        let value = cost(engine, "mithril_battleaxe");

        button(&mut client, ClientProt::IfButton1, STOCK, slot6);
        let said_value = said(engine, &mut client, 1);
        assert_eq!(
            said_value,
            [format!("Mithril battleaxe: currently costs {value}gp.")],
            "at its base stock, its value"
        );

        button(&mut client, ClientProt::IfButton2, STOCK, slot6);
        said(engine, &mut client, 1);
        assert_eq!(count(engine, client.pid, "inv", "mithril_battleaxe"), 1);
        assert_eq!(count(engine, client.pid, "inv", "coins"), coins - value);
        assert_eq!(count(engine, client.pid, "axeshop", "mithril_battleaxe"), 0);

        button(&mut client, ClientProt::IfButton1, STOCK, slot6);
        assert_eq!(
            said(engine, &mut client, 1),
            [format!(
                "Mithril battleaxe: currently costs {}gp.",
                value * 130 / 100
            )],
            "with none left, 130%"
        );
        button(&mut client, ClientProt::IfButton2, STOCK, slot6);
        assert_eq!(
            said(engine, &mut client, 1),
            ["The shop has run out of stock."]
        );
    });
}

#[test]
fn a_sale_pays_289_s_price_and_bob_takes_only_his_stock() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = customer(
            engine,
            "axeseller",
            &[("steel_axe", 1), ("steel_axe", 1), ("bronze_dagger", 1)],
        );
        trade(engine, &mut client, nid);
        let value = cost(engine, "steel_axe");
        let held = count(engine, client.pid, "axeshop", "steel_axe");
        let base = 3;
        assert_eq!(held, base, "Bob holds his base of steel hatchets");

        // 289: Bob buys at 60% of the value, less 2% for each one he holds
        // over his base.
        let price = |over: u32| value * (600 - 20 * over) / 1000;
        side_button(engine, &mut client, ClientProt::IfButton1, 0, "steel_axe");
        assert_eq!(
            said(engine, &mut client, 1),
            [format!("{STEEL_AXE}: shop will buy for {}gp.", price(0))]
        );
        side_button(engine, &mut client, ClientProt::IfButton2, 0, "steel_axe");
        said(engine, &mut client, 1);
        assert_eq!(count(engine, client.pid, "inv", "coins"), price(0));
        assert_eq!(count(engine, client.pid, "axeshop", "steel_axe"), base + 1);
        side_button(engine, &mut client, ClientProt::IfButton1, 1, "steel_axe");
        assert_eq!(
            said(engine, &mut client, 1),
            [format!("{STEEL_AXE}: shop will buy for {}gp.", price(1))]
        );

        side_button(
            engine,
            &mut client,
            ClientProt::IfButton2,
            2,
            "bronze_dagger",
        );
        assert_eq!(
            said(engine, &mut client, 1),
            ["You can't sell this item to this shop."],
            "Bob's is no general store"
        );
        assert_eq!(count(engine, client.pid, "inv", "bronze_dagger"), 1);
    });
}

#[test]
fn a_closed_shop_stops_going_to_the_client_and_reopens_whole() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = customer(engine, "axebrowser", &[("coins", 10_000)]);
        trade(engine, &mut client, nid);
        let axeshop = id(engine, "inv", "axeshop");
        // Below his base, Bob restocks (every 100 ticks for bronze pickaxes).
        button(&mut client, ClientProt::IfButton2, STOCK, 0);
        said(engine, &mut client, 1);
        engine.harness_close_modal(client.pid);
        let mut packets = Vec::new();
        for tick in 0..110 {
            // The client's keep-alive, or 100 silent ticks log it out.
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.cycle();
            packets.extend(client.packets());
        }
        assert_eq!(
            count(engine, client.pid, "axeshop", "bronze_pickaxe"),
            5,
            "the shop restocked"
        );
        assert!(
            !invs_sent(&packets).contains(&axeshop.g2()),
            "a closed shop's restock is not sent"
        );

        let packets = trade(engine, &mut client, nid);
        assert!(
            invs_sent(&packets).contains(&axeshop.g2()),
            "reopened, it goes whole"
        );
    });
}

/// 289's Karamja general store (`generalshop7`, 2011's inventory 34) is kept
/// at 2011's Musa Point by Shopkeeper Kofi (npc 11674; no source found for a
/// rebuild of the store): 289's own keepers, 532 and 533, are 2011's
/// gravecreepers.
#[cfg(since_647)]
#[test]
fn kofi_keeps_289_s_karamja_general_store() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = customer_of(engine, "vkq2_kofi", "musabuyer", &[]);
        let packets = trade(engine, &mut client, nid);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SHOP),
            "Kofi's Trade opens the shop"
        );
        let store = id(engine, "inv", "generalshop7");
        assert_eq!(store, TypeId::new(34));
        assert!(
            invs_sent(&packets).contains(&store.g2()),
            "289's Karamja stock"
        );
    });
}

/// A shop's base stock of `obj`, from its inventory type.
#[cfg(since_647)]
fn base_stock_of(engine: &Engine, inv: &str, obj: &str) -> u16 {
    let ty = engine
        .cache
        .invs
        .get_by_debugname(inv)
        .unwrap_or_else(|| panic!("inv {inv}"));
    let obj_id = id(engine, "obj", obj);
    let objs = ty.stockobj.as_deref().unwrap_or_default();
    let counts = ty.stockcount.as_deref().unwrap_or_default();
    objs.iter()
        .position(|o| *o == obj_id)
        .map(|i| counts[i])
        .unwrap_or_else(|| panic!("{inv} stocks no {obj}"))
}

/// 2011's shops hold the base stock the 2011 wiki gives (each shop's revision is in its
/// `_unpack/all.inv` section), not 289's 1 to 5. One line from each shop the change touched.
#[cfg(since_647)]
#[test]
fn shops_hold_2011_s_base_stock() {
    runner::on_loaded_engine(|engine| {
        for (inv, obj, stock) in [
            ("armourshop", "mithril_platebody", 10),
            ("swordshop", "adamant_longsword", 10),
            ("shieldshop", "mithril_sq_shield", 10),
            ("helmetshop", "adamant_full_helm", 10),
            ("runiteshop", "rune_sword", 10),
            ("staffshop", "staff_of_fire", 10),
            ("clotheshop", "leather_armour", 10),
            ("wydinstore", "pot_flour", 500),
            ("wydinstore", "bread", 10),
            ("wydinstore", "banana", 0),
            ("boozeshop", "jug_wine", 10),
            ("pickaxeshop", "rune_pickaxe", 10),
            ("miningstore", "hammer", 10),
            ("aprilfoolshorseshop", "horsey_grey", 10),
            ("archeryshop", "bronze_arrow", 1000),
            ("archeryshop", "bolt", 300),
            ("archeryshop", "maple_longbow", 10),
            ("runeshop", "firerune", 300),
            ("runeshop", "deathrune", 10),
            ("fishingshop", "harpoon", 30),
            ("fishingshop", "raw_sardine", 10),
        ] {
            assert_eq!(base_stock_of(engine, inv, obj), stock, "{inv}'s {obj}");
        }
    });
}

/// Cassie's iron kiteshields were stocked at 0 (289's), so no one could ever buy one. The 2011 wiki
/// ("Cassie's Shield Shop" rev 524659, 2011-05-07) stocks all eight of her shields at 10: Trade, then
/// Buy 1 on her fifth slot, gets one.
#[cfg(since_647)]
#[test]
fn cassie_sells_an_iron_kiteshield() {
    runner::on_loaded_engine(|engine| {
        let coins = 10_000;
        let (mut client, nid) = customer_of(engine, "cassie", "shieldbuyer", &[("coins", coins)]);
        // Cassie stands behind her counter and wanders: stand on a free tile she could step to.
        let (cx, y, cz) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.nid() == nid)
            .map(|n| {
                let c = n.npc.pathing.coord;
                (c.x(), c.y(), c.z())
            })
            .unwrap();
        let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .find(|&(dx, dz)| {
                rsmod::can_travel(y, cx, cz, dx, dz, 1, 0, CollisionType::Normal)
                    && !rsmod::is_flagged(
                        cx.wrapping_add_signed(dx as i16),
                        cz.wrapping_add_signed(dz as i16),
                        y,
                        0x100 | 0x200000,
                    )
            })
            .map(|(dx, dz)| {
                (
                    cx.wrapping_add_signed(dx as i16),
                    cz.wrapping_add_signed(dz as i16),
                )
            })
            .expect("a tile beside Cassie");
        engine.harness_telejump(client.pid, sx, y, sz);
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
            "Cassie's Trade opens the shop"
        );
        // Slot 4: iron kiteshields (shieldshop's stock5).
        let slot4 = 4 * SLOT_COMPONENTS;
        let value = cost(engine, "iron_kiteshield");
        button(&mut client, ClientProt::IfButton2, STOCK, slot4);
        let said = said(engine, &mut client, 2);
        assert_eq!(
            count(engine, client.pid, "inv", "iron_kiteshield"),
            1,
            "bought; the game said {said:?}"
        );
        assert_eq!(count(engine, client.pid, "inv", "coins"), coins - value);
        assert_eq!(
            count(engine, client.pid, "shieldshop", "iron_kiteshield"),
            9
        );
    });
}

/// A shop's base stock, in slot order, from its inventory type.
#[cfg(since_647)]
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
            let name = &engine.cache.objs.get_by_id(*o).unwrap().debugname;
            (name.to_string(), *c)
        })
        .collect()
}

#[cfg(since_647)]
fn stock(items: &[(&str, u16)]) -> Vec<(String, u16)> {
    items.iter().map(|(o, c)| (o.to_string(), *c)).collect()
}

/// Each shop's base stock at 2011, from the 2011 wiki mirror: Aubury's Rune Shop
/// rev 520084 and Oziach's Body Armour Shop rev 546322 (their Stock columns),
/// Diango's Toy Store rev 528487 (Default Stock; its firework row reads 50 and
/// 150 for a price of 150), and Herquin's Gems rev 537028, Gem Trader (stall)
/// rev 533907 and Grum's Gold Exchange rev 535813 (Default Stock 0: they hold only
/// what players sell them).
#[cfg(since_647)]
#[test]
fn the_f2p_shops_hold_2011_s_base_stock() {
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            base_stock(engine, "runeshop"),
            stock(&[
                ("firerune", 300),
                ("waterrune", 300),
                ("airrune", 300),
                ("earthrune", 300),
                ("mindrune", 100),
                ("bodyrune", 100),
                ("chaosrune", 30),
                ("deathrune", 10),
            ]),
            "Aubury's"
        );
        assert_eq!(
            base_stock(engine, "runeplateshop"),
            stock(&[("rune_platebody", 10), ("dragonhide_body", 10)]),
            "Oziach's"
        );
        assert_eq!(
            base_stock(engine, "aprilfoolshorseshop"),
            stock(&[
                ("horsey_brown", 10),
                ("horsey_white", 10),
                ("horsey_black", 10),
                ("horsey_grey", 10),
                ("spinning_plate", 10),
                ("apr08_dragon_kite", 10),
                ("celebration_cake", 10),
                ("celebration_candles", 100),
                ("rowed_firework", 50),
                ("rowed_firecracker", 400),
                ("rowed_bubble_maker", 10),
                ("rowed_confetti", 10),
                ("rowed_souvenir_mug", 10),
            ]),
            "Diango's"
        );
        for (inv, shop) in [
            ("gemshop", "Herquin's"),
            ("gemshop2", "the Gem Trader's"),
            ("goldshop", "Grum's"),
        ] {
            let held: Vec<u16> = base_stock(engine, inv)
                .into_iter()
                .map(|(_, n)| n)
                .collect();
            assert!(
                held.iter().all(|n| *n == 0),
                "{shop} stocks nothing of its own"
            );
        }
    });
}

/// Diango's new toys are on his shelf: Trade, then Buy 1 on the celebration
/// cake (its price at the base stock is its value, 150).
#[cfg(since_647)]
#[test]
fn diango_sells_the_celebration_cake() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = customer_of(
            engine,
            "aprilfoolshorsesalesman",
            "toybuyer",
            &[("coins", 500)],
        );
        trade(engine, &mut client, nid);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SHOP),
            "Trade opens Diango's shop"
        );
        // Slot 6 (0-based): the celebration cake, after four toy horseys, a spinning plate and a kite.
        button(
            &mut client,
            ClientProt::IfButton2,
            STOCK,
            6 * SLOT_COMPONENTS,
        );
        said(engine, &mut client, 1);
        assert_eq!(count(engine, client.pid, "inv", "celebration_cake"), 1);
        assert_eq!(count(engine, client.pid, "inv", "coins"), 350);
        assert_eq!(
            count(
                engine,
                client.pid,
                "aprilfoolshorseshop",
                "celebration_cake"
            ),
            9
        );
    });
}

/// What a shop pays for `obj` at its base stock, from the sale panel's Value.
#[cfg(since_647)]
fn pays(
    engine: &mut Engine,
    (keeper, op): (&str, u8),
    name: &str,
    obj: &str,
    shown: &str,
) -> String {
    let (mut client, nid) = customer_of(engine, keeper, name, &[(obj, 1)]);
    trade_op(engine, &mut client, nid, op);
    side_button(engine, &mut client, ClientProt::IfButton1, 0, obj);
    let said = said(engine, &mut client, 1);
    assert_eq!(said.len(), 1, "{keeper} values the {obj}: {said:?}");
    assert!(said[0].starts_with(shown), "{}", said[0]);
    said[0].clone()
}

/// Aubury pays 60% of the value at his base stock: the wiki's Buy column
/// (rev 520084) is 10 for a fire rune (17), 84 for a chaos rune (140) and 186
/// for a death rune (310). 289 paid 55%.
#[cfg(since_647)]
#[test]
fn aubury_pays_60_percent() {
    runner::on_loaded_engine(|engine| {
        for (obj, shown, gp) in [
            ("firerune", "Fire rune", 10),
            ("chaosrune", "Chaos rune", 84),
            ("deathrune", "Death rune", 186),
        ] {
            let said = pays(engine, ("varrock_rune_seller", 4), "runesell", obj, shown);
            assert_eq!(said, format!("{shown}: shop will buy for {gp}gp."));
        }
    });
}

/// Grum pays 60% of the value: the wiki's Max Buy Price (rev 535813) is 210
/// for a gold ring (350), 540 for a sapphire ring (900) and 330 for a gold
/// bracelet (550). 289 paid 70%.
#[cfg(since_647)]
#[test]
fn grum_pays_60_percent() {
    runner::on_loaded_engine(|engine| {
        for (obj, shown, gp) in [
            ("gold_ring", "Gold ring", 210),
            ("sapphire_ring", "Sapphire ring", 540),
            ("jewl_gold_bracelet", "Gold bracelet", 330),
        ] {
            let said = pays(engine, ("grum", 3), "goldsell", obj, shown);
            assert_eq!(said, format!("{shown}: shop will buy for {gp}gp."));
        }
    });
}

/// Kofi's assistant at Musa Point (npc 11677) is a multi-npc: varbit 7451
/// (`vkq2_quest`) shows him as the assistant, or, from quest step 15 on, as
/// a sick one, and the client offers the shown npc's Trade. Trade on him
/// opens the same shop as Kofi's.
#[cfg(since_647)]
#[test]
fn kofi_s_assistant_trades_the_karamja_general_store() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = customer_of(engine, "vkq2_assistant", "musaassist", &[]);
        let packets = trade(engine, &mut client, nid);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SHOP),
            "the assistant's Trade opens the shop"
        );
        let store = id(engine, "inv", "generalshop7");
        assert!(
            invs_sent(&packets).contains(&store.g2()),
            "the Karamja general store's stock"
        );

        // Whichever he shows as (the assistant by default, the sick one from
        // quest step 15), the shown npc has Trade.
        let assistant = engine
            .cache
            .npcs
            .get_by_debugname("vkq2_assistant")
            .expect("npc vkq2_assistant");
        for (step, shown) in [(0, "vkq2_assistant_npc"), (15, "vkq2_assistant_sick")] {
            let shown_id = assistant.multi_npc(step).expect("shows as an npc");
            assert_eq!(shown_id, id(engine, "npc", shown), "step {step}");
            let ops = engine.cache.npcs.get_by_id(shown_id).unwrap().op.as_deref();
            assert!(
                ops.is_some_and(|o| o.get(2).is_some_and(|op| op.is_some())),
                "{shown} has Trade"
            );
        }
    });
}

/// Talk-to on the assistant is the trigger on his own npc (a multi-npc's is
/// its own): the store's greeting.
#[cfg(since_647)]
#[test]
fn kofi_s_assistant_greets_with_the_shopkeepers_line() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = customer_of(engine, "vkq2_assistant", "musatalk", &[]);
        client.op_npc(1, nid);
        let mut texts = Vec::new();
        for _ in 0..15 {
            engine.cycle();
            let packets = client.packets();
            texts.extend(server::settexts(&packets).into_iter().map(|(_, t)| t));
        }
        assert!(
            texts.iter().any(|t| t == "Can I help you at all?"),
            "Talk-to greets: {texts:?}"
        );
    });
}

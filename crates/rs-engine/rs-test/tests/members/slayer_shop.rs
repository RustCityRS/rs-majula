//! The Slayer masters' equipment shop: Trade (OPNPC4) opens inventory 538
//! (`smki_slayershop`) on 2011's shop. Order, stock and prices are the shop's
//! as recorded on Turael and Chaeldar in 2010 (`LQ6RoIIWum4`, `-WA_za-zEH8`).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::server;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

const SHOP: u16 = 620;
const SHOP_VARP: u16 = 118;
const STOCK: i32 = 620 << 16 | 25;
const BACKPACK: i32 = 621 << 16;
const TITLE: i32 = 620 << 16 | 20;
const BASE_VARC: u16 = 946;
const SLOT_COMPONENTS: i32 = 6;

/// (obj, stock, price) in the shop's order.
const STOCKLIST: [(&str, u32, i32); 22] = [
    ("slayer_gem", 300, 1),
    ("slayer_mirror_shield", 10, 5000),
    ("slayer_leafbladed_spear", 10, 31000),
    ("slayer_broad_arrows", 3000, 90),
    ("slayer_bag_of_salt", 1000, 10),
    ("slayer_rock_hammer", 10, 500),
    ("slayer_facemask", 10, 200),
    ("slayer_earmuffs", 10, 200),
    ("slayer_nosepeg", 10, 200),
    ("slayer_staff", 10, 21000),
    ("wallbeast_spike_helmet", 10, 650),
    ("fishing_explosive", 1000, 60),
    ("slayer_icy_water", 1000, 1),
    ("deal_slayer_gloves", 10, 200),
    ("slayer_buglan_off", 10, 130),
    ("slayer_boots", 10, 200),
    ("slayer_spray_pump_10", 10, 300),
    ("slayer_fungicide", 1000, 10),
    ("witchwood_icon", 10, 900),
    ("molanisk_bell", 10, 150),
    ("slayer_broad_arrow_head", 3000, 50),
    ("xbows_slayer_bolts_unfinished", 3000, 50),
];

/// Every form of a Slayer master with a Trade op.
const MASTERS: [&str; 11] = [
    "turael",
    "turael_8461",
    "mazchna",
    "mazchna_8464",
    "slayer_master_3",
    "slayer_master_4",
    "smki_sumona",
    "smki_sumona_multi",
    "slayer_master_5_duradel",
    "slayer_master_5_duradel_luc",
    "slayer_master_6_kuradal",
];

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn shop(engine: &Engine) -> TypeId {
    engine
        .cache
        .invs
        .get_by_debugname("smki_slayershop")
        .expect("smki_slayershop")
        .id
}

fn count(engine: &Engine, pid: Pid, inv: TypeId, name: &str) -> u32 {
    let obj = obj(engine, name);
    engine
        .harness_player(pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(obj))
}

/// The first spawn of `master`, if it has one.
fn spawned(engine: &Engine, master: &str) -> Option<(Nid, u16, u8, u16)> {
    let id = engine.cache.npcs.get_by_debugname(master).expect(master).id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.z(),
            )
        })
}

/// A level 3 player with `coins`, beside the npc at (x, level, z).
fn customer(engine: &mut Engine, name: &str, x: u16, level: u8, z: u16, coins: u32) -> HarnessClient {
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or((x + 1, z));
    engine.harness_telejump(client.pid, sx, level, sz);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let coin = obj(engine, "coins");
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(0, coin, coins);
    engine.tick();
    client.packets();
    client
}

fn trade(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> Vec<(u16, Vec<u8>)> {
    client.op_npc(4, nid);
    let mut packets = Vec::new();
    for _ in 0..10 {
        engine.tick();
        packets.extend(client.packets());
        if engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(SHOP)
        {
            engine.tick();
            packets.extend(client.packets());
            break;
        }
    }
    packets
}

fn said(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..2 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

#[test]
fn trade_on_turael_sells_the_slayer_equipment() {
    runner::on_loaded_engine(|engine| {
        let (nid, x, level, z) = ["turael", "turael_8461"]
            .iter()
            .find_map(|m| spawned(engine, m))
            .expect("Turael spawned");
        engine.harness_reset();
        let mut client = customer(engine, "slayerbuyer", x, level, z, 1000);
        let pid = client.pid;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let shop = shop(engine);

        let packets = trade(engine, &mut client, nid);
        assert!(
            engine.harness_player(pid).unwrap().is_interface_open(SHOP),
            "Trade opens the shop"
        );
        assert!(
            server::varps(&packets).contains(&(SHOP_VARP, shop.int())),
            "varp 118 names the slayer shop"
        );
        assert!(
            server::settexts(&packets)
                .iter()
                .any(|(com, text)| *com == TITLE && text == "Slayer Equipment"),
            "the recorded title"
        );
        let bases: Vec<i32> = server::varcs(&packets)
            .into_iter()
            .filter(|(v, _)| (BASE_VARC..BASE_VARC + 22).contains(v))
            .map(|(_, b)| b)
            .collect();
        assert_eq!(bases, STOCKLIST.map(|(_, n, _)| n as i32), "base stocks");
        for (slot, (name, stock, price)) in STOCKLIST.into_iter().enumerate() {
            let id = obj(engine, name);
            let held = engine.harness_player(pid).unwrap().invs[&shop]
                .get(slot as u16)
                .map(|i| (i.obj, i.num));
            assert_eq!(held, Some((id, stock)), "slot {slot} {name}");
            assert_eq!(
                engine.cache.objs.get_by_id(id).unwrap().cost,
                price,
                "{name}'s price"
            );
        }

        // Buy 1 of the gem, the face mask and the earmuffs: no level asked.
        for slot in [0, 6, 7] {
            client.if_button(2, STOCK, (slot * SLOT_COMPONENTS) as u16, TypeId::NULL);
            said(engine, &mut client);
        }
        assert_eq!(count(engine, pid, inv, "slayer_gem"), 1);
        assert_eq!(count(engine, pid, inv, "slayer_facemask"), 1);
        assert_eq!(count(engine, pid, inv, "slayer_earmuffs"), 1);
        assert_eq!(count(engine, pid, inv, "coins"), 1000 - 401);
        assert_eq!(count(engine, pid, shop, "slayer_facemask"), 9);

        // No source gives what the shop pays, so it buys nothing back.
        let slot = (0..28)
            .find(|&s| {
                let id = obj(engine, "slayer_facemask");
                engine.harness_player(pid).unwrap().invs[&inv]
                    .get(s)
                    .is_some_and(|i| i.obj == id)
            })
            .expect("face mask slot");
        let mask = obj(engine, "slayer_facemask");
        client.if_button(2, BACKPACK, slot, mask);
        assert_eq!(
            said(engine, &mut client),
            ["You can't sell this item to this shop."]
        );
        assert_eq!(count(engine, pid, inv, "slayer_facemask"), 1);
        assert_eq!(count(engine, pid, inv, "coins"), 1000 - 401);
    });
}

#[test]
fn trade_on_every_spawned_master_opens_the_same_shop() {
    runner::on_loaded_engine(|engine| {
        let masters: Vec<(&str, Nid, u16, u8, u16)> = MASTERS
            .iter()
            .filter_map(|m| spawned(engine, m).map(|(n, x, level, z)| (*m, n, x, level, z)))
            .collect();
        assert!(!masters.is_empty(), "no master spawned");
        eprintln!(
            "spawned masters: {:?}",
            masters.iter().map(|m| m.0).collect::<Vec<_>>()
        );
        for (i, (master, nid, x, level, z)) in masters.into_iter().enumerate() {
            engine.harness_reset();
            let mut client = customer(engine, &format!("slayershop{i}"), x, level, z, 0);
            // Sumona's multinpc hides her until `ics_little_var` (the low bits
            // of this varp) reaches 26.
            if master.starts_with("smki_sumona") {
                let var = engine.cache.varps.debugnames["main_ics_var"];
                engine
                    .harness_player_mut(client.pid)
                    .unwrap()
                    .vars
                    .set(var.g2(), VarValue::Int(26));
                engine.tick();
                client.packets();
            }
            let shop = shop(engine);
            let packets = trade(engine, &mut client, nid);
            assert!(
                server::varps(&packets).contains(&(SHOP_VARP, shop.int())),
                "Trade on {master}"
            );
        }
    });
}

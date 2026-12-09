//! The tool leprechauns at 647 (`skill_farming`): the Amazing Farming Equipment Store (cache 786
//! interfaces 125 and 126, varp 615 `farming_tools` and varbit 1778) behind Exchange, the
//! Herblore Habitat leprechaun's potion store, and a banknote used on a leprechaun. The Lumbridge leprechauns are cache 786's
//! `farming_tools_leprechaun` (map n49_50, by the tree patch west of the castle) and
//! `farming_tools_leprechaun_sitting_lumbridge` (map n50_51, by the hop patch).

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// A player beside the leprechaun `npc`: the client and the leprechaun's nid.
fn beside(engine: &mut Engine, who: &str, npc: &str) -> (HarnessClient, u16) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let lep = id(engine, "npc", npc);
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == lep)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let (dx, dz) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx as i8, dz as i8, 1, 0, CollisionType::Normal)
        })
        .expect("a tile beside the leprechaun");
    let mut client = engine.harness_login_returning(who).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    engine.harness_telejump(
        client.pid,
        x.wrapping_add_signed(dx),
        0,
        z.wrapping_add_signed(dz),
    );
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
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

fn backpack<'a>(engine: &'a mut Engine, client: &HarnessClient) -> &'a mut rs_inv::Inventory {
    let inv = id(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
}

fn give(engine: &mut Engine, client: &HarnessClient, items: &[(&str, u32)]) {
    let ids: Vec<(TypeId, u32)> = items
        .iter()
        .map(|&(n, c)| (id(engine, "obj", n), c))
        .collect();
    let pack = backpack(engine, client);
    pack.clear();
    let mut slot = 0u16;
    for (obj, count) in ids {
        for _ in 0..count {
            pack.set(slot, obj, 1);
            slot += 1;
        }
    }
}

fn total(engine: &mut Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    backpack(engine, client).total(o)
}

/// Varp 615 `farming_tools`.
fn tools(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(615)
        .as_int()
}

fn bits(v: i32, start: u32, end: u32) -> i32 {
    ((v as u32 >> start) & ((1u32 << (end - start + 1)) - 1)) as i32
}

/// Varbit 1778: bits 3-5 of varp 1357.
fn scarecrows(engine: &Engine, client: &HarnessClient) -> i32 {
    bits(
        engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(1357)
            .as_int(),
        3,
        5,
    )
}

fn press(engine: &mut Engine, client: &mut HarnessClient, op: u8, name: &str) -> Vec<String> {
    client.if_button(op, com(name), 0xFFFF, TypeId::from(0xFFFFu16));
    run(engine, client, 2)
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn open_store(engine: &mut Engine, client: &mut HarnessClient, nid: u16) {
    client.op_npc(3, nid);
    run(engine, client, 6);
    let p = engine.harness_player(client.pid).unwrap();
    assert!(
        p.is_interface_open(rs_test::names::iface("farming_tools")),
        "the store opened"
    );
    assert!(
        p.is_interface_open(rs_test::names::iface("farming_tools_side")),
        "its side opened"
    );
}

#[test]
fn exchange_stores_and_returns_each_tool() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "lep_tools", "farming_tools_leprechaun");
        give(
            engine,
            &client,
            &[
                ("rake", 1),
                ("dibber", 1),
                ("spade", 1),
                ("gardening_trowel", 1),
                ("secateurs", 1),
                ("watering_can_5", 1),
            ],
        );
        open_store(engine, &mut client, nid);
        for (side, _) in [
            ("rake_store", 0),
            ("dibber_store", 1),
            ("spade_store", 2),
            ("trowel_store", 8),
            ("secateurs_store", 3),
            ("wateringcan_store", 4),
        ] {
            press(
                engine,
                &mut client,
                1,
                &format!("farming_tools_side:{side}"),
            );
        }
        let v = tools(engine, &client);
        assert_eq!(bits(v, 0, 0), 1, "rake");
        assert_eq!(bits(v, 1, 1), 1, "dibber");
        assert_eq!(bits(v, 2, 2), 1, "spade");
        assert_eq!(bits(v, 3, 3), 1, "secateurs");
        assert_eq!(bits(v, 4, 7), 6, "watering can (5) is value 6");
        assert_eq!(bits(v, 8, 8), 1, "trowel");
        assert_eq!(total(engine, &client, "rake"), 0);
        assert_eq!(total(engine, &client, "watering_can_5"), 0);

        // A second rake does not fit: the store holds one.
        give(engine, &client, &[("rake", 1)]);
        press(engine, &mut client, 1, "farming_tools_side:rake_store");
        assert_eq!(
            total(engine, &client, "rake"),
            1,
            "a second rake stays in the pack"
        );
        backpack(engine, &client).clear();

        for main in [
            "rake_remove",
            "dibber_remove",
            "spade_remove",
            "trowel_remove",
            "secateurs_remove",
            "wateringcan_remove",
        ] {
            press(engine, &mut client, 1, &format!("farming_tools:{main}"));
        }
        assert_eq!(tools(engine, &client), 0, "everything taken back");
        for o in [
            "rake",
            "dibber",
            "spade",
            "gardening_trowel",
            "secateurs",
            "watering_can_5",
        ] {
            assert_eq!(total(engine, &client, o), 1, "{o} back");
        }
        no_script_errors(engine, "tools");
    });
}

#[test]
fn exchange_stores_and_returns_buckets_compost_and_scarecrows_by_amount() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(
            engine,
            "lep_stack",
            "farming_tools_leprechaun_sitting_lumbridge",
        );
        give(
            engine,
            &client,
            &[
                ("bucket_empty", 8),
                ("bucket_compost", 6),
                ("bucket_supercompost", 6),
                ("scarecrow_complete", 6),
            ],
        );
        open_store(engine, &mut client, nid);
        press(engine, &mut client, 1, "farming_tools_side:buckets_store");
        press(engine, &mut client, 2, "farming_tools_side:buckets_store");
        assert_eq!(
            bits(tools(engine, &client), 9, 13),
            6,
            "Store 1 then Store 5"
        );
        press(engine, &mut client, 3, "farming_tools_side:buckets_store");
        assert_eq!(bits(tools(engine, &client), 9, 13), 8, "Store All");
        assert_eq!(total(engine, &client, "bucket_empty"), 0);

        client.if_button(
            4,
            com("farming_tools_side:compost_store"),
            0xFFFF,
            TypeId::from(0xFFFFu16),
        );
        run(engine, &mut client, 2);
        client.resume_p_countdialog(4);
        run(engine, &mut client, 2);
        assert_eq!(bits(tools(engine, &client), 14, 21), 4, "Store X");
        press(
            engine,
            &mut client,
            3,
            "farming_tools_side:supercompost_store",
        );
        assert_eq!(bits(tools(engine, &client), 22, 29), 6, "supercompost");

        // Scarecrows stop at four.
        press(engine, &mut client, 3, "farming_tools_side:scarecrow_store");
        assert_eq!(scarecrows(engine, &client), 4, "four scarecrows");
        assert_eq!(total(engine, &client, "scarecrow_complete"), 2);

        // Remove: 1, 5, X and All, never more than the pack holds.
        press(engine, &mut client, 1, "farming_tools:buckets_remove");
        assert_eq!(bits(tools(engine, &client), 9, 13), 7);
        press(engine, &mut client, 2, "farming_tools:buckets_remove");
        assert_eq!(bits(tools(engine, &client), 9, 13), 2);
        client.if_button(
            4,
            com("farming_tools:compost_remove"),
            0xFFFF,
            TypeId::from(0xFFFFu16),
        );
        run(engine, &mut client, 2);
        client.resume_p_countdialog(3);
        run(engine, &mut client, 2);
        assert_eq!(bits(tools(engine, &client), 14, 21), 1, "Remove X");
        press(engine, &mut client, 3, "farming_tools:scarecrow_remove");
        assert_eq!(scarecrows(engine, &client), 0, "Remove All");
        assert_eq!(total(engine, &client, "scarecrow_complete"), 6);
        assert_eq!(total(engine, &client, "bucket_empty"), 6);
        assert_eq!(total(engine, &client, "bucket_compost"), 5);

        // A full pack takes nothing.
        give(engine, &client, &[("bucket_empty", 28)]);
        press(engine, &mut client, 3, "farming_tools:supercompost_remove");
        assert_eq!(
            bits(tools(engine, &client), 22, 29),
            6,
            "no room, nothing removed"
        );
        no_script_errors(engine, "stacks");
    });
}

/// Varp 1935: the Herblore Habitat potion store, five bits a potion (varbits 8399-8404).
fn potions(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(1935)
        .as_int()
}

fn count_x(engine: &mut Engine, client: &mut HarnessClient, name: &str, n: i32) {
    client.if_button(4, com(name), 0xFFFF, TypeId::from(0xFFFFu16));
    run(engine, client, 2);
    client.resume_p_countdialog(n);
    run(engine, client, 2);
}

/// Exchange-potions on the Herblore Habitat leprechaun: each of the six 3-dose potions goes in
/// by 1, 5, All and X up to 30, and comes back out the same ways, never past the pack's room.
#[test]
fn ecosystem_leprechaun_stores_six_potions_up_to_thirty() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "lep_potions", "ecosystem_leprechaun");
        give(
            engine,
            &client,
            &[
                ("3doseadvanced_hunter_potion", 3),
                ("3dosefarming_potion", 7),
                ("3dosescentless_potion", 1),
                ("3doseguthix_potion", 1),
                ("3dosesaradomin_potion", 1),
                ("3dosezamorak_potion", 1),
            ],
        );
        client.op_npc(4, nid);
        run(engine, &mut client, 6);
        let p = engine.harness_player(client.pid).unwrap();
        assert!(
            p.is_interface_open(rs_test::names::iface("ecosystem_potion_storage")),
            "the store opened"
        );
        assert!(
            p.is_interface_open(rs_test::names::iface("ecosystem_potion_storage_side")),
            "its side opened"
        );

        press(
            engine,
            &mut client,
            1,
            "ecosystem_potion_storage_side:farming_store",
        );
        assert_eq!(bits(potions(engine, &client), 5, 9), 1, "Store-1");
        press(
            engine,
            &mut client,
            2,
            "ecosystem_potion_storage_side:farming_store",
        );
        assert_eq!(bits(potions(engine, &client), 5, 9), 6, "Store-5");
        count_x(
            engine,
            &mut client,
            "ecosystem_potion_storage_side:hunter_store",
            2,
        );
        assert_eq!(bits(potions(engine, &client), 0, 4), 2, "Store-X");
        for (side, start) in [
            ("scentless_store", 10),
            ("guthix_store", 15),
            ("saradomin_store", 20),
            ("zamorak_store", 25),
        ] {
            press(
                engine,
                &mut client,
                3,
                &format!("ecosystem_potion_storage_side:{side}"),
            );
            assert_eq!(
                bits(potions(engine, &client), start, start + 4),
                1,
                "{side}"
            );
        }
        assert_eq!(total(engine, &client, "3dosefarming_potion"), 1);
        assert_eq!(total(engine, &client, "3dosezamorak_potion"), 0);

        // Thirty is the most of one potion.
        let v = potions(engine, &client) & !(31 << 5) | (29 << 5);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(1935, VarValue::Int(v));
        give(engine, &client, &[("3dosefarming_potion", 5)]);
        press(
            engine,
            &mut client,
            3,
            "ecosystem_potion_storage_side:farming_store",
        );
        assert_eq!(bits(potions(engine, &client), 5, 9), 30, "full at thirty");
        assert_eq!(total(engine, &client, "3dosefarming_potion"), 4);

        // Remove-1, -5, -X and -All, never past the pack's room.
        backpack(engine, &client).clear();
        press(
            engine,
            &mut client,
            1,
            "ecosystem_potion_storage:farming_remove",
        );
        press(
            engine,
            &mut client,
            2,
            "ecosystem_potion_storage:farming_remove",
        );
        count_x(
            engine,
            &mut client,
            "ecosystem_potion_storage:farming_remove",
            3,
        );
        assert_eq!(bits(potions(engine, &client), 5, 9), 21, "Remove 1, 5, X 3");
        press(
            engine,
            &mut client,
            3,
            "ecosystem_potion_storage:farming_remove",
        );
        assert_eq!(
            bits(potions(engine, &client), 5, 9),
            2,
            "Remove-All stops at a full pack"
        );
        assert_eq!(total(engine, &client, "3dosefarming_potion"), 28);
        backpack(engine, &client).clear();
        press(
            engine,
            &mut client,
            3,
            "ecosystem_potion_storage:hunter_remove",
        );
        assert_eq!(bits(potions(engine, &client), 0, 4), 0, "hunter out");
        assert_eq!(total(engine, &client, "3doseadvanced_hunter_potion"), 2);

        press(
            engine,
            &mut client,
            1,
            "ecosystem_potion_storage:close_button",
        );
        let p = engine.harness_player(client.pid).unwrap();
        assert!(
            !p.is_interface_open(rs_test::names::iface("ecosystem_potion_storage")),
            "closed"
        );
        no_script_errors(engine, "potions");
    });
}

/// An item used on an npc (`OPNPCT`), and what it shows.
fn use_on_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    nid: u16,
) -> Conversation {
    let o = id(engine, "obj", obj);
    let slot = (0..28u16)
        .find(|&s| backpack(engine, client).has_at(s, o))
        .unwrap_or_else(|| panic!("{obj} is held")) as i32;
    let mut p = ClientPacket::new();
    p.p2_alt2(o.int())
        .p2_alt2(slot)
        .p2_alt1(nid as i32)
        .p4_alt3(BACKPACK)
        .p1_alt2(0);
    client.send(ClientProt::OpNpcT, &p.finish());
    converse(engine, client, &[], 12)
}

/// A banknote used on a tool leprechaun: "That IS a banknote!" (wiki 2011-05-13 and
/// 2011-05-18), and the note stays in the pack.
#[test]
fn a_banknote_used_on_a_leprechaun_is_already_a_banknote() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "lep_note", "farming_tools_leprechaun");
        give(engine, &client, &[("cert_potato", 1)]);
        let t = use_on_npc(engine, &mut client, "cert_potato", nid);
        assert!(t.said("That IS a banknote!"), "{:?}", t.texts);
        assert_eq!(total(engine, &client, "cert_potato"), 1);
        no_script_errors(engine, "banknote");
    });
}

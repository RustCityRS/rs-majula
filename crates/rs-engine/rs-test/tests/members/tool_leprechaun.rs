//! The tool leprechauns at 647 (`skill_farming`): the Amazing Farming Equipment Store (cache 786
//! interfaces 125 and 126, varp 615 `farming_tools` and varbit 1778) behind Exchange, the
//! Herblore Habitat leprechaun's potion store, a banknote or a crop used on a leprechaun, and
//! Teleport to Vinesweeper and the rabbit hole back. The Lumbridge leprechauns are cache 786's
//! `farming_tools_leprechaun` (map n49_50, by the tree patch west of the castle) and
//! `farming_tools_leprechaun_sitting_lumbridge` (map n50_51, by the hop patch).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse};
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};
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
fn beside(engine: &mut Engine, who: &str, npc: &str) -> (HarnessClient, Nid) {
    beside_in(engine, who, npc, None)
}

/// As [`beside`], for the one that stands in map square `square`.
fn beside_in(
    engine: &mut Engine,
    who: &str,
    npc: &str,
    square: Option<(u16, u16)>,
) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let lep = id(engine, "npc", npc);
    // He wanders while the player logs in: his tile is read after it.
    let mut client = engine.harness_login_returning(who).expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let c = n.npc.pathing.coord;
            n.npc.uid.id() == lep && square.is_none_or(|s| s == (c.x() >> 6, c.z() >> 6))
        })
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
    engine.harness_telejump(
        client.pid,
        x.wrapping_add_signed(dx),
        0,
        z.wrapping_add_signed(dz),
    );
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn run(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..ticks {
        engine.tick();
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

/// No script failed since `before` (`Engine::script_errors` is always empty in the harness).
fn no_script_errors(before: u64, what: &str) {
    assert_eq!(script_errors(), before, "{what}: a script failed");
}

fn script_errors() -> u64 {
    counters::get(&COUNTERS.script_errors)
}

fn open_store(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) {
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
        let errors = script_errors();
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
        no_script_errors(errors, "tools");
    });
}

#[test]
fn exchange_stores_and_returns_buckets_compost_and_scarecrows_by_amount() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = script_errors();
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
        no_script_errors(errors, "stacks");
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
        let errors = script_errors();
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
        // He wanders off: a player clicks him again.
        let store = rs_test::names::iface("ecosystem_potion_storage");
        let mut said = Vec::new();
        for _ in 0..5 {
            client.op_npc(4, nid);
            said.extend(run(engine, &mut client, 6));
            let player = engine.harness_player(client.pid).unwrap();
            if player.is_interface_open(store) {
                break;
            }
        }
        let at = engine.get_npc(nid).unwrap().npc.pathing.coord;
        let p = engine.harness_player(client.pid).unwrap();
        assert!(
            p.is_interface_open(store),
            "the store opened: {said:?}, {:?} by {at:?}",
            p.pathing.coord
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
        no_script_errors(errors, "potions");
    });
}

/// An item used on an npc (`OPNPCT`), and what it shows.
fn use_on_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    nid: Nid,
) -> Conversation {
    let o = id(engine, "obj", obj);
    let slot = (0..28u16)
        .find(|&s| backpack(engine, client).has_at(s, o))
        .unwrap_or_else(|| panic!("{obj} is held")) as i32;
    let mut p = ClientPacket::new();
    p.p2_alt2(o.int())
        .p2_alt2(slot)
        .p2_alt1(nid.int())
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
        let errors = script_errors();
        let (mut client, nid) = beside(engine, "lep_note", "farming_tools_leprechaun");
        give(engine, &client, &[("cert_potato", 1)]);
        let t = use_on_npc(engine, &mut client, "cert_potato", nid);
        assert!(t.said("That IS a banknote!"), "{:?}", t.texts);
        assert_eq!(total(engine, &client, "cert_potato"), 1);
        no_script_errors(errors, "banknote");
    });
}

/// Every one of a crop held becomes notes, under one item box (26RfGbqZa6Y, 2011-12-13: 10
/// lantadymes to 10 notes, then 7 more join them), and what is not a crop stays as it is.
#[test]
fn crops_used_on_a_leprechaun_become_banknotes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = script_errors();
        let (mut client, nid) = beside(engine, "lep_crops", "farming_tools_leprechaun");
        give(
            engine,
            &client,
            &[
                ("spade", 1),
                ("unidentified_lantadyme", 10),
                ("lantadyme", 1),
                ("potato", 2),
            ],
        );
        for (crop, cert, count) in [
            ("unidentified_lantadyme", "cert_unidentified_lantadyme", 10),
            ("lantadyme", "cert_lantadyme", 1),
            ("potato", "cert_potato", 2),
        ] {
            let t = use_on_npc(engine, &mut client, crop, nid);
            assert!(
                t.said("The leprechaun exchanges your items for banknotes."),
                "{crop}: {:?}",
                t.texts
            );
            assert_eq!(total(engine, &client, crop), 0, "{crop} swapped");
            assert_eq!(total(engine, &client, cert), count, "{cert}");
        }
        let note = id(engine, "obj", "cert_unidentified_lantadyme");
        assert!(
            backpack(engine, &client).has_at(1, note),
            "the notes land in the first herb's slot"
        );

        let herb = id(engine, "obj", "unidentified_lantadyme");
        for slot in 10..17 {
            backpack(engine, &client).set(slot, herb, 1);
        }
        use_on_npc(engine, &mut client, "unidentified_lantadyme", nid);
        assert_eq!(
            total(engine, &client, "cert_unidentified_lantadyme"),
            17,
            "seven more join the ten"
        );

        let t = use_on_npc(engine, &mut client, "spade", nid);
        assert!(!t.said("exchanges your items"), "{:?}", t.texts);
        assert_eq!(total(engine, &client, "spade"), 1);
        no_script_errors(errors, "crops");
    });
}

/// The South Falador leprechaun takes no cabbages (wiki 2011-05-13 and 2011-05-18); the
/// Lumbridge one does.
#[test]
fn the_south_falador_leprechaun_refuses_cabbages() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors = script_errors();
        let (mut client, nid) = beside_in(
            engine,
            "lep_cabbage",
            "farming_tools_leprechaun_fiddler",
            Some((47, 51)),
        );
        give(engine, &client, &[("cabbage", 3), ("potato", 1)]);
        use_on_npc(engine, &mut client, "cabbage", nid);
        assert_eq!(total(engine, &client, "cabbage"), 3, "cabbages refused");
        use_on_npc(engine, &mut client, "potato", nid);
        assert_eq!(total(engine, &client, "cert_potato"), 1, "a potato is not");
        no_script_errors(errors, "cabbages");
    });
}

/// Teleport: "Avach nimporto!", the rings round the player, Vinesweeper five ticks after the
/// words, and the rabbit hole there leads back to where he left (ameeZ4g25HM, 2010-06-18).
#[test]
fn teleport_goes_to_vinesweeper_and_its_rabbit_hole_back() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (who, npc, op) in [
            ("lep_tele", "farming_tools_leprechaun", 4),
            ("lep_tele_eco", "ecosystem_leprechaun", 5),
        ] {
            let errors = script_errors();
            let (mut client, nid) = beside(engine, who, npc);
            let at = |engine: &Engine, client: &HarnessClient| {
                let c = engine.harness_player(client.pid).unwrap().pathing.coord;
                (c.x(), c.z())
            };
            set_recording(true);
            forget_calls();
            client.op_npc(op, nid);
            let (mut from, mut words, mut jump) = ((0, 0), None, None);
            for tick in 0..20 {
                engine.tick();
                if words.is_none() && !calls_for("spotanim_pl").is_empty() {
                    words = Some(tick);
                    from = at(engine, &client);
                }
                if at(engine, &client) == (1638, 4709) {
                    jump = Some(tick);
                    break;
                }
            }
            set_recording(false);
            let (words, jump) = (words.expect("he cast"), jump.expect("at Vinesweeper"));
            assert_eq!(jump - words, 5, "{npc}: ticks from the words to the jump");

            run(engine, &mut client, 3);
            client.op_loc(1, 1637, 4710, TypeId::from_int(29534));
            run(engine, &mut client, 8);
            assert_eq!(at(engine, &client), from, "{npc}: back where he left");
            no_script_errors(errors, npc);
        }
    });
}

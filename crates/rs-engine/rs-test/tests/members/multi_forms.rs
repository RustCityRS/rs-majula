//! Npcs and locs that take their form from a variable the client is now sent
//! (`varp_transmit_647` in rs-pack): what the new form offers has to answer. An
//! npc's click runs the trigger of the npc that is placed, not of its form.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// `^routequest_complete`: In Search of the Myreque, without which Veliaf says nothing.
const ROUTEQUEST_COMPLETE: i32 = 105;

/// A tile of map square (`mx`, `mz`).
fn tile(mx: u16, mz: u16, x: u16, z: u16) -> (u16, u16) {
    (mx * 64 + x, mz * 64 + z)
}

fn varp(engine: &Engine, name: &str) -> u16 {
    let varp = engine.cache.varps.get_by_debugname(name);
    varp.unwrap_or_else(|| panic!("no varp {name}")).id.g2()
}

fn get(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    player.vars.get(v).as_int()
}

fn set(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(v, VarValue::Int(value));
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    client
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

/// Stands beside the placed npc of that name and talks to it.
fn talk(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Conversation {
    let want: TypeId = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let (nid, coord) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .unwrap_or_else(|| panic!("{name} is placed"));
    let (x, level, z) = (coord.x(), coord.y(), coord.z());
    let (sx, sz) = [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]
        .into_iter()
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {name}"));
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    talk_to(client, nid);
    converse(engine, client, &[], 60)
}

#[test]
fn cornelius_takes_the_job_and_serves_the_bank() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_teller");
        // The booth (bits 15 and 16) and the wall (17 and 18) are repaired.
        set(engine, &client, "myreque_2_main_var", 1 << 15 | 1 << 17);
        let t = talk(engine, &mut client, "burgh_potential_bank_teller_multinpc");
        assert!(t.said("Do you fancy the job?"), "{:?}", t.texts);
        let teller = get(engine, &client, "myreque_2_main_var") >> 19 & 3;
        assert_eq!(teller, 1, "he is the bank teller");

        let t = talk(engine, &mut client, "burgh_actual_bank_teller_multinpc");
        assert!(t.said("How may I help you?"), "{:?}", t.texts);
    });
}

#[test]
fn the_blood_tithe_npcs_answer() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_tithe");
        // blood_tithe_visible, bits 23 and 24.
        set(engine, &client, "myreque_2_main_var", 1 << 23);
        let t = talk(engine, &mut client, "npc_3510");
        assert!(t.said("draining my blood"), "Wiskit: {:?}", t.texts);
        for juvinate in ["burgh_juve1_multinpc", "burgh_juve2_multinpc"] {
            let t = talk(engine, &mut client, juvinate);
            assert!(t.said("delicious blood"), "{juvinate}: {:?}", t.texts);
        }
        // Form 2, after the fight (300): Veliaf stands in Wiskit's place.
        set(engine, &client, "myreque_2_main_var", 2 << 23);
        set(engine, &client, "myreque2_multivar", 300);
        set(engine, &client, "routequest", ROUTEQUEST_COMPLETE);
        let t = talk(engine, &mut client, "npc_3510");
        assert!(
            t.said("Hey there, how's it going?"),
            "Veliaf: {:?}",
            t.texts
        );
    });
}

#[test]
fn both_doors_of_rashiliyias_tomb_lead_in() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_tomb");
        // The cache's "Enter" is the left door's fourth option and the right door's third.
        for (door, op, x) in [
            ("zq_rash_door_bottom_left_multi", 4, 37),
            ("zq_rash_door_bottom_right_multi", 3, 36),
        ] {
            let loc = engine.cache.locs.get_by_debugname(door).unwrap().id;
            let (x, z) = tile(45, 48, x, 19);
            set(engine, &client, "zombiequeen", 15);
            set(engine, &client, "zq_temp", 2);
            engine.harness_telejump(client.pid, x, 0, z + 1);
            settle(engine, &mut client, 3);
            client.op_loc(op, x, z, loc);
            settle(engine, &mut client, 6);
            let at = engine.harness_player(client.pid).unwrap().pathing.coord;
            assert_eq!((at.x(), at.z()), tile(45, 148, 49, 53), "{door}");
            engine.harness_close_modal(client.pid);
        }
    });
}

#[test]
fn sandy_stands_at_the_window_too() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The desk's Sandy hides while he is distracted; this one shows then.
        let looking = engine.cache.npcs.get_by_debugname("handsand_sandy_looking");
        let id = looking.unwrap().id;
        let placed = engine.npc_list.npcs.iter().flatten();
        assert_eq!(placed.filter(|n| n.npc.uid.id() == id).count(), 1);
    });
}

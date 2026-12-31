//! Npcs and locs that take their form from a variable the client is now sent
//! (`varp_transmit_647` in rs-pack): what the new form offers has to answer. An
//! npc's click runs the trigger of the npc that is placed, not of its form.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_grid::CoordGrid;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The backpack's component.
const BACKPACK: i32 = 149 << 16;

/// The bank's interface.
const BANK: u16 = 762;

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

/// The first npc placed with that name, and where it is now.
fn placed(engine: &Engine, name: &str) -> (Nid, CoordGrid) {
    let want: TypeId = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let npcs = engine.npc_list.npcs.iter().flatten();
    npcs.filter(|n| n.npc.uid.id() == want)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .next()
        .unwrap_or_else(|| panic!("{name} is placed"))
}

/// Stands beside the placed npc of that name and talks to it. Some of them wander, so a side of it
/// can have a wall between: then the next side.
fn talk(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Conversation {
    let mut last = None;
    for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)] {
        let (nid, at) = placed(engine, name);
        let (x, level) = (at.x().wrapping_add_signed(dx), at.y());
        let z = at.z().wrapping_add_signed(dz);
        if rsmod::is_flagged(x, z, level, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, x, level, z);
        settle(engine, client, 3);
        talk_to(client, nid);
        let t = converse(engine, client, &[], 60);
        let reached = !t.messages.iter().any(|m| m.contains("I can't reach that"));
        last = Some(t);
        if reached {
            break;
        }
    }
    last.unwrap_or_else(|| panic!("a walkable tile beside {name}"))
}

#[test]
fn cornelius_takes_the_job_and_serves_the_bank() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_teller");
        // The booth (bits 15 and 16) and the wall (17 and 18) are repaired.
        set(engine, &client, "myreque_2_main_var", 1 << 15 | 1 << 17);
        let t = talk(engine, &mut client, "burgh_potential_bank_teller_multinpc");
        assert!(
            t.said("Do you fancy the job?"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        let teller = get(engine, &client, "myreque_2_main_var") >> 19 & 3;
        assert_eq!(teller, 1, "he is the bank teller");

        // From the customers' side of the repaired booth.
        let (x, z) = tile(54, 50, 39, 11);
        engine.harness_telejump(client.pid, x, 0, z);
        settle(engine, &mut client, 3);
        let (teller, _) = placed(engine, "burgh_actual_bank_teller_multinpc");
        talk_to(&mut client, teller);
        let t = converse(engine, &mut client, &[], 60);
        assert!(
            t.said("How may I help you?"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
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
        assert!(
            t.said("draining my blood"),
            "Wiskit: {:?} {:?}",
            t.texts,
            t.messages
        );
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
fn the_right_door_of_rashiliyias_tomb_leads_in() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_tomb");
        // "Enter" is the cache's third option of the open right door. (The left door has it as its
        // fourth, which the harness cannot send.)
        let door = "zq_rash_door_bottom_right_multi";
        let door = engine.cache.locs.get_by_debugname(door).unwrap().id;
        let (x, z) = tile(45, 48, 36, 19);
        set(engine, &client, "zombiequeen", 15);
        set(engine, &client, "zq_temp", 2);
        engine.harness_telejump(client.pid, x, 0, z + 1);
        settle(engine, &mut client, 3);
        client.op_loc(3, x, z, door);
        settle(engine, &mut client, 6);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((at.x(), at.z()), tile(45, 148, 49, 53));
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

/// The npcs of that name in the world.
fn nids(engine: &Engine, name: &str) -> Vec<Nid> {
    let want = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let npcs = engine.npc_list.npcs.iter().flatten();
    npcs.filter(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .collect()
}

#[test]
fn burgh_de_rotts_repaired_booth_opens_the_bank() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_booth");
        // The booth and the wall are repaired and Cornelius is hired.
        let hired = 1 << 15 | 1 << 17 | 1 << 19;
        set(engine, &client, "myreque_2_main_var", hired);
        let booth = "burgh_bank_booth_multiloc";
        let booth = engine.cache.locs.get_by_debugname(booth).unwrap().id;
        let (x, z) = tile(54, 50, 38, 11);
        engine.harness_telejump(client.pid, x + 1, 0, z);
        settle(engine, &mut client, 3);
        // Use-quickly.
        client.op_loc(2, x, z, booth);
        settle(engine, &mut client, 5);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.is_interface_open(BANK), "the bank is open");
    });
}

#[test]
fn only_the_general_who_fights_stands_in_the_arena() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_general");
        // Bouncer is beaten: Justin's talk brings the General.
        set(engine, &client, "arenaquest", 11);
        let before = nids(engine, "general_khazard").len();
        let t = talk(engine, &mut client, "justin_servil");
        assert!(
            t.said("The agreement was"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        assert_eq!(nids(engine, "general_khazard").len(), before + 1);
        // arena_general_state, bits 6 and 7: 1 shows the arena's multinpc on the same tile.
        assert_eq!(get(engine, &client, "arena_var2") >> 6 & 3, 0);
    });
}

fn strong(engine: &mut Engine, client: &mut HarnessClient) {
    for stat in ["attack", "strength", "defence"] {
        client.client_cheat(&format!("setstat {stat} 99"));
        settle(engine, client, 2);
    }
    // And the life points of level 99: both bosses attack as soon as they appear, and the Evil
    // Spirit hits up to 280.
    let player = engine.harness_player_mut(client.pid).unwrap();
    life::set(player, 99 * life::SCALE);
}

/// Fights the npc, a hit from beaten, until the bits `mask` of the varp are `want`.
fn beat(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    varp: &str,
    mask: i32,
    want: i32,
) {
    engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
    let mut log = Vec::new();
    for tick in 0..300 {
        if get(engine, client, varp) & mask == want {
            break;
        }
        client.send(ClientProt::NoTimeout, &[]);
        if tick % 15 == 0 && engine.get_npc(nid).is_some() {
            client.op_npc(2, nid);
        }
        let player = engine.harness_player_mut(client.pid);
        life::set(player.expect("still in the game"), 99 * life::SCALE);
        engine.tick();
        for (_, m) in HarnessClient::game_messages(&client.packets()) {
            log.push(format!("[{tick}] {m}"));
        }
    }
    let now = get(engine, client, varp) & mask;
    assert_eq!(now, want, "{varp} after the fight: {log:?}");
}

/// `ics_little_priestvis`, bits 14 and 15 of `ics_little_multi`: 1 hides Sophanem's High Priest.
const PRIEST_HIDDEN: i32 = 1 << 14;

#[test]
fn gadderanks_falls_and_lies_wounded() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_gadder");
        strong(engine, &mut client);
        // The station (260) stands: his talk ends in the fight.
        set(engine, &client, "myreque2_multivar", 260);
        set(engine, &client, "myreque_2_main_var", 1 << 23);
        let gadderanks = nids(engine, "burgh_gadderanks_multinpc")[0];
        let t = talk(engine, &mut client, "burgh_gadderanks_multinpc");
        assert!(
            t.said("We'll see about that"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
        beat(
            engine,
            &mut client,
            gadderanks,
            "myreque2_multivar",
            511,
            280,
        );
        settle(engine, &mut client, 3);
        assert_eq!(nids(engine, "burgh_gadderanks_wounded").len(), 1);
    });
}

#[test]
fn the_brewing_control_stops_when_the_evil_spirit_falls() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_spirit");
        strong(engine, &mut client);
        // The wrench is blessed (11).
        set(engine, &client, "rum_deal_quest", 11);
        let wrench = engine.cache.objs.get_by_debugname("deal_wrench_blessed");
        let wrench = wrench.unwrap().id;
        let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&backpack).unwrap().set(0, wrench, 1);
        let control = engine.cache.locs.get_by_debugname("deal_multicontrol");
        let control = control.unwrap().id;
        let (x, z) = tile(33, 79, 31, 44);
        engine.harness_telejump(client.pid, x + 1, 1, z - 1);
        settle(engine, &mut client, 3);
        client.op_loc_t(x, z, control, BACKPACK, 0, wrench);
        settle(engine, &mut client, 4);
        // deal_multi_hopper, bits 5 and 6 of deal_var: 1 spins.
        assert_eq!(get(engine, &client, "deal_var") >> 5 & 3, 1, "it spins");
        let spirit = nids(engine, "deal_evil_spirit")[0];
        beat(engine, &mut client, spirit, "rum_deal_quest", !0, 12);
        settle(engine, &mut client, 3);
        assert_eq!(get(engine, &client, "deal_var") >> 5 & 3, 0, "it stops");
    });
}

#[test]
fn the_high_priest_is_back_once_the_possessed_priest_falls() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "multi_priest");
        strong(engine, &mut client);
        // The ceremony (19), at the east chamber's door.
        set(engine, &client, "main_ics_var", 19);
        set(engine, &client, "ics_little_multi", PRIEST_HIDDEN);
        let door = "icthalarins_ancient_temple_door";
        let door = engine.cache.locs.get_by_debugname(door).unwrap().id;
        let (x, z) = tile(51, 143, 42, 47);
        engine.harness_telejump(client.pid, x, 0, z);
        settle(engine, &mut client, 3);
        client.op_loc(1, x, z, door);
        let t = converse(engine, &mut client, &[], 100);
        assert!(t.said("protect us"), "{:?} {:?}", t.texts, t.messages);
        let priest = nids(engine, "ics_little_possessedpriest")[0];
        beat(engine, &mut client, priest, "main_ics_var", 31, 21);
        assert_eq!(get(engine, &client, "ics_little_multi") & 3 << 14, 0);
        let t = talk(engine, &mut client, "ics_little_hipriest_town");
        assert!(
            t.said("We have defeated The Devourer"),
            "{:?} {:?}",
            t.texts,
            t.messages
        );
    });
}

/// Saves the varps with those values, then logs in again.
fn after_login(engine: &mut Engine, name: &str, saved: [(&str, i32); 2]) -> HarnessClient {
    let client = login(engine, name);
    for (varp, value) in saved {
        set(engine, &client, varp, value);
    }
    let mut client = engine.harness_relog(client.pid, name).expect("relog");
    settle(engine, &mut client, 10);
    client
}

#[test]
fn an_older_save_gets_the_high_priest_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // Back in the chamber (25) and complete (26): both need him.
        for stage in [25, 26] {
            let saved = [("main_ics_var", stage), ("ics_little_multi", PRIEST_HIDDEN)];
            let mut client = after_login(engine, "multi_save", saved);
            assert_eq!(get(engine, &client, "ics_little_multi") & 3 << 14, 0);
            let t = talk(engine, &mut client, "ics_little_hipriest_town");
            assert!(!t.texts.is_empty(), "he answers at {stage}");
        }
        // With the symbol just made (18) he is away at the ceremony.
        let saved = [("main_ics_var", 18), ("ics_little_multi", PRIEST_HIDDEN)];
        let client = after_login(engine, "multi_save", saved);
        assert_eq!(
            get(engine, &client, "ics_little_multi") & 3 << 14,
            PRIEST_HIDDEN
        );
    });
}

#[test]
fn an_older_save_s_blood_tithe_is_over() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The station (260) stands; after the fight (300) it is Veliaf; at the end (430) nobody.
        for (stage, form) in [(260, 1), (300, 2), (430, 3)] {
            let saved = [
                ("myreque2_multivar", stage),
                ("myreque_2_main_var", 1 << 23),
            ];
            let client = after_login(engine, "multi_tithe2", saved);
            let now = get(engine, &client, "myreque_2_main_var") >> 23 & 3;
            assert_eq!(now, form, "at {stage}");
        }
    });
}

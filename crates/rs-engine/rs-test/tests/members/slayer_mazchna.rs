//! Mazchna's and Vannaka's requirements and slayer tasks (`skill_slayer`), Mazchna.wiki,
//! Vannaka.wiki and the Jagex Knowledge Base's amounts (May 2011).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::world;
use rs_test::talk::{Conversation, converse, settexts};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SLAYER: usize = 18;
const HILL_GIANTS: i32 = 14;
const MAZCHNA: &str = "slayer_master_2_multi";
const VANNAKA: &str = "slayer_master_3";
const MAZCHNA_TASKS: [i32; 23] = [
    8, 9, 10, 11, 12, 13, 14, 21, 22, 23, 37, 38, 39, 44, 47, 51, 53, 62, 68, 77, 78, 108, 34,
];

fn varp(engine: &Engine, name: &str) -> u16 {
    engine.cache.varps.debugnames.get(name).unwrap().g2()
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v)
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v, VarValue::Int(value));
}

fn gem(engine: &Engine) -> TypeId {
    *engine.cache.objs.debugnames.get("slayer_gem").unwrap()
}

/// (backpack slot, how many) of the enchanted gem.
fn gems(engine: &Engine, client: &HarnessClient) -> (Option<u16>, u32) {
    let o = gem(engine);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    ((0..28).find(|&s| inv.has_at(s, o)), inv.total(o))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, x: u16, z: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, x, z)
        .expect("login");
    ticks(engine, &mut client, 10);
    client
}

fn beside(x: u16, z: u16) -> impl Iterator<Item = (u16, u16)> {
    [(0, 1), (1, 0), (0, -1), (-1, 0), (1, 1), (-1, -1)]
        .into_iter()
        .map(move |(dx, dz): (i16, i16)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
}

/// A spawned npc of that name on the ground level: its nid and tile.
fn npc(engine: &Engine, name: &str) -> (Nid, u16, u16) {
    npc_other(engine, name, None)
}

/// As `npc`, passing over one already used (a killed npc stays listed until it respawns).
fn npc_other(engine: &Engine, name: &str, skip: Option<Nid>) -> (Nid, u16, u16) {
    let want = *engine.cache.npcs.debugnames.get(name).unwrap();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            n.npc.uid.id() == want && n.npc.pathing.coord.y() == 0 && Some(n.npc.uid.nid()) != skip
        })
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

/// What an op shows: its boxes (taking `choices`) and chat lines.
fn shown(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut first: Vec<String> = Vec::new();
    let mut chat: Vec<String> = Vec::new();
    for _ in 0..12 {
        engine.tick();
        let packets = client.packets();
        first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
        chat.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
        if !first.is_empty() {
            break;
        }
    }
    let mut t = Conversation::default();
    if !first.is_empty() {
        let more = converse(engine, client, choices, 300);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        first.extend(more.texts);
        chat.extend(more.messages);
    }
    t.texts = first;
    t.messages = chat;
    t
}

/// A master's op (1 Talk-to, 3 Get-task).
fn master(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    op: u8,
    choices: &[&str],
) -> Conversation {
    let (nid, x, z) = npc(engine, name);
    for at in beside(x, z) {
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        ticks(engine, client, 2);
        client.op_npc(op, nid);
        let t = shown(engine, client, choices);
        if !t.texts.is_empty() {
            return t;
        }
    }
    panic!("{name} was never reached");
}

/// Sets the combat stats so the combat level is well above (`99`) or below (`1`) a master's.
fn set_combat(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [0, 1, 2] {
        player.stats.levels[skill] = level;
        player.stats.base_levels[skill] = level;
    }
}

fn priest_in_peril_done(engine: &mut Engine, client: &HarnessClient) {
    set_var(engine, client, "priestperil", 60);
}

#[test]
fn mazchna_asks_combat_20_and_priest_in_peril() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_mazreq", 3222, 3218);
        priest_in_peril_done(engine, &client);
        let t = master(engine, &mut client, MAZCHNA, 3, &[]);
        assert!(t.said("not strong enough"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "combat 3");

        set_combat(engine, &client, 40);
        set_var(engine, &client, "priestperil", 0);
        let (nid, _, _) = npc(engine, MAZCHNA);
        client.op_npc(3, nid);
        shown(engine, &mut client, &[]);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "no quest");
        assert_eq!(gems(engine, &client).1, 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn mazchna_gives_a_task_and_the_gem_contacts_him() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_maz", 3222, 3218);
        set_combat(engine, &client, 40);
        priest_in_peril_done(engine, &client);
        let t = master(engine, &mut client, MAZCHNA, 3, &["Okay, great!"]);
        let task = var(engine, &client, "slayer_target");
        let count = var(engine, &client, "slayer_count");
        assert!(MAZCHNA_TASKS.contains(&task), "task {task}; {:?}", t.texts);
        let amounts = match task {
            108 => 30..=59,
            _ => 40..=69,
        };
        assert!(amounts.contains(&count), "task {task} count {count}");
        assert!(t.said("Your new task is to kill"), "{:?}", t.texts);
        let (slot, held) = gems(engine, &client);
        assert_eq!(held, 1, "the gem is given");

        client.if_button(1, BACKPACK, slot.unwrap(), gem(engine));
        let t = shown(engine, &mut client, &["How am I doing so far?", "Who are you?"]);
        assert!(t.said("only "), "{:?}", t.texts);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn vannaka_asks_combat_40_and_keeps_an_unfinished_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_van", 3222, 3218);
        let t = master(engine, &mut client, VANNAKA, 3, &[]);
        assert!(t.said("not strong enough"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "slayer_target"), 0, "combat 3");

        set_combat(engine, &client, 60);
        let t = master(engine, &mut client, VANNAKA, 3, &["Okay, great!"]);
        let task = var(engine, &client, "slayer_target");
        let count = var(engine, &client, "slayer_count");
        assert!(t.said("Your new task is to kill"), "{:?}", t.texts);
        assert!(task != 0, "{:?}", t.texts);
        let amounts = if [24, 54, 65].contains(&task) {
            30..=59
        } else {
            60..=119
        };
        assert!(amounts.contains(&count), "task {task} count {count}");

        let t = master(
            engine,
            &mut client,
            VANNAKA,
            1,
            &["I need another assignment."],
        );
        assert!(t.said("You're still hunting"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "slayer_target"), task);
        assert_eq!(var(engine, &client, "slayer_count"), count);

        let slot = gems(engine, &client).0.unwrap();
        client.if_button(1, BACKPACK, slot, gem(engine));
        let t = shown(engine, &mut client, &["Who are you?"]);
        assert!(t.said("My name is Vannaka"), "{:?}", t.texts);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn a_hill_giant_counts_for_the_task_and_pays_slayer_xp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_giant", 3222, 3218);
        set_var(engine, &client, "slayer_target", HILL_GIANTS);
        set_var(engine, &client, "slayer_count", 2);
        set_combat(engine, &client, 99);
        world::ready_to_fight(&mut client);
        let before = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER];
        let (nid, x, z) = npc(engine, "giant");
        let at = beside(x, z).next().expect("a tile beside the hill giant");
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        life::set(
            engine.harness_player_mut(client.pid).unwrap(),
            99 * life::SCALE,
        );
        ticks(engine, &mut client, 3);
        client.op_npc(2, nid);
        for tick in 0..120 {
            // One life point, so a hit kills.
            if let Some(n) = engine.get_npc_mut(nid) {
                n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] = 1;
            }
            if let Some(player) = engine.harness_player_mut(client.pid) {
                life::set(player, 99 * life::SCALE);
            }
            engine.tick();
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            // One kill: the giants attack first, and the player would go on to the next.
            if var(engine, &client, "slayer_count") != 2 {
                break;
            }
        }
        assert_eq!(var(engine, &client, "slayer_count"), 1);
        let after = engine.harness_player(client.pid).unwrap().stats.xp[SLAYER];
        assert_eq!(after - before, 350);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

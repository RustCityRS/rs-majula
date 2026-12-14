//! Lunar Diplomacy, part 1: Lokar Searunner's start in Rellekka, Brundt's seal of passage and the
//! sail to the Pirates' Cove (dialogue: 2013 transcript, rev 8495653, quest unchanged since).

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

// Stat indexes of 647's skill order.
const DEFENCE: usize = 1;
const MAGIC: usize = 6;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;
const CRAFTING: usize = 12;
const MINING: usize = 14;
const HERBLORE: usize = 15;

static TURN: Mutex<()> = Mutex::new(());

fn npc(engine: &Engine, name: &str) -> (u16, u16, u16) {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .map(|(nid, c)| (nid, c.x(), c.z()))
        .next()
        .unwrap_or_else(|| panic!("npc {name} is spawned"))
}

fn set_varp(engine: &mut Engine, pid: u16, name: &str, value: i32) {
    let varp = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(value));
}

fn quest(engine: &Engine, pid: u16) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("lunar_quest").unwrap().id;
    engine
        .harness_player(pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
        & 0xFFFFF
}

/// A player in Rellekka beside npc `name`, who meets (or, with `fit` false, misses Magic) the
/// start's requirements.
fn visitor(engine: &mut Engine, who: &str, name: &str, fit: bool) -> (HarnessClient, u16) {
    engine.harness_reset();
    let (nid, x, z) = npc(engine, name);
    let client = engine.harness_login_returning(who).expect("login");
    engine.cycle();
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let needs = [
        (CRAFTING, 61),
        (DEFENCE, 40),
        (FIREMAKING, 49),
        (MINING, 60),
        (HERBLORE, 5),
        (MAGIC, if fit { 65 } else { 64 }),
        (WOODCUTTING, 55),
    ];
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (stat, level) in needs {
        player.stats.levels[stat] = level;
        player.stats.base_levels[stat] = level;
    }
    for (varp, value) in [("zanaris", 6), ("viking", 10), ("runemysteries", 6), ("zombiequeen", 15)] {
        set_varp(engine, client.pid, varp, value);
    }
    let mut client = client;
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn seals(engine: &Engine, pid: u16) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let seal = engine.cache.objs.get_by_debugname("lunar_seal_of_passage").unwrap().id;
    engine.harness_player(pid).unwrap().invs.get(&inv).unwrap().total(seal)
}

#[test]
fn lokar_starts_brundt_gives_the_seal_and_lokar_sails_to_the_cove() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, lokar) = visitor(engine, "lunar_a", "lokar_searunner", true);
        talk_to(&mut client, lokar);
        let talk = converse(
            engine,
            &mut client,
            &["You've been away", "Why did you leave?", "Why not, I've always"],
            400,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("Don't talk to me outerlander! I don't have time for the likes of you!"),
            "{:?}",
            talk.texts
        );
        assert_eq!(quest(engine, client.pid), 10, "Lokar starts the quest");

        let (mut client, brundt) = visitor(engine, "lunar_b", "viking_brundt", true);
        set_varp(engine, client.pid, "lunar_quest", 10);
        talk_to(&mut client, brundt);
        let talk = converse(engine, &mut client, &[], 300);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("A seal of passage? Whatever for?"), "{:?}", talk.texts);
        assert_eq!(seals(engine, client.pid), 1, "Brundt gives the seal");

        // Back to Lokar with the seal: he sails the player to the Pirates' Cove (map square 34,59).
        let (nid, lx, lz) = npc(engine, "lokar_searunner");
        engine.harness_telejump(client.pid, lx + 1, 0, lz);
        for _ in 0..3 {
            engine.cycle();
        }
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Arrr! Yar!"], 400);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("I suppose that will have to do."), "{:?}", talk.texts);
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(
            c.x() / 64 == 34 && c.z() / 64 == 59,
            "at the Pirates' Cove, not {},{}",
            c.x(),
            c.z()
        );
    });
}

#[test]
fn lokar_turns_away_a_player_whose_magic_is_too_low() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, lokar) = visitor(engine, "lunar_c", "lokar_searunner", false);
        talk_to(&mut client, lokar);
        let talk = converse(engine, &mut client, &[], 200);
        assert!(
            talk.said("Your skills are blatantly lacking. You need to go practice more!"),
            "{:?}",
            talk.texts
        );
        assert_eq!(quest(engine, client.pid), 0, "the quest is not started");
    });
}

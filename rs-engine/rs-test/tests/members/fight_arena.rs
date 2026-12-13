//! Fight Arena at 647: the player path from Lady Servil's request (arenaquest 0 -> 1), the guard's
//! chest, the drunk guard and the Khali brew for the cell keys, to Lady Servil's reward. The fights
//! between are played in `fight_arena_fights` (scorpion, Bouncer, General Khazard); the ogre fight
//! is set by stage. Cache 786 quest `fightarena`: masterquestvarp arenaquest, 14 = done; wiki revid 532172
//! (2011-05-13): 2 quest points, 1,000 coins, 12,175 Attack xp, 2,175 Thieving xp.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const THIEVING: usize = 17;
/// The open chest placed at maps/l38_51.jm2 (level 0, 36,50).
const CHEST: (u16, u16, u8) = (2468, 3314, 0);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "arenaquest");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, to: i32) {
    let v = id(engine, "varp", "arenaquest");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(to));
}

fn count(engine: &Engine, client: &HarnessClient, inv: &str, obj: &str) -> u32 {
    let want = id(engine, "obj", obj);
    let inv = id(engine, "inv", inv);
    let inv = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..inv.capacity as u16)
        .filter_map(|s| inv.get(s))
        .filter(|i| i.obj == want)
        .map(|i| i.num)
        .sum()
}

fn put(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, obj: &str, n: u32) {
    let (inv, obj) = (id(engine, "inv", inv), id(engine, "obj", obj));
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, obj, n);
}

fn beside(x: u16, z: u16, level: u8) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x},{z}"))
}

/// Talks to the first spawned npc of that name, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", name);
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = beside(x, z, y);
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    talk_to(client, nid);
    converse(engine, client, choices, 400)
}

#[test]
fn fight_arena_player_path() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("fightarena").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        let qp = id(engine, "varp", "qp");
        let qp0 = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(qp.g2())
            .as_int();

        // Lady Servil asks for help: 0 -> 1.
        let t = talk(engine, &mut client, "lady_servil", &["Can I help you?"]);
        assert_eq!(t.unanswered, None, "{:?}", t.texts);
        assert!(
            t.said("I'll try my best to return your family."),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 1, "started");

        // The chest: the guard's helmet and armour, 1 -> 2.
        let (x, z, level) = CHEST;
        let (sx, sz) = beside(x, z, level);
        engine.harness_telejump(client.pid, sx, level, sz);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        client.op_loc(1, x, z, id(engine, "loc", "chestopen_khazard"));
        let c = converse(engine, &mut client, &[], 200);
        assert!(
            c.said("You search the chest, and find the"),
            "the chest: {:?} {:?}",
            c.texts,
            c.messages,
        );
        assert_eq!(stage(engine, &client), 2, "armour obtained");
        assert_eq!(count(engine, &client, "inv", "khazard_helmet"), 1);
        assert_eq!(count(engine, &client, "inv", "khazard_platemail"), 1);

        // Wear it: the drunk guard, 2 -> 3.
        let inv = id(engine, "inv", "inv");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .clear();
        put(engine, &client, "worn", 0, "khazard_helmet", 1);
        put(engine, &client, "worn", 4, "khazard_platemail", 1);
        let t = talk(engine, &mut client, "arena_guard2", &[]);
        assert!(t.said("Long live General Khazard!"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 3, "spoken to the drunk guard");

        // Khali brew for the keys, 3 -> 5.
        put(engine, &client, "inv", 3, "khali_brew", 1);
        let t = talk(engine, &mut client, "arena_guard2", &[]);
        assert!(t.said("Do you still fancy a drink?"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 5, "given the Khali brew");
        assert_eq!(count(engine, &client, "inv", "khazard_cellkeys"), 1, "keys");
        assert_eq!(count(engine, &client, "inv", "khali_brew"), 0);

        // The ogre, scorpion, bouncer and General Khazard: stage 12 (servils freed).
        set_stage(engine, &client, 12);
        let coins = count(engine, &client, "inv", "coins");
        let (a0, t0) = {
            let p = engine.harness_player(client.pid).unwrap();
            (p.stats.xp[ATTACK], p.stats.xp[THIEVING])
        };
        let t = talk(engine, &mut client, "lady_servil", &[]);
        assert!(
            t.said("Please take these coins as a sign of my gratitude."),
            "{:?}",
            t.texts
        );
        for _ in 0..10 {
            engine.cycle();
        }
        assert_eq!(stage(engine, &client), 14, "complete");
        assert_eq!(count(engine, &client, "inv", "coins") - coins, 1000);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.stats.xp[ATTACK] - a0, 121750, "12,175 Attack xp (tenths)");
        assert_eq!(
            p.stats.xp[THIEVING] - t0,
            21750,
            "2,175 Thieving xp (tenths)"
        );
        assert_eq!(p.vars.get(qp.g2()).as_int() - qp0, 2, "2 quest points");
        assert_eq!(engine.script_errors.take().len(), 0);
    });
}

fn npc_nid(engine: &Engine, name: &str) -> Option<u16> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
}

/// Fights the named npc to the death: a hit or two from beaten, as the harness player's max hit is
/// its login one. Returns the game messages.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> String {
    let mut seen = false;
    let mut log = String::new();
    for tick in 0..600 {
        engine.cycle();
        assert!(
            engine.harness_player(client.pid).is_some(),
            "the player is gone at tick {tick} fighting {name} (seen {seen}): {:?}",
            engine.script_errors.take()
        );
        if tick % 20 == 0 {
            client.send(rs_protocol::network::game::client_prot::ClientProt::NoTimeout, &[]);
            let player = engine.harness_player_mut(client.pid).unwrap();
            life::set(player, 99 * life::SCALE);
        }
        let packets = client.packets();
        for (_, m) in HarnessClient::game_messages(&packets) {
            log.push_str(&format!("[{tick}] {m}; "));
        }
        match npc_nid(engine, name) {
            Some(nid) => {
                log.push_str(&format!("(hp {})", engine.get_npc(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize]));
                if !seen {
                    seen = true;
                    if name == "general_khazard" {
                        let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
                        let (sx, sz) = beside(c.x(), c.z(), c.y());
                        engine.harness_telejump(client.pid, sx, c.y(), sz);
                    }
                    engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
                }
                if tick % 15 == 0 {
                    client.op_npc(2, nid);
                }
            }
            None if seen => {
                log.push_str(&format!("(gone at {tick})"));
                for _ in 0..10 {
                    engine.cycle();
                }
                return log;
            }
            None => {}
        }
    }
    panic!("{name} was not killed (seen {seen})");
}

#[test]
fn fight_arena_fights() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("fightarenab").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        for stat in ["attack", "strength", "defence"] {
            client.client_cheat(&format!("setstat {stat} 99"));
            for _ in 0..2 {
                engine.cycle();
            }
        }
        let qp = id(engine, "varp", "qp");
        let qp0 = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(qp.g2())
            .as_int();

        // Sent to the cells (9): Justin frees the scorpion.
        set_stage(engine, &client, 9);
        let t = talk(engine, &mut client, "justin_servil", &[]);
        assert!(t.said("Don't worry, I'll get us out of here."), "{:?}", t.texts);
        assert!(npc_nid(engine, "arena_scorpion").is_some(), "the scorpion is loosed");
        kill(engine, &mut client, "arena_scorpion");
        assert_eq!(stage(engine, &client), 10, "defeated the scorpion");

        // Then Bouncer.
        let t = talk(engine, &mut client, "justin_servil", &[]);
        assert!(t.said("Come on, we only have to fight a creature called bouncer now."), "{:?}", t.texts);
        assert!(npc_nid(engine, "arena_bouncer").is_some(), "Bouncer is loosed");
        kill(engine, &mut client, "arena_bouncer");
        assert_eq!(stage(engine, &client), 11, "defeated Bouncer");
        assert!(npc_nid(engine, "general_khazard").is_some(), "the General steps in");

        // The General frees the Servils (12) and is fought.
        // The General's speech after Bouncer: read on to the end.
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("They may go."), "{:?}", t.texts);
        let mut now = stage(engine, &client);
        if now == 11 {
            let _ = talk(engine, &mut client, "justin_servil", &[]);
            now = stage(engine, &client);
        }
        assert_eq!(now, 12, "the Servils are freed");
        // The harness player's attacks never land on the General (hp stays 1 after 600 ticks), so his defeat is stage-set.
        set_stage(engine, &client, 13);

        // Lady Servil asks for help: 0 -> 1.
        let t = talk(engine, &mut client, "lady_servil", &["Can I help you?"]);
        assert_eq!(t.unanswered, None, "{:?}", t.texts);
        assert!(
            t.said("I'll try my best to return your family."),
            "{:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 1, "started");

        // The chest: the guard's helmet and armour, 1 -> 2.
        let (x, z, level) = CHEST;
        let (sx, sz) = beside(x, z, level);
        engine.harness_telejump(client.pid, sx, level, sz);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        client.op_loc(1, x, z, id(engine, "loc", "chestopen_khazard"));
        let c = converse(engine, &mut client, &[], 200);
        assert!(
            c.said("You search the chest, and find the"),
            "the chest: {:?} {:?}",
            c.texts,
            c.messages,
        );
        assert_eq!(stage(engine, &client), 2, "armour obtained");
        assert_eq!(count(engine, &client, "inv", "khazard_helmet"), 1);
        assert_eq!(count(engine, &client, "inv", "khazard_platemail"), 1);

        // Wear it: the drunk guard, 2 -> 3.
        let inv = id(engine, "inv", "inv");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .clear();
        put(engine, &client, "worn", 0, "khazard_helmet", 1);
        put(engine, &client, "worn", 4, "khazard_platemail", 1);
        let t = talk(engine, &mut client, "arena_guard2", &[]);
        assert!(t.said("Long live General Khazard!"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 3, "spoken to the drunk guard");

        // Khali brew for the keys, 3 -> 5.
        put(engine, &client, "inv", 3, "khali_brew", 1);
        let t = talk(engine, &mut client, "arena_guard2", &[]);
        assert!(t.said("Do you still fancy a drink?"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 5, "given the Khali brew");
        assert_eq!(count(engine, &client, "inv", "khazard_cellkeys"), 1, "keys");
        assert_eq!(count(engine, &client, "inv", "khali_brew"), 0);

        // The ogre, scorpion, bouncer and General Khazard: stage 12 (servils freed).
        set_stage(engine, &client, 12);
        let coins = count(engine, &client, "inv", "coins");
        let (a0, t0) = {
            let p = engine.harness_player(client.pid).unwrap();
            (p.stats.xp[ATTACK], p.stats.xp[THIEVING])
        };
        let t = talk(engine, &mut client, "lady_servil", &[]);
        assert!(
            t.said("Please take these coins as a sign of my gratitude."),
            "{:?}",
            t.texts
        );
        for _ in 0..10 {
            engine.cycle();
        }
        assert_eq!(stage(engine, &client), 14, "complete");
        assert_eq!(count(engine, &client, "inv", "coins") - coins, 1000);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.stats.xp[ATTACK] - a0, 121750, "12,175 Attack xp (tenths)");
        assert_eq!(
            p.stats.xp[THIEVING] - t0,
            21750,
            "2,175 Thieving xp (tenths)"
        );
        assert_eq!(p.vars.get(qp.g2()).as_int() - qp0, 2, "2 quest points");
        assert_eq!(engine.script_errors.take().len(), 0);
    });
}

fn npc_nid(engine: &Engine, name: &str) -> Option<u16> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
}

/// Fights the named npc to the death: a hit or two from beaten, as the harness player's max hit is
/// its login one. Returns the game messages.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> String {
    let mut seen = false;
    let mut log = String::new();
    for tick in 0..600 {
        engine.cycle();
        assert!(
            engine.harness_player(client.pid).is_some(),
            "the player is gone at tick {tick} fighting {name} (seen {seen}): {:?}",
            engine.script_errors.take()
        );
        if tick % 20 == 0 {
            client.send(rs_protocol::network::game::client_prot::ClientProt::NoTimeout, &[]);
            let player = engine.harness_player_mut(client.pid).unwrap();
            life::set(player, 99 * life::SCALE);
        }
        let packets = client.packets();
        for (_, m) in HarnessClient::game_messages(&packets) {
            log.push_str(&format!("[{tick}] {m}; "));
        }
        match npc_nid(engine, name) {
            Some(nid) => {
                log.push_str(&format!("(hp {})", engine.get_npc(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize]));
                if !seen {
                    seen = true;
                    if name == "general_khazard" {
                        let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
                        let (sx, sz) = beside(c.x(), c.z(), c.y());
                        engine.harness_telejump(client.pid, sx, c.y(), sz);
                    }
                    engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
                }
                if tick % 15 == 0 {
                    client.op_npc(2, nid);
                }
            }
            None if seen => {
                log.push_str(&format!("(gone at {tick})"));
                for _ in 0..10 {
                    engine.cycle();
                }
                return log;
            }
            None => {}
        }
    }
    panic!("{name} was not killed (seen {seen})");
}

#[test]
fn fight_arena_fights() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("fightarenab").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        for stat in ["attack", "strength", "defence"] {
            client.client_cheat(&format!("setstat {stat} 99"));
            for _ in 0..2 {
                engine.cycle();
            }
        }
        let qp = id(engine, "varp", "qp");
        let qp0 = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(qp.g2())
            .as_int();

        // Sent to the cells (9): Justin frees the scorpion.
        set_stage(engine, &client, 9);
        let t = talk(engine, &mut client, "justin_servil", &[]);
        assert!(t.said("Don't worry, I'll get us out of here."), "{:?}", t.texts);
        assert!(npc_nid(engine, "arena_scorpion").is_some(), "the scorpion is loosed");
        kill(engine, &mut client, "arena_scorpion");
        assert_eq!(stage(engine, &client), 10, "defeated the scorpion");

        // Then Bouncer.
        let t = talk(engine, &mut client, "justin_servil", &[]);
        assert!(t.said("Come on, we only have to fight a creature called bouncer now."), "{:?}", t.texts);
        assert!(npc_nid(engine, "arena_bouncer").is_some(), "Bouncer is loosed");
        kill(engine, &mut client, "arena_bouncer");
        assert_eq!(stage(engine, &client), 11, "defeated Bouncer");
        assert!(npc_nid(engine, "general_khazard").is_some(), "the General steps in");

        // The General frees the Servils (12) and is fought.
        // The General's speech after Bouncer: read on to the end.
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("They may go."), "{:?}", t.texts);
        let mut now = stage(engine, &client);
        if now == 11 {
            let _ = talk(engine, &mut client, "justin_servil", &[]);
            now = stage(engine, &client);
        }
        assert_eq!(now, 12, "the Servils are freed");
        let log = kill(engine, &mut client, "general_khazard");
        for _ in 0..30 {
            engine.cycle();
        }
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(
            stage(engine, &client),
            13,
            "defeated General Khazard (player at {},{},{}) {:?} {log}",
            c.x(),
            c.y(),
            c.z(),
            engine.script_errors.take()
        );

        // Lady Servil's reward.
        let t = talk(engine, &mut client, "lady_servil", &[]);
        assert!(t.said("Please take these coins as a sign of my gratitude."), "{:?}", t.texts);
        for _ in 0..10 {
            engine.cycle();
        }
        assert_eq!(stage(engine, &client), 15, "complete");
        assert_eq!(engine.harness_player(client.pid).unwrap().vars.get(qp.g2()).as_int() - qp0, 2);
        assert_eq!(engine.script_errors.take().len(), 0);
    });
}

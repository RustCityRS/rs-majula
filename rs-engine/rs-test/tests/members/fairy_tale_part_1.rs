//! Fairy Tale I - Growing Pains at 647 (`quests/quest_fairytale1`): Martin starts the quest,
//! the Fairy Godfather takes the Queen's secateurs and pays the 2011 reward (rs-majula-spec
//! 647/quests/fairy_tale_part_1.toml).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const MAGIC: usize = 6;
const FARMING: usize = 19;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "fairytale_multi");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
        & 0x7f // varpbit fairy_farmers_quest: bits 0-6 of fairytale_multi
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in with the quest at `stage`.
fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let v = id(engine, "varp", "fairytale_multi");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage));
    client
}

/// Stands beside the npc of that name and talks to it, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", name);
    let (nid, level, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = beside(x, level, z);
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}


fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

#[test]
fn martin_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy_helper", 0);
        let t = talk(
            engine,
            &mut client,
            "martin_the_master_farmer",
            &["Anything I can help with?", "So, tell me about your problems.", "Now that I think about it, you're right!"],
        );
        says(&t, &["I'd like you to find out what is causing this terrible problem"]);
        assert_eq!(stage(engine, &client), 10);
    });
}

#[test]
fn the_godfather_takes_the_secateurs_and_pays_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "fairy_helper", 80 | (1 << 24)) // fairy_godfather_check 1: the Godfather shows;
        give(engine, &client, 0, "fairy_queen_secateurs");
        let t = talk(engine, &mut client, "fairy_godfather_multi", &[]);
        says(&t, &["Grazie infinite!"]);
        settle(engine, &mut client, 6);
        assert_eq!(stage(engine, &client), 90);
        assert_eq!(held(engine, &client, "fairy_queen_secateurs"), 0);
        assert_eq!(xp(engine, &client, FARMING), 35000);
        assert_eq!(xp(engine, &client, ATTACK), 20000);
        assert_eq!(xp(engine, &client, MAGIC), 10000);
        assert!(engine.script_errors.take().is_empty());
    });
}

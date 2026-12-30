//! Mazchna's and Vannaka's Slayer challenges (`skill_slayer`), played from the
//! offer to the reward. Their lines are from recordings of June 2010.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SLAYER: usize = 18;
const MAZCHNA: &str = "slayer_master_2_multi";
const VANNAKA: &str = "slayer_master_3";
const ACCEPT: &str = "Yes, I accept your challenge.";
const DECLINE: &str = "No thanks";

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

/// Writes a varbit.
fn set_bit(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let bit = engine
        .cache
        .varpbits
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varbit {name}"));
    let (base, start, end) = (bit.basevar, bit.start_bit as u32, bit.end_bit as u32);
    let p = engine.harness_player_mut(client.pid).unwrap();
    let cur = p.vars.get(base).as_int() as u32;
    let mask = (u32::MAX >> (31 - (end - start))) << start;
    let next = (cur & !mask) | (((value as u32) << start) & mask);
    p.vars.set(base, VarValue::Int(next as i32));
}

fn count(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let o = *engine.cache.objs.debugnames.get(obj).unwrap();
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(o)
}

fn strong(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [0, 1, 2, SLAYER] {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
    }
    life::set(player, 99 * life::SCALE);
}

fn xp(engine: &Engine, client: &HarnessClient) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[SLAYER]
}

/// Asks `name` (master `number`) for a task until he offers his challenge, which is by chance.
/// Returns everything said the time it was offered.
fn offered(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    number: i32,
    answer: &str,
) -> Conversation {
    for _ in 0..80 {
        set_var(engine, client, "slayer_master", number);
        set_var(engine, client, "slayer_master_run", 5);
        set_var(engine, client, "slayer_count", 0);
        let t = master(engine, client, name, 3, &[answer]);
        if t.said("special challenge") {
            return t;
        }
    }
    panic!("{name} never offered a challenge");
}

/// Kills an npc of that nid, which is left at 1 life point: the tile it died on, and what was
/// shown after.
fn slay(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> (u16, u16, Conversation) {
    let at = |engine: &mut Engine| {
        engine
            .get_npc_mut(nid)
            .filter(|n| n.npc.active)
            .map(|n| (n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
    };
    let mut tile = at(engine).expect("the npc is there");
    engine.harness_telejump(client.pid, tile.0, 0, tile.1.wrapping_sub(1));
    ticks(engine, client, 2);
    client.op_npc(2, nid);
    let mut shown_after = Conversation::default();
    let mut gone = 0;
    for _ in 0..300 {
        life::set(
            engine.harness_player_mut(client.pid).unwrap(),
            99 * life::SCALE,
        );
        match at(engine) {
            Some(c) => {
                tile = c;
                engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
            }
            None => gone += 1,
        }
        engine.tick();
        let packets = client.packets();
        let texts: Vec<String> = settexts(&packets).into_iter().map(|(_, t)| t).collect();
        if !texts.is_empty() {
            let more = converse(engine, client, &[], 300);
            shown_after.texts.extend(texts);
            shown_after.texts.extend(more.texts);
            shown_after.messages.extend(more.messages);
            break;
        }
        if gone > 8 {
            break;
        }
    }
    assert!(gone > 0 || !shown_after.texts.is_empty(), "npc was killed");
    (tile.0, tile.1, shown_after)
}

/// Kills dragons of that name until one leaves its perfect scale, and takes it.
fn take_scale(engine: &mut Engine, client: &mut HarnessClient, dragon: &str, scale: &str) {
    let want = *engine.cache.npcs.debugnames.get(dragon).unwrap();
    let obj = *engine.cache.objs.debugnames.get(scale).unwrap();
    for _ in 0..60 {
        let alive = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want && n.npc.active && n.npc.pathing.coord.y() == 0)
            .map(|n| n.npc.uid.nid());
        let Some(nid) = alive else {
            ticks(engine, client, 50);
            continue;
        };
        strong(engine, client);
        let (x, z, _) = slay(engine, client, nid);
        client.op_obj(3, x, z, obj);
        for _ in 0..8 {
            life::set(
                engine.harness_player_mut(client.pid).unwrap(),
                99 * life::SCALE,
            );
            ticks(engine, client, 1);
        }
        if count(engine, client, scale) > 0 {
            return;
        }
    }
    panic!("no {scale} from {dragon}");
}

#[test]
fn vannaka_challenge_takes_four_scales_for_xp_and_points() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_chalvan", 3222, 3218);
        strong(engine, &client);
        set_bit(engine, &client, "surok_quest", 150);
        set_bit(engine, &client, "smki", 250);
        let t = offered(engine, &mut client, VANNAKA, 2, ACCEPT);
        assert!(t.said("collecting their scales"), "{:?}", t.texts);
        assert!(t.said("four different coloured scales"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "slayer_challenge"), 2);
        assert_eq!(var(engine, &client, "slayer_count"), 0, "no normal task");

        // three of the four are not enough
        let dragons = [
            ("green_dragon", "slayc_green_dragon_scale"),
            ("blue_dragon", "slayc_blue_dragon_scale"),
            ("red_dragon", "slayc_red_dragon_scale"),
            ("black_dragon", "slayc_black_dragon_scale"),
        ];
        for (dragon, scale) in &dragons[..3] {
            take_scale(engine, &mut client, dragon, scale);
        }
        let before = xp(engine, &client);
        let (nid, x, z) = npc(engine, VANNAKA);
        engine.harness_telejump(client.pid, x, 0, z.wrapping_sub(1));
        ticks(engine, &mut client, 2);
        client.op_npc(3, nid);
        shown(engine, &mut client, &[]);
        assert_eq!(var(engine, &client, "slayer_challenge"), 2, "one colour short");
        assert_eq!(xp(engine, &client), before);

        let (dragon, scale) = dragons[3];
        take_scale(engine, &mut client, dragon, scale);
        let (nid, x, z) = npc(engine, VANNAKA);
        engine.harness_telejump(client.pid, x, 0, z.wrapping_sub(1));
        ticks(engine, &mut client, 2);
        let before = xp(engine, &client);
        client.op_npc(3, nid);
        let t = shown(engine, &mut client, &[]);
        assert_eq!(var(engine, &client, "slayer_challenge"), 0, "handed in");
        assert_eq!(xp(engine, &client) - before, 40000);
        assert_eq!(var(engine, &client, "slayer_points"), 6);
        let line = "Congratulations! You have completed your challenge. You gain 4000 Slayer experience and 6 points.";
        assert!(t.messages.iter().any(|m| m == line), "{:?}", t.messages);
        for (_, scale) in dragons {
            assert_eq!(count(engine, &client, scale), 0, "{scale}");
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn mazchna_challenge_clears_three_fairy_rings_for_xp_and_points() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_chalmaz", 3222, 3218);
        strong(engine, &client);
        priest_and_druid_done(engine, &client);
        set_bit(engine, &client, "smki", 250);
        let t = offered(engine, &mut client, MAZCHNA, 1, ACCEPT);
        assert!(t.said("rings of fairy magic"), "{:?}", t.texts);
        assert!(t.said("Mazchna hands you"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "slayer_challenge"), 1);
        assert_eq!(gems(engine, &client).1, 1);

        let before = xp(engine, &client);
        let mut chat = Vec::new();
        let mut after = Conversation::default();
        for (x, z, monster, opening) in [
            (3597, 3495, "ravenous_vampire", "haunted woods"),
            (3447, 3470, "ravenous_ghoul", "farming patch"),
            (3469, 3431, "slayc_snail", "swamplands to the south"),
        ] {
            strong(engine, &client);
            engine.harness_telejump(client.pid, x, 0, z);
            ticks(engine, &mut client, 3);
            let (slot, _) = gems(engine, &client);
            let gem = gem(engine);
            client.if_button(1, BACKPACK, slot.unwrap(), gem);
            let t = shown(engine, &mut client, &[]);
            assert!(t.said(opening), "{monster}: {:?}", t.texts);
            let (nid, _, _) = npc(engine, monster);
            let (_, _, t) = slay(engine, &mut client, nid);
            chat.extend(t.messages.clone());
            after = t;
        }
        assert!(after.said("more than mere coincidence"), "{:?}", after.texts);
        chat.extend(ticks_said(engine, &mut client, 3));
        assert_eq!(var(engine, &client, "slayer_challenge"), 0, "done");
        assert_eq!(xp(engine, &client) - before, 20000);
        assert_eq!(var(engine, &client, "slayer_points"), 3);
        let line = "Congratulations! You have completed your challenge. You gain 2000 Slayer experience and 3 points.";
        assert!(chat.iter().any(|m| m == line), "{chat:?}");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn a_declined_challenge_gives_an_ordinary_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slayer_chalno", 3222, 3218);
        strong(engine, &client);
        priest_and_druid_done(engine, &client);
        let t = offered(engine, &mut client, MAZCHNA, 1, DECLINE);
        assert!(t.said("special challenge"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "slayer_challenge"), 0);
        assert!(var(engine, &client, "slayer_count") > 0, "a task");
    });
}

fn priest_and_druid_done(engine: &mut Engine, client: &HarnessClient) {
    set_var(engine, client, "priestperil", 60);
    set_var(engine, client, "druidspirit", 110);
}

fn ticks_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut chat = Vec::new();
    for _ in 0..n {
        engine.tick();
        let packets = client.packets();
        chat.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    chat
}

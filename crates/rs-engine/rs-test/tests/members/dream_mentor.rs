//! Dream Mentor (quest, rev 647), part 1: the requirements, the cave under Lunar Isle, the Fallen
//! Man's offer and the status interface (521).
//!
//! Sources: runescape.wiki Transcript:Dream Mentor (oldid 9792134) and Dream Mentor (oldid 529457);
//! cache 786 interface 521, locs, npcs and maps; rs-majula-spec 647/quests/dream_mentor.toml.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_io::Packet;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::com;
use rs_test::runner;
use rs_test::server::{settexts, subs};
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;

const STATS: [usize; 4] = [0, 1, 2, 3];
const LEVEL: u8 = 2;
const EADGAR: i32 = 110;
const LUNAR: i32 = 190;

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    let vars = &mut engine.harness_player_mut(client.pid).unwrap().vars;
    vars.set(id.g2(), VarValue::Int(value));
}

fn set_bit(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (base, lsb) = (bit.basevar, bit.start_bit as u32);
    let mask = ((1i64 << (bit.end_bit as u32 - lsb + 1)) - 1) as i32;
    let vars = &mut engine.harness_player_mut(client.pid).unwrap().vars;
    let cur = vars.get(base).as_int();
    vars.set(base, VarValue::Int((cur & !(mask << lsb)) | ((value & mask) << lsb)));
}

fn bit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (lsb, end) = (bit.start_bit as u32, bit.end_bit as u32);
    let vars = &engine.harness_player(client.pid).unwrap().vars;
    (vars.get(bit.basevar).as_int() >> lsb) & ((1i64 << (end - lsb + 1)) - 1) as i32
}

fn login(engine: &mut Engine, who: &str, lunar: i32, eadgar: i32, level: u8) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(who).expect("login");
    engine.tick();
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in STATS {
        player.stats.levels[stat] = level as _;
        player.stats.base_levels[stat] = level as _;
    }
    set_bit(engine, &client, "lunar_quest_main", lunar);
    set_varp(engine, &client, "eadgar_quest", eadgar);
    engine.tick();
    client.packets();
    client
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    for _ in 0..n {
        engine.tick();
        out.extend(client.packets());
    }
    out
}

/// Stands the player at (x, z) on the cave level.
fn stand(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) {
    world::calm(engine, x, z, 30);
    engine.harness_telejump(client.pid, x, LEVEL, z);
    ticks(engine, client, 5);
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16, u8) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

/// Talk-to on the Fallen Man from beside him.
fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let nid = fallen(engine);
    stand(engine, client, 2347, 10362);
    talk_to(client, nid);
    converse(engine, client, choices, 400)
}

fn fallen(engine: &Engine) -> rs_util::Nid {
    let want = *engine.cache.npcs.debugnames.get("dream_cyrisus_unconscious").unwrap();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .expect("the Fallen Man is spawned")
}

/// Each IF_SETPOSITION as (com, x, y).
fn positions(packets: &[(u16, Vec<u8>)]) -> Vec<(i32, i16, i16)> {
    packets
        .iter()
        .filter(|(op, _)| *op == ServerProt::IfSetPosition as u16)
        .map(|(_, p)| {
            let mut b = Packet::from(p.to_vec());
            let com = b.g4_alt3();
            let x = b.g2_alt3() as i16;
            let y = b.g2_alt3() as i16;
            (com, x, y)
        })
        .collect()
}

fn inspect(engine: &mut Engine, client: &mut HarnessClient) -> Vec<(u16, Vec<u8>)> {
    let nid = fallen(engine);
    stand(engine, client, 2347, 10362);
    client.op_npc(3, nid);
    ticks(engine, client, 8)
}

fn opened_521(packets: &[(u16, Vec<u8>)]) -> bool {
    subs(packets).iter().any(|&(iface, _)| iface == 521)
}

fn status(packets: &[(u16, Vec<u8>)], health: i16, spirit: i16, armament: i16) {
    assert!(opened_521(packets), "521 opens: {:?}", subs(packets));
    let texts = settexts(packets);
    let positions = positions(packets);
    for (part, pct, x, y) in [
        ("health", health, 2 * health - 195, 6),
        ("spirit", spirit, 2 * spirit - 195, 8),
        ("armament", armament, 2 * armament - 194, 6),
    ] {
        let text = (com(&format!("dream_cyrisus:dream_{part}_text")), format!("{pct}%"));
        assert!(texts.contains(&text), "{text:?} in {texts:?}");
        let bar = (com(&format!("dream_cyrisus:dream_{part}_bar")), x, y);
        assert!(positions.contains(&bar), "{bar:?} in {positions:?}");
    }
}

fn errors() -> u64 {
    counters::get(&COUNTERS.script_errors)
}

/// A refusal opens no box, and `converse` then ticks to its limit: keep it short,
/// or the idle player is logged out.
fn left_alone(who: &'static str, lunar: i32, eadgar: i32, level: u8) {
    runner::on_loaded_engine(move |engine| {
        let before = errors();
        let mut client = login(engine, who, lunar, eadgar, level);
        let nid = fallen(engine);
        stand(engine, &mut client, 2347, 10362);
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &["Yes."], 20);
        assert!(!t.said("Torn clothes"), "{who}: {:?}", t.texts);
        assert!(
            t.messages.iter().any(|m| m == "Nothing interesting happens."),
            "{who}: {:?}",
            t.messages
        );
        assert_eq!(bit(engine, &client, "dream_prog"), 0, "{who}");
        assert_eq!(errors(), before, "script errors");
    });
}

#[test]
fn the_fallen_man_is_left_alone_without_lunar_diplomacy() {
    left_alone("dreq_lunar", LUNAR - 1, EADGAR, 99);
}

#[test]
fn the_fallen_man_is_left_alone_without_eadgars_ruse() {
    left_alone("dreq_eadgar", LUNAR, EADGAR - 1, 99);
}

#[test]
fn the_fallen_man_is_left_alone_below_combat_85() {
    left_alone("dreq_combat", LUNAR, EADGAR, 40);
}

#[test]
fn the_cave_leads_to_the_fallen_man_and_back() {
    runner::on_loaded_engine(|engine| {
        let before = errors();
        let mut client = login(engine, "dream_cave", LUNAR, EADGAR, 99);
        let cave = *engine.cache.locs.debugnames.get("dream_cave_wall_entrance").unwrap();
        stand(engine, &mut client, 2335, 10345);
        client.op_loc(1, 2335, 10346, cave);
        ticks(engine, &mut client, 8);
        assert_eq!(at(engine, &client), (2341, 10356, LEVEL), "in");
        client.op_loc(1, 2341, 10355, cave);
        ticks(engine, &mut client, 8);
        assert_eq!(at(engine, &client), (2335, 10345, LEVEL), "out");
        assert_eq!(errors(), before, "script errors");
    });
}

#[test]
fn helping_the_fallen_man_starts_the_quest() {
    runner::on_loaded_engine(|engine| {
        let before = errors();
        let mut client = login(engine, "dream_start", LUNAR, EADGAR, 99);

        let t = talk(engine, &mut client, &["No."]);
        assert!(t.said("down on his luck"), "{:?}", t.texts);
        assert_eq!(bit(engine, &client, "dream_prog"), 0);

        let t = talk(engine, &mut client, &["Yes."]);
        assert!(t.said("Torn clothes"), "{:?}", t.texts);
        assert!(t.said("bar markers"), "{:?}", t.texts);
        assert_eq!(bit(engine, &client, "dream_prog"), 2);
        status(&t.packets, 0, 0, 0);

        set_bit(engine, &client, "dream_health", 40);
        set_bit(engine, &client, "dream_spirit", 65);
        set_bit(engine, &client, "dream_armament", 100);
        let packets = inspect(engine, &mut client);
        status(&packets, 40, 65, 100);

        client.if_button(1, com("questlist_v4:quests"), 124, rs_ver::TypeId::NULL);
        let packets = ticks(engine, &mut client, 3);
        let texts = settexts(&packets);
        assert!(texts.iter().any(|(_, t)| t.contains("Dream Mentor")), "{texts:?}");
        assert_eq!(errors(), before, "script errors");
    });
}

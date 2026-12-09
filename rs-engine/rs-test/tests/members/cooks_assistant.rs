//! Cook's Assistant's quest items at 2011 (rev 647): the super large egg on the
//! ground and the Destroy lines of the egg, the milk, the flour and the
//! Cook-o-matic manual.
//!
//! Sources: 2011 wiki Super large egg (rev 556337, 2011-05-13), Top-quality
//! milk (rev 558646, 2011-05-19), Extra fine flour (rev 531379, 2011-05-19),
//! Cook-o-matic manual (rev 526417, 2011-05-03); runescape.wikia.com on Wayback
//! (egg 2009-12-19 and 2012-01-14, manual 2010-04-09 and 2012-01-13) gives the
//! same lines either side of May 2011. Cache 786 gives the egg, the milk and
//! the flour their Destroy lines (param_1); the manual has none. The full-pack
//! line is the take's own, shown for bones on 2010-03-15 (recording
//! 2b-QI7RNkj0).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::settexts;
use rs_ver::TypeId;

/// The super large egg's spawn north of the Lumbridge chickens (o50_51, 27 35).
const EGG: (u16, u16) = (3227, 3299);
/// Three tiles east of the egg, for a telegrab.
const PEN: (u16, u16) = (3230, 3299);
const MAGIC: usize = 6;
const NO_REASON: &str =
    "You have no reason to pick that egg up; eggs of that size are only useful for royal cakes.";

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn login(engine: &mut Engine, name: &str, cookquest: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let v = ty(engine, "varp", "cookquest");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(cookquest));
    engine.cycle();
    client.packets();
    client
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) -> TypeId {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
    o
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<(u16, Vec<u8>)> {
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.cycle();
        packets.extend(client.packets());
    }
    packets
}

fn said(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// Walks beside the egg's spawn and takes it; what the game said.
fn take_egg(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let egg = ty(engine, "obj", "cook_egg");
    engine.harness_telejump(client.pid, EGG.0 + 1, 0, EGG.1);
    ticks(engine, client, 2);
    client.op_obj(3, EGG.0, EGG.1, egg);
    said(&ticks(engine, client, 6))
}

/// The egg lies at its spawn.
fn egg_lies(engine: &Engine) -> bool {
    let egg = ty(engine, "obj", "cook_egg");
    engine.zones.zone(EGG.0, 0, EGG.1).is_some_and(|zone| {
        zone.visible_objs(0, engine.clock)
            .any(|o| o.is_at(EGG.0, EGG.1) && o.id() == egg)
    })
}

/// Off the quest, before it and after it, the egg is refused with the wiki's line.
#[test]
fn egg_take_off_quest_is_refused() {
    runner::on_loaded_engine(|engine| {
        for stage in [0, 2] {
            let mut client = login(engine, &format!("egg_off{stage}"), stage);
            assert!(egg_lies(engine), "the egg is spawned");
            let said = take_egg(engine, &mut client);
            assert!(
                said.iter().any(|t| t == NO_REASON),
                "stage {stage}: {said:?}"
            );
            assert_eq!(total(engine, &client, "cook_egg"), 0, "stage {stage}");
            assert!(egg_lies(engine), "stage {stage}: the egg stays");
        }
    });
}

/// On the quest the egg is taken.
#[test]
fn egg_take_on_quest() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "egg_on", 1);
        let said = take_egg(engine, &mut client);
        assert!(!said.iter().any(|t| t == NO_REASON), "{said:?}");
        assert_eq!(total(engine, &client, "cook_egg"), 1);
    });
}

/// On the quest with a full pack: the take's own full-pack line, the egg stays.
#[test]
fn egg_take_full_pack() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "egg_full", 1);
        for slot in 0..28 {
            give(engine, &client, slot, "pot_empty", 1);
        }
        let said = take_egg(engine, &mut client);
        assert!(
            said.iter()
                .any(|t| t == "You don't have enough inventory space to hold that item."),
            "{said:?}"
        );
        assert_eq!(total(engine, &client, "cook_egg"), 0);
        assert!(egg_lies(engine), "the egg stays");
    });
}

/// Telekinetic Grab on the egg off the quest: the same refusal ("even with
/// tele-grab"), no runes spent.
#[test]
fn egg_telegrab_off_quest_is_refused() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "egg_grab", 0);
        give(engine, &client, 0, "lawrune", 1);
        give(engine, &client, 1, "airrune", 1);
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.base_levels[MAGIC] = 99;
            player.stats.levels[MAGIC] = 99;
        }
        let egg = ty(engine, "obj", "cook_egg");
        engine.harness_telejump(client.pid, PEN.0, 0, PEN.1);
        ticks(engine, &mut client, 2);
        client.op_obj_t(EGG.0, EGG.1, egg, com("magic:sb16"), u16::MAX, TypeId::NULL);
        let said = said(&ticks(engine, &mut client, 10));
        assert!(said.iter().any(|t| t == NO_REASON), "{said:?}");
        assert_eq!(total(engine, &client, "cook_egg"), 0);
        assert_eq!(total(engine, &client, "lawrune"), 1, "no runes spent");
        assert!(egg_lies(engine), "the egg stays");
    });
}

/// The Destroy box's line for an item held in slot 0.
fn destroy_line(engine: &mut Engine, name: &str) -> Vec<String> {
    let mut client = login(engine, &format!("d_{}", name.len()), 1);
    let o = give(engine, &client, 0, name, 1);
    // The client puts an obj's iop5 (Destroy) on the slot's op 8 (held_ops.rs).
    client.if_button(8, BACKPACK, 0, o);
    let message = com("confirm_destroy:destroy_message") as u32;
    let mut lines = Vec::new();
    for _ in 0..3 {
        engine.cycle();
        lines.extend(
            settexts(&client.packets())
                .into_iter()
                .filter(|(c, _)| *c == message)
                .map(|(_, t)| t),
        );
    }
    lines
}

#[test]
fn egg_destroy_line() {
    runner::on_loaded_engine(|engine| {
        let lines = destroy_line(engine, "cook_egg");
        assert_eq!(
            lines,
            ["You'll have to pick up another from near the chickens."]
        );
    });
}

#[test]
fn milk_destroy_line() {
    runner::on_loaded_engine(|engine| {
        let lines = destroy_line(engine, "cook_milk");
        assert_eq!(lines, ["You'll have to milk the prized cow again."]);
    });
}

#[test]
fn flour_destroy_line() {
    runner::on_loaded_engine(|engine| {
        let lines = destroy_line(engine, "cook_flour");
        assert_eq!(lines, ["You'll have to visit the mill again."]);
    });
}

#[test]
fn manual_destroy_line() {
    runner::on_loaded_engine(|engine| {
        let lines = destroy_line(engine, "cookrange_manual");
        assert_eq!(
            lines,
            ["You will need to speak to the cook in Lumbridge Castle to get another."]
        );
    });
}

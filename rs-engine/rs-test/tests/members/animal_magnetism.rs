//! Animal Magnetism at 647 (`quests/quest_animal_magnetism`): the item steps that need no
//! dialogue: the hammer on Helda's selected iron (inside and outside the Rimmington mine), the
//! notes translated, the container made, and the stage-gated undead tree.
//!
//! Sources: Transcript:Animal_Magnetism (RuneScape Wiki, rev 33416290, Wayback 2020-11-25) for
//! the messages; 2011 wiki oldid 518958 for the items; cache 786 for `anma_main` and the objs.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let bit = engine.cache.varpbits.get_by_debugname("anma_main").expect("anma_main");
    let (base, start, end) = (bit.basevar, bit.start_bit, bit.end_bit);
    let width = u32::from(end - start) + 1;
    let mask = (((1u64 << width) - 1) as u32) << start;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let old = player.vars.get(base).as_int() as u32;
    let new = (old & !mask) | (((stage as u32) << start) & mask);
    player.vars.set(base, VarValue::Int(new as i32));
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname("anma_main").expect("anma_main");
    let value = engine.harness_player(client.pid).unwrap().vars.get(bit.basevar).as_int() as u32;
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    ((value >> bit.start_bit) & ((1u64 << width) - 1) as u32) as i32
}

fn login(engine: &mut Engine, name: &str, at: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    set_stage(engine, &client, at);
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
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o)
}

fn said(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut packets = Vec::new();
    for _ in 0..4 {
        engine.cycle();
        packets.extend(client.packets());
    }
    HarnessClient::game_messages(&packets).into_iter().map(|(_, t)| t).collect()
}

fn use_on(client: &mut HarnessClient, a: (TypeId, u16), b: (TypeId, u16)) {
    let pack = i32::from(BACKPACK);
    client.if_button_t(pack, a.1, a.0, pack, b.1, b.0);
}

/// Inside the mine's box (x 2968-2987, z 3233-3248, derived from the map), the hammer makes the
/// magnet from the selected iron.
#[test]
fn hammer_in_the_mine_makes_the_magnet() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "anma_mine", 120);
        let iron = give(engine, &client, 0, "anma_iron_bar", 1);
        let hammer = give(engine, &client, 1, "hammer", 1);
        engine.harness_telejump(client.pid, 2977, 0, 3240);
        said(engine, &mut client);
        use_on(&mut client, (hammer, 1), (iron, 0));
        let said = said(engine, &mut client);
        assert!(said.iter().any(|t| t == "You hammer the iron bar and create a magnet."), "{said:?}");
        assert_eq!(total(engine, &client, "anma_magnet"), 1);
        assert_eq!(total(engine, &client, "anma_iron_bar"), 0);
        assert_eq!(stage(engine, &client), 130);
    });
}

/// Outside the box the iron stays.
#[test]
fn hammer_elsewhere_is_refused() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "anma_away", 120);
        let iron = give(engine, &client, 0, "anma_iron_bar", 1);
        let hammer = give(engine, &client, 1, "hammer", 1);
        engine.harness_telejump(client.pid, 3222, 0, 3218);
        said(engine, &mut client);
        use_on(&mut client, (hammer, 1), (iron, 0));
        let said = said(engine, &mut client);
        assert!(said.iter().any(|t| t == "You aren't in the right area for this to work."), "{said:?}");
        assert_eq!(total(engine, &client, "anma_iron_bar"), 1);
        assert_eq!(stage(engine, &client), 120);
    });
}

/// The garbled notes translate.
#[test]
fn notes_translate() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "anma_notes", 180);
        let notes = give(engine, &client, 0, "anma_garb_notes", 1);
        client.if_button(1, i32::from(BACKPACK), 0, notes);
        let said = said(engine, &mut client);
        assert!(said.iter().any(|t| t == "It suddenly all makes sense."), "{said:?}");
        assert_eq!(total(engine, &client, "anma_trans_notes"), 1);
        assert_eq!(total(engine, &client, "anma_garb_notes"), 0);
    });
}

/// Pattern, hard leather and polished buttons make the container; short of one, the line.
#[test]
fn container_is_made() {
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "anma_cont", 190);
        let pattern = give(engine, &client, 0, "anma_pattern", 1);
        let leather = give(engine, &client, 1, "hard_leather", 1);
        use_on(&mut client, (leather, 1), (pattern, 0));
        let said1 = said(engine, &mut client);
        assert!(
            said1.iter().any(|t| t == "You need polished buttons as well as these 2 items."),
            "{said1:?}"
        );
        give(engine, &client, 2, "anma_p_buttons", 1);
        use_on(&mut client, (leather, 1), (pattern, 0));
        said(engine, &mut client);
        assert_eq!(total(engine, &client, "anma_container"), 1);
        assert_eq!(total(engine, &client, "anma_pattern"), 0);
    });
}

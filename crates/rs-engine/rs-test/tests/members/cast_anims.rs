//! The elemental spells' caster animations and sounds after the June 2010
//! redraw: one animation per element, with and without a staff, a cast sound,
//! and a hit sound only when the spell lands.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::com;
use rs_test::runner;
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COW: u16 = 12362;
const MAGIC: usize = 6;
const COM_MAGICATTACK: u16 = 50;

/// A level 99 caster with `runes`, wielding `staff`, two tiles west of a field
/// cow that outlasts the cast.
fn caster(
    engine: &mut Engine,
    name: &str,
    runes: &[&str],
    staff: Option<&str>,
) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let c = n.npc.pathing.coord;
            n.npc.uid.id() == TypeId::new(COW)
                && (3256..3265).contains(&c.x())
                && (3256..3297).contains(&c.z())
        })
        .map(|n| n.npc.uid.nid())
        .expect("a cow in the Lumbridge field");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let obj = |engine: &Engine, name: &str| engine.cache.objs.get_by_debugname(name).unwrap().id;
    let runes: Vec<TypeId> = runes.iter().map(|r| obj(engine, r)).collect();
    let staff = staff.map(|s| obj(engine, s));
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[MAGIC] = 99;
    player.stats.levels[MAGIC] = 99;
    for (slot, rune) in runes.into_iter().enumerate() {
        let backpack = player.invs.get_mut(&inv).expect("backpack");
        backpack.set(slot as u16, rune, 100);
    }
    if let Some(staff) = staff {
        player.invs.get_mut(&worn).expect("worn").set(3, staff, 1);
    }
    for _ in 0..10 {
        engine.tick();
    }
    let npc = &mut engine.get_npc_mut(nid).unwrap().npc;
    npc.stats.levels = npc.stats.base_levels;
    npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
    let c = npc.pathing.coord;
    engine.harness_telejump(client.pid, c.x() - 2, 0, c.z());
    engine.tick();
    client.packets();
    forget_calls();
    (client, nid)
}

/// Casts `button` once at an attack roll of `roll` and returns the player
/// animations and the sounds of the next ticks.
fn cast(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    button: &str,
    roll: i32,
) -> (Vec<String>, Vec<String>) {
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(COM_MAGICATTACK, VarValue::Int(roll));
    set_recording(true);
    client.op_npc_t(nid, com(button), u16::MAX, TypeId::NULL);
    let (mut anims, mut sounds) = (Vec::new(), Vec::new());
    for tick in 0..4 {
        engine.tick();
        client.packets();
        if tick % 4 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        anims.extend(calls_for("anim"));
        sounds.extend(calls_for("sound_synth"));
        forget_calls();
    }
    set_recording(false);
    (anims, sounds)
}

fn heard(sounds: &[String], id: u16) -> bool {
    sounds.iter().any(|c| c.starts_with(&format!("{id},")))
}

#[test]
fn wind_strike_with_a_staff_animates_and_sounds_its_hit() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster(engine, "staffstrike", &["mindrune"], Some("staff_of_air"));
        let (anims, sounds) = cast(engine, &mut client, nid, "magic:sb0", 100_000_000);
        assert!(anims.contains(&"14222".to_string()), "anim: {anims:?}");
        assert!(heard(&sounds, 220), "cast: {sounds:?}");
        assert!(heard(&sounds, 221), "hit: {sounds:?}");
    });
}

#[test]
fn wind_wave_without_a_staff_animates() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster(engine, "barewave", &["bloodrune", "airrune"], None);
        let (anims, sounds) = cast(engine, &mut client, nid, "magic:sb34", 100_000_000);
        assert!(anims.contains(&"14222".to_string()), "anim: {anims:?}");
        assert!(heard(&sounds, 222), "cast: {sounds:?}");
        assert!(heard(&sounds, 223), "hit: {sounds:?}");
    });
}

#[test]
fn a_splash_has_no_hit_sound() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster(engine, "splasher", &["mindrune", "airrune"], None);
        let (_, sounds) = cast(engine, &mut client, nid, "magic:sb0", -64);
        assert!(heard(&sounds, 220), "cast: {sounds:?}");
        assert!(!heard(&sounds, 221), "no hit: {sounds:?}");
    });
}

#[test]
fn a_wave_splash_plays_the_fail_sound_in_place_of_the_cast() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, nid) = caster(engine, "wavesplash", &["bloodrune", "airrune"], None);
        let (_, sounds) = cast(engine, &mut client, nid, "magic:sb34", -64);
        assert!(heard(&sounds, 2375), "fail: {sounds:?}");
        assert!(!heard(&sounds, 222), "no cast: {sounds:?}");
        assert!(!heard(&sounds, 223), "no hit: {sounds:?}");
    });
}

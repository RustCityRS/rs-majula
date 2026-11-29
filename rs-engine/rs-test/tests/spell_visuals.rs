//! The four elements' Strike spells cast at a cow, with the proposed 2011
//! visuals and sounds (`.claude/647-combat-audit/spell-visual-FINAL.md`,
//! sections 1 and 7; proposals for Tyler to judge in game, not confirmed).
//!
//! Each cast plays the element's animation, its cast graphic at height 0 on
//! the caster, its projectile with the element's delay, its impact at 124 on
//! the cow, its cast sound at once and its hit sound as the projectile lands
//! (the impact graphic's delay). A spell row without the new columns (Curse)
//! still plays its cast graphic at 92.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_protocol::network::game::zone_prot::ZoneProt;
use rs_test::names::com;
use rs_test::runner;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

/// 2011's field cow, east of Lumbridge.
const COW: u16 = 12362;
const MAGIC: usize = 6;
/// `%com_magicattack` (varp 50), the player's magic attack roll. Set far above
/// any cow's defence roll so the cast hits: the hit path is under test, not
/// the accuracy roll.
const COM_MAGICATTACK: u16 = 50;
/// `failedspell_impact`, a splash.
const SPLASH: u16 = 85;
/// `curse_casting`.
const CURSE_CAST: u16 = 108;

/// One Strike spell's proposed values.
struct Strike {
    com: &'static str,
    runes: &'static [(u16, u32)],
    seq: u16,
    cast: u16,
    proj: u16,
    delay: u16,
    impact: u16,
    cast_sound: u16,
    hit_sound: u16,
}

const AIR: u16 = 556;
const MIND: u16 = 558;
const WATER: u16 = 555;
const EARTH: u16 = 557;
const FIRE: u16 = 554;
const BODY: u16 = 559;

/// A projectile seen on the wire: spotanim, start height, end height, start
/// delay, end delay.
type Proj = (u16, u8, u8, u16, u16);

/// The MAP_PROJANIM bodies for `spotanim` in `packets`: coord, dx, dz,
/// target (u16), spotanim (u16), src height, dst height, start delay (u16),
/// end delay (u16), peak, arc (u16). Inside UPDATE_ZONE_PARTIAL_ENCLOSED each
/// is led by its zone prot byte.
fn projectiles(packets: &[(u16, Vec<u8>)], spotanim: u16) -> Vec<Proj> {
    let id = spotanim.to_be_bytes();
    let read = |b: &[u8]| -> Proj {
        (
            u16::from_be_bytes([b[5], b[6]]),
            b[7],
            b[8],
            u16::from_be_bytes([b[9], b[10]]),
            u16::from_be_bytes([b[11], b[12]]),
        )
    };
    let mut out = Vec::new();
    for (op, body) in packets {
        if *op == ServerProt::UpdateZonePartialEnclosed as u16 {
            for i in 0..body.len() {
                if body[i] == ZoneProt::MapProjAnim as u8
                    && body.get(i + 6..i + 8) == Some(&id[..])
                    && body.len() >= i + 1 + 16
                {
                    out.push(read(&body[i + 1..]));
                }
            }
        } else if *op == ServerProt::MapProjAnim as u16 && body.len() >= 16 && body[5..7] == id {
            out.push(read(body));
        }
    }
    out
}

/// A field cow's nid, made safe to fight: full stats, 3000 life points.
fn cow(engine: &mut Engine) -> u16 {
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let c = n.npc.pathing.coord;
            n.npc.uid.id() == TypeId::new(COW)
                // The player stands 2 west: the field's west fence is on x = 3252.
                && (3256..3265).contains(&c.x())
                && (3256..3297).contains(&c.z())
        })
        .map(|n| n.npc.uid.nid())
        .expect("a cow in the Lumbridge field");
    let npc = &mut engine.get_npc_mut(nid).unwrap().npc;
    npc.stats.levels = npc.stats.base_levels;
    npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
    nid
}

/// Casts spell component `spell` at a field cow from 2 tiles west with
/// `runes` in the backpack, and returns the recorded calls and the packets.
fn cast_at_cow(
    engine: &mut Engine,
    name: &str,
    spell: &str,
    runes: &[(u16, u32)],
) -> (HarnessClient, Calls) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let nid = cow(engine);
    let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
    engine.harness_telejump(client.pid, c.x() - 2, 0, c.z());
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[MAGIC] = 99;
    player.stats.levels[MAGIC] = 99;
    let backpack = player.invs.get_mut(&inv).expect("backpack");
    for (slot, (obj, count)) in runes.iter().enumerate() {
        backpack.set(slot as u16, TypeId::new(*obj), *count);
    }
    // 289's single-combat check counts a fight as eight ticks from
    // `%lastcombat`, 0 for a new player: wait them out.
    for _ in 0..10 {
        engine.cycle();
    }
    client.packets();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(COM_MAGICATTACK, VarValue::Int(100_000_000));
    // The cow may have wandered: stand 2 west of it again.
    let npc = &mut engine.get_npc_mut(nid).unwrap().npc;
    npc.stats.levels = npc.stats.base_levels;
    npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
    let c = npc.pathing.coord;
    engine.harness_telejump(client.pid, c.x() - 2, 0, c.z());
    engine.cycle();
    client.packets();

    set_recording(true);
    forget_calls();
    client.op_npc_t(nid, com(spell), 0xFFFF, TypeId::NULL);
    let mut calls = Calls::default();
    for tick in 0..8 {
        engine.cycle();
        calls.packets.extend(client.packets());
        if tick % 4 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        calls.anim.extend(calls_for("anim"));
        calls.spotanim_pl.extend(calls_for("spotanim_pl"));
        calls.spotanim_npc.extend(calls_for("spotanim_npc"));
        calls.sound_synth.extend(calls_for("sound_synth"));
        forget_calls();
    }
    set_recording(false);
    let errors: Vec<String> = engine
        .script_errors
        .take()
        .into_iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(errors.is_empty(), "script errors: {errors:?}");
    (client, calls)
}

#[derive(Default)]
struct Calls {
    anim: Vec<String>,
    spotanim_pl: Vec<String>,
    spotanim_npc: Vec<String>,
    sound_synth: Vec<String>,
    packets: Vec<(u16, Vec<u8>)>,
}

fn check_strike(name: &str, s: &Strike) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (name, com_name, runes) = (name.to_string(), s.com, s.runes);
    let calls = runner::on_loaded_engine(move |engine| {
        let (_client, calls) = cast_at_cow(engine, &name, com_name, runes);
        calls
    });
    assert!(
        !calls
            .spotanim_npc
            .iter()
            .any(|c| c.starts_with(&format!("{SPLASH},"))),
        "{}: the cast hits, it does not splash: {:?}",
        s.com,
        calls.spotanim_npc
    );
    // The first: the cow's swing back plays the player's block animation after it.
    assert_eq!(
        calls.anim.first(),
        Some(&s.seq.to_string()),
        "{}: the element's casting animation: {:?}",
        s.com,
        calls.anim
    );
    assert_eq!(
        calls.spotanim_pl,
        vec![format!("{},0,0", s.cast)],
        "{}: the cast graphic at height 0 on the caster, at once",
        s.com
    );
    let proj = projectiles(&calls.packets, s.proj);
    assert_eq!(proj.len(), 1, "{}: one projectile {} sent", s.com, s.proj);
    let (_, src, dst, start, end) = proj[0];
    assert_eq!(
        (src, dst, start),
        (43, 31, s.delay),
        "{}: projectile {} leaves at the element's delay, heights unchanged",
        s.com,
        s.proj
    );
    // 289's flight law, kept: 10 cycles a tile, less 5 (the cow may have
    // wandered a tile or two from where the player stood).
    let tiles = (end - start + 5) / 10;
    assert!(
        (1..=10).contains(&tiles) && end == start + tiles * 10 - 5,
        "{}: the flight is unchanged: {start} to {end}",
        s.com
    );
    // The recorder sees every npc in the world (a sleeping troll guard plays
    // its own): count only this spell's impact.
    let impact = format!("{},124,{end}", s.impact);
    assert_eq!(
        calls.spotanim_npc.iter().filter(|c| **c == impact).count(),
        1,
        "{}: the impact at height 124 as the projectile lands: {:?}",
        s.com,
        calls.spotanim_npc
    );
    assert!(
        calls.sound_synth.contains(&format!("{},1,0", s.cast_sound)),
        "{}: cast sound {} at once: {:?}",
        s.com,
        s.cast_sound,
        calls.sound_synth
    );
    assert!(
        calls
            .sound_synth
            .contains(&format!("{},1,{end}", s.hit_sound)),
        "{}: hit sound {} once, as the projectile lands (delay {end}): {:?}",
        s.com,
        s.hit_sound,
        calls.sound_synth
    );
}

#[test]
fn wind_strike_plays_the_proposed_visuals_and_sounds() {
    check_strike(
        "windcaster",
        &Strike {
            com: "magic:sb0",
            runes: &[(MIND, 10), (AIR, 10)],
            seq: 14222,
            cast: 457,
            proj: 458,
            delay: 58,
            impact: 463,
            cast_sound: 220,
            hit_sound: 221,
        },
    );
}

#[test]
fn water_strike_plays_the_proposed_visuals_and_sounds() {
    check_strike(
        "watercaster",
        &Strike {
            com: "magic:sb2",
            runes: &[(MIND, 10), (WATER, 10), (AIR, 10)],
            seq: 14220,
            cast: 2701,
            proj: 2703,
            delay: 51,
            impact: 2708,
            cast_sound: 211,
            hit_sound: 212,
        },
    );
}

#[test]
fn earth_strike_plays_the_proposed_visuals_and_sounds() {
    check_strike(
        "earthcaster",
        &Strike {
            com: "magic:sb4",
            runes: &[(MIND, 10), (EARTH, 10), (AIR, 10)],
            seq: 14221,
            cast: 2713,
            proj: 2718,
            delay: 51,
            impact: 2723,
            cast_sound: 132,
            hit_sound: 133,
        },
    );
}

#[test]
fn fire_strike_plays_the_proposed_visuals_and_sounds() {
    check_strike(
        "firecaster",
        &Strike {
            com: "magic:sb6",
            runes: &[(MIND, 10), (FIRE, 10), (AIR, 10)],
            seq: 14223,
            cast: 2728,
            proj: 2729,
            delay: 45,
            impact: 2737,
            cast_sound: 160,
            hit_sound: 161,
        },
    );
}

/// Curse's row has no `spotanim_origin_height`: its cast graphic stays at 92.
#[test]
fn a_spell_without_the_new_columns_keeps_its_cast_graphic_at_92() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let calls = runner::on_loaded_engine(|engine| {
        let (_client, calls) = cast_at_cow(
            engine,
            "cursecaster",
            "magic:sb9",
            &[(BODY, 10), (WATER, 10), (EARTH, 10)],
        );
        calls
    });
    assert_eq!(
        calls.spotanim_pl,
        vec![format!("{CURSE_CAST},92,0")],
        "Curse's cast graphic at 92, as before"
    );
}

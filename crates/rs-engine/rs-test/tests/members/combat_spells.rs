//! 2011's combat spells hit: each Strike, Bolt, Blast and Wave of the four
//! elements, and Stun, cast at a field cow.
//!
//! The spell rows named 289's spotanims (`windstrike_casting` and so on),
//! which cache 786 does not have: each packed as -1 and every cast stopped at
//! "Spotanim not found: -1" after taking the runes and the experience, before
//! the hit. The rows now name cache 786's redrawn spell graphics.

// 742's rows still name 289's spotanims (the same -1), and are 742's to fix.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::com;
use rs_test::runner;
use rs_util::Nid;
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
/// any cow's defence roll so the cast hits: the hit is under test, not the
/// accuracy roll.
const COM_MAGICATTACK: u16 = 50;
/// `failedspell_impact`, a splash.
const SPLASH: u16 = 85;

const FIRE: u16 = 554;
const WATER: u16 = 555;
const AIR: u16 = 556;
const EARTH: u16 = 557;
const MIND: u16 = 558;
const DEATH: u16 = 560;
const CHAOS: u16 = 562;
const BLOOD: u16 = 565;
const SOUL: u16 = 566;

/// One spell: its spellbook component, enough runes for one cast, and the
/// cache 786 spotanims its row names (cast, projectile, impact).
struct Spell {
    com: &'static str,
    runes: &'static [(u16, u32)],
    cast: u16,
    proj: u16,
    impact: u16,
    damages: bool,
}

/// What one cast did, from the recorded script calls.
#[derive(Default, Debug)]
struct Calls {
    spotanim_pl: Vec<String>,
    spotanim_npc: Vec<String>,
    npc_hit_by: Vec<String>,
    npc_anim: Vec<String>,
    sound_synth: Vec<String>,
    packets: Vec<(u16, Vec<u8>)>,
    /// Script errors during the cast. The harness has no database, so
    /// `engine.script_errors` keeps none: count them with the engine's
    /// counter instead.
    errors: u64,
}

/// A field cow's nid, made safe to fight: full stats, 3000 life points.
fn cow(engine: &mut Engine) -> Nid {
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

/// Casts `spell` at a field cow from 2 tiles west, as a new player with 99
/// Magic and `attack` as their magic attack roll, and records the calls of the
/// next 10 ticks.
fn cast_at_cow(engine: &mut Engine, name: &str, spell: &Spell, attack: i32) -> Calls {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let nid = cow(engine);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[MAGIC] = 99;
    player.stats.levels[MAGIC] = 99;
    let backpack = player.invs.get_mut(&inv).expect("backpack");
    for (slot, (obj, count)) in spell.runes.iter().enumerate() {
        backpack.set(slot as u16, TypeId::new(*obj), *count);
    }
    // 289's single-combat check counts a fight as eight ticks from
    // `%lastcombat`, 0 for a new player: wait them out.
    for _ in 0..10 {
        engine.tick();
    }
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(COM_MAGICATTACK, VarValue::Int(attack));
    // The cow may have wandered: stand 2 west of it again.
    let npc = &mut engine.get_npc_mut(nid).unwrap().npc;
    npc.stats.levels = npc.stats.base_levels;
    npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
    let c = npc.pathing.coord;
    engine.harness_telejump(client.pid, c.x() - 2, 0, c.z());
    engine.tick();
    client.packets();

    let errors_before = counters::get(&COUNTERS.script_errors);
    set_recording(true);
    forget_calls();
    client.op_npc_t(nid, com(spell.com), 0xFFFF, TypeId::NULL);
    let mut calls = Calls::default();
    for tick in 0..10 {
        engine.tick();
        calls.packets.extend(client.packets());
        if tick % 4 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        calls.spotanim_pl.extend(calls_for("spotanim_pl"));
        calls.spotanim_npc.extend(calls_for("spotanim_npc"));
        calls.npc_hit_by.extend(calls_for("npc_hit_by"));
        calls.npc_anim.extend(calls_for("npc_anim"));
        calls.sound_synth.extend(calls_for("sound_synth"));
        forget_calls();
    }
    set_recording(false);
    calls.errors = counters::get(&COUNTERS.script_errors) - errors_before;
    calls
}

/// Whether `packets` carry a projectile of `spotanim`: MAP_PROJANIM, alone or
/// inside UPDATE_ZONE_PARTIAL_ENCLOSED, has the spotanim at bytes 5-6 of its
/// body (coord, dx, dz, target).
fn sends_projectile(packets: &[(u16, Vec<u8>)], spotanim: u16) -> bool {
    use rs_protocol::network::game::server_prot::ServerProt;
    use rs_protocol::network::game::zone_prot::ZoneProt;
    let id = spotanim.to_be_bytes();
    packets.iter().any(|(op, body)| {
        if *op == ServerProt::UpdateZonePartialEnclosed as u16 {
            (0..body.len()).any(|i| {
                body[i] == ZoneProt::MapProjAnim as u8
                    && body.len() >= i + 1 + 16
                    && body[i + 6..i + 8] == id
            })
        } else {
            *op == ServerProt::MapProjAnim as u16 && body.len() >= 16 && body[5..7] == id
        }
    })
}

fn check(spells: Vec<(&'static str, Spell)>) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    // The test runs in a fork of the loaded world, so it asserts there.
    runner::on_loaded_engine(move |engine| {
        for (name, spell) in spells {
            let calls = cast_at_cow(engine, name, &spell, 100_000_000);
        let s = spell.com;
        assert_eq!(calls.errors, 0, "{s}: script errors during the cast");
        assert!(
            calls
                .spotanim_pl
                .iter()
                .any(|c| c.starts_with(&format!("{},", spell.cast))),
            "{s}: cast graphic {} on the caster: {:?}",
            spell.cast,
            calls.spotanim_pl
        );
        assert!(
            sends_projectile(&calls.packets, spell.proj),
            "{s}: projectile {} sent",
            spell.proj
        );
        assert!(
            !calls
                .spotanim_npc
                .iter()
                .any(|c| c.starts_with(&format!("{SPLASH},"))),
            "{s}: the cast hits, it does not splash: {:?}",
            calls.spotanim_npc
        );
        // The recorder sees every npc in the world: count only this impact.
        assert!(
            calls
                .spotanim_npc
                .iter()
                .any(|c| c.starts_with(&format!("{},124,", spell.impact))),
            "{s}: impact {} at height 124 on the cow: {:?}",
            spell.impact,
            calls.spotanim_npc
        );
        if spell.damages {
            assert!(
                !calls.npc_hit_by.is_empty(),
                "{s}: the cow takes the hit: {calls:?}"
            );
            // 2011's npcs flinch on a landed spell: the cow plays its block
            // animation as the impact graphic lands (same delay). The
            // recorder sees every npc, and the player's melee follow-up plays
            // the block at delay 20: match the impact's own delay.
            let block = engine
                .cache
                .seqs
                .get_by_debugname("cow_update_defend")
                .expect("cow_update_defend")
                .id;
            let delay = calls
                .spotanim_npc
                .iter()
                .find(|c| c.starts_with(&format!("{},124,", spell.impact)))
                .and_then(|c| c.rsplit(',').next())
                .expect("impact delay")
                .to_string();
            assert!(
                calls.npc_anim.contains(&format!("{block},{delay}")),
                "{s}: the cow plays its block animation {block} at the impact's delay {delay}: {:?}",
                calls.npc_anim
            );
        }
        }
    });
}

const fn spell(
    com: &'static str,
    runes: &'static [(u16, u32)],
    cast: u16,
    proj: u16,
    impact: u16,
) -> Spell {
    Spell {
        com,
        runes,
        cast,
        proj,
        impact,
        damages: true,
    }
}

#[test]
fn wind_spells_hit() {
    check(vec![
        (
            "windstrike",
            spell("magic:sb0", &[(MIND, 1), (AIR, 1)], 457, 458, 463),
        ),
        (
            "windbolt",
            spell("magic:sb8", &[(CHAOS, 1), (AIR, 2)], 457, 459, 464),
        ),
        (
            "windblast",
            spell("magic:sb20", &[(DEATH, 1), (AIR, 3)], 457, 460, 2699),
        ),
        (
            "windwave",
            spell("magic:sb34", &[(BLOOD, 1), (AIR, 5)], 457, 461, 2700),
        ),
    ]);
}

#[test]
fn water_spells_hit() {
    check(vec![
        (
            "waterstrike",
            spell(
                "magic:sb2",
                &[(MIND, 1), (WATER, 1), (AIR, 1)],
                2701,
                2703,
                2708,
            ),
        ),
        (
            "waterbolt",
            spell(
                "magic:sb11",
                &[(CHAOS, 1), (WATER, 2), (AIR, 2)],
                2701,
                2704,
                2709,
            ),
        ),
        (
            "waterblast",
            spell(
                "magic:sb23",
                &[(DEATH, 1), (WATER, 3), (AIR, 3)],
                2701,
                2705,
                2710,
            ),
        ),
        (
            "waterwave",
            spell(
                "magic:sb36",
                &[(BLOOD, 1), (WATER, 7), (AIR, 5)],
                2701,
                2706,
                2711,
            ),
        ),
    ]);
}

#[test]
fn earth_spells_hit() {
    check(vec![
        (
            "earthstrike",
            spell(
                "magic:sb4",
                &[(MIND, 1), (EARTH, 2), (AIR, 1)],
                2713,
                2718,
                2723,
            ),
        ),
        (
            "earthbolt",
            spell(
                "magic:sb14",
                &[(CHAOS, 1), (EARTH, 3), (AIR, 2)],
                2714,
                2719,
                2724,
            ),
        ),
        (
            "earthblast",
            spell(
                "magic:sb27",
                &[(DEATH, 1), (EARTH, 4), (AIR, 3)],
                2715,
                2720,
                2725,
            ),
        ),
        (
            "earthwave",
            spell(
                "magic:sb40",
                &[(BLOOD, 1), (EARTH, 7), (AIR, 5)],
                2716,
                2721,
                2726,
            ),
        ),
    ]);
}

#[test]
fn fire_spells_hit() {
    check(vec![
        (
            "firestrike",
            spell(
                "magic:sb6",
                &[(MIND, 1), (FIRE, 3), (AIR, 2)],
                2728,
                2729,
                2737,
            ),
        ),
        (
            "firebolt",
            spell(
                "magic:sb17",
                &[(CHAOS, 1), (FIRE, 4), (AIR, 3)],
                2728,
                2730,
                2738,
            ),
        ),
        (
            "fireblast",
            spell(
                "magic:sb32",
                &[(DEATH, 1), (FIRE, 5), (AIR, 4)],
                2728,
                2731,
                2739,
            ),
        ),
        (
            "firewave",
            spell(
                "magic:sb42",
                &[(BLOOD, 1), (FIRE, 7), (AIR, 5)],
                2728,
                2733,
                2740,
            ),
        ),
    ]);
}

/// Stun's cast and projectile (173 `stun_casting`, 174 `stun_travel`) are in
/// cache 786 under their names; its impact is now 348 (`stunned_blackjack`).
#[test]
fn stun_lands() {
    check(vec![(
        "stuncaster",
        Spell {
            com: "magic:sb43",
            runes: &[(SOUL, 1), (WATER, 12), (EARTH, 12)],
            cast: 173,
            proj: 174,
            impact: 348,
            damages: false,
        },
    )]);
}

/// The id `synth.pack` gives a sound.
fn synth(name: &str) -> String {
    let pack = format!(
        "{}/../../../{}/pack/synth.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    std::fs::read_to_string(&pack)
        .expect(&pack)
        .lines()
        .find_map(|l| l.strip_suffix(&format!("={name}")).map(str::to_owned))
        .expect(name)
}

/// The repeat counts `sound` was sent with. The client plays nothing for 0.
fn loops_of(calls: &Calls, sound: &str) -> Vec<String> {
    let id = synth(sound);
    calls
        .sound_synth
        .iter()
        .filter_map(|c| c.split_once(','))
        .filter(|(sent, _)| *sent == id)
        .map(|(_, rest)| rest.split(',').next().unwrap().to_string())
        .collect()
}

#[test]
fn a_wind_strike_cast_and_splash_are_heard() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let strike = spell("magic:sb0", &[(MIND, 1), (AIR, 1)], 457, 458, 463);
        let hit = cast_at_cow(engine, "heardhit", &strike, 100_000_000);
        assert_eq!(
            loops_of(&hit, "windstrike_cast_and_fire"),
            ["1"],
            "the cast: {:?}",
            hit.sound_synth
        );
        assert_eq!(
            loops_of(&hit, "windstrike_hit"),
            ["1"],
            "the hit: {:?}",
            hit.sound_synth
        );

        let miss = cast_at_cow(engine, "heardsplash", &strike, 0);
        assert!(
            miss.spotanim_npc
                .iter()
                .any(|c| c.starts_with(&format!("{SPLASH},"))),
            "the cast splashes: {:?}",
            miss.spotanim_npc
        );
        assert_eq!(
            loops_of(&miss, "wind_wave_fail"),
            ["1"],
            "the splash: {:?}",
            miss.sound_synth
        );
    });
}

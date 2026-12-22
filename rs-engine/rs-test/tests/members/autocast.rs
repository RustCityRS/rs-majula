//! 2011's combat spells from the spellbook (interface 192): "Cast" on an npc,
//! and "Autocast" and "Defensive Casting".
//!
//! Cache 786 gives each standard combat spell op1 "Autocast" and an npc and
//! player target ("Cast"), so the client sends `IF_BUTTON1` for Autocast and
//! `OPNPCT` for a cast without the server unlocking anything. Autocast lives
//! in varp 108 (`lastcastspell`): bit 0 (`autocast_set`) says it is on, bits
//! 1-31 (`autocast_spell`) name the spell by enum_729's key, 1 for Wind
//! Strike. Defensive Casting (192:2, op1) is bit 8 of varp 439
//! (`autocast_defmode`). 2011 autocasts without a staff (wiki Autocast, revid
//! 520136, 2011-04-17) and trains Defence for single casts too while
//! Defensive Casting is on (Update:Changes to Autocasting Spells, revid
//! 596515).
//!
//! The spells' graphics may still be null (another change owns them); these
//! cases check the cast itself, not its looks.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_test::names::com;
use rs_test::runner;
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COW: u16 = 12362;
const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const MAGIC: usize = 6;
const LASTCASTSPELL: u16 = 108;
const ALTERNATE_SPELLS: u16 = 439;
/// enum_729's key for Wind Strike, with `autocast_set`: `1 << 1 | 1`.
const WIND_STRIKE_AUTOCAST: i32 = 3;
/// Wind Strike's 289 experience (5.5), in tenths.
const WIND_STRIKE_XP: i32 = 55;
const OPTION_NODEF: u16 = 172;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

fn count(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let id = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let backpack = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..backpack.capacity as u16)
        .filter_map(|s| backpack.get(s))
        .filter(|i| i.obj == id)
        .map(|i| i.num)
        .sum()
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

fn hp(engine: &Engine, nid: Nid) -> u16 {
    engine.get_npc(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize]
}

fn no_script_errors(engine: &mut Engine) {
    let errors: Vec<String> = engine
        .script_errors
        .take()
        .into_iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(errors.is_empty(), "script errors: {errors:?}");
}

/// A player with `magic` and air and mind runes, standing two tiles west of
/// an unhurt cow in the field east of Lumbridge castle; returns the cow too.
fn caster_by_a_cow(engine: &mut Engine, name: &str, magic: u16) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.stats.levels[NpcStat::Hitpoints as usize] == 80)
        .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
        .find(|(_, id, c)| {
            *id == TypeId::new(COW)
                && (3256..3265).contains(&c.x())
                && (3256..3297).contains(&c.z())
        })
        .map(|(nid, _, c)| (nid, c.x(), c.z()))
        .expect("a cow in the Lumbridge field");
    engine.harness_telejump(client.pid, x - 2, 0, z);
    let air = obj(engine, "airrune");
    let mind = obj(engine, "mindrune");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[MAGIC] = magic;
    player.stats.levels[MAGIC] = magic;
    let backpack = player.invs.get_mut(&inv).expect("backpack");
    backpack.set(0, air, 100);
    backpack.set(1, mind, 100);
    // 289's single-combat check reads a new player's first eight ticks as
    // "I'm already under attack!" (see combat_fight.rs).
    for _ in 0..10 {
        engine.tick();
    }
    client.packets();
    forget_calls();
    let _ = engine.script_errors.take();
    (client, nid)
}

fn spellbook(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    client.if_button(1, com(&format!("magic:{name}")), u16::MAX, TypeId::NULL);
    engine.tick();
}

/// Advances the engine until the cow's life points drop or `limit` ticks pass.
fn until_hit(engine: &mut Engine, nid: Nid, before: u16, limit: usize) {
    for _ in 0..limit {
        if hp(engine, nid) != before {
            return;
        }
        engine.tick();
    }
}

/// "Cast" Wind Strike on a cow outside the tutorial: its runes and its 5.5
/// experience, hit or splash.
#[test]
fn wind_strike_is_cast_on_a_cow() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = caster_by_a_cow(engine, "windcaster", 1);
        let before = xp(engine, &client, MAGIC);
        client.op_npc_t(nid, com("magic:sb0"), u16::MAX, TypeId::NULL);
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(count(engine, &client, "airrune"), 99, "an air rune");
        assert_eq!(count(engine, &client, "mindrune"), 99, "a mind rune");
        assert!(
            xp(engine, &client, MAGIC) - before >= WIND_STRIKE_XP,
            "Wind Strike's experience"
        );
        no_script_errors(engine);
    });
}

/// "Autocast" on Wind Strike sets it, with no staff worn; a second
/// "Autocast" on it clears it.
#[test]
fn autocast_is_set_and_cleared_from_the_spellbook() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = caster_by_a_cow(engine, "autocaster", 1);
        assert_eq!(varp(engine, &client, LASTCASTSPELL), 0);
        spellbook(engine, &mut client, "sb0");
        assert_eq!(
            varp(engine, &client, LASTCASTSPELL),
            WIND_STRIKE_AUTOCAST,
            "autocast_set and Wind Strike's enum_729 key"
        );
        spellbook(engine, &mut client, "sb0");
        assert_eq!(varp(engine, &client, LASTCASTSPELL), 0, "cleared");
        no_script_errors(engine);
    });
}

/// A spell above the player's Magic level is not set, with 289's message.
#[test]
fn autocast_refuses_a_spell_above_the_level() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = caster_by_a_cow(engine, "lowautocaster", 1);
        // Wind Bolt, level 17.
        spellbook(engine, &mut client, "sb8");
        assert_eq!(varp(engine, &client, LASTCASTSPELL), 0);
        assert_eq!(
            calls_for("mes"),
            ["Your Magic level is not high enough for this spell."]
        );
        no_script_errors(engine);
    });
}

/// With Wind Strike on autocast, "Attack" on the cow casts it: its runes and
/// Magic experience, and no melee.
#[test]
fn attacking_with_autocast_casts_the_spell() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = caster_by_a_cow(engine, "autoattacker", 1);
        spellbook(engine, &mut client, "sb0");
        let magic = xp(engine, &client, MAGIC);
        let attack = xp(engine, &client, ATTACK);
        client.op_npc(2, nid);
        for _ in 0..4 {
            engine.tick();
        }
        assert!(count(engine, &client, "airrune") < 100, "an air rune went");
        assert!(count(engine, &client, "mindrune") < 100, "a mind rune went");
        assert!(xp(engine, &client, MAGIC) - magic >= WIND_STRIKE_XP);
        assert_eq!(xp(engine, &client, ATTACK), attack, "no melee");
        no_script_errors(engine);
    });
}

/// Defensive Casting toggles bit 8 of varp 439; with it on, a Wind Strike
/// that hits trains Defence as well as Magic.
#[test]
fn defensive_casting_trains_defence() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = caster_by_a_cow(engine, "defcaster", 99);
        spellbook(engine, &mut client, "com_2");
        assert_eq!(varp(engine, &client, ALTERNATE_SPELLS) >> 8 & 1, 1, "on");
        // Auto retaliate off (%option_nodef, varp 172; see combat_tab.rs): the
        // cow fights back, and a melee reply would take its life points too.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(OPTION_NODEF, VarValue::Int(1));
        let defence = xp(engine, &client, DEFENCE);
        // Cast until one hits: the roll is the game's, the Defence xp is not. A
        // hit pays Magic for its damage on top of the cast's 5.5.
        let mut hit = false;
        for _ in 0..20 {
            let before = hp(engine, nid);
            let magic = xp(engine, &client, MAGIC);
            client.op_npc_t(nid, com("magic:sb0"), u16::MAX, TypeId::NULL);
            until_hit(engine, nid, before, 8);
            if xp(engine, &client, MAGIC) - magic > WIND_STRIKE_XP {
                hit = true;
                break;
            }
        }
        assert!(hit, "a Wind Strike hit");
        assert!(hp(engine, nid) < 80, "and took the cow's life points");
        assert!(xp(engine, &client, DEFENCE) > defence, "Defence xp");
        spellbook(engine, &mut client, "com_2");
        assert_eq!(varp(engine, &client, ALTERNATE_SPELLS) >> 8 & 1, 0, "off");
        no_script_errors(engine);
    });
}

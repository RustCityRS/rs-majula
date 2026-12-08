//! 2011's weapons fight in the styles their combat tab shows.
//!
//! 2011's combat tab (combat_side, 884) draws the worn weapon's style buttons
//! itself: cache 786's clientscript 1142 (combat_side_setup) picks a layout by
//! the weapon's param_686, and each button's tooltip names its style and
//! damage type ("Controlled<br>Slash<br>Shared XP"). 289 chose the styles by
//! its own weapon categories, which no 2011-only weapon has, so the abyssal
//! whip, the staff of light and the Ivandis flail fought as fists: their
//! second button kicked (aggressive crush). Each case wields the weapon as the
//! client does (`IF_BUTTON2` on the backpack slot), clicks each style button
//! (`IF_BUTTON1`) and reads the style (%damagestyle, varp 37) and damage type
//! (%damagetype, varp 36) the server fights with.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const DAMAGETYPE: u16 = 36;
const DAMAGESTYLE: u16 = 37;
const STYLES: [&str; 4] = ["button1", "button2", "button3", "button4"];

// skill_combat/configs/combat_damagestyles.constant
const ACCURATE: i32 = 0;
const AGGRESSIVE: i32 = 1;
const DEFENSIVE: i32 = 2;
const CONTROLLED: i32 = 3;
// skill_combat/configs/combat_damagetypes.constant
const STAB: i32 = 0;
const SLASH: i32 = 1;
const CRUSH: i32 = 2;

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

/// Logs a player in with every stat at 99, wields `name` from backpack slot
/// 0, and returns the (style, damage type) each of the four style buttons
/// gives. A layout with three buttons keeps the third for the fourth, as
/// ~player_combat_stat clamps %com_mode.
fn styles(engine: &mut Engine, name: &str) -> Vec<(i32, i32)> {
    let weapon = obj(engine, name);
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in 0..player.stats.base_levels.len() {
        player.stats.base_levels[stat] = 99;
        player.stats.levels[stat] = 99;
    }
    player
        .invs
        .get_mut(&inv)
        .expect("backpack")
        .set(0, weapon, 1);

    client.if_button(2, BACKPACK, 0, weapon);
    engine.cycle();
    assert!(
        engine
            .harness_player(client.pid)
            .and_then(|p| p.invs.get(&worn))
            .is_some_and(|w| w.has_at(3, weapon)),
        "{name} is wielded"
    );

    STYLES
        .into_iter()
        .map(|button| {
            client.if_button(
                1,
                com(&format!("combat_side:{button}")),
                0xFFFF,
                TypeId::NULL,
            );
            engine.cycle();
            (
                varp(engine, &client, DAMAGESTYLE),
                varp(engine, &client, DAMAGETYPE),
            )
        })
        .collect()
}

/// The whip's buttons (param_686 11): Flick "Accurate Slash", Lash
/// "Controlled Slash", Deflect "Defensive Slash".
#[test]
fn the_abyssal_whip_flicks_lashes_and_deflects() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            styles(engine, "abyssal_whip"),
            [
                (ACCURATE, SLASH),
                (CONTROLLED, SLASH),
                (DEFENSIVE, SLASH),
                (DEFENSIVE, SLASH)
            ]
        );
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

/// The staff of light's buttons (param_686 26), which the tridents share
/// (25): Jab "Accurate Stab", Swipe "Aggressive Slash", Fend "Defensive Crush".
#[test]
fn the_staff_of_light_jabs_swipes_and_fends() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            styles(engine, "staff_of_light"),
            [
                (ACCURATE, STAB),
                (AGGRESSIVE, SLASH),
                (DEFENSIVE, CRUSH),
                (DEFENSIVE, CRUSH)
            ]
        );
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

/// The Ivandis flail's buttons (param_686 23): Slash "Accurate Slash", Crush
/// "Aggressive Crush", Slash "Defensive Slash".
#[test]
fn the_ivandis_flail_slashes_and_crushes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            styles(engine, "myq4_flail_of_ivandis_inv_30"),
            [
                (ACCURATE, SLASH),
                (AGGRESSIVE, CRUSH),
                (DEFENSIVE, SLASH),
                (DEFENSIVE, SLASH)
            ]
        );
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

/// A weapon 289 ported keeps its styles: the rune dagger's 289 category
/// (weapon_stab) and its 2011 buttons (param_686 5: Stab, Lunge, Slash,
/// Block) agree.
#[test]
fn a_ported_weapon_keeps_its_styles() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(
            styles(engine, "rune_dagger"),
            [
                (ACCURATE, STAB),
                (AGGRESSIVE, STAB),
                (AGGRESSIVE, SLASH),
                (DEFENSIVE, STAB)
            ]
        );
        assert!(engine.script_errors.take().is_empty(), "no script errors");
    });
}

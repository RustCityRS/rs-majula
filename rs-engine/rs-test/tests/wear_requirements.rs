//! 2011's wear requirements come from the cache.
//!
//! Cache 786 gives an obj up to six (stat, level) wear requirements in its
//! params 749-760, the pairs the 2011 client's clientscript 929
//! (obj_wear_skill_requirements) checks. 289 checks a list of 345 objs by
//! name, so 2011's other weapons and armour -- the abyssal whip (Attack 70),
//! the staff of light (Attack and Magic 75) -- could be worn at any level.
//! Its quest requirements (params 743-748, quest-list ids, as clientscript 930
//! reads them) and special ones (param_741, clientscript 933) are checked
//! too: the dragon scimitar needs Monkey Madness, a Barbarian hasta its
//! smithing lesson. Each case clicks Wield on the item in backpack slot 0
//! (`IF_BUTTON2`), as the client does, with chosen stats and vars.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const STRENGTH: usize = 2;
const MAGIC: usize = 6;
/// %mm_main: Monkey Madness's progress; the quest list counts 9 complete.
const MM_MAIN: u16 = 365;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

/// Logs a player in with every stat at 99 but those in `levels`, clicks
/// Wield on `name` in backpack slot 0, and returns whether it is still in
/// the backpack and the game messages the click sent.
fn wield(engine: &mut Engine, name: &str, levels: &[(usize, u16)]) -> (bool, Vec<String>) {
    wield_with(engine, name, levels, &[])
}

/// As `wield`, with the varps in `vars` set first.
fn wield_with(
    engine: &mut Engine,
    name: &str,
    levels: &[(usize, u16)],
    vars: &[(u16, i32)],
) -> (bool, Vec<String>) {
    let item = obj(engine, name);
    engine.harness_reset();
    let _ = engine.script_errors.take();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in 0..player.stats.base_levels.len() {
        let level = levels
            .iter()
            .find(|(s, _)| *s == stat)
            .map_or(99, |(_, l)| *l);
        player.stats.base_levels[stat] = level;
        player.stats.levels[stat] = level;
    }
    for (varp, value) in vars {
        player.vars.set(*varp, VarValue::Int(*value));
    }
    player.invs.get_mut(&inv).expect("backpack").set(0, item, 1);
    forget_calls();
    client.if_button(2, BACKPACK, 0, item);
    engine.cycle();
    let kept = engine
        .harness_player(client.pid)
        .and_then(|p| p.invs.get(&inv))
        .is_some_and(|backpack| backpack.has_at(0, item));
    assert!(engine.script_errors.take().is_empty(), "no script errors");
    (kept, calls_for("mes"))
}

/// The whip's cache requirement is Attack 70 (param_749 attack, param_750 70).
#[test]
fn the_abyssal_whip_needs_attack_70() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (kept, mes) = wield(engine, "abyssal_whip", &[(ATTACK, 69)]);
        assert!(kept, "no whip at Attack 69");
        assert!(
            mes.iter()
                .any(|m| m.contains("You need to have an Attack level of 70.")),
            "names the requirement: {mes:?}"
        );
        let (kept, _) = wield(engine, "abyssal_whip", &[(ATTACK, 70)]);
        assert!(!kept, "wielded at Attack 70");
    });
}

/// Two pairs: the staff of light needs Attack 75 (749/750) and Magic 75
/// (751/752); the refusal names both, and either short level refuses.
#[test]
fn the_staff_of_light_needs_attack_and_magic_75() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (kept, mes) = wield(engine, "staff_of_light", &[(MAGIC, 74)]);
        assert!(kept, "no staff at Magic 74");
        assert!(
            mes.iter()
                .any(|m| m
                    .contains("You need to have an Attack level of 75 and a Magic level of 75.")),
            "names both requirements: {mes:?}"
        );
        let (kept, _) = wield(engine, "staff_of_light", &[(ATTACK, 74)]);
        assert!(kept, "no staff at Attack 74");
        let (kept, _) = wield(engine, "staff_of_light", &[(ATTACK, 75), (MAGIC, 75)]);
        assert!(!kept, "wielded at 75 and 75");
    });
}

/// An item with no cache requirement is worn at level 1: a bronze dagger.
#[test]
fn an_item_without_requirements_is_worn_at_level_1() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (kept, mes) = wield(
            engine,
            "bronze_dagger",
            &[(ATTACK, 1), (DEFENCE, 1), (STRENGTH, 1)],
        );
        assert!(!kept, "wielded: {mes:?}");
    });
}

/// The dragon scimitar needs Monkey Madness (quest-list id 73, param_743):
/// refused at 99 without it, naming the quest; wielded once %mm_main is 9.
#[test]
fn the_dragon_scimitar_needs_monkey_madness() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (kept, mes) = wield(engine, "dragon_scimitar", &[]);
        assert!(kept, "no scimitar without Monkey Madness");
        assert!(
            mes.iter()
                .any(|m| m.contains("You need to complete Monkey Madness first.")),
            "names the quest: {mes:?}"
        );
        let (kept, mes) = wield_with(engine, "dragon_scimitar", &[], &[(MM_MAIN, 9)]);
        assert!(!kept, "wielded after Monkey Madness: {mes:?}");
    });
}

/// A Barbarian hasta's special requirement (param_741 2) is the hasta
/// smithing lesson: without it, refused even at 99.
#[test]
fn a_hasta_needs_its_smithing_lesson() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (kept, mes) = wield(engine, "brut_rune_spear", &[]);
        assert!(kept, "no hasta without the lesson");
        assert!(
            mes.iter()
                .any(|m| m.contains("You have not earned the right to wear this yet.")),
            "refused: {mes:?}"
        );
    });
}

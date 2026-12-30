//! 2011's combat tab answers as 289's attack tabs did.
//!
//! 289 sends one attack tab per weapon category, each with its own style
//! buttons and special bar, and turns auto retaliate on and off from its
//! controls tab. 2011 has one tab, combat_side (884), which lays itself out
//! from the worn weapon in its own scripts and reads three varps: the style
//! (%com_mode, 43, script 1134), auto retaliate (%option_nodef, 172, 1139) and
//! the special attack (%sa_attack, 301). The case clicks each of its buttons
//! as the client does (`IF_BUTTON1`) on an unarmed player.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::com;
use rs_test::runner;
use rs_ver::TypeId;

const COMBAT_SIDE: u16 = 884;
const SPECIAL_BAR: &str = "sp_attack_button";
const STYLES: [&str; 4] = ["button1", "button2", "button3", "button4"];
const RETALIATE: &str = "auto_retaliate";

const COM_MODE: u16 = 43;
const OPTION_NODEF: u16 = 172;
const SA_ATTACK: u16 = 301;
#[cfg(before_742)]
const SA_ENERGY: u16 = 300;

/// `IF_BUTTON1` on combat_side's component `name`, with no obj or slot.
fn click(engine: &mut Engine, client: &mut HarnessClient, name: &str) {
    client.if_button(1, com(&format!("combat_side:{name}")), 0xFFFF, TypeId::NULL);
    engine.tick();
}

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

#[test]
fn the_combat_tab_answers_its_buttons() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("brawler").expect("login");
        engine.tick();
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(COMBAT_SIDE),
            "login opens combat_side"
        );

        // Unarmed has three styles (punch, kick, block): the fourth button
        // keeps the last, as 289's ~player_combat_stat clamps it.
        for (com, style) in STYLES.into_iter().zip([0, 1, 2, 2]) {
            click(engine, &mut client, com);
            assert_eq!(varp(engine, &client, COM_MODE), style, "style button {com}");
        }

        let retaliate = varp(engine, &client, OPTION_NODEF);
        click(engine, &mut client, RETALIATE);
        assert_ne!(varp(engine, &client, OPTION_NODEF), retaliate, "toggled");
        click(engine, &mut client, RETALIATE);
        assert_eq!(varp(engine, &client, OPTION_NODEF), retaliate, "and back");

        click(engine, &mut client, SPECIAL_BAR);
        assert_eq!(varp(engine, &client, SA_ATTACK), 1, "the special bar arms");
        click(engine, &mut client, SPECIAL_BAR);
        assert_eq!(varp(engine, &client, SA_ATTACK), 0, "and disarms");
    });
}

/// The staff of light's Power of Light goes off on the click: the whole bar, and its raise.
#[cfg(before_742)]
#[test]
fn the_staff_of_lights_special_goes_off_on_the_bar() {
    use rs_pack::cache::VarValue;
    use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("lightbearer")
            .expect("login");
        engine.tick();
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let staff = engine
            .cache
            .objs
            .get_by_debugname("staff_of_light")
            .unwrap()
            .id;
        let raise = engine.cache.seqs.get_by_debugname("seq_12804").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(SA_ENERGY, VarValue::Int(1000));
        player.invs.get_mut(&worn).expect("worn").set(3, staff, 1);
        set_recording(true);
        forget_calls();
        click(engine, &mut client, SPECIAL_BAR);
        let played = calls_for("anim");
        set_recording(false);
        assert_eq!(varp(engine, &client, SA_ENERGY), 0, "the whole bar");
        let raise = raise.index().to_string();
        assert!(
            played.contains(&raise),
            "seq_12804 ({raise}) plays: {played:?}"
        );
    });
}

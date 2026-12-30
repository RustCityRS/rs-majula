//! Wield requirements ported from 289 reach the items 647 renamed.
//!
//! The level checks are `[opheld2,<obj>]` triggers written with 289's obj
//! names. Where 647 renamed the obj -- `black_axe` is `black_hatchet`, the
//! dragonhide set is `*_d_hide_*`, the Saradomin rune set lost its `rune_`
//! prefix -- the trigger's subject did not exist, so it never dispatched and
//! anyone could wield the item at any level. Each case clicks Wield on the
//! item in the backpack, as the client does, and checks the level gate holds.

#![cfg(since_530)]

use rs_engine::Engine;
#[cfg(since_647)]
use rs_pack::ParamValue;
#[cfg(since_647)]
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
#[cfg(since_647)]
use rs_test::server;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls};

/// `%elemental_workshop_bits`: Elemental Workshop I's progress bits.
#[cfg(since_647)]
const ELEMENTAL_WORKSHOP_BITS: u16 = 299;

fn id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

/// Logs a returning player in holding `obj` in backpack slot 0, with every
/// stat at `level`, and clicks its Wield (`IF_BUTTON2`). Returns whether the
/// obj is still in the backpack afterwards.
fn wield(engine: &mut Engine, name: &str, level: u16) -> bool {
    let obj = id(engine, name);
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in 0..player.stats.base_levels.len() {
        player.stats.base_levels[stat] = level;
        player.stats.levels[stat] = level;
    }
    player.invs.get_mut(&inv).expect("backpack").set(0, obj, 1);
    forget_calls();

    client.if_button(2, BACKPACK, 0, obj);
    engine.tick();

    engine
        .harness_player(client.pid)
        .and_then(|p| p.invs.get(&inv))
        .is_some_and(|backpack| backpack.has_at(0, obj))
}

/// Whether the wield trigger answered at all. The refusal is the 289 port's:
/// a level message, or for the dragonhide body the Dragon Slayer one that
/// 289 checks first.
fn refused() -> bool {
    calls_for("mes").iter().any(|m| {
        !m.contains("You have completed the Task") && !m.contains("You have now completed")
    })
}

#[cfg(since_647)]
#[test]
fn the_renamed_items_keep_their_wield_levels() {
    runner::on_loaded_engine(|engine| {
        for name in ["black_axe", "dragonhide_body", "rune_platebody_saradomin"] {
            assert!(
                wield(engine, name, 1),
                "{name} stays in the backpack at level 1"
            );
            assert!(refused(), "{name}: the wield trigger answered");
        }

        // And the gate lets a player of the level through: Wield moves it.
        assert!(!wield(engine, "black_axe", 10), "wielded at attack 10");
        assert!(!refused(), "no refusal at the required level");
    });
}

/// 289's wield requirements that 647's first port dropped, because the names
/// did not resolve then: rune claws (40 Attack), the rune halberd (40 Attack
/// and 20 Strength), the trimmed rune platebody (Dragon Slayer and 40
/// Defence), and the Fremennik helms (The Fremennik Trials and 45 Defence):
/// a berserker helm stays in the backpack even at 99 without the quest.
#[test]
fn the_wield_requirements_the_first_port_dropped_hold() {
    runner::on_loaded_engine(|engine| {
        for name in [
            "rune_claws",
            "rune_halberd",
            "rune_platebody_trim",
            "viking_helmet_crush",
        ] {
            assert!(
                wield(engine, name, 1),
                "{name} stays in the backpack at level 1"
            );
            assert!(refused(), "{name}: the wield trigger answered");
        }
        assert!(
            wield(engine, "viking_helmet_crush", 99),
            "no helm without the Trials"
        );
        assert!(
            calls_for("mes")
                .iter()
                .any(|m| m.contains("Only Fremenniks are worthy of wearing this helm.")),
            "289's Fremennik message"
        );
        assert!(!wield(engine, "rune_claws", 40), "rune claws at Attack 40");
    });
}

/// Two lines the PR's newer 289 has and the first re-port missed: dragon
/// platelegs need 60 Defence (`tier60.rs2`), and the dragon dagger's quest
/// message spells "Lost City Of Zanaris" (`levelrequire.rs2`).
#[test]
fn the_newer_289_wield_lines_hold() {
    runner::on_loaded_engine(|engine| {
        assert!(
            wield(engine, "dragon_platelegs", 1),
            "dragon platelegs stay in the backpack at level 1"
        );
        assert!(refused(), "dragon_platelegs: the wield trigger answered");
        assert!(
            !wield(engine, "dragon_platelegs", 60),
            "dragon platelegs at Defence 60"
        );

        assert!(
            wield(engine, "dragon_dagger", 99),
            "no dragon dagger without Lost City"
        );
        assert!(
            calls_for("mes")
                .iter()
                .any(|m| m.contains("You need to complete the Lost City Of Zanaris Quest.")),
            "289's Zanaris message"
        );
    });
}

/// A wielded weapon brings its 2011 stance: the render anim (BAS) its cache
/// param 644 names (`void-634`'s RENDER_EMOTE), which the appearance carries in
/// place of 289's seven base animations. On 647 a two-handed sword stands as
/// 124, a sword as 1381; nothing wielded is 1426 (void-634's `human_stand`).
#[cfg(since_647)]
#[test]
fn a_wielded_weapon_brings_its_2011_stance() {
    runner::on_loaded_engine(|engine| {
        let two_handed = id(engine, "bronze_2h_sword");
        let sword = id(engine, "bronze_sword");
        let stance = |obj: TypeId| {
            let params = engine.cache.objs.get_by_id(obj).unwrap().params.as_ref();
            match params.and_then(|p| p.get(&TypeId::new(644))) {
                Some(ParamValue::Int(bas)) => Some(TypeId::from_int(*bas)),
                other => panic!("param 644 of {obj:?}: {other:?}"),
            }
        };
        let (two_handed_bas, sword_bas) = (stance(two_handed), stance(sword));
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine.harness_reset();
        let mut client = engine.harness_login_returning("stance").expect("login");
        engine.tick();
        let player = engine.harness_player_mut(client.pid).unwrap();
        let backpack = player.invs.get_mut(&inv).expect("backpack");
        backpack.set(0, two_handed, 1);
        backpack.set(1, sword, 1);

        client.if_button(2, BACKPACK, 0, two_handed);
        engine.tick();
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(
            player.info.readyanim, two_handed_bas,
            "the two-handed sword's stance"
        );

        client.if_button(2, BACKPACK, 1, sword);
        engine.tick();
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.info.readyanim, sword_bas, "the sword's stance");
    });
}

/// 289's `~equip` of the elemental shield (player/scripts/equip.rs2) takes it
/// off for a tick and plays its shimmer: `shield_appear`, synth 1539 (647's
/// synth.pack, the wire id), then puts it back on.
/// The cache asks Elemental Workshop I (quest-list id 37, param_743) to wear
/// it; the quest list counts it done at bit 20 of `%elemental_workshop_bits`
/// (varp 299), which the player has.
#[cfg(since_647)]
#[test]
fn wearing_the_elemental_shield_plays_its_shimmer() {
    runner::on_loaded_engine(|engine| {
        let obj = id(engine, "elemental_shield");
        engine.harness_reset();
        let mut client = engine.harness_login_returning("elemental").expect("login");
        engine.tick();
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        player
            .vars
            .set(ELEMENTAL_WORKSHOP_BITS, VarValue::Int(1 << 20));
        player.invs.get_mut(&inv).expect("backpack").set(0, obj, 1);
        engine.tick();
        client.packets();
        client.if_button(2, BACKPACK, 0, obj);
        let mut packets = Vec::new();
        for _ in 0..4 {
            engine.tick();
            packets.extend(client.packets());
        }
        let sounds: Vec<u16> = server::synths(&packets)
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        assert!(
            sounds.contains(&1539),
            "shield_appear played; synths {sounds:?}"
        );
        let worn_shield = engine
            .harness_player(client.pid)
            .and_then(|p| p.invs.get(&worn))
            .is_some_and(|w| w.total(obj) == 1);
        assert!(worn_shield, "the shield is worn");
    });
}

/// What a worn item hides of the body under it (`wearpos2`/`wearpos3`), server-side
/// data the 2011 cache doesn't carry. The values come from the first dated cache that has
/// them, RuneScape build 712 (14 April 2012, openrs2 cache 299), on items whose models match
/// cache 786; wizards_robe's is derived from cache 786 (its worn model includes the stock arms).
#[cfg(all(since_647, before_742))]
#[test]
fn worn_items_hide_the_body_under_them() {
    use rs_pack::types::WearPos;
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let hides = |name: &str| {
            let obj = engine.cache.objs.get_by_id(id(engine, name)).unwrap();
            (obj.wearpos2, obj.wearpos3)
        };
        assert_eq!(hides("khazard_helmet"), (Some(WearPos::Head), None));
        assert_eq!(hides("gasmask"), (Some(WearPos::Head), Some(WearPos::Jaw)));
        assert_eq!(
            hides("plague_jacket"),
            (Some(WearPos::Arms), Some(WearPos::Hands))
        );
        assert_eq!(hides("white_claws"), (Some(WearPos::LeftHand), None));
        assert_eq!(hides("wizards_robe"), (Some(WearPos::Arms), None));
        // The disputed head items, settled from dated 2010-11 pictures (see their comments).
        assert_eq!(
            hides("rune_full_helm_charged"),
            (Some(WearPos::Head), Some(WearPos::Jaw))
        );
        assert_eq!(hides("viking_helmet_crush"), (Some(WearPos::Head), None));
        assert_eq!(hides("pvpw_hood"), (Some(WearPos::Head), None));
        assert_eq!(
            hides("hvh_black_dhide_coif_80"),
            (Some(WearPos::Head), None)
        );
        assert_eq!(hides("rcguild_hat_green2"), (None, None));
        // Hats that leave the hair showing, in build 712 as in the 2013 wiki picture.
        assert_eq!(hides("xmas10_salty_claws_hat"), (None, None));
        assert_eq!(hides("santa_hat"), (None, None));
    });
}

/// The lost-head events' leftovers carry a Wield op in cache 786, but 2011 did not let them
/// be wielded: "Broken pickaxe" (mirror revid 523373) "equipable = No", "Pickaxe handle"
/// (547137) "once removed, could not be re-equipped". The refusal's message is unknown.
#[cfg(all(since_647, before_742))]
#[test]
fn the_lost_tool_leftovers_cannot_be_wielded_gap() {
    runner::on_loaded_engine(|engine| {
        for name in [
            "macro_pickaxehandle",
            "macro_broken_rune_pickaxe",
            "macro_hatchethandle",
            "macro_broken_bronze_hatchet",
            "macro_broken_dragon_hatchet",
        ] {
            let obj = id(engine, name);
            engine.harness_reset();
            let mut client = engine.harness_login_returning(name).expect("login");
            engine.tick();
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.invs.get_mut(&inv).expect("backpack").set(0, obj, 1);

            client.if_button(1, BACKPACK, 0, obj);
            engine.tick();

            let player = engine.harness_player(client.pid).unwrap();
            assert!(
                !player.invs.get(&worn).is_some_and(|w| w.has_at(3, obj)),
                "{name} is in the weapon hand"
            );
            assert!(
                player.invs.get(&inv).is_some_and(|i| i.has_at(0, obj)),
                "{name} left the backpack"
            );
        }
    });
}

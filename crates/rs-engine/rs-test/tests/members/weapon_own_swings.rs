//! 2011's own weapons swing and block with their own animations.
//!
//! The abyssal whip, the godswords and the metal crossbows punched, and the
//! old crossbow shot with a seq of another skeleton. The seqs and what shows
//! each are on the objs in `_unpack/all.obj`; that every weapon has some is
//! rs-pack's `weapon_anims_647`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_pack::cache::VarValue;
use rs_pack::types::{NpcMode, NpcStat};
use rs_test::names::{BACKPACK, com};
use rs_test::{runner, world};
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

const RIGHTHAND: u16 = 3;
const COM_DEFENDANIM: u16 = 55;
/// Monkey Madness, which the dragon scimitar asks for, and its last stage.
const MM_MAIN: u16 = 365;
const MM_COMPLETE: i32 = 9;

fn obj(engine: &Engine, name: &str) -> TypeId {
    let obj = engine.cache.objs.get_by_debugname(name);
    obj.unwrap_or_else(|| panic!("no obj {name}")).id
}

fn seq(engine: &Engine, name: &str) -> i32 {
    let seq = engine.cache.seqs.get_by_debugname(name);
    seq.unwrap_or_else(|| panic!("no seq {name}")).id.index() as i32
}

/// Wields `weapon` (and `ammo`), attacks a cow with each of `swings`' style
/// buttons (1 to 4) and wants that style's swing and no punch, and `block` as the
/// animation the player blocks with.
fn fights(
    weapon: &'static str,
    ammo: Option<&'static str>,
    swings: &'static [(i32, &'static str)],
    block: &'static str,
) {
    runner::on_loaded_world(crate::MEMBERS, move |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("swinger").expect("login");
        engine.tick();
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let held: Vec<TypeId> = [Some(weapon), ammo]
            .into_iter()
            .flatten()
            .map(|name| obj(engine, name))
            .collect();
        // Enough of what is shot or thrown: with one dart the second attack is a punch.
        let counts: Vec<_> = held
            .iter()
            .map(|id| engine.cache.objs.get_by_id(*id).unwrap().stackable)
            .map(|stackable| if stackable { 100 } else { 1 })
            .collect();
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in 0..player.stats.base_levels.len() {
            player.stats.base_levels[stat] = 99;
            player.stats.levels[stat] = 99;
        }
        player.vars.set(MM_MAIN, VarValue::Int(MM_COMPLETE));
        for (slot, id) in held.iter().enumerate() {
            let backpack = player.invs.get_mut(&inv).expect("backpack");
            backpack.set(slot as u16, *id, counts[slot]);
        }
        for (slot, id) in held.iter().enumerate() {
            client.if_button(2, BACKPACK, slot as u16, *id);
            engine.tick();
        }
        let player = engine.harness_player(client.pid).unwrap();
        assert!(
            player.invs[&worn].has_at(RIGHTHAND, held[0]),
            "{weapon} is wielded"
        );

        // A cow of the Lumbridge field that stays where it is, alive for every swing.
        let cow = engine.cache.npcs.get_by_debugname("cow_12362").unwrap().id;
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
            .find(|(_, id, c)| *id == cow && (3256..3265).contains(&c.x()))
            .map(|(nid, _, c)| (nid, c.x(), c.z()))
            .expect("a cow");
        let npc = &mut engine.get_npc_mut(nid).unwrap().npc;
        npc.default_mode = NpcMode::None;
        npc.interaction.target_op = Some(NpcMode::None as u8);
        npc.pathing.clear_waypoints();
        npc.stats.levels[NpcStat::Hitpoints as usize] = 30000;
        let (px, pz) = world::beside(0, x, z).expect("a tile beside the cow");
        engine.harness_telejump(client.pid, px, 0, pz);
        engine.tick();

        for (style, swing) in swings {
            let button = com(&format!("combat_side:button{style}"));
            client.if_button(1, button, 0xFFFF, TypeId::NULL);
            for _ in 0..8 {
                engine.tick();
            }
            set_recording(true);
            forget_calls();
            client.op_npc(2, nid);
            for _ in 0..10 {
                engine.tick();
            }
            let played = calls_for("anim");
            set_recording(false);
            client.packets();
            let want = seq(engine, swing).to_string();
            let punches = ["human_unarmedpunch", "human_unarmedkick"];
            assert!(
                played.contains(&want),
                "{weapon}, style {style}: {swing} ({want}) plays: {played:?}"
            );
            for punch in punches.map(|p| seq(engine, p).to_string()) {
                assert!(
                    !played.contains(&punch),
                    "{weapon}, style {style}, punches: {played:?}"
                );
            }
        }
        let blocks = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(COM_DEFENDANIM)
            .as_int();
        assert_eq!(blocks, seq(engine, block), "{weapon} blocks with {block}");
    });
}

#[test]
fn the_abyssal_whip_lashes() {
    const LASH: &str = "seq_11968";
    fights(
        "abyssal_whip",
        None,
        &[(1, LASH), (2, LASH), (3, LASH)],
        "seq_11974",
    );
}

#[test]
fn the_saradomin_godsword_slashes_and_smashes() {
    fights(
        "godwars_saradomin_completed_godsword",
        None,
        &[(1, "seq_11979"), (2, "seq_11979"), (3, "seq_11980")],
        "seq_12022",
    );
}

#[test]
fn the_dragon_scimitar_slashes_and_lunges() {
    fights(
        "dragon_scimitar",
        None,
        &[(2, "seq_15071"), (3, "seq_15072")],
        "seq_15074",
    );
}

#[test]
fn the_ivandis_flail_swings_itself() {
    fights(
        "myq4_flail_of_ivandis_inv_30",
        None,
        &[(1, "seq_9047"), (2, "seq_9047")],
        "seq_9048",
    );
}

#[test]
fn crossbows_fire_and_reload() {
    for crossbow in ["xbows_crossbow_runite", "crossbow"] {
        fights(
            crossbow,
            Some("bolt"),
            &[(1, "xbows_human_fire_and_reload")],
            "human_unarmedblock",
        );
    }
}

/// Since April 2011 "all scimitars share" the dragon one's (wiki "Scimitar", rev 552522).
#[test]
fn a_metal_scimitar_swings_as_the_dragon_one() {
    fights(
        "adamant_scimitar",
        None,
        &[(1, "seq_15071"), (2, "seq_15071"), (3, "seq_15072")],
        "seq_15074",
    );
}

#[test]
fn a_worn_barrows_axe_swings_as_the_whole_one() {
    fights(
        "barrows_dharok_weapon_25",
        None,
        &[(2, "seq_12003"), (3, "seq_12002")],
        "seq_12004",
    );
}

#[test]
fn a_painted_whip_lashes() {
    fights(
        "barbassault_abyssal_whip_blue",
        None,
        &[(2, "seq_11968")],
        "seq_11974",
    );
}

#[test]
fn a_dungeoneering_maul_pounds_with_its_own_swing() {
    fights("rand_maul_7", None, &[(1, "seq_13055")], "seq_13054");
}

#[test]
fn a_twice_poisoned_dart_is_thrown() {
    fights(
        "bronze_dart__p_5628",
        None,
        &[(1, "human_stake2")],
        "human_unarmedblock",
    );
}

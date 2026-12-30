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
const MAGIC: usize = 6;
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

#[test]
fn the_staff_of_light_jabs_slashes_fends_and_blocks_with_its_own() {
    fights(
        "staff_of_light",
        None,
        &[
            (1, "seq_15072"),
            (2, "seq_15071"),
            (3, "human_stafforb_pummel"),
        ],
        "seq_12806",
    );
}

/// The `key` seq of Wind Strike's row, so that a retimed spell needs no change here.
fn wind_strike(key: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/647/scripts/skill_combat/configs/magic/magic_combat_spells.dbrow");
    let rows = std::fs::read_to_string(path).unwrap();
    let (_, row) = rows.split_once("[magic_spell_wind_strike]").unwrap();
    let data = format!("data={key},");
    let value = row.lines().find_map(|l| l.trim().strip_prefix(&data));
    value.unwrap_or_else(|| panic!("no {key}")).to_string()
}

/// A staff of light stays in the hand: a manual cast and an autocast both play
/// the spell's animation with a staff (YvCXHL_Ncsw at 17 s).
#[test]
fn the_staff_of_light_casts_and_autocasts_as_a_staff() {
    runner::on_loaded_world(crate::MEMBERS, move |engine| {
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("lightcaster")
            .expect("login");
        engine.tick();
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let staff = obj(engine, "staff_of_light");
        let air = obj(engine, "airrune");
        let mind = obj(engine, "mindrune");
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in 0..player.stats.base_levels.len() {
            player.stats.base_levels[stat] = 99;
            player.stats.levels[stat] = 99;
        }
        let backpack = player.invs.get_mut(&inv).expect("backpack");
        backpack.set(0, staff, 1);
        backpack.set(1, air, 100);
        backpack.set(2, mind, 100);
        client.if_button(2, BACKPACK, 0, staff);
        engine.tick();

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
        engine.harness_telejump(client.pid, x - 2, 0, z);
        // A new player reads as under attack for its first eight ticks.
        for _ in 0..10 {
            engine.tick();
        }

        let want = seq(engine, &wind_strike("staffanim")).to_string();
        for autocast in [false, true] {
            if autocast {
                client.if_button(1, com("magic:sb0"), u16::MAX, TypeId::NULL);
                for _ in 0..8 {
                    engine.tick();
                }
            }
            let magic = engine.harness_player(client.pid).unwrap().stats.xp[MAGIC];
            set_recording(true);
            forget_calls();
            if autocast {
                client.op_npc(2, nid);
            } else {
                client.op_npc_t(nid, com("magic:sb0"), u16::MAX, TypeId::NULL);
            }
            for _ in 0..5 {
                engine.tick();
            }
            let played = calls_for("anim");
            set_recording(false);
            client.packets();
            assert!(
                played.contains(&want),
                "autocast {autocast}: the staff cast ({want}) plays: {played:?}"
            );
            let player = engine.harness_player(client.pid).unwrap();
            assert!(
                player.stats.xp[MAGIC] > magic,
                "autocast {autocast}: no experience"
            );
            assert!(
                player.invs[&worn].has_at(RIGHTHAND, staff),
                "the staff is held"
            );
        }
    });
}

#[test]
fn the_zamorakian_spear_lunges_and_swipes_the_right_way_round() {
    fights(
        "godwars_zamorak_spear",
        None,
        &[
            (1, "seq_12006"),
            (2, "seq_12005"),
            (3, "seq_12009"),
            (4, "seq_12006"),
        ],
        "seq_12008",
    );
}

#[test]
fn a_chinchompa_blocks_with_its_own() {
    fights(
        "chinchompa_captured",
        None,
        &[(1, "human_chinchompa_attack")],
        "seq_5163",
    );
}

#[test]
fn the_clan_vexillum_fights_with_its_own() {
    fights(
        "clan_flag",
        None,
        &[(1, "seq_8170"), (2, "seq_8170"), (3, "seq_8170")],
        "seq_8177",
    );
}

#[test]
fn a_sling_blocks_with_its_own() {
    fights("sling", None, &[(1, "seq_14867")], "seq_14866");
}

// Its ranged and magic styles are not built (it takes the unarmed buttons): all
// three buttons must still attack, now with its own seq.
#[test]
fn a_salamander_attacks_with_all_three_buttons() {
    fights(
        "orange_salamander",
        None,
        &[(1, "seq_5247"), (2, "seq_5247"), (3, "seq_5247")],
        "seq_1871",
    );
}

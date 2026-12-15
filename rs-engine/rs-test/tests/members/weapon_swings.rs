//! Members' weapons that come after 289 swing and block as weapons, not fists.
//!
//! The swing comes from the obj's category and anim params, which 289 has for its own weapons
//! only: a weapon without them punches and kicks. Each of these takes what every other weapon
//! with its cache combat buttons (param_686) and stance has.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_pack::ParamValue;
use rs_pack::types::NpcStat;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).unwrap().id
}

fn seq(engine: &Engine, name: &str) -> i32 {
    engine.cache.seqs.get_by_debugname(name).unwrap().id.index() as i32
}

/// The weapon, the swing of the style a fresh login fights with, and its block.
const WEAPONS: [(&str, &str, &str, &str); 7] = [
    (
        "dragon_axe",
        "slashattack_anim",
        "human_axe_hack",
        "human_axe_block",
    ),
    (
        "dragon_pickaxe",
        "stabattack_anim",
        "human_blunt_pound",
        "human_axe_block",
    ),
    (
        "mud_battlestaff",
        "crushattack_anim",
        "human_stafforb_pummel",
        "human_stafforb_block",
    ),
    (
        "mystic_mud_staff",
        "crushattack_anim",
        "human_stafforb_pummel",
        "human_stafforb_block",
    ),
    (
        "godwars_steam_battlestaff",
        "crushattack_anim",
        "human_stafforb_pummel",
        "human_stafforb_block",
    ),
    (
        "godwars_mystic_steam_battlestaff",
        "crushattack_anim",
        "human_stafforb_pummel",
        "human_stafforb_block",
    ),
    (
        "fairy_enchanted_secateurs",
        "stabattack_anim",
        "human_sword_stab",
        "human_sword_def",
    ),
];

#[test]
fn members_weapons_are_not_fists() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        for (n, (name, param, swing, block)) in WEAPONS.into_iter().enumerate() {
            let o = obj(engine, name);
            for (p, s) in [(param, swing), ("defend_anim", block)] {
                let p = engine.cache.params.get_by_debugname(p).unwrap().id;
                let got = engine.cache.objs.get_by_debugname(name).unwrap();
                let got = got.params.as_deref().and_then(|ps| ps.get(&p));
                assert!(
                    matches!(got, Some(ParamValue::Int(v)) if *v == seq(engine, s)),
                    "{name}: {got:?}, not {s}"
                );
            }

            engine.harness_reset();
            let mut client = engine
                .harness_login_returning(&format!("swing{n}"))
                .expect("login");
            for _ in 0..10 {
                engine.cycle();
            }
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let player = engine.harness_player_mut(client.pid).unwrap();
            for stat in 0..player.stats.base_levels.len() {
                player.stats.base_levels[stat] = 60;
                player.stats.levels[stat] = 60;
            }
            player.invs.get_mut(&inv).unwrap().set(0, o, 1);
            client.if_button(2, BACKPACK, 0, o);
            for _ in 0..2 {
                engine.cycle();
            }

            // A cow of the Lumbridge field, alive for the whole fight.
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
            engine.harness_telejump(client.pid, x - 2, 0, z);
            for _ in 0..3 {
                engine.cycle();
            }
            engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 3000;
            set_recording(true);
            forget_calls();
            client.op_npc(2, nid);
            for _ in 0..20 {
                engine.cycle();
            }
            let played = calls_for("anim");
            set_recording(false);
            let plays = |s: &str| played.contains(&seq(engine, s).to_string());
            assert!(plays(swing), "{name} swings: {played:?}");
            assert!(
                !plays("human_unarmedpunch") && !plays("human_unarmedkick"),
                "{name} never punches: {played:?}"
            );
            client.packets();
        }
    });
}

//! What a player blocks with: a shield with a block of its own decides,
//! otherwise the weapon (`combat_defend_anim`). The footage and the stand-ins
//! are on the objs in `_unpack/all.obj`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_pack::ParamValue;
use rs_pack::types::{NpcMode, NpcStat};
use rs_test::names::{BACKPACK, com};
use rs_test::{runner, world};
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

/// The block's seq id, and the items that give it.
const BLOCKS: &[(i32, &[u16])] = &[
    (
        1156,
        &[
            6524, 6631, 6633, 7332, 7334, 7336, 7338, 7340, 7342, 7344, 7346, 7348, 7350, 7352,
            7354, 7356, 7358, 7360, 8714, 8716, 8718, 8720, 8722, 8724, 8726, 8728, 8730, 8732,
            8734, 8736, 8738, 8740, 8742, 8744, 8746, 8748, 8750, 8752, 8754, 8756, 8758, 8760,
            8762, 8764, 8766, 8768, 8770, 8772, 8774, 8776, 10352, 10665, 10666, 10667, 10668,
            10669, 10670, 10671, 10672, 10673, 10674, 10675, 10676, 10677, 10678, 10679, 11283,
            11284, 12908, 12913, 12915, 12920, 12922, 12927, 12929, 12934, 13742, 13964, 13966,
            14577, 14578, 14579, 19340, 19345, 19410, 19425, 19440, 19749,
        ],
    ),
    (
        2403,
        &[
            6215, 6217, 6219, 6221, 6223, 6225, 6227, 6229, 6231, 6233, 6235, 6237, 6239, 6241,
            6243, 6245, 6247, 6249, 6251, 6253, 6255, 6257, 6259, 6261, 6263, 6265, 6267, 6269,
            6271, 6273, 6275, 6277, 6279,
        ],
    ),
    (4177, &[8844, 8845, 8846, 8847, 8848, 8849, 8850, 20072]),
    (
        7050,
        &[1307, 1309, 1311, 1313, 1315, 1317, 1319, 6609, 10858],
    ),
];

const COM_DEFENDANIM: u16 = 55;

#[test]
fn every_changed_item_has_its_block() {
    runner::on_loaded_engine(|engine| {
        let defend = engine.cache.params.get_by_debugname("defend_anim");
        let defend = defend.expect("defend_anim").id;
        let mut wrong = Vec::new();
        for (block, objs) in BLOCKS {
            for &id in *objs {
                let obj = engine.cache.objs.get_by_id(TypeId::new(id)).expect("obj");
                let got = obj.params.as_ref().and_then(|p| p.get(&defend));
                if !matches!(got, Some(ParamValue::Int(v)) if v == block) {
                    wrong.push((id, *block));
                }
            }
        }
        let items: usize = BLOCKS.iter().map(|(_, objs)| objs.len()).sum();
        assert!(
            wrong.is_empty(),
            "{} of {items} items without their block (item, block): {wrong:?}",
            wrong.len()
        );
    });
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    let obj = engine.cache.objs.get_by_debugname(name);
    obj.unwrap_or_else(|| panic!("no obj {name}")).id
}

/// Wields `held`, picks the style button, fights a cow that hits back until the
/// player has played every one of `want` (seq ids), and wants `block` as the
/// animation the player blocks with.
fn hit_back(held: &'static [&'static str], style: i32, want: &'static [i32], block: i32) {
    runner::on_loaded_world(crate::MEMBERS, move |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("blocker").expect("login");
        engine.tick();
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let held: Vec<TypeId> = held.iter().map(|name| obj(engine, name)).collect();
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in 0..player.stats.base_levels.len() {
            player.stats.base_levels[stat] = 99;
            player.stats.levels[stat] = 99;
        }
        for (slot, id) in held.iter().enumerate() {
            let backpack = player.invs.get_mut(&inv).expect("backpack");
            backpack.set(slot as u16, *id, 1);
        }
        for (slot, id) in held.iter().enumerate() {
            client.if_button(2, BACKPACK, slot as u16, *id);
            engine.tick();
        }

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
        npc.pathing.clear_waypoints();
        npc.stats.levels[NpcStat::Hitpoints as usize] = 30000;
        let (px, pz) = world::beside(0, x, z).expect("a tile beside the cow");
        engine.harness_telejump(client.pid, px, 0, pz);
        engine.tick();

        let button = com(&format!("combat_side:button{style}"));
        client.if_button(1, button, 0xFFFF, TypeId::NULL);
        for _ in 0..8 {
            engine.tick();
        }
        set_recording(true);
        forget_calls();
        client.op_npc(2, nid);
        let mut played = Vec::new();
        for _ in 0..300 {
            engine.tick();
            client.packets();
            played = calls_for("anim");
            if want.iter().all(|seq| played.contains(&seq.to_string())) {
                break;
            }
        }
        set_recording(false);
        for seq in want {
            assert!(played.contains(&seq.to_string()), "{seq} plays: {played:?}");
        }
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.vars.get(COM_DEFENDANIM).as_int(), block, "the block");
    });
}

#[test]
fn a_hit_on_a_shield_plays_the_shields_block() {
    hit_back(&["rune_scimitar", "tzhaar_spikeshield"], 1, &[1156], 1156);
}

#[test]
fn a_hit_on_a_2h_sword_plays_its_block_and_block_has_its_swing() {
    // 410 is the Block style's swing, 7050 the block.
    hit_back(&["rune_2h_sword"], 4, &[410, 7050], 7050);
}

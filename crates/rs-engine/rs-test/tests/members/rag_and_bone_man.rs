//! Rag and Bone Man (quest 68, 2011), talked through as the client does: the Odd Old Man, at the
//! quarry north of the Paterdomus path, gives it, takes the eight polished bones, and ends it
//! with 2 quest points and 500 Cooking and Prayer experience (2011 wiki "Rag and Bone Man",
//! oldid 548965). Lines are the wiki transcript's (rev 12167455, 2014).

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const COOKING: usize = 7;
const PRAYER: usize = 5;
const BONES: [&str; 8] = [
    "rag_polished_goblin_bone",
    "rag_polished_bear_bone",
    "rag_polished_medium_frog_bone",
    "rag_polished_ram_bone",
    "rag_polished_unicorn_bone",
    "rag_polished_monkey_bone",
    "rag_polished_giant_rat_bone",
    "rag_polished_giant_bat_bone",
];

/// A player beside the Odd Old Man, with the quest at `stage` and `objs` carried.
fn visitor(engine: &mut Engine, stage: i32, objs: &[&str]) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning("rag_hunter").expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    let oom = engine
        .cache
        .npcs
        .get_by_debugname("rag2_odd_old_man_multi")
        .unwrap()
        .id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == oom)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("the Odd Old Man is spawned");
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    0,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a walkable tile beside the Odd Old Man");
    engine.harness_telejump(client.pid, sx, 0, sz);
    let varp = engine.cache.varps.get_by_debugname("rag_quest").unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let ids: Vec<_> = objs
        .iter()
        .map(|o| engine.cache.objs.get_by_debugname(o).unwrap().id)
        .collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.vars.set(varp.g2(), VarValue::Int(stage));
    let backpack = player.invs.get_mut(&inv).unwrap();
    for (slot, id) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, 1);
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    (client, nid)
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("rag_quest").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

#[test]
fn the_odd_old_man_gives_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 0, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 120);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            talk.said("I'm an archeologist and I work with the museum."),
            "said {:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 1, "Rag and Bone Man started");
    });
}

#[test]
fn the_odd_old_man_takes_the_eight_bones_for_the_rewards() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 1, &BONES);
        let before_cooking = engine.harness_player(client.pid).unwrap().stats.xp[COOKING];
        let before_prayer = engine.harness_player(client.pid).unwrap().stats.xp[PRAYER];
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 120);
        assert!(
            talk.said("The museum will be thrilled to know I've completed the collection."),
            "said {:?}",
            talk.texts
        );
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(stage(engine, &client), 4, "Rag and Bone Man complete");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let player = engine.harness_player(client.pid).unwrap();
        let backpack = player.invs.get(&inv).unwrap();
        for bone in BONES {
            let id = engine.cache.objs.get_by_debugname(bone).unwrap().id;
            assert_eq!(backpack.total(id) as i64, 0, "{bone} handed in");
        }
        assert_eq!(
            player.stats.xp[COOKING] - before_cooking,
            5000,
            "500 Cooking xp, in tenths"
        );
        assert_eq!(
            player.stats.xp[PRAYER] - before_prayer,
            5000,
            "500 Prayer xp, in tenths"
        );
    });
}

#[test]
fn a_started_quest_with_no_bones_gets_the_list() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(engine, 1, &[]);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 120);
        assert!(
            talk.said("You still need to bring me a goblin bone."),
            "said {:?}",
            talk.texts
        );
        assert!(
            talk.said("You still need to bring me a giant bat bone."),
            "said {:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 1, "still started");
    });
}

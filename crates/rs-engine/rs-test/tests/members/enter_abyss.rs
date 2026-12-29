//! Enter the Abyss, the miniquest of 2011's two Mages of Zamorak: met in the
//! Wilderness, the scrying orb in Varrock's Chaos Temple, three essence mine
//! teleports, the reward.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_util::Nid;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

const RUNECRAFT: usize = 20;

/// Moves the player one step from the spawned npc `name`.
fn beside(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let id = engine.cache.npcs.get_by_debugname(name).expect(name).id;
    let (nid, x, y, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .map(|(nid, c)| (nid, c.x(), c.y(), c.z()))
        .next()
        .unwrap_or_else(|| panic!("{name} is spawned"));
    world::calm(engine, x, z, 16);
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(y, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, y, 0x100 | 0x200000))
        .expect("a walkable tile beside the npc");
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    nid
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let nid = beside(engine, client, name);
    talk_to(client, nid);
    converse(engine, client, choices, 1500)
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = engine.cache.varps.get_by_debugname(name).expect(name).id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).expect(name).id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

fn count(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let id = engine.cache.objs.get_by_debugname(obj).expect(obj).id;
    let inv = engine.cache.invs.get_by_debugname("inv").expect("inv").id;
    engine.harness_player(client.pid).unwrap().invs[&inv]
        .slots
        .iter()
        .flatten()
        .filter(|item| item.obj == id)
        .map(|item| item.num)
        .sum()
}

/// Takes an essence teleport (op `op` of `name`) and waits to arrive.
fn teleport(engine: &mut Engine, client: &mut HarnessClient, name: &str, op: u8) {
    let nid = beside(engine, client, name);
    client.op_npc(op, nid);
    for _ in 0..30 {
        engine.tick();
    }
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    assert_eq!((c.x() / 64, c.z() / 64), (45, 75), "{name} teleports");
    client.packets();
}

fn player(engine: &mut Engine, name: &str, mysteries: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..3 {
        engine.tick();
    }
    set_varp(engine, &client, "runemysteries", mysteries);
    client.packets();
    client
}

#[test]
fn a_player_walks_the_miniquest_to_its_reward() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "abyss_seeker", 6);

        let t = talk(engine, &mut client, "npc_2257", &[]);
        assert_eq!(varp(engine, &client, "varplayer_492"), 1, "{t:?}");

        let t = talk(engine, &mut client, "npc_2260", &["Where do you get", "Yes"]);
        assert_eq!(varp(engine, &client, "varplayer_492"), 2, "{t:?}");
        assert_eq!(count(engine, &client, "scrying_orb_empty"), 1, "{t:?}");

        // The same teleporter twice is one reading.
        teleport(engine, &mut client, "varrock_rune_seller", 5);
        teleport(engine, &mut client, "varrock_rune_seller", 5);
        teleport(engine, &mut client, "sedridor", 3);
        assert_eq!(count(engine, &client, "scrying_orb_empty"), 1);
        assert_eq!(count(engine, &client, "scrying_orb_full"), 0);
        teleport(engine, &mut client, "ardounge_wizard", 3);
        assert_eq!(count(engine, &client, "scrying_orb_empty"), 0);
        assert_eq!(count(engine, &client, "scrying_orb_full"), 1);

        let t = talk(engine, &mut client, "npc_2260", &[]);
        assert_eq!(varp(engine, &client, "varplayer_492"), 3, "{t:?}");
        assert_eq!(count(engine, &client, "scrying_orb_full"), 0, "{t:?}");

        let xp = engine.harness_player(client.pid).unwrap().stats.xp[RUNECRAFT];
        let t = talk(engine, &mut client, "npc_2260", &[]);
        assert_eq!(varp(engine, &client, "varplayer_492"), 4, "{t:?}");
        let after = engine.harness_player(client.pid).unwrap().stats.xp[RUNECRAFT];
        assert_eq!(after - xp, 10000, "1,000 xp; {t:?}");
        assert_eq!(count(engine, &client, "rcu_instruction_book"), 1);
        assert_eq!(count(engine, &client, "rcu_pouch_small"), 1);
    });
}

#[test]
fn the_mage_replaces_a_lost_orb_and_needs_rune_mysteries() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "abyss_novice", 0);
        // No chat box opens, so `converse` runs its whole limit, and the engine
        // logs out a client that sends nothing for 100 ticks.
        let nid = beside(engine, &mut client, "npc_2257");
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 60);
        assert_eq!(varp(engine, &client, "varplayer_492"), 0, "{t:?}");

        // Holding the errand with no orb anywhere: a new one.
        set_varp(engine, &client, "runemysteries", 6);
        set_varp(engine, &client, "varplayer_492", 2);
        let t = talk(engine, &mut client, "npc_2260", &["Nope"]);
        assert_eq!(count(engine, &client, "scrying_orb_empty"), 1, "{t:?}");
    });
}

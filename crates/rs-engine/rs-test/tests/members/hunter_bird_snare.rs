//! 2011's bird snares (2011 Knowledge Base, Hunter: bird snaring): a snare bought from
//! Aleck in Yanille, laid by a crimson swift, checked for its loot and 34 experience; one
//! trap at level 1; a trap that falls after its time.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::{runner, world};
use rs_util::Nid;
use rs_ver::TypeId;
use std::fs;

const HUNTER: usize = 21;
const SNARE: &str = "hunting_ojibway_bird_snare";
const STOCK: i32 = 620 << 16 | 25;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn loc_id(name: &str) -> TypeId {
    let pack = format!(
        "{}/../../../{}/pack/loc.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    let id: u16 = fs::read_to_string(pack)
        .expect("loc.pack")
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == name))
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("no loc {name}"));
    TypeId::from(id)
}

fn loc_at(engine: &Engine, name: &str, at: (u16, u16)) -> bool {
    engine
        .zones
        .zone(at.0, 0, at.1)
        .and_then(|zone| zone.get_loc(at.0, at.1, loc_id(name)))
        .is_some()
}

fn npc(engine: &Engine, name: &str) -> Nid {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.npc_type == id)
        .unwrap_or_else(|| panic!("{name} spawned"))
        .npc
        .nid
}

fn count(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let id = obj(engine, name);
    let player = engine.harness_player(client.pid).unwrap();
    let backpack = player.invs.get(&inv).unwrap();
    (0..28)
        .filter_map(|s| backpack.get(s))
        .filter(|o| o.obj == id)
        .map(|o| o.num)
        .sum()
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    for _ in 0..n {
        // A silent client is logged out after 100 ticks.
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        client.packets();
    }
}

/// A player of Hunter `level` beside npc `name`, which stands still, with `items`.
fn hunter(
    engine: &mut Engine,
    login: &str,
    name: &str,
    level: u16,
    items: &[(&str, u32)],
) -> (HarnessClient, Nid, (u16, u16)) {
    let nid = npc(engine, name);
    world::hold(engine, nid);
    let at = world::around(engine, nid)[0];
    let y = engine.get_npc(nid).unwrap().npc.pathing.coord.y();
    assert_eq!(y, 0);
    engine.harness_reset();
    let mut client = engine.harness_login_returning(login).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let items: Vec<_> = items.iter().map(|(n, c)| (obj(engine, n), *c)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[HUNTER] = level;
    player.stats.base_levels[HUNTER] = level;
    let backpack = player.invs.get_mut(&inv).unwrap();
    for (slot, (item, count)) in items.into_iter().enumerate() {
        backpack.set(slot as u16, item, count);
    }
    ticks(engine, &mut client, 2);
    (client, nid, at)
}

fn lay(engine: &mut Engine, client: &mut HarnessClient) {
    let snare = obj(engine, SNARE);
    client.if_button(1, BACKPACK, 0, snare);
    ticks(engine, client, 2);
}

#[test]
fn a_snare_from_aleck_catches_a_crimson_swift() {
    runner::on_loaded_engine(|engine| {
        let (mut client, aleck, _) = hunter(
            engine,
            "snarebuy",
            "hunting_shop_owner_yanille",
            40,
            &[("coins", 100)],
        );
        client.op_npc(5, aleck);
        ticks(engine, &mut client, 5);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(620),
            "Aleck's shop opens"
        );
        // Slot 4, six components a slot: buy one.
        client.if_button(2, STOCK, 4 * 6, TypeId::NULL);
        ticks(engine, &mut client, 1);
        assert_eq!(count(engine, &client, SNARE), 1);
        assert_eq!(count(engine, &client, "coins"), 94);
        engine.harness_close_modal(client.pid);
        ticks(engine, &mut client, 2);

        let bird = npc(engine, "hunting_bird_jungle");
        world::hold(engine, bird);
        let at = world::around(engine, bird)[0];
        engine.harness_telejump(client.pid, at.0, 0, at.1);
        ticks(engine, &mut client, 2);
        // The snare was bought into slot 1.
        let snare = obj(engine, SNARE);
        client.if_button(1, BACKPACK, 1, snare);
        ticks(engine, &mut client, 2);
        assert_eq!(count(engine, &client, SNARE), 0);
        assert!(loc_at(engine, "hunting_ojibway_trap", at), "the snare stands");
        ticks(engine, &mut client, 10);
        assert!(
            loc_at(engine, "hunting_ojibway_trap_full_jungle", at),
            "a swift caught"
        );
        let before = engine.harness_player(client.pid).unwrap().stats.xp[HUNTER];
        client.op_loc(1, at.0, at.1, loc_id("hunting_ojibway_trap_full_jungle"));
        ticks(engine, &mut client, 4);
        for item in [SNARE, "bones", "spit_raw_bird_meat"] {
            assert_eq!(count(engine, &client, item), 1, "{item}");
        }
        assert_eq!(count(engine, &client, "hunting_jungle_feather"), 5);
        let after = engine.harness_player(client.pid).unwrap().stats.xp[HUNTER];
        assert_eq!(after - before, 340);
        assert!(!loc_at(engine, "hunting_ojibway_trap_full_jungle", at));
    });
}

#[test]
fn one_snare_at_level_1_and_it_falls() {
    runner::on_loaded_engine(|engine| {
        // Nardah's shop has no birds by it: the snare only waits.
        let (mut client, _, at) = hunter(
            engine,
            "snarelimit",
            "hunting_shop_owner_nardah",
            1,
            &[(SNARE, 1), (SNARE, 1)],
        );
        lay(engine, &mut client);
        assert!(loc_at(engine, "hunting_ojibway_trap", at), "the first stands");
        let next = world::beside(0, at.0, at.1).expect("an open tile");
        engine.harness_telejump(client.pid, next.0, 0, next.1);
        ticks(engine, &mut client, 2);
        let snare = obj(engine, SNARE);
        client.if_button(1, BACKPACK, 1, snare);
        ticks(engine, &mut client, 2);
        assert_eq!(count(engine, &client, SNARE), 1, "the second is refused");
        assert!(!loc_at(engine, "hunting_ojibway_trap", next));
        ticks(engine, &mut client, 110);
        assert!(!loc_at(engine, "hunting_ojibway_trap", at), "the first fell");
        client.if_button(1, BACKPACK, 1, snare);
        ticks(engine, &mut client, 2);
        assert!(
            loc_at(engine, "hunting_ojibway_trap", next),
            "room for one again"
        );
        // Dismantle gives the snare back.
        client.op_loc(1, next.0, next.1, loc_id("hunting_ojibway_trap"));
        ticks(engine, &mut client, 4);
        assert_eq!(count(engine, &client, SNARE), 1);
        assert!(!loc_at(engine, "hunting_ojibway_trap", next));
    });
}

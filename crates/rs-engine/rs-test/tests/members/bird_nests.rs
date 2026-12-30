//! Bird nests from woodcutting (2011 wiki, "Bird's nest" rev 521650).
//!
//! - Chopping a tree now and then drops a nest: "a bird's nest falls out of the tree". The player
//!   takes it and clicks Search, which leaves the empty nest and one thing out of it.
//! - Every kind of nest gives its own contents.
//! - A full backpack keeps the nest as it was.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_packet::ClientPacket;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_ver::TypeId;
use std::sync::Mutex;

const WOODCUTTING: usize = 8;
const BACKPACK: i32 = 149 << 16;
/// Draynor's willow.
const WILLOW: (u16, u16) = (3114, 3488);
const FALLS: &str = "a bird's nest falls out of the tree";
const FULL: &str = "Your inventory is too full to take anything out of the bird's nest.";

const SEEDS: [&str; 14] = [
    "acorn",
    "apple_tree_seed",
    "banana_tree_seed",
    "willow_seed",
    "orange_tree_seed",
    "curry_tree_seed",
    "maple_seed",
    "calquat_tree_seed",
    "palm_tree_seed",
    "papaya_tree_seed",
    "pineapple_tree_seed",
    "spirit_tree_seed",
    "yew_seed",
    "magic_tree_seed",
];
const RINGS: [&str; 5] = [
    "sapphire_ring",
    "gold_ring",
    "emerald_ring",
    "ruby_ring",
    "diamond_ring",
];
const NESTS: [(&str, &[&str]); 6] = [
    ("bird_nest_seeds", &SEEDS),
    ("bird_nest_ring", &RINGS),
    ("bird_nest_egg_red", &["bird_egg_red"]),
    ("bird_nest_egg_green", &["bird_egg_green"]),
    ("bird_nest_egg_blue", &["bird_egg_blue"]),
    ("bird_nest_egg_raven", &["lore_raven_egg"]),
];

/// The cases share one loaded engine and each starts with a reset.
static TURN: Mutex<()> = Mutex::new(());

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

/// The willow's id by its name in `pack/loc.pack`.
fn willow_id() -> TypeId {
    let pack = format!(
        "{}/../../../{}/loc.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::PACK_DIR
    );
    std::fs::read_to_string(pack)
        .expect("loc.pack")
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == "willowtree"))
        .and_then(|(id, _)| id.parse().ok().map(TypeId::from_int))
        .expect("loc.pack has no willowtree")
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(o) as i32
}

fn in_slot(engine: &Engine, client: &HarnessClient, slot: u16, name: &str) -> bool {
    let o = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().has_at(slot as _, o)
}

/// Clicks Search (the nest's first option) on the backpack slot; returns what the game said.
fn search(engine: &mut Engine, client: &mut HarnessClient, slot: u16, nest: &str) -> Vec<String> {
    client.packets();
    let o = obj(engine, nest);
    let mut p = ClientPacket::new();
    p.p4(BACKPACK).p2_alt3(o.int()).p2_alt1(slot as i32);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut said = Vec::new();
    for _ in 0..4 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

#[test]
fn every_nest_gives_its_contents_when_searched() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("nester").expect("login");
        engine.tick();
        let _ = engine.script_errors.take();
        for (slot, (nest, contents)) in NESTS.iter().enumerate() {
            let slot = slot as u16 * 2;
            give(engine, &client, slot, nest);
            let before: i32 = contents.iter().map(|c| held(engine, &client, c)).sum();
            let said = search(engine, &mut client, slot, nest);
            let after: i32 = contents.iter().map(|c| held(engine, &client, c)).sum();
            assert_eq!(after - before, 1, "{nest}: {said:?}");
            assert!(
                in_slot(engine, &client, slot, "bird_nest_empty"),
                "{nest} leaves the empty nest; {said:?}"
            );
            match *nest {
                "bird_nest_seeds" | "bird_nest_ring" => assert!(
                    said.iter()
                        .any(|m| m.starts_with("You take a")
                            && m.ends_with(" out of the bird's nest.")),
                    "{nest}: {said:?}"
                ),
                _ => {}
            }
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn a_full_backpack_keeps_the_nest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("nestfull").expect("login");
        engine.tick();
        for slot in 0..28 {
            give(engine, &client, slot, "bronze_axe");
        }
        give(engine, &client, 3, "bird_nest_ring");
        let _ = engine.script_errors.take();
        let said = search(engine, &mut client, 3, "bird_nest_ring");
        assert!(said.iter().any(|m| m == FULL), "{said:?}");
        assert!(in_slot(engine, &client, 3, "bird_nest_ring"), "{said:?}");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Chops Draynor's willow wearing the strung rabbit foot until a nest falls, takes it from the
/// ground and searches it.
#[test]
fn chopping_drops_a_nest_to_take_and_search() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let willow = willow_id();
        let logs = obj(engine, "willow_logs");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let axe = obj(engine, "dragon_axe");
        let foot = obj(engine, "hunting_strung_rabbit_foot");

        engine.harness_reset();
        let mut client = engine.harness_login_returning("nestchop").expect("login");
        engine.tick();
        let (x, z) = WILLOW;
        let ty = engine.cache.locs.get_by_id(willow).expect("loc type");
        let (w, l) = (ty.width.max(1) as i32, ty.length.max(1) as i32);
        let (sx, sz) = (0..w)
            .map(|dx| (dx, l))
            .chain((0..l).map(|dz| (w, dz)))
            .chain((0..w).map(|dx| (dx, -1)))
            .chain((0..l).map(|dz| (-1, dz)))
            .map(|(dx, dz)| {
                (
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                )
            })
            .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
            .expect("a walkable tile beside the tree");
        engine.harness_telejump(client.pid, sx, 0, sz);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&inv).unwrap().set(0, axe, 1);
        // The strung rabbit foot's worn slot is the amulet's (2).
        player.invs.get_mut(&worn).unwrap().set(2, foot, 1);
        player.stats.levels[WOODCUTTING] = 99;
        player.stats.base_levels[WOODCUTTING] = 99;
        player.stats.xp[WOODCUTTING] = 130_344_310;
        let me = player.uid.username37();
        engine.tick();
        client.packets();
        let _ = engine.script_errors.take();

        let mut fell = false;
        // About 1 chop in 150 drops a nest; this is thousands of chops.
        for tick in 0..60_000 {
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            if tick % 40 == 0 {
                client.op_loc(1, x, z, willow);
            }
            engine.tick();
            let said = HarnessClient::game_messages(&client.packets());
            let player = engine.harness_player_mut(client.pid).expect("still on");
            player.invs.get_mut(&inv).unwrap().delete(logs, 28);
            if said.iter().any(|(_, m)| m == FALLS) {
                fell = true;
                break;
            }
        }
        assert!(fell, "no nest fell");

        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        let (nx, nz) = (at.x(), at.z());
        let (nest, contents) = NESTS
            .iter()
            .find(|(nest, _)| {
                let id = obj(engine, nest);
                engine
                    .zones
                    .zone(nx, 0, nz)
                    .is_some_and(|zone| zone.get_obj(nx, nz, id, Some(me)).is_some())
            })
            .expect("a nest lies where the woodcutter stands");
        let id = obj(engine, nest);
        client.op_obj(3, nx, nz, id);
        for _ in 0..4 {
            engine.tick();
            client.packets();
        }
        assert_eq!(held(engine, &client, nest), 1, "{nest} was taken");
        let player = engine.harness_player(client.pid).unwrap();
        let bag = player.invs.get(&inv).unwrap();
        let slot = (0..28)
            .find(|&slot| bag.has_at(slot, id))
            .expect("in the backpack") as u16;
        let said = search(engine, &mut client, slot, nest);
        assert!(
            in_slot(engine, &client, slot, "bird_nest_empty"),
            "{said:?}"
        );
        assert_eq!(
            contents
                .iter()
                .map(|c| held(engine, &client, c))
                .sum::<i32>(),
            1,
            "{said:?}"
        );
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

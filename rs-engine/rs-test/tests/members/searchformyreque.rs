//! In Search of the Myreque at 647 (spec rs-majula-spec 647/quests/searchformyreque.toml): the
//! start at Vanstrom Klause in Canifis (needs Nature Spirit), stage %routequest 5, and the
//! reward of 600 xp in five skills plus 2 quest points. %routequest is the cache's varp 387.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use rs_vm::subject::ScriptSubject;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const STRENGTH: usize = 2;
const HITPOINTS: usize = 3;
const CRAFTING: usize = 12;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

fn get(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = varp(engine, name);
    engine.harness_player(client.pid).unwrap().vars.get(id).as_int()
}

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat] as i32
}

fn beside(x: u16, z: u16, level: u8) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x},{z} level {level}"))
}

#[test]
fn in_search_of_the_myreque_starts_and_pays_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("myreque_647").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        let (routequest, druidspirit, qp) = (
            varp(engine, "routequest"),
            varp(engine, "druidspirit"),
            varp(engine, "qp"),
        );
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(druidspirit, VarValue::Int(110));

        // Vanstrom Klause, seated in Canifis (multi npc 2020 shows him until the ambush).
        let vanstrom = engine
            .cache
            .npcs
            .get_by_debugname("multi_vanstrom_stranger_entity")
            .expect("the multi npc")
            .id;
        let (nid, x, y, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == vanstrom)
            .map(|n| {
                let c = n.npc.pathing.coord;
                (n.npc.uid.nid(), c.x(), c.y(), c.z())
            })
            .expect("Vanstrom is spawned");
        let (sx, sz) = beside(x, z, y);
        engine.harness_telejump(client.pid, sx, y, sz);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        talk_to(&mut client, nid);
        let start = converse(
            engine,
            &mut client,
            &["Perhaps I could help you out here.", "Yes, I'll do it!"],
            400,
        );
        assert_eq!(start.unanswered, None, "{:?}", start.texts);
        assert!(
            start.said("That's great news, my friend, really great news! Perhaps the many peoples of Morytania now have an additional hero that they can come to rely upon!"),
            "{:?}",
            start.texts
        );
        assert_eq!(get(engine, &client, "routequest"), 5, "started");
        let _ = routequest;

        // The reward.
        let before_qp = engine.harness_player(client.pid).unwrap().vars.get(qp).as_int();
        let before: Vec<i32> = [ATTACK, DEFENCE, STRENGTH, HITPOINTS, CRAFTING]
            .iter()
            .map(|&s| xp(engine, &client, s))
            .collect();
        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[queue,routequest_complete]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("routequest_complete");
        for _ in 0..8 {
            engine.cycle();
        }
        assert_eq!(get(engine, &client, "routequest"), 105, "complete");
        for (i, &s) in [ATTACK, DEFENCE, STRENGTH, HITPOINTS, CRAFTING].iter().enumerate() {
            assert_eq!(xp(engine, &client, s) - before[i], 6000, "600 xp in stat {s}");
        }
        assert_eq!(
            engine.harness_player(client.pid).unwrap().vars.get(qp).as_int() - before_qp,
            2,
            "2 quest points"
        );
        let _ = TypeId::new(0);
        assert!(
            engine.script_errors.take().is_empty(),
            "no script errors"
        );
    });
}

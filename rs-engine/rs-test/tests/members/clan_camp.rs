//! The Clan Camp's Scribe and Captain of the Guard at 647 (`areas/area_clan_camp`):
//! the Scribe's dialogue and clan charter, and the Captain's clan cloak.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::{converse, explore, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

/// Every engine in this binary shares rs-pathfinder's process-static
/// collision map: the cases take turns.
static TURN: Mutex<()> = Mutex::new(());

/// A spawn of npc `name`: its nid, and a tile beside it that one step from
/// the npc reaches (npcs wander).
fn beside(engine: &Engine, name: &str) -> (Nid, u16, u8, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id;
    let (nid, nx, y, nz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(y, nx, nz, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    nx.wrapping_add_signed(dx as i16),
                    nz.wrapping_add_signed(dz as i16),
                    y,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                nx.wrapping_add_signed(dx as i16),
                nz.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or_else(|| panic!("a tile beside {name} at {nx},{nz}"));
    (nid, sx, y, sz)
}

/// A player beside `npc`, with the backpack's obj `name` counted by `total`.
fn visit(engine: &mut Engine, who: &str, npc: &str) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client: HarnessClient = engine.harness_login_returning(who).expect("login");
    for _ in 0..10 {
        engine.cycle();
    }
    let (nid, x, y, z) = beside(engine, npc);
    engine.harness_telejump(client.pid, x, y, z);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let obj = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&backpack)
        .unwrap()
        .total(TypeId::new(obj.g2()))
}

/// The Scribe says something down every branch of Talk-to and fails no script.
#[test]
fn the_scribe_answers_every_branch() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        let branches = explore(
            engine,
            |engine| {
                let (mut client, nid) = visit(engine, "scribe_visitor", "clan_camp_scribe");
                talk_to(&mut client, nid);
                client
            },
            24,
        );
        let errors: Vec<String> = engine
            .script_errors
            .take()
            .into_iter()
            .map(|e| format!("{e:?}"))
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
        assert!(!branches.is_empty());
        for branch in &branches {
            assert!(
                !branch.conversation.texts.is_empty(),
                "path {:?}: nothing said",
                branch.path
            );
        }
    });
}

/// "How do I start a clan?" then Yes: the Scribe gives a clan charter, and
/// someone who holds one is greeted as a returning visitor.
#[test]
fn the_scribe_gives_a_clan_charter() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visit(engine, "scribe_founder", "clan_camp_scribe");
        assert_eq!(held(engine, &client, "clan_charter"), 0);
        talk_to(&mut client, nid);
        let said = converse(
            engine,
            &mut client,
            &["How do I start a clan?", "Yes."],
            200,
        );
        assert!(said.said("Good day"), "{:?}", said.texts);
        assert!(said.said("a leader and four other founders"));
        assert!(said.said("allows you to create your new clan"));
        assert_eq!(held(engine, &client, "clan_charter"), 1);

        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &["I've got to go now."], 200);
        assert!(
            said.said("How wonderful to see you again"),
            "{:?}",
            said.texts
        );
        assert_eq!(held(engine, &client, "clan_charter"), 1, "no second one");
    });
}

/// Saying No gives no charter.
#[test]
fn the_scribe_gives_none_to_those_who_decline() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visit(engine, "scribe_decliner", "clan_camp_scribe");
        talk_to(&mut client, nid);
        converse(engine, &mut client, &["How do I start a clan?", "No."], 200);
        assert_eq!(held(engine, &client, "clan_charter"), 0);
    });
}

/// Get-cloak: "Sure, here you go!" and a clan cloak.
#[test]
fn the_captain_of_the_guard_gives_a_clan_cloak() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visit(engine, "cloak_seeker", "clan_camp_captain");
        assert_eq!(held(engine, &client, "clan_cloak"), 0);
        client.op_npc(3, nid);
        let said = converse(engine, &mut client, &[], 60);
        assert!(said.said("Sure, here you go!"), "{:?}", said.texts);
        assert!(said.said("hands you a clan cloak"));
        assert_eq!(held(engine, &client, "clan_cloak"), 1);
        assert!(engine.script_errors.take().is_empty());
    });
}

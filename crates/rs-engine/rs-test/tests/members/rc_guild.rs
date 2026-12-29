//! The Runecrafting Guild: the portal's level 50, Korvak's pouch shop and
//! repairs, and Larriar's cape. Sources are with the content,
//! `areas/area_rc_guild/scripts/rc_guild.rs2`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const ATTACK: usize = 0;
const RUNECRAFT: usize = 20;

fn npc_type(engine: &Engine, name: &str) -> TypeId {
    engine.cache.npcs.get_by_debugname(name).expect(name).id
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn give(engine: &mut Engine, pid: Pid, inv: &str, slot: u16, name: &str, num: u32) {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player_mut(pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(slot, obj, num);
}

fn count(engine: &Engine, pid: Pid, inv: &str, name: &str) -> u32 {
    let obj = obj(engine, name);
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(obj)
}

fn player(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

fn beside(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Nid {
    let id = npc_type(engine, name);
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

fn coord(engine: &Engine, pid: Pid) -> (u16, u16, u8) {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

fn skill(engine: &mut Engine, pid: Pid, stat: usize, base: u16, level: u16) {
    let p = engine.harness_player_mut(pid).unwrap();
    p.stats.base_levels[stat] = base;
    p.stats.levels[stat] = level;
}

fn portal(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) {
    let loc = engine
        .cache
        .locs
        .get_by_debugname("rcguild_wiztower_portal")
        .expect("the portal")
        .id;
    client.op_loc(1, x, z, loc);
    for _ in 0..6 {
        engine.tick();
    }
    client.packets();
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let nid = beside(engine, client, name);
    talk_to(client, nid);
    let talked = converse(engine, client, choices, 300);
    assert!(talked.unanswered.is_none(), "{:?}", talked.unanswered);
    talked
}

#[test]
fn the_portal_wants_fifty_runecraft() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "guild_door");
        let pid = client.pid;
        let tower = (3108, 3160, 1);
        for (x, z, level) in [tower, (1696, 5461, 2)] {
            assert!(
                !rsmod::is_flagged(x, z, level, 0x100 | 0x200000),
                "{x},{z},{level} is walkable"
            );
        }
        engine.harness_telejump(pid, tower.0, tower.2, tower.1);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        skill(engine, pid, RUNECRAFT, 49, 49);
        portal(engine, &mut client, 3107, 3160);
        // The click walks them onto the portal's own tile.
        assert_eq!(coord(engine, pid), (3107, 3160, 1), "49 is refused");
        // A boost counts.
        skill(engine, pid, RUNECRAFT, 49, 50);
        portal(engine, &mut client, 3107, 3160);
        assert_eq!(coord(engine, pid), (1696, 5461, 2), "50 enters");
        portal(engine, &mut client, 1696, 5460);
        assert_eq!(coord(engine, pid), tower, "and back");
    });
}

#[test]
fn korvak_sells_repairs_and_replaces_pouches() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "guild_pouches");
        let pid = client.pid;
        let help = "Can you help me with my essence pouches?";
        give(engine, pid, "inv", 0, "coins", 100_000);
        talk(
            engine,
            &mut client,
            "rcguild_wizard_korvac",
            &[
                help,
                "I'd like to buy a pouch.",
                "Buy a large pouch for 25,000 gp.",
            ],
        );
        assert_eq!(count(engine, pid, "inv", "rcu_pouch_large"), 1);
        assert_eq!(count(engine, pid, "inv", "coins"), 75_000);

        let slot = 5;
        give(engine, pid, "inv", slot, "rcu_pouch_giant_degrade", 1);
        let said = talk(
            engine,
            &mut client,
            "rcguild_wizard_korvac",
            &[
                help,
                "I'd like to have a pouch repaired.",
                "Repair giant pouch for 12,000 gp.",
            ],
        );
        assert!(said.said("So soothing."), "{:?}", said.texts);
        assert_eq!(count(engine, pid, "inv", "rcu_pouch_giant"), 1);
        assert_eq!(count(engine, pid, "inv", "rcu_pouch_giant_degrade"), 0);
        assert_eq!(count(engine, pid, "inv", "coins"), 63_000);

        talk(
            engine,
            &mut client,
            "rcguild_wizard_korvac",
            &["I've lost my medium-sized pouch. Could you replace it?"],
        );
        assert_eq!(count(engine, pid, "inv", "rcu_pouch_medium"), 1);
        assert_eq!(count(engine, pid, "inv", "coins"), 63_000, "free");
    });
}

#[test]
fn larriar_sells_the_cape_at_ninety_nine() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let buy = [
            "Can I buy a Runecrafting skillcape?",
            "I think I have the money right here, actually.",
        ];
        let mut client = player(engine, "guild_cape");
        let pid = client.pid;
        give(engine, pid, "inv", 0, "coins", 200_000);
        skill(engine, pid, RUNECRAFT, 98, 99);
        talk(
            engine,
            &mut client,
            "skillcapes_runecrafting_seller",
            &buy[..1],
        );
        assert_eq!(
            count(engine, pid, "inv", "coins"),
            200_000,
            "98 buys nothing"
        );

        skill(engine, pid, RUNECRAFT, 99, 99);
        talk(engine, &mut client, "skillcapes_runecrafting_seller", &buy);
        assert_eq!(count(engine, pid, "inv", "skillcape_runecrafting"), 1);
        assert_eq!(count(engine, pid, "inv", "skillcape_runecrafting_hood"), 1);
        assert_eq!(count(engine, pid, "inv", "coins"), 101_000);

        // A second 99 gets the trimmed cape.
        skill(engine, pid, ATTACK, 99, 99);
        talk(engine, &mut client, "skillcapes_runecrafting_seller", &buy);
        assert_eq!(
            count(engine, pid, "inv", "skillcape_runecrafting_trimmed"),
            1
        );
        assert_eq!(count(engine, pid, "inv", "coins"), 2_000);
    });
}

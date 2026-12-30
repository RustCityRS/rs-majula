//! Finishing a Slayer monster: rock slugs, desert lizards, gargoyles and
//! mutated zygomites are not beaten to death, they are finished with salt, an
//! ice cooler, a rock hammer or fungicide (May 2011 wiki).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::world;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;

const SLAYER: usize = 18;
const NPC_HITPOINTS: usize = 3;
const LIFE: u16 = 1240;

fn set_level(engine: &mut Engine, pid: Pid, skill: usize, level: u16) {
    let points: f64 = (1..level)
        .map(|l| (f64::from(l) + 300.0 * 2f64.powf(f64::from(l) / 7.0)).floor())
        .sum();
    let player = engine.harness_player_mut(pid).unwrap();
    player.stats.levels[skill] = level;
    player.stats.base_levels[skill] = level;
    player.stats.xp[skill] = (points / 4.0).floor() as i32 * 10;
}

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).expect(name).id
}

fn npc_type(engine: &Engine, name: &str) -> TypeId {
    engine.cache.npcs.get_by_debugname(name).expect(name).id
}

/// A strong player beside a spawned `npc`, holding `items` from slot 0.
fn hunter(engine: &mut Engine, name: &str, npc: &str, items: &[&str]) -> (HarnessClient, Nid) {
    let want = npc_type(engine, npc);
    let (nid, x, y, z, wx, wz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want && n.npc.active)
        .find_map(|n| {
            let c = n.npc.pathing.coord;
            world::beside(c.y(), c.x(), c.z())
                .map(|(wx, wz)| (n.npc.uid.nid(), c.x(), c.y(), c.z(), wx, wz))
        })
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    world::calm(engine, x, z, 20);
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let pid = client.pid;
    for skill in 0..6 {
        set_level(engine, pid, skill, 99);
    }
    set_level(engine, pid, SLAYER, 99);
    let held: Vec<TypeId> = items.iter().map(|i| obj(engine, i)).collect();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(pid).unwrap();
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
    for (slot, item) in held.into_iter().enumerate() {
        player.invs.get_mut(&inv).unwrap().set(slot as u16, item, 1);
    }
    engine.harness_telejump(pid, wx, y, wz);
    // The levels were set without `[changestat]`: a click on the first combat style works out the
    // attack roll and max hit from them, or the hunter fights like a level 1.
    let punch = com("combat_side:button1");
    client.if_button(1, punch, 0xFFFF, TypeId::NULL);
    // A reset world's clock starts near 0, so `%lastcombat` of 0 reads as
    // "under attack" for the first eight ticks (see combat_fight.rs).
    for _ in 0..10 {
        engine.tick();
        client.packets();
    }
    (client, nid)
}

fn set_hp(engine: &mut Engine, nid: Nid, hp: u16) {
    let target = engine.get_npc_mut(nid).unwrap();
    target.npc.stats.levels[NPC_HITPOINTS] = hp;
    target.npc.stats.base_levels[NPC_HITPOINTS] = 300;
}

fn hp(engine: &Engine, nid: Nid) -> u16 {
    engine.get_npc(nid).expect("npc").npc.stats.levels[NPC_HITPOINTS]
}

fn dead(engine: &Engine, nid: Nid) -> bool {
    engine.get_npc(nid).is_none_or(|n| !n.npc.active)
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, count: u32) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..count {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

fn held(engine: &Engine, pid: Pid, slot: u16) -> Option<TypeId> {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(pid).unwrap();
    player.invs.get(&inv).unwrap().get(slot).map(|i| i.obj)
}

/// Backpack slot `slot` used on the npc.
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    slot: u16,
    item: &str,
) -> Vec<String> {
    let item = obj(engine, item);
    client.op_npc_t(nid, BACKPACK, slot, item);
    ticks(engine, client, 8)
}

fn script_errors() -> u64 {
    counters::get(&COUNTERS.script_errors)
}

/// Fight a nearly dead monster: it must hang on at 1 life point.
fn beat_down(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> Vec<String> {
    set_hp(engine, nid, 5);
    client.op_npc(2, nid);
    let said = ticks(engine, client, 40);
    // The blow that beats it down leaves 0 until the tick after, when the script holds it at 1.
    if hp(engine, nid) == 0 {
        ticks(engine, client, 1);
    }
    assert!(!dead(engine, nid), "beaten to death without the finisher");
    assert_eq!(hp(engine, nid), 1);
    said
}

#[test]
fn a_rock_slug_hangs_on_until_it_is_salted() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let errors = script_errors();
        let (mut client, nid) = hunter(engine, "salter", "rockslug", &["slayer_bag_of_salt"]);
        beat_down(engine, &mut client, nid);
        use_on(engine, &mut client, nid, 0, "slayer_bag_of_salt");
        assert!(dead(engine, nid), "salt finishes it");
        assert_eq!(held(engine, client.pid, 0), None, "the salt is used up");
        assert_eq!(script_errors(), errors);
    });
}

#[test]
fn salt_on_a_healthy_rock_slug_is_wasted() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "salter2", "rockslug", &["slayer_bag_of_salt"]);
        set_hp(engine, nid, 31);
        use_on(engine, &mut client, nid, 0, "slayer_bag_of_salt");
        assert!(!dead(engine, nid));
        assert_eq!(hp(engine, nid), 31);
        assert_eq!(held(engine, client.pid, 0), None);
    });
}

#[test]
fn an_ice_cooler_freezes_a_weak_lizard_only() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let cooler = "slayer_icy_water";
        let (mut client, nid) = hunter(
            engine,
            "chiller",
            "slayer_lizard_large1_green",
            &[cooler, cooler],
        );
        set_hp(engine, nid, 21);
        let said = use_on(engine, &mut client, nid, 0, cooler);
        assert!(!dead(engine, nid));
        assert!(
            said.iter()
                .any(|m| m == "The lizard isn't weak enough to be affected by the icy water."),
            "{said:?}"
        );
        assert_eq!(held(engine, client.pid, 0), None, "wasted");
        beat_down(engine, &mut client, nid);
        let said = use_on(engine, &mut client, nid, 1, cooler);
        assert!(dead(engine, nid));
        assert!(
            said.iter()
                .any(|m| m == "The lizard shudders and collapses from the freezing water."),
            "{said:?}"
        );
        assert_eq!(held(engine, client.pid, 1), None);
    });
}

#[test]
fn a_rock_hammer_smashes_a_weak_gargoyle() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "smasher1", "gargoyle", &["slayer_rock_hammer"]);
        set_hp(engine, nid, 101);
        use_on(engine, &mut client, nid, 0, "slayer_rock_hammer");
        assert!(!dead(engine, nid));
        assert_eq!(hp(engine, nid), 101);
        beat_down(engine, &mut client, nid);
        let said = use_on(engine, &mut client, nid, 0, "slayer_rock_hammer");
        assert!(dead(engine, nid));
        assert!(
            said.iter().any(|m| m == "The gargoyle cracks apart."),
            "{said:?}"
        );
        assert_eq!(
            held(engine, client.pid, 0),
            Some(obj(engine, "slayer_rock_hammer")),
            "the hammer is kept"
        );
    });
}

#[test]
fn smash_on_a_gargoyle_needs_the_hammer() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, nid) = hunter(engine, "smasher2", "gargoyle", &[]);
        set_hp(engine, nid, 50);
        client.op_npc(3, nid);
        ticks(engine, &mut client, 8);
        assert!(!dead(engine, nid), "no hammer");
        let hammer = obj(engine, "slayer_rock_hammer");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&inv).unwrap().set(0, hammer, 1);
        client.op_npc(3, nid);
        ticks(engine, &mut client, 8);
        assert!(dead(engine, nid));
    });
}

#[test]
fn fungi_picked_become_a_zygomite_that_fungicide_destroys() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let errors = script_errors();
        let (mut client, nid) = hunter(
            engine,
            "sprayer",
            "slayer_mutated_zygomite_adolescent_cap",
            &["slayer_spray_pump_10"],
        );
        // Auto retaliate off (%option_nodef, varp 172): a swing back would kill it at 21.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(172, VarValue::Int(1));
        client.op_npc(1, nid);
        ticks(engine, &mut client, 8);
        assert_eq!(
            engine.get_npc(nid).unwrap().npc.uid.id(),
            npc_type(engine, "slayer_mutated_zygomite_adolescent")
        );
        set_hp(engine, nid, 21);
        use_on(engine, &mut client, nid, 0, "slayer_spray_pump_10");
        assert!(!dead(engine, nid));
        assert_eq!(
            held(engine, client.pid, 0),
            Some(obj(engine, "slayer_spray_pump_9")),
            "a charge is spent"
        );
        let said = beat_down(engine, &mut client, nid);
        assert!(
            said.iter()
                .any(|m| m == "The zygomite is on its last legs! Finish it quickly!"),
            "{said:?}"
        );
        // The player is still swinging: this use lands on the same tick as a hit.
        let said = use_on(engine, &mut client, nid, 0, "slayer_spray_pump_9");
        assert!(dead(engine, nid));
        assert!(
            said.iter().any(|m| m
                == "The zygomite is covered in fungicide. It bubbles away to nothing!"),
            "{said:?}"
        );
        assert_eq!(
            held(engine, client.pid, 0),
            Some(obj(engine, "slayer_spray_pump_8"))
        );
        assert_eq!(script_errors(), errors);
    });
}

#[test]
fn fungicide_refills_a_used_spray_pump() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let (mut client, _) = hunter(
            engine,
            "refiller",
            "rockslug",
            &["slayer_spray_pump_0", "slayer_fungicide"],
        );
        let (refill, pump) = (
            obj(engine, "slayer_fungicide"),
            obj(engine, "slayer_spray_pump_0"),
        );
        client.if_button_t(BACKPACK, 1, refill, BACKPACK, 0, pump);
        ticks(engine, &mut client, 4);
        assert_eq!(
            held(engine, client.pid, 0),
            Some(obj(engine, "slayer_spray_pump_10"))
        );
        assert_eq!(held(engine, client.pid, 1), None);
    });
}

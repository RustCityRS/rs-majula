//! Summer's End (2011), part 1: after Spirit of Summer the girl at the Wilderness wall asks for
//! help again; through the portal at the ruined farm, with Jennica's ring, the player reaches the
//! void where the elders explain (cache quest 95: sum2_quest 5..35; lines from the wiki
//! transcript, oldid 10803852).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::talk::{converse, settexts, talk_to};
use rs_test::{runner, world};
use rs_ver::TypeId;

const NO_SLOT: u16 = 0xFFFF;
/// npc sum1_ghost_summer_outside_wilderness_multi.
const GHOST: u16 = 13482;
const AT_WALL: (u16, u16) = (3257, 3518);
const RUBBLE: (u16, u16) = (3256, 3519);
/// sum1_quest is bits 0-6 of sum1_var1, sum2_quest bits 0-5 of sum2_var1.
const SUM1_VAR1: &str = "sum1_var1";
const SUM2_VAR1: &str = "sum2_var1";
const SUM1_COMPLETE: i32 = 75;
/// The ruined farm's portal and the spirit farm's.
const FARM: (u16, u16) = (3232, 3736);
const SPIRIT_FARM: (u16, u16) = (2945, 4286);
/// Summoning, woodcutting, hunter, mining, firemaking, prayer: the cache's requirements.
const REQUIREMENTS: [(usize, u16); 6] = [(23, 23), (8, 37), (21, 35), (14, 45), (11, 47), (5, 55)];

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn inv_named<'a>(
    engine: &'a mut Engine,
    client: &HarnessClient,
    name: &str,
) -> &'a mut rs_inv::Inventory {
    let inv = *engine.cache.invs.debugnames.get(name).unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .entry(inv)
        .or_insert_with(|| rs_inv::Inventory::with_stack_mode(516, rs_inv::StackMode::Always))
}

fn count(engine: &mut Engine, client: &HarnessClient, inv: &str, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    inv_named(engine, client, inv).total(o)
}

fn wear(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    inv_named(engine, client, "worn").set(slot, o, 1);
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let varp = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(varp.g2(), VarValue::Int(value));
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let varp = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, SUM2_VAR1) & 0x3f
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn near(engine: &Engine, client: &HarnessClient, to: (u16, u16)) -> bool {
    let (x, z) = at(engine, client);
    x.abs_diff(to.0) <= 3 && z.abs_diff(to.1) <= 3
}

fn tick(engine: &mut Engine, n: usize) {
    for _ in 0..n {
        engine.tick();
    }
}

/// A player at the wall, Spirit of Summer done, with the requirements unless `short`.
fn player(engine: &mut Engine, short: bool) -> HarnessClient {
    engine.harness_reset();
    let client = engine.harness_login_returning("summersend").expect("login");
    tick(engine, 10);
    engine.harness_telejump(client.pid, AT_WALL.0, 0, AT_WALL.1);
    set_var(engine, &client, SUM1_VAR1, SUM1_COMPLETE);
    let p = engine.harness_player_mut(client.pid).unwrap();
    for (stat, level) in REQUIREMENTS {
        let level = if short && stat == 5 { level - 1 } else { level };
        p.stats.base_levels[stat] = level;
        p.stats.levels[stat] = level;
    }
    tick(engine, 3);
    client
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
) -> rs_test::talk::Conversation {
    talk_within(engine, client, choices, 120)
}

/// [`talk`] that gives up after `max` ticks: a client that sends nothing for long is logged out.
fn talk_within(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
    max: usize,
) -> rs_test::talk::Conversation {
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == TypeId::new(GHOST))
        .map(|n| n.npc.uid.nid())
        .expect("the spirit stands at the Wilderness wall");
    client.packets();
    talk_to(client, nid);
    let talk = converse(engine, client, choices, max);
    assert!(
        talk.unanswered.is_none(),
        "{:?} {:?}",
        talk.unanswered,
        talk.texts
    );
    talk
}

fn operate_ring(client: &mut HarnessClient) {
    client.if_button(
        2,
        rs_test::names::com("wornitems:ring"),
        NO_SLOT,
        TypeId::NULL,
    );
}

#[test]
fn without_the_requirements_nothing_is_offered() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, true);
        wear(engine, &client, 2, "amulet_of_ghostspeak");
        wear(engine, &client, 12, "sum1_jennicas_ring");
        // Nothing opens, so wait only long enough to walk up to her.
        let talk = talk_within(engine, &mut client, &[], 20);
        assert!(!talk.said("happe-"), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn without_the_amulet_she_only_wails_and_without_the_ring_she_sends_for_it() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, false);
        let said = talk(engine, &mut client, &[]);
        assert!(said.said("Woo wooo wooo!"), "{:?}", said.texts);
        wear(engine, &client, 2, "amulet_of_ghostspeak");
        let said = talk(engine, &mut client, &[]);
        assert!(said.said("you will need mother's ring"), "{:?}", said.texts);
        assert_eq!(stage(engine, &client), 0);
    });
}

#[test]
fn the_ring_comes_out_of_the_rubble_once() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, false);
        let rubble = id(engine, "loc", "sum1_rubble_multi");
        client.packets();
        client.op_loc(1, RUBBLE.0, RUBBLE.1, rubble);
        let found = converse(engine, &mut client, &[], 40);
        assert!(
            found.said("find Jennica's ring"),
            "{:?} {:?}",
            found.texts,
            found.messages
        );
        assert_eq!(count(engine, &client, "inv", "sum1_jennicas_ring"), 1);
        client.op_loc(1, RUBBLE.0, RUBBLE.1, rubble);
        let again = converse(engine, &mut client, &[], 40);
        assert!(again.said("There's nothing here."), "{:?}", again.texts);
        assert_eq!(count(engine, &client, "inv", "sum1_jennicas_ring"), 1);
    });
}

#[test]
fn summer_takes_the_player_to_the_farm_and_the_ring_leads_to_the_elders() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, false);
        wear(engine, &client, 2, "amulet_of_ghostspeak");
        wear(engine, &client, 12, "sum1_jennicas_ring");
        world::calm(engine, FARM.0, FARM.1, 40);
        let qp = var(engine, &client, "qp");

        let said = talk(engine, &mut client, &["Okay, I will come."]);
        assert!(said.said("I don't have time now!"), "{:?}", said.texts);
        assert_eq!(stage(engine, &client), 5);
        tick(engine, 3);
        assert!(near(engine, &client, FARM), "at {:?}", at(engine, &client));

        client.packets();
        operate_ring(&mut client);
        tick(engine, 2);
        assert!(
            at(engine, &client).0 > 6400,
            "not in the void: {:?}",
            at(engine, &client)
        );
        let said = converse(
            engine,
            &mut client,
            &["Oh no, I'm not putting my faith in him."],
            300,
        );
        assert!(
            said.unanswered.is_none(),
            "{:?} {:?}",
            said.unanswered,
            said.texts
        );
        assert!(
            said.said("thank you for coming") || said.said("Thank you for coming"),
            "{:?}",
            said.texts
        );
        assert!(said.said("lure the Beast inside"), "{:?}", said.texts);
        tick(engine, 3);
        assert_eq!(stage(engine, &client), 10);
        assert!(near(engine, &client, FARM), "at {:?}", at(engine, &client));
        assert_eq!(var(engine, &client, "qp"), qp);

        // From stage 10 the ring goes to the spirit farm and back.
        operate_ring(&mut client);
        tick(engine, 6);
        assert!(
            near(engine, &client, SPIRIT_FARM),
            "at {:?}",
            at(engine, &client)
        );
        operate_ring(&mut client);
        tick(engine, 6);
        assert!(near(engine, &client, FARM), "at {:?}", at(engine, &client));

        // The journal (quest list row 143).
        client.packets();
        client.if_button(
            1,
            rs_test::names::com("questlist_v4:quests"),
            143,
            TypeId::NULL,
        );
        tick(engine, 3);
        let journal: String = settexts(&client.packets())
            .into_iter()
            .map(|(_, t)| t)
            .collect::<Vec<_>>()
            .join(" ");
        assert!(journal.contains("horribly bright place"), "{journal}");
        assert!(journal.contains("cave north of the farm"), "{journal}");
    });
}

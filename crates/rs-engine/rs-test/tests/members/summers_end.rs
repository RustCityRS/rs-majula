//! Summer's End (2011), part 1: after Spirit of Summer the girl at the Wilderness wall asks for
//! help again; through the portal at the ruined farm, with Jennica's ring, the player reaches the
//! void where the elders explain (cache quest 95: sum2_quest 5..35; lines from the wiki
//! transcript, oldid 10803852).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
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

/// sum2_cave_collapsed is bit 7 of sum2_var1.
const COLLAPSED: i32 = 1 << 7;
/// The mine north of each farm: sum2_cave_entrance_multi1 (real) and _multi2 (spirit).
const REAL_ENTRANCE: (u16, u16) = (3209, 3780);
const REAL_DOOR: (u16, u16) = (3214, 3782);
const SPIRIT_ENTRANCE: (u16, u16) = (2917, 4335);
const SPIRIT_DOOR: (u16, u16) = (2922, 4337);
const ANIMALLORE: usize = 23;
const LOOT: [&str; 4] = ["bronze_pickaxe", "mithril_axe", "spade", "tinderbox"];

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    inv_named(engine, client, "inv").set(slot, o, 1);
}

fn messages_after(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    client.send(ClientProt::NoTimeout, &[]);
    tick(engine, ticks);
    HarnessClient::game_messages(&client.packets())
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// A player at stage 10 (the elders heard), wearing the amulet and the ring.
fn lurer(engine: &mut Engine, bits: i32) -> HarnessClient {
    let client = player(engine, false);
    wear(engine, &client, 2, "amulet_of_ghostspeak");
    wear(engine, &client, 12, "sum1_jennicas_ring");
    set_var(engine, &client, SUM2_VAR1, 10 | bits);
    inv_named(engine, &client, "inv").clear();
    client
}

fn follower(engine: &Engine, client: &HarnessClient) -> bool {
    var(engine, client, "follower_uid") > 0
}

fn summon(engine: &mut Engine, client: &mut HarnessClient, pouch: &str) {
    set_var(engine, client, "lore_spell_points", 60);
    give(engine, client, 0, pouch);
    let o = id(engine, "obj", pouch);
    client.if_button(7, BACKPACK, 0, o);
}

fn summoning_ready(engine: &mut Engine, client: &HarnessClient) {
    set_var(engine, client, "wolf_var", 110 << 1);
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.stats.base_levels[ANIMALLORE] = 99;
    p.stats.levels[ANIMALLORE] = 99;
    p.stats.xp[ANIMALLORE] = 130_344_310;
}

/// Through the farm's portal into the Spirit Realm.
fn to_spirit_farm(engine: &mut Engine, client: &mut HarnessClient) {
    engine.harness_telejump(client.pid, FARM.0, 0, FARM.1);
    tick(engine, 3);
    operate_ring(client);
    tick(engine, 6);
    assert!(
        near(engine, client, SPIRIT_FARM),
        "{:?}",
        at(engine, client)
    );
}

#[test]
fn the_mine_is_collapsed_after_the_skeleton_is_looted() {
    runner::on_loaded_engine(|engine| {
        let mut client = lurer(engine, 0);
        world::calm(engine, REAL_DOOR.0, REAL_DOOR.1, 40);

        // Level 1 is the real world's cave: the skeleton by the way in.
        engine.harness_telejump(client.pid, 2885, 1, 4373);
        tick(engine, 3);
        client.packets();
        let corpse = id(engine, "loc", "sum2_corpse");
        client.op_loc(1, 2885, 4375, corpse);
        messages_after(engine, &mut client, 6);
        for name in LOOT {
            assert_eq!(count(engine, &client, "inv", name), 1, "{name}");
        }

        engine.harness_telejump(client.pid, REAL_DOOR.0, 0, REAL_DOOR.1);
        tick(engine, 3);
        client.packets();
        let entrance = id(engine, "loc", "sum2_cave_entrance_multi1");
        client.op_loc(2, REAL_ENTRANCE.0, REAL_ENTRANCE.1, entrance);
        let said = messages_after(engine, &mut client, 10);
        assert!(
            said.iter()
                .any(|m| m == "You mine away the support from the cave entrance and it collapses."),
            "{said:?}"
        );
        assert_ne!(var(engine, &client, SUM2_VAR1) & COLLAPSED, 0);
    });
}

#[test]
fn a_familiar_the_beast_knows_is_devoured_and_a_blue_one_lures_it_in() {
    runner::on_loaded_engine(|engine| {
        let mut client = lurer(engine, COLLAPSED);
        summoning_ready(engine, &client);
        world::calm(engine, SPIRIT_DOOR.0, SPIRIT_DOOR.1, 60);
        to_spirit_farm(engine, &mut client);

        // Erik reminds the player what to do.
        let erik = id(engine, "npc", "sum2_ghost_erik_bonde");
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == erik)
            .map(|n| n.npc.uid.nid())
            .expect("Erik stands by the spirit farm");
        client.packets();
        talk_to(&mut client, nid);
        let said = converse(engine, &mut client, &["I'm working on it."], 60);
        assert!(said.said("Have you lured the Beast"), "{:?}", said.texts);

        // A gold charm familiar: too familiar.
        engine.harness_telejump(client.pid, 2932, 0, 4329);
        tick(engine, 3);
        client.packets();
        summon(engine, &mut client, "lore_wolf");
        let mut said = Vec::new();
        for _ in 0..30 {
            said.extend(messages_after(engine, &mut client, 3));
            if said.iter().any(|m| m.contains("devoured your familiar")) {
                break;
            }
        }
        assert!(
            said.iter()
                .any(|m| m == "The Spirit Beast devoured your familiar!"),
            "{said:?}"
        );
        assert!(!follower(engine, &client));
        converse(engine, &mut client, &[], 20);
        assert_eq!(stage(engine, &client), 10);

        // A blue charm one: the player slips in with the Beast behind.
        let entrance = id(engine, "loc", "sum2_cave_entrance_multi2");
        let mut said = Vec::new();
        for i in 0..200 {
            if stage(engine, &client) == 15 {
                break;
            }
            if i % 10 == 0 {
                engine.harness_telejump(client.pid, SPIRIT_DOOR.0, 0, SPIRIT_DOOR.1);
                said.extend(messages_after(engine, &mut client, 2));
                if !follower(engine, &client) {
                    summon(engine, &mut client, "lore_giant_rat");
                    said.extend(messages_after(engine, &mut client, 2));
                }
            }
            client.op_loc(1, SPIRIT_ENTRANCE.0, SPIRIT_ENTRANCE.1, entrance);
            said.extend(messages_after(engine, &mut client, 1));
        }
        assert_eq!(stage(engine, &client), 15, "{said:?}");
        // The player's own copy of the cave, not the map's.
        let (x, _) = at(engine, &client);
        assert!(!(2880..2944).contains(&x), "{:?}", at(engine, &client));
    });
}

const HITS: &str = "sum2_beast_hits";

fn set_varbit(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (varp, lsb, msb) = (bit.basevar, bit.start_bit as u32, bit.end_bit as u32);
    let mask = ((1i64 << (msb - lsb + 1)) - 1) as i32;
    let vars = &mut engine.harness_player_mut(client.pid).unwrap().vars;
    let cur = vars.get(varp).as_int();
    vars.set(
        varp,
        VarValue::Int((cur & !(mask << lsb)) | ((value & mask) << lsb)),
    );
}

fn varbit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).unwrap();
    let (lsb, width) = (
        bit.start_bit as u32,
        bit.end_bit as u32 - bit.start_bit as u32 + 1,
    );
    let vars = &engine.harness_player(client.pid).unwrap().vars;
    (vars.get(bit.basevar).as_int() >> lsb) & ((1i64 << width) - 1) as i32
}

/// From the spirit door into the player's copy of the cave, answering Meranek. Gives the copy's
/// south-west corner.
fn enter_cave(engine: &mut Engine, client: &mut HarnessClient, answer: &str) -> (u16, u16) {
    engine.harness_telejump(client.pid, SPIRIT_DOOR.0, 0, SPIRIT_DOOR.1);
    tick(engine, 3);
    client.packets();
    let entrance = id(engine, "loc", "sum2_cave_entrance_multi2");
    client.op_loc(1, SPIRIT_ENTRANCE.0, SPIRIT_ENTRANCE.1, entrance);
    client.send(ClientProt::NoTimeout, &[]);
    tick(engine, 4);
    let talk = converse(engine, client, &[answer], 120);
    assert!(talk.unanswered.is_none(), "{:?}", talk.texts);
    tick(engine, 2);
    let (x, z) = at(engine, client);
    assert!(!(2880..2944).contains(&x), "({x}, {z})");
    (x - 5, z - 20)
}

/// A player in the cave's first room, the Beast lured, wearing the amulet.
fn in_the_room(engine: &mut Engine) -> (HarnessClient, (u16, u16)) {
    let mut client = lurer(engine, COLLAPSED);
    set_var(engine, &client, SUM2_VAR1, 15 | COLLAPSED);
    set_varbit(engine, &client, "life_points", 990);
    let base = enter_cave(engine, &mut client, "Yes, I am.");
    (client, base)
}

fn beast(engine: &Engine) -> Option<(u16, u16)> {
    let beast = engine
        .cache
        .npcs
        .get_by_debugname("sum2_spirit_beast_powerful_stage_1")
        .unwrap()
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == TypeId::new(beast))
        .map(|n| (n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
}

/// Ticks on with life kept full until `done` or `max` ticks.
fn survive(
    engine: &mut Engine,
    client: &mut HarnessClient,
    max: usize,
    done: impl Fn(&mut Engine, &HarnessClient, &[String]) -> bool,
) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..max {
        set_varbit(engine, client, "life_points", 990);
        said.extend(messages_after(engine, client, 1));
        if done(engine, client, &said) {
            break;
        }
    }
    said
}

fn use_on_pyre(
    engine: &mut Engine,
    client: &mut HarnessClient,
    pit: (u16, u16),
    loc: &str,
    slot: u16,
    obj: &str,
) -> Vec<String> {
    let loc = id(engine, "loc", loc);
    let obj = id(engine, "obj", obj);
    client.packets();
    client.op_loc_t(pit.0, pit.1, loc, BACKPACK, slot, obj);
    survive(engine, client, 4, |_, _, _| false)
}

#[test]
fn three_lit_pyres_of_cursed_willow_drive_the_beast_deeper_in() {
    runner::on_loaded_engine(|engine| {
        let (mut client, base) = in_the_room(engine);
        give(engine, &client, 0, "tinderbox");
        give(engine, &client, 1, "mithril_axe");

        engine.harness_telejump(client.pid, base.0 + 8, 0, base.1 + 45);
        tick(engine, 2);
        client.packets();
        let roots = id(engine, "loc", "sum1_cave_roots1_cursed_multi");
        client.op_loc(1, base.0 + 7, base.1 + 45, roots);
        let said = survive(engine, &mut client, 80, |engine, client, _| {
            count(engine, client, "inv", "sum2_willow_logs_cursed") > 0
        });
        assert!(
            said.iter()
                .any(|m| m == "You swing your hatchet at the tree."),
            "{said:?}"
        );
        assert!(
            said.iter().any(|m| m == "You get some cursed willow logs."),
            "{said:?}"
        );

        let states = [
            "sum1_cave_pyre_logs_0",
            "sum2_cave_pyre_logs_3",
            "sum2_cave_pyre_logs_6",
            "sum2_cave_pyre_logs_9",
            "sum2_cave_pyre_logs_12",
        ];
        // Logs stacked and not lit are gone once the player leaves.
        let pit = (base.0 + 13, base.1 + 36);
        inv_named(engine, &client, "inv").clear();
        give(engine, &client, 2, "sum2_willow_logs_cursed");
        engine.harness_telejump(client.pid, pit.0 - 1, 0, pit.1);
        tick(engine, 2);
        let said = use_on_pyre(
            engine,
            &mut client,
            pit,
            states[0],
            2,
            "sum2_willow_logs_cursed",
        );
        assert!(
            said.iter().any(|m| m == "You add logs to the pyre."),
            "{said:?}"
        );
        engine.harness_telejump(client.pid, base.0 + 4, 0, base.1 + 18);
        tick(engine, 2);
        let exit = id(engine, "loc", "sum1_cave_exit");
        client.op_loc(1, base.0 + 3, base.1 + 18, exit);
        survive(engine, &mut client, 8, |_, _, _| false);
        assert!(
            near(engine, &client, SPIRIT_DOOR),
            "{:?}",
            at(engine, &client)
        );
        // He has told the plan once: now he asks, when spoken to.
        let base = enter_cave(engine, &mut client, "I'm ready.");
        assert_eq!(beast(engine), None);
        let meranek = engine
            .cache
            .npcs
            .get_by_debugname("sum2_ghost_meranek_thanatos")
            .unwrap()
            .id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| {
                n.npc.uid.id() == TypeId::new(meranek) && n.npc.pathing.coord.x() == base.0 + 9
            })
            .map(|n| n.npc.uid.nid())
            .expect("Meranek waits in the cave");
        client.packets();
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["I'm ready."], 120);
        assert!(talk.unanswered.is_none(), "{:?}", talk.texts);
        tick(engine, 2);
        assert!(beast(engine).is_some(), "{:?}", talk.texts);

        for (lit, (x, z)) in [(13, 36), (14, 50), (20, 41)].into_iter().enumerate() {
            let pit = (base.0 + x, base.1 + z);
            inv_named(engine, &client, "inv").clear();
            give(engine, &client, 0, "tinderbox");
            engine.harness_telejump(client.pid, pit.0 - 1, 0, pit.1);
            tick(engine, 2);
            for (n, state) in states.into_iter().enumerate() {
                give(engine, &client, 2, "sum2_willow_logs_cursed");
                use_on_pyre(
                    engine,
                    &mut client,
                    pit,
                    state,
                    2,
                    "sum2_willow_logs_cursed",
                );
                assert_eq!(
                    count(engine, &client, "inv", "sum2_willow_logs_cursed"),
                    0,
                    "pit {lit} log {n}"
                );
                if n == 0 {
                    let said = use_on_pyre(engine, &mut client, pit, states[1], 0, "tinderbox");
                    assert!(
                        said.iter()
                            .any(|m| m == "Your pyre is not built up enough to set fire to it."),
                        "{said:?}"
                    );
                }
            }
            // The Beast a few spaces off: its five tiles against the pit.
            survive(engine, &mut client, 100, |engine, _, _| {
                beast(engine).is_some_and(|(bx, bz)| {
                    let dx = bx.saturating_sub(pit.0).max(pit.0.saturating_sub(bx + 4));
                    let dz = bz.saturating_sub(pit.1).max(pit.1.saturating_sub(bz + 4));
                    dx.max(dz) <= 5
                })
            });
            let at_beast = beast(engine);
            let said = use_on_pyre(
                engine,
                &mut client,
                pit,
                "sum2_cave_pyre_logs_15",
                0,
                "tinderbox",
            );
            assert_eq!(
                varbit(engine, &client, HITS),
                lit as i32 + 1,
                "pit {pit:?} beast {at_beast:?} {said:?}"
            );
            if lit == 2 {
                assert!(
                    said.iter().any(|m| m
                        == "The Beast seems to have had enough for now and walks deeper into the cave."),
                    "{said:?}"
                );
            }
        }
        assert_eq!(stage(engine, &client), 20);
        assert_eq!(beast(engine), None);
    });
}

#[test]
fn the_beast_blasts_the_tile_the_player_stands_on() {
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = in_the_room(engine);
        assert!(beast(engine).is_some());
        for _ in 0..60 {
            messages_after(engine, &mut client, 1);
            if varbit(engine, &client, "life_points") <= 690 {
                return;
            }
        }
        panic!(
            "no blast: {} life, beast {:?}",
            varbit(engine, &client, "life_points"),
            beast(engine)
        );
    });
}

#[test]
fn a_death_in_the_cave_is_left_by_the_wilderness_wall_and_the_fires_are_remembered() {
    runner::on_loaded_engine(|engine| {
        let (mut client, _) = in_the_room(engine);
        set_varbit(engine, &client, HITS, 1);
        set_varbit(engine, &client, "life_points", 10);
        for _ in 0..60 {
            messages_after(engine, &mut client, 1);
            if near(engine, &client, AT_WALL) {
                assert_eq!(varbit(engine, &client, HITS), 1);
                return;
            }
        }
        panic!("still at {:?}", at(engine, &client));
    });
}

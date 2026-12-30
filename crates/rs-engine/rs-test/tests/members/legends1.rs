//! Legends' Quest at 647 (`quests/quest_legends`): Lost City's 289 quest on cache 786.
//! The whole quest, from Radimus to the reward, through the real npcs and map locs.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const HITPOINTS: usize = 3;
const WOODCUTTING: usize = 8;
const CRAFTING: usize = 12;
// quest_legends.constant
const STARTED: i32 = 1;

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

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: i32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count as _);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
        client.packets();
    }
}

fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .collect()
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// A long journey, or a spot in the open: nothing the quest asks to be walked.
fn go(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) {
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 3);
}

fn calm_here(engine: &mut Engine, client: &HarnessClient) {
    let (x, z) = at(engine, client);
    world::calm(engine, x, z, 20);
}

/// Talks to the spawned npc of that name, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, ..) = npcs(engine, npc)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    world::meet(engine, client.pid, nid);
    settle(engine, client, 2);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

/// What an op shows: a few ticks for the walk, then the boxes, taking `choices`.
fn boxes(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn op_loc(engine: &mut Engine, client: &mut HarnessClient, op: u8, loc: &str, x: u16, z: u16) {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    if op == 1 {
        p.p2_alt1(z as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    } else {
        p.p2_alt1(loc.int())
            .p1_alt2(0)
            .p2_alt2(z as i32)
            .p2_alt3(x as i32);
        client.send(ClientProt::OpLoc2, &p.finish());
    }
}

/// `OPHELD1` / `OPHELD2`: an option of a backpack item.
fn op_held(engine: &mut Engine, client: &mut HarnessClient, op: u8, name: &str) {
    let obj = id(engine, "obj", name).int();
    let slot = slot_of(engine, client, name);
    client.if_button(op, BACKPACK, slot as u16, TypeId::from_int(obj));
}

#[test]
fn the_quest_plays_from_radimus_to_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("legends_one")
            .expect("login");
        settle(engine, &mut client, 10);
        // The requirements' end states, and the levels the walk uses.
        for (quest, complete) in [
            ("crestquest", 11),
            ("heroquest", 15),
            ("zombiequeen", 15),
            ("upass", 10),
            ("waterfall_quest", 10),
            ("qp", 200),
        ] {
            set_var(engine, &client, quest, complete);
        }
        let stats = &mut engine.harness_player_mut(client.pid).unwrap().stats;
        for stat in [HITPOINTS, WOODCUTTING, CRAFTING] {
            stats.levels[stat] = 99;
            stats.base_levels[stat] = 99;
        }

        // The guild gate, under the guards' eyes.
        go(engine, &mut client, 2728, 3347);
        calm_here(engine, &client);
        op_loc(engine, &mut client, 1, "legendsguildgatel", 2728, 3349);
        boxes(
            engine,
            &mut client,
            &[
                "What is this place?",
                "Can I go on the quest?",
                "Yes, I'd like to talk to Grand Vizier Erkle.",
            ],
        );
        settle(engine, &mut client, 8);
        assert!(
            at(engine, &client).1 >= 3349,
            "the guards let the player in: {:?}",
            at(engine, &client)
        );

        // Radimus, outside building: the start.
        talk(
            engine,
            &mut client,
            "radimus_erkle_multi_1",
            &["Yes actually, what's involved?", "Yes, it sounds great!"],
        );
        assert_eq!(var(engine, &client, "legendsquest"), STARTED);
        assert_eq!(held(engine, &client, "thkaramjamap"), 1);

        // His cupboard holds the machete.
        go(engine, &mut client, 2727, 3365);
        op_loc(engine, &mut client, 1, "legends_cupboard", 2726, 3365);
        settle(engine, &mut client, 6);
        op_loc(engine, &mut client, 2, "legends_cupboardopen", 2726, 3365);
        boxes(engine, &mut client, &[]);
        settle(engine, &mut client, 4);
        assert_eq!(
            held(engine, &client, "machette"),
            1,
            "the cupboard gives a machete"
        );

        // Cut into the Kharazi Jungle.
        give(engine, &client, 2, "rune_axe", 1);
        go(engine, &mut client, 2763, 2941);
        let wood = engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING];
        for _ in 0..20 {
            op_loc(engine, &mut client, 1, "kharazi_jungle_tree1", 2763, 2938);
            boxes(engine, &mut client, &[]);
            settle(engine, &mut client, 6);
            if engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING] > wood {
                break;
            }
        }
        assert!(
            engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING] > wood,
            "the jungle is cut"
        );

        // Map the west, the middle and the east.
        for slot in 3..9 {
            give(engine, &client, slot, "papyrus", 1);
            give(engine, &client, slot + 6, "charcoal", 1);
        }
        for x in [2772, 2840, 2910] {
            go(engine, &mut client, x, 2910);
            calm_here(engine, &client);
            let before = var(engine, &client, "legends_bits");
            for _ in 0..12 {
                if held(engine, &client, "thkaramjamapcomp") == 1 {
                    break;
                }
                op_held(engine, &mut client, 2, "thkaramjamap");
                boxes(engine, &mut client, &[]);
                settle(engine, &mut client, 2);
                if var(engine, &client, "legends_bits") != before {
                    break;
                }
            }
        }
        assert_eq!(
            held(engine, &client, "thkaramjamapcomp"),
            1,
            "the map is complete"
        );

        // A forester trades the bullroarer for a copy.
        go(engine, &mut client, 2817, 2942);
        let (nid, ..) = npcs(engine, "jungleforester_f")
            .into_iter()
            .next()
            .expect("a forester is spawned");
        world::meet(engine, client.pid, nid);
        settle(engine, &mut client, 2);
        let item = id(engine, "obj", "thkaramjamapcomp").int();
        let slot = slot_of(engine, &client, "thkaramjamapcomp");
        client.op_npc_t(nid, BACKPACK, slot as u16, TypeId::from_int(item));
        boxes(engine, &mut client, &["Yes, go ahead make a copy!"]);
        assert_eq!(held(engine, &client, "bullroarer"), 1);

        // Swing it in the jungle until Gujuo comes and asks what the noise is.
        let choices = [
            "I was hoping to attract the attention of a native.",
            "I want to develop friendly relations with your people.",
            "Can you get your people together?",
            "What can we do instead then?",
            "How do we make the totem pole?",
            "I will release Ungadulu...",
        ];
        go(engine, &mut client, 2840, 2910);
        let asked = var(engine, &client, "legendsquest");
        for _ in 0..30 {
            calm_here(engine, &client);
            op_held(engine, &mut client, 1, "bullroarer");
            settle(engine, &mut client, 8);
            boxes(engine, &mut client, &choices);
            if var(engine, &client, "legendsquest") > asked + 2 {
                break;
            }
            settle(engine, &mut client, 10);
        }
        let stage = var(engine, &client, "legendsquest");
        assert!(
            stage > asked + 2,
            "Gujuo asked for Ungadulu: {asked} -> {stage} at {:?}",
            at(engine, &client)
        );

        second_part(engine, &mut client);
        third_part(engine, &mut client);

        let errors = counters::get(&COUNTERS.script_errors) - errors_before;
        assert_eq!(errors, 0, "no script errors");
    });
}

/// Restores what a potion, food or a wait would: stats and life points.
fn fit(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels.fill(99);
    player.stats.base_levels.fill(99);
    life::set(player, 99 * life::SCALE);
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "legendsquest")
}

fn drop_all(engine: &mut Engine, client: &HarnessClient, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let invs = &mut engine.harness_player_mut(client.pid).unwrap().invs;
    invs.get_mut(&inv).unwrap().delete(o, u32::MAX >> 1);
}

/// Items from outside the quest (shops, mines, skills), into the first free slots.
fn supply(engine: &mut Engine, client: &HarnessClient, name: &str, count: i32) {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let slot = {
        let player = engine.harness_player(client.pid).unwrap();
        let inv = player.invs.get(&inv).unwrap();
        (0..28)
            .find(|&s| inv.get(s).is_none())
            .unwrap_or_else(|| panic!("no free slot for {name}"))
    };
    give(engine, client, slot, name, count);
}

/// The nearest loc of that name around the player.
fn find(engine: &Engine, client: &HarnessClient, name: &str) -> (u16, u16) {
    let loc = id(engine, "loc", name);
    let (px, pz) = at(engine, client);
    let mut best: Option<(u16, u16, u16)> = None;
    for x in px - 100..=px + 100 {
        for z in pz - 100..=pz + 100 {
            if engine.zones.find_loc(x, 0, z, loc).is_some() {
                let d = px.abs_diff(x).max(pz.abs_diff(z));
                if best.is_none_or(|(b, ..)| d < b) {
                    best = Some((d, x, z));
                }
            }
        }
    }
    let (_, x, z) = best.unwrap_or_else(|| panic!("{name} is near {:?}", (px, pz)));
    (x, z)
}

/// Sends one op, lets the player walk it out, then answers the boxes.
fn act(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
    send: impl FnOnce(&mut HarnessClient),
) -> Conversation {
    fit(engine, client);
    client.packets();
    send(client);
    // The packets stay queued for `boxes`.
    let mut last = at(engine, client);
    let mut still = 0;
    for _ in 0..150 {
        engine.tick();
        let now = at(engine, client);
        still = if now == last { still + 1 } else { 0 };
        last = now;
        if still >= 3 {
            break;
        }
    }
    let talk = boxes(engine, client, choices);
    settle(engine, client, 4);
    talk
}

fn loc_at(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let loc = id(engine, "loc", loc);
    act(engine, client, choices, |c| c.op_loc(op, x, z, loc))
}

fn loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let spot = find(engine, client, name);
    loc_at(engine, client, op, name, spot, choices)
}

fn use_at(
    engine: &mut Engine,
    client: &mut HarnessClient,
    item: &str,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let slot = slot_of(engine, client, item) as u16;
    let obj = id(engine, "obj", item);
    let loc = id(engine, "loc", loc);
    act(engine, client, choices, |c| {
        c.op_loc_t(x, z, loc, BACKPACK, slot, obj)
    })
}

fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    item: &str,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let spot = find(engine, client, name);
    use_at(engine, client, item, name, spot, choices)
}

/// Uses one backpack item on another.
fn combine(
    engine: &mut Engine,
    client: &mut HarnessClient,
    used: &str,
    target: &str,
    choices: &[&str],
) -> Conversation {
    let (s1, o1) = (
        slot_of(engine, client, used) as u16,
        id(engine, "obj", used),
    );
    let (s2, o2) = (
        slot_of(engine, client, target) as u16,
        id(engine, "obj", target),
    );
    act(engine, client, choices, |c| {
        c.if_button_t(BACKPACK, s1, o1, BACKPACK, s2, o2)
    })
}

fn held_op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    fit(engine, client);
    client.packets();
    op_held(engine, client, 1, name);
    let talk = boxes(engine, client, choices);
    settle(engine, client, 4);
    talk
}

fn nearest_npc(engine: &Engine, client: &HarnessClient, name: &str) -> (Nid, u16, u16) {
    let (px, pz) = at(engine, client);
    npcs(engine, name)
        .into_iter()
        .min_by_key(|&(_, x, z)| px.abs_diff(x).max(pz.abs_diff(z)))
        .unwrap_or_else(|| panic!("{name} is spawned, player at {:?}", (px, pz)))
}

fn npc_op(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, ..) = nearest_npc(engine, client, name);
    act(engine, client, choices, |c| c.op_npc(op, nid))
}

fn use_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    item: &str,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let slot = slot_of(engine, client, item) as u16;
    let obj = id(engine, "obj", item);
    let (nid, ..) = nearest_npc(engine, client, name);
    act(engine, client, choices, |c| {
        c.op_npc_t(nid, BACKPACK, slot, obj)
    })
}

/// Attacks until the spawned npc dies; returns where it last stood.
fn kill(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> (u16, u16) {
    let (nid, mut x, mut z) = nearest_npc(engine, client, name);
    for turn in 0..600 {
        let Some(n) = npcs(engine, name).into_iter().find(|n| n.0 == nid) else {
            settle(engine, client, 3);
            boxes(engine, client, &[]);
            return (x, z);
        };
        (x, z) = (n.1, n.2);
        fit(engine, client);
        if turn % 5 == 0 {
            client.op_npc(2, nid);
            client.send(ClientProt::NoTimeout, &[]);
        }
        settle(engine, client, 2);
    }
    panic!("{name} dies, player at {:?}", at(engine, client));
}

/// Swings the bullroarer in the jungle until Gujuo comes and the stage moves.
fn gujuo(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str], wanted: i32) {
    go(engine, client, 2840, 2910);
    for _ in 0..30 {
        fit(engine, client);
        calm_here(engine, client);
        client.packets();
        op_held(engine, client, 1, "bullroarer");
        settle(engine, client, 8);
        boxes(engine, client, choices);
        settle(engine, client, 4);
        if stage(engine, client) >= wanted {
            return;
        }
        settle(engine, client, 10);
    }
    panic!(
        "Gujuo moves the quest to {wanted}: at {}",
        stage(engine, client)
    );
}

fn until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    what: &str,
    done: impl Fn(&Engine, &HarnessClient) -> bool,
    mut step: impl FnMut(&mut Engine, &mut HarnessClient),
) {
    for _ in 0..60 {
        if done(engine, client) {
            return;
        }
        step(engine, client);
    }
    assert!(
        done(engine, client),
        "{what}: stage {} at {:?}",
        stage(engine, client),
        at(engine, client)
    );
}

/// From the jungle down the crevice to Ungadulu's cave.
fn enter_cave(engine: &mut Engine, client: &mut HarnessClient) {
    go(engine, client, 2773, 2937);
    until(
        engine,
        client,
        "through the crevice",
        |e, c| at(e, c).1 > 9000,
        |e, c| {
            calm_here(e, c);
            loc(
                e,
                c,
                1,
                "lgshamancaverock1",
                &["Yes, I'll crawl through, I'm very athletic."],
            );
        },
    );
}

/// The bowl is filled at the sacred pool through a hollow reed.
fn fill_from_pool(engine: &mut Engine, client: &mut HarnessClient) {
    go(engine, client, 2838, 2910);
    calm_here(engine, client);
    use_loc(engine, client, "machette", "tall_reeds", &[]);
    assert_eq!(held(engine, client, "reed_hollow"), 1, "a reed is cut");
    use_loc(engine, client, "reed_hollow", "sacred_water", &[]);
    assert_eq!(
        held(engine, client, "goldbowlbless_pure"),
        1,
        "the bowl is filled"
    );
}

/// Caverns and Ungadulu, to the germinated seeds and the dry pool.
fn second_part(engine: &mut Engine, client: &mut HarnessClient) {
    for spent in ["papyrus", "charcoal"] {
        drop_all(engine, client, spent);
    }
    enter_cave(engine, client);

    // Ungadulu in his octagram: the curse first, then the wall's close look.
    calm_here(engine, client);
    until(
        engine,
        client,
        "Ungadulu is spoken to",
        |e, c| stage(e, c) >= 7,
        |e, c| {
            loc(
                e,
                c,
                2,
                "lqfirewall_straight",
                &[
                    "Who are you?",
                    "How can I extinguish the flames?",
                    "Where do I get pure water from?",
                ],
            );
        },
    );

    gujuo(
        engine,
        client,
        &[
            "I need some pure water to douse some magic flames.",
            "What kind of a vessel?",
            "Ok thanks for your help.",
        ],
        8,
    );

    // The golden bowl on an anvil, blessed by Gujuo.
    go(engine, client, 3188, 3425);
    supply(engine, client, "hammer", 1);
    until(
        engine,
        client,
        "a golden bowl",
        |e, c| held(e, c, "goldbowl_empty") == 1,
        |e, c| {
            drop_all(e, c, "gold_bar");
            supply(e, c, "gold_bar", 1);
            supply(e, c, "gold_bar", 1);
            use_loc(e, c, "gold_bar", "anvil", &["Yes"]);
        },
    );
    drop_all(engine, client, "gold_bar");
    until(
        engine,
        client,
        "a blessed bowl",
        |e, c| held(e, c, "goldbowlbless_empty") == 1,
        |e, c| {
            go(e, c, 2840, 2910);
            fit(e, c);
            calm_here(e, c);
            client_swing(e, c);
            use_npc(
                e,
                c,
                "goldbowl_empty",
                "gujuo",
                &[
                    "Yes, I'd like you to bless my gold bowl.",
                    "Yes, I'd like to bless my gold bowl.",
                ],
            );
        },
    );
    fill_from_pool(engine, client);
    assert_eq!(stage(engine, client), 10, "the bowl is filled");

    // The Book of Binding, deeper in the cave.
    for item in ["lockpick", "rune_pickaxe"] {
        supply(engine, client, item, 1);
    }
    enter_cave(engine, client);
    let gate = find(engine, client, "lglockpickgatebottoml");
    until(
        engine,
        client,
        "past the ancient gate",
        |e, c| at(e, c).1 < gate.1,
        |e, c| {
            loc_at(e, c, 2, "lglockpickgatebottoml", gate, &[]);
        },
    );
    for boulder in [
        "mine_test_boulder1",
        "mine_test_boulder2",
        "mine_test_boulder3",
    ] {
        let spot = find(engine, client, boulder);
        for _ in 0..30 {
            if at(engine, client).1 < spot.1 {
                break;
            }
            loc_at(engine, client, 1, boulder, spot, &[]);
        }
        assert!(
            at(engine, client).1 < spot.1,
            "past {boulder}: {:?} {spot:?}",
            at(engine, client)
        );
    }
    let gate = find(engine, client, "lgstrengthtrialgatel");
    until(
        engine,
        client,
        "through the stiff gate",
        |e, c| at(e, c).1 < gate.1,
        |e, c| {
            loc_at(
                e,
                c,
                1,
                "lgstrengthtrialgatel",
                gate,
                &["Yes, I'm very strong, I'll force them open."],
            );
        },
    );
    let wall = find(engine, client, "crumbled_wall_low");
    until(
        engine,
        client,
        "over the jagged wall",
        |e, c| at(e, c).1 < wall.1,
        |e, c| {
            loc_at(e, c, 2, "crumbled_wall_low", wall, &[]);
        },
    );
    let door = find(engine, client, "lgancientwalldoor");
    for rune in ["soulrune", "mindrune", "earthrune", "lawrune", "lawrune"] {
        if held(engine, client, rune) == 0 {
            supply(engine, client, rune, if rune == "lawrune" { 2 } else { 1 });
        }
        use_at(
            engine,
            client,
            rune,
            "lgancientwalldoor",
            door,
            &["Yes, I'll go through!"],
        );
    }
    if at(engine, client).1 >= door.1 {
        loc_at(
            engine,
            client,
            1,
            "lgancientwalldoor",
            door,
            &["Yes, I'll go through!"],
        );
    }

    // The seven gems on their rocks bring the book.
    for (gem, x, z) in [
        ("opal", 2764, 9309),
        ("jade", 2771, 9303),
        ("red_topaz", 2772, 9295),
        ("sapphire", 2781, 9291),
        ("diamond", 2774, 9287),
        ("ruby", 2767, 9289),
        ("emerald", 2757, 9297),
    ] {
        supply(engine, client, gem, 1);
        use_at(engine, client, gem, "lg_gemplacerock", (x, z), &[]);
        assert_eq!(
            held(engine, client, gem),
            0,
            "{gem} is placed from {:?}",
            at(engine, client)
        );
    }
    settle(engine, client, 30);
    boxes(engine, client, &[]);
    let book = id(engine, "obj", "book_of_binding");
    act(engine, client, &[], |c| c.op_obj(3, 2765, 9297, book));
    assert_eq!(
        held(engine, client, "book_of_binding"),
        1,
        "the book is taken"
    );

    // Back out, in again by the crevice, through the flames to Ungadulu.
    go(engine, client, 2773, 9341);
    use_loc(
        engine,
        client,
        "goldbowlbless_pure",
        "lqfirewall_straight",
        &[],
    );
    use_npc(engine, client, "book_of_binding", "ungadulu_good", &[]);
    settle(engine, client, 10);
    boxes(engine, client, &[]);
    assert_eq!(stage(engine, client), 11, "the demon is out");
    kill(engine, client, "nezikchened");
    settle(engine, client, 10);
    boxes(engine, client, &[]);
    assert_eq!(stage(engine, client), 12, "the demon is beaten");
    npc_op(
        engine,
        client,
        1,
        "ungadulu_good",
        &[
            "I need to collect some Yommi tree seeds for Gujuo.",
            "Ok, thanks...",
        ],
    );
    assert!(
        held(engine, client, "yommiseeds") >= 3,
        "seeds from Ungadulu"
    );
    combine(engine, client, "yommiseeds", "goldbowlbless_pure", &[]);
    assert_eq!(stage(engine, client), 13, "germinated");
}

fn client_swing(engine: &mut Engine, client: &mut HarnessClient) {
    for _ in 0..30 {
        if !npcs(engine, "gujuo").is_empty() {
            return;
        }
        client.packets();
        op_held(engine, client, 1, "bullroarer");
        settle(engine, client, 8);
        converse(engine, client, &["Ok thanks for your help."], 200);
        settle(engine, client, 10);
    }
}

/// Viyeldi's caves, the totem and the reward.
fn third_part(engine: &mut Engine, client: &mut HarnessClient) {
    // The pool is found fouled.
    go(engine, client, 2838, 2910);
    calm_here(engine, client);
    use_loc(engine, client, "machette", "tall_reeds", &[]);
    use_loc(engine, client, "reed_hollow", "sacred_water", &[]);
    assert_eq!(stage(engine, client), 14, "the pool is dry");
    gujuo(
        engine,
        client,
        &[
            "The water pool has dried up",
            "Where is the source of the spring of pure water?",
            "If I went, could you help me?",
            "Ok thanks for your help.",
        ],
        15,
    );
    drop_all(engine, client, "reed_hollow");

    // The bravery potion.
    supply(engine, client, "ardrigal_sol", 1);
    supply(engine, client, "snake_weed", 1);
    combine(engine, client, "snake_weed", "ardrigal_sol", &[]);
    held_op(
        engine,
        client,
        "bravery_pot",
        &["Yes, I'll bravely drink the bravery potion."],
    );

    // Past the book's room to the magic gate and the winch.
    enter_cave(engine, client);
    let gate = find(engine, client, "lglockpickgatebottoml");
    until(
        engine,
        client,
        "past the ancient gate again",
        |e, c| at(e, c).1 < gate.1,
        |e, c| {
            loc_at(e, c, 2, "lglockpickgatebottoml", gate, &[]);
        },
    );
    for boulder in [
        "mine_test_boulder1",
        "mine_test_boulder2",
        "mine_test_boulder3",
    ] {
        let spot = find(engine, client, boulder);
        for _ in 0..30 {
            if at(engine, client).1 < spot.1 {
                break;
            }
            loc_at(engine, client, 1, boulder, spot, &[]);
        }
    }
    let gate = find(engine, client, "lgstrengthtrialgatel");
    until(
        engine,
        client,
        "through the stiff gate again",
        |e, c| at(e, c).1 < gate.1,
        |e, c| {
            loc_at(
                e,
                c,
                1,
                "lgstrengthtrialgatel",
                gate,
                &["Yes, I'm very strong, I'll force them open."],
            );
        },
    );
    let wall = find(engine, client, "crumbled_wall_low");
    until(
        engine,
        client,
        "over the jagged wall again",
        |e, c| at(e, c).1 < wall.1,
        |e, c| {
            loc_at(e, c, 2, "crumbled_wall_low", wall, &[]);
        },
    );
    let door = find(engine, client, "lgancientwalldoor");
    loc_at(
        engine,
        client,
        1,
        "lgancientwalldoor",
        door,
        &["Yes, I'll go through!"],
    );

    supply(engine, client, "stafforb", 1);
    supply(engine, client, "waterrune", 3000);
    supply(engine, client, "cosmicrune", 300);
    let magic_gate = find(engine, client, "dng_mine_tunnel_right");
    let spell = com("magic:sb29");
    let target = id(engine, "loc", "dng_mine_tunnel_right");
    until(
        engine,
        client,
        "through the magic gate",
        |e, c| at(e, c).1 >= 9318,
        |e, c| {
            act(e, c, &[], |h| {
                h.op_loc_t(
                    magic_gate.0,
                    magic_gate.1,
                    target,
                    spell,
                    u16::MAX,
                    TypeId::NULL,
                )
            });
        },
    );
    supply(engine, client, "rope", 1);
    use_loc(engine, client, "rope", "lg_winchdown_norope", &[]);
    until(
        engine,
        client,
        "down the winch",
        |e, c| at(e, c).1 < 5000,
        |e, c| {
            loc(
                e,
                c,
                1,
                "lg_winchdown_rope",
                &["Yes, I'll shimmy down the rope into possible doom."],
            );
        },
    );
    assert_eq!(stage(engine, client), 16, "in the lower dungeon");

    // The three heroes hold the heart crystal.
    for (hero, piece) in [
        ("san_tojalon", "heartcrystal_sectiona"),
        ("irvig_senay", "heartcrystal_sectionb"),
        ("ranalph_devere", "heartcrystal_sectionc"),
    ] {
        let (_, x, z) = nearest_npc(engine, client, hero);
        go(engine, client, x + 1, z);
        let (dx, dz) = kill(engine, client, hero);
        if held(engine, client, piece) == 0 {
            let obj = id(engine, "obj", piece);
            act(engine, client, &[], |c| c.op_obj(3, dx, dz, obj));
        }
        assert_eq!(held(engine, client, piece), 1, "{piece} from {hero}");
    }
    let (x, z) = find(engine, client, "furnace_legendsquest");
    go(engine, client, x, z - 1);
    for piece in [
        "heartcrystal_sectiona",
        "heartcrystal_sectionb",
        "heartcrystal_sectionc",
    ] {
        use_loc(engine, client, piece, "furnace_legendsquest", &[]);
    }
    assert_eq!(
        held(engine, client, "heartcrystal"),
        1,
        "the heart is smelted"
    );
    use_loc(engine, client, "heartcrystal", "dragons_eye_rock", &[]);
    use_loc(
        engine,
        client,
        "heartcrystal_glow",
        "heart_recess_empty",
        &[],
    );
    assert_eq!(stage(engine, client), 18, "the heart is in the recess");
    loc(engine, client, 1, "legendsquest_force_barrier", &[]);

    // The source, and the spirit's dagger.
    npc_op(
        engine,
        client,
        1,
        "boulder_legends",
        &[
            "Er... me?",
            "Yes, I need it for my quest.",
            "What can I do about that?",
            "I'll do what I must to get the water.",
            "Ok, I'll do it.",
        ],
    );
    settle(engine, client, 10);
    boxes(engine, client, &[]);
    assert_eq!(held(engine, client, "deathdagger"), 1, "the dagger");

    go(engine, client, 2773, 9341);
    use_npc(engine, client, "deathdagger", "ungadulu_good", &[]);
    settle(engine, client, 6);
    boxes(engine, client, &[]);
    assert_eq!(held(engine, client, "holyforce"), 1, "the Holy Force");

    // Back to the spirit: the Holy Force shows the demon.
    go(engine, client, 2421, 4690);
    let (_, x, z) = nearest_npc(engine, client, "boulder_legends");
    go(engine, client, x + 2, z);
    npc_op(engine, client, 1, "boulder_legends", &[]);
    held_op(engine, client, "holyforce", &[]);
    settle(engine, client, 10);
    boxes(engine, client, &[]);
    kill(engine, client, "nezikchened");
    settle(engine, client, 10);
    boxes(engine, client, &[]);
    assert_eq!(stage(engine, client), 22, "beaten at the source");
    npc_op(engine, client, 1, "boulder_legends", &[]);
    use_loc(engine, client, "goldbowlbless_empty", "lgwaterpool", &[]);
    assert_eq!(stage(engine, client), 25, "sacred water");

    // The Yommi tree becomes the totem pole.
    go(engine, client, 2778, 2915);
    supply(engine, client, "rune_axe", 1);
    until(
        engine,
        client,
        "the totem pole",
        |e, c| held(e, c, "thtotempole") == 1,
        |e, c| {
            calm_here(e, c);
            if held(e, c, "yommiseeds_germ") == 0 {
                panic!("the seeds ran out");
            }
            use_at(e, c, "yommiseeds_germ", "fertilesoil", (2778, 2916), &[]);
            for (item, tree) in [
                ("goldbowlbless_pure", "yommitree_sapling"),
                ("rune_axe", "yommitree_adult"),
                ("rune_axe", "yommitree_felled"),
                ("rune_axe", "yommitree_trimmed"),
            ] {
                settle(e, c, 4);
                if e.zones
                    .find_loc(2778, 0, 2916, id(e, "loc", tree))
                    .is_some()
                {
                    use_at(e, c, item, tree, (2778, 2916), &[]);
                }
            }
            if e.zones
                .find_loc(2778, 0, 2916, id(e, "loc", "yommitree_totem"))
                .is_some()
            {
                loc_at(e, c, 1, "yommitree_totem", (2778, 2916), &[]);
            }
        },
    );
    assert_eq!(stage(engine, client), 30, "the totem pole is made");

    // The evil pole, the last fight, and Gujuo's gilded totem.
    go(engine, client, 2851, 2915);
    calm_here(engine, client);
    use_loc(engine, client, "thtotempole", "lg_ord_totem_pole", &[]);
    settle(engine, client, 10);
    boxes(engine, client, &[]);
    for hero in [
        "san_tojalon",
        "irvig_senay",
        "ranalph_devere",
        "nezikchened",
    ] {
        if !npcs(engine, hero).is_empty() && stage(engine, client) < 35 {
            let (_, x, z) = nearest_npc(engine, client, hero);
            if at(engine, client).0.abs_diff(x) < 20 && at(engine, client).1.abs_diff(z) < 20 {
                kill(engine, client, hero);
                settle(engine, client, 10);
                boxes(engine, client, &[]);
            }
        }
    }
    assert_eq!(stage(engine, client), 35, "the demon is beaten for good");
    use_loc(engine, client, "thtotempole", "lg_ord_totem_pole", &[]);
    settle(engine, client, 30);
    boxes(engine, client, &[]);
    assert_eq!(
        held(engine, client, "thtotempolegift"),
        1,
        "the gilded totem"
    );
    assert_eq!(stage(engine, client), 45);

    // Radimus, outside and then in the Main Hall.
    go(engine, client, 2727, 3365);
    use_npc(
        engine,
        client,
        "thtotempolegift",
        "radimus_erkle_multi_1",
        &[],
    );
    assert_eq!(stage(engine, client), 50, "returned to Radimus");
    go(engine, client, 2728, 3369);
    loc(engine, client, 1, "legendsguilddoorl", &[]);
    assert!(
        at(engine, client).1 >= 3373,
        "in the Main Hall: {:?}",
        at(engine, client)
    );
    npc_op(
        engine,
        client,
        1,
        "radimus_erkle_multi_1",
        &[
            "Yes, I'll train now.",
            "* Attack *",
            "* Defence *",
            "* Strength *",
            "* Attack *",
        ],
    );
    settle(engine, client, 20);
    boxes(engine, client, &[]);
    assert_eq!(stage(engine, client), 75, "the quest is complete");
}

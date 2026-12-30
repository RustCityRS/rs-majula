//! Legends' Quest at 647 (`quests/quest_legends`): Lost City's 289 quest on cache 786.
//! This walks its first part, from Radimus to Gujuo's request to free Ungadulu.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::harness::HarnessClient;
use rs_engine::Engine;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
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
    world::hold(client, op, obj, slot);
}

#[test]
fn the_first_part_plays_from_radimus_to_gujuos_request() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("legends_one").expect("login");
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
        assert_eq!(held(engine, &client, "machette"), 1, "the cupboard gives a machete");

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
        assert_eq!(held(engine, &client, "thkaramjamapcomp"), 1, "the map is complete");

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
        world::use_on_npc(&mut client, nid, item, slot);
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
        assert!(stage > asked + 2, "Gujuo asked for Ungadulu: {asked} -> {stage} at {:?}", at(engine, &client));

        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

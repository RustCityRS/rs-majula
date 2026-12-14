//! What Lies Below at 647 (rs-majula-spec 647/quests/what_lies_below.toml): Rat's folder, the
//! five pages, Rat's letter and Surok Magis's wand and diary.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::names::BACKPACK;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());


fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// Moves the player beside npc `name`: its nid.
fn to(engine: &mut Engine, client: &HarnessClient, name: &str) -> u16 {
    let npc = id(engine, "npc", name);
    let (nid, nx, y, nz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == npc)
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
        .unwrap_or_else(|| panic!("a tile beside {name}"));
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.cycle();
    }
    nid
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = id(engine, "varp", "surok_main");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
        & 255
}

fn give(engine: &mut Engine, client: &HarnessClient, items: &[(&str, u32)]) {
    let inv = id(engine, "inv", "inv");
    let ids: Vec<(TypeId, u32)> = items
        .iter()
        .map(|&(n, c)| (id(engine, "obj", n), c))
        .collect();
    let pack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, (o, c)) in ids.into_iter().enumerate() {
        pack.set(slot as u16, o, c);
    }
}

/// Talks to `npc`, answering `answers`, and plays out the rest (the scroll's texts included).
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    answers: &[&str],
) -> Conversation {
    let nid = to(engine, client, npc);
    client.packets();
    talk_to(client, nid);
    let mut talk = converse(engine, client, answers, 400);
    for _ in 0..3 {
        engine.cycle();
        talk.texts
            .extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
    }
    talk
}

fn shows(talk: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(talk.said(line), "2011 shows {line:?}; {:?}", talk.texts);
    }
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    let inv = id(engine, "inv", "inv");
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as u32
}

#[test]
fn what_lies_below_to_the_wand_and_diary() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("wlb_2011").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }

        let t = talk(
            engine,
            &mut client,
            "surok_rat",
            &["Shall I get them back for you?", "Accept Quest"],
        );
        assert_eq!(t.unanswered, None, "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 5, "{:?}", t.texts);
        assert_eq!(held(engine, &client, "surok_rat_emptyfolder"), 1);

        // Five pages into the folder.
        give(
            engine,
            &client,
            &[
                ("surok_rat_emptyfolder", 1),
                ("surok_paper", 1),
                ("surok_paper", 1),
                ("surok_paper", 1),
                ("surok_paper", 1),
                ("surok_paper", 1),
            ],
        );
        let paper = id(engine, "obj", "surok_paper");
        for slot in 1..=5u16 {
            let folder = ["surok_rat_emptyfolder", "surok_rat_halffolder"]
                .into_iter()
                .find(|n| held(engine, &client, n) > 0)
                .unwrap_or("surok_rat_halffolder");
            let f = id(engine, "obj", folder);
            client.if_button_t(BACKPACK, slot, paper, BACKPACK, 0, f);
            for _ in 0..4 {
                engine.cycle();
            }
            client.packets();
        }
        assert_eq!(held(engine, &client, "surok_rat_fullfolder"), 1);

        let t = talk(engine, &mut client, "surok_rat", &[]);
        assert_eq!(stage(engine, &client), 10, "{:?}", t.texts);
        assert_eq!(held(engine, &client, "surok_letter1"), 1);

        let t = talk(engine, &mut client, "luc2_surok", &["Go on, then!"]);
        assert_eq!(stage(engine, &client), 20, "{:?}", t.texts);
        assert_eq!(held(engine, &client, "surok_metalwand"), 1);
        assert_eq!(held(engine, &client, "surok_diary"), 1);
        assert_eq!(engine.script_errors.take().map(|e| e.len()).unwrap_or(0), 0);
    });
}

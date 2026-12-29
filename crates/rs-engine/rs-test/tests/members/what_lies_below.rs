//! What Lies Below at 647 (rs-majula-spec 647/quests/what_lies_below.toml): Rat's folder, the
//! five pages, Rat's letter and Surok Magis's wand and diary.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::server::messages;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const RUNECRAFT: usize = 20;
/// View on the quest list's row (questlist_v4:quests), this quest's row and the journal's qj1.
const QUEST_LIST: i32 = 190 << 16 | 18;
const QUEST_ROW: i32 = 121;
const JOURNAL_LINE_1: u32 = 275 << 16 | 16;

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
fn to(engine: &mut Engine, client: &HarnessClient, name: &str) -> Nid {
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
        engine.tick();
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
        engine.tick();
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
        .total(o)
}

/// The journal's text once View is clicked on the quest's row, its colour tags taken off.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(QUEST_ROW);
    client.packets();
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    let mut plain = String::new();
    for line in 0..40 {
        let text = texts
            .iter()
            .find(|(c, _)| *c == JOURNAL_LINE_1 + line)
            .map_or("", |(_, t)| t.as_str());
        let mut tag = false;
        for ch in text.chars() {
            match ch {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => plain.push(ch),
                _ => {}
            }
        }
        plain.push(' ');
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn reads(engine: &mut Engine, client: &mut HarnessClient, lines: &[&str]) {
    let journal = journal(engine, client);
    for line in lines {
        assert!(journal.contains(line), "journal shows {line:?}: {journal}");
    }
}

#[test]
fn what_lies_below_to_the_wand_and_diary() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient = engine.harness_login_returning("wlb_2011").expect("login");
        for _ in 0..10 {
            engine.tick();
        }

        // Without 35 Runecraft and Rune Mysteries the quest is not offered.
        let t = talk(engine, &mut client, "surok_rat", &[]);
        assert_eq!(t.unanswered, None, "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 0, "{:?}", t.texts);
        reads(
            engine,
            &mut client,
            &[
                "on the road south of Varrock.",
                "Have level 35 Runecrafting.",
            ],
        );
        let mysteries = id(engine, "varp", "runemysteries");
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[RUNECRAFT] = 35;
        player.stats.base_levels[RUNECRAFT] = 35;
        player.vars.set(mysteries.g2(), VarValue::Int(6));

        let t = talk(
            engine,
            &mut client,
            "surok_rat",
            &[
                "Shall I get them back for you?",
                "Of course! Tell me what you need me to do.",
            ],
        );
        assert_eq!(t.unanswered, None, "{:?}", t.texts);
        shows(&t, &["When you find all 5 pages"]);
        reads(
            engine,
            &mut client,
            &["I need to kill outlaws west of Varrock"],
        );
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
            let mut said = Vec::new();
            for _ in 0..4 {
                engine.tick();
                said.extend(messages(&client.packets()).into_iter().map(|(_, _, t)| t));
            }
            if slot == 5 {
                for line in ["You add the page to", "You add the last page to"] {
                    assert!(said.iter().any(|m| m.starts_with(line)), "{line}: {said:?}");
                }
            }
        }
        assert_eq!(held(engine, &client, "surok_rat_fullfolder"), 1);

        let t = talk(engine, &mut client, "surok_rat", &[]);
        assert_eq!(stage(engine, &client), 10, "{:?}", t.texts);
        assert_eq!(held(engine, &client, "surok_letter1"), 1);
        shows(&t, &["Take it to a wizard named Surok Magis"]);
        reads(
            engine,
            &mut client,
            &["I need to deliver Rat's letter to Surok Magis in Varrock."],
        );

        let t = talk(engine, &mut client, "luc2_surok", &["Go on, then!"]);
        assert_eq!(stage(engine, &client), 20, "{:?}", t.texts);
        assert_eq!(held(engine, &client, "surok_metalwand"), 1);
        assert_eq!(held(engine, &client, "surok_diary"), 1);
        shows(
            &t,
            &[
                "Of all the luck!",
                "I have also given you a copy of a diary",
            ],
        );
        reads(
            engine,
            &mut client,
            &["I need to infuse the metal wand with chaos runes at the Chaos Altar."],
        );
    });
}

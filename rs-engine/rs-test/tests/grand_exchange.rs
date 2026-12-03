//! The Grand Exchange's people and windows at 647 (May 2011): its clerks,
//! the Grand Exchange Tutor, and every banker's and booth's Collect.
//!
//! - A banker's Collect (op4) and a booth's Collect (op3) open the
//!   collection box (stockcollect, 109), and each offer's box goes to the
//!   client (invs `stockmarket_collect0`-`5`, enum 1079).
//! - A clerk's Exchange (op3) opens the exchange (stockmarket, 105) on the
//!   summary of the six offers (varp 1112 at -1, clientscript 621), and
//!   History (op4) the trade history (exchange_history, 643).
//! - Until the player has had the lesson from Brugsen Bursen or the Tutor,
//!   a clerk sends them to one of the two (wiki "Brugsen Bursen", 2011-05-18:
//!   "Players must first talk to him or the Grand Exchange tutor before they
//!   are able to use the Grand Exchange.").
//! - The clerks' and the Tutor's lines are 2010-11's, from dated recordings
//!   (S0MnrJ9S0Wk 2010-01-23, M4Sl3DsTtio 2010-05-20, 3jpEBIaiRms 2010-08-16,
//!   QQIu-18wID8 2011-01-08), as each box broke them.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_engine::stockmarket::{SELL, StockOffer, StockSlot, status};
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{com, iface};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{Conversation, converse, explore};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// Varp 1117, `exchange_tutorial`: 1 once the player has had the lesson.
const EXCHANGE_TUTORIAL: u16 = 1117;

const COAL: u16 = 453;
const COINS: u16 = 995;

/// The Grand Exchange's middle, between its four clerks (n49_54: clerks at
/// 3164-3165, 3488 and 3491; bankers at 3163 and 3166, 3489-3490).
const GE: (u16, u16) = (3164, 3489);

/// A sell offer of 1,000 coal at 228 gp, 400 sold: 91,200 gp wait in its box.
fn selling_coal() -> StockSlot {
    StockSlot {
        offer: Some(StockOffer {
            state: status::IN_PROGRESS | SELL,
            obj: COAL,
            price: 228,
            count: 1000,
            completed_count: 400,
            completed_gold: 91_200,
            seq: 7,
        }),
        collect: [Some((COINS, 91_200)), None],
    }
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<(u16, Vec<u8>)> {
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.cycle();
        packets.extend(client.packets());
    }
    packets
}

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

fn inv(engine: &Engine, name: &str) -> i32 {
    engine
        .cache
        .invs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no inv {name}"))
        .id
        .g2() as i32
}

/// The spawn of npc `name` nearest to the Grand Exchange's middle: its nid
/// and tile.
fn npc_near_ge(engine: &Engine, name: &str) -> (u16, u16, u16) {
    let id = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("npc.pack names {name}"))
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .min_by_key(|&(_, x, z)| x.abs_diff(GE.0) as u32 + z.abs_diff(GE.1) as u32)
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

/// A walkable tile `d` tiles straight out from (x, z), on the side away
/// from the Grand Exchange's middle first.
fn out_from(x: u16, z: u16, d: u16) -> (u16, u16) {
    let away_x: i32 = if x >= GE.0 { 1 } else { -1 };
    let away_z: i32 = if z >= GE.1 { 1 } else { -1 };
    [(0, away_z), (away_x, 0), (0, -away_z), (-away_x, 0)]
        .into_iter()
        .map(|(dx, dz)| {
            (
                (x as i32 + dx * d as i32) as u16,
                (z as i32 + dz * d as i32) as u16,
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile {d} out from ({x}, {z})"))
}

/// A player at the Grand Exchange who has (`lesson`) or has not had the
/// lesson, with `slots` in their save.
fn at_ge(
    engine: &mut Engine,
    name: &str,
    lesson: bool,
    slots: &[(usize, StockSlot)],
) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_stockmarket(name, slots)
        .expect("login");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(EXCHANGE_TUTORIAL, VarValue::Int(lesson as i32));
    engine.harness_telejump(client.pid, GE.0, 0, GE.1 - 4);
    ticks(engine, &mut client, 3);
    let _ = engine.script_errors.take();
    client
}

/// Stands the player 2 tiles out from npc `name` (across the counter) and
/// uses its op `op`; returns what the client was sent.
fn op_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    op: u8,
) -> Vec<(u16, Vec<u8>)> {
    let (nid, x, z) = npc_near_ge(engine, name);
    let (sx, sz) = out_from(x, z, 2);
    engine.harness_telejump(client.pid, sx, 0, sz);
    ticks(engine, client, 2);
    client.op_npc(op, nid);
    ticks(engine, client, 4)
}

fn is_open(engine: &Engine, client: &HarnessClient, name: &str) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface(name))
}

/// An inv sent whole: its id, and each slot's (obj, count).
type SentInv = (i32, Vec<Option<(i32, i32)>>);

/// The collection boxes sent whole.
fn boxes_sent(engine: &Engine, packets: &[(u16, Vec<u8>)]) -> Vec<SentInv> {
    let ids: Vec<i32> = (0..6)
        .map(|n| inv(engine, &format!("stockmarket_collect{n}")))
        .collect();
    server::invs(packets)
        .into_iter()
        .filter(|i| ids.contains(&i.inv))
        .map(|i| (i.inv, i.slots))
        .collect()
}

fn assert_all_boxes_sent(engine: &Engine, packets: &[(u16, Vec<u8>)]) {
    let sent = boxes_sent(engine, packets);
    for n in 0..6 {
        let id = inv(engine, &format!("stockmarket_collect{n}"));
        assert!(
            sent.iter().any(|(i, _)| *i == id),
            "offer {n}'s box (inv {id}) sent; sent {sent:?}"
        );
    }
    let coal = inv(engine, "stockmarket_collect1");
    assert!(
        sent.contains(&(coal, vec![Some((COINS as i32, 91_200)), None])),
        "offer 1's box holds the coal's 91,200 gp; sent {sent:?}"
    );
}

/// OPLOC3 (Collect, on a booth) as 647's client sends it: x g2_alt2, ctrl
/// g1_alt3, z g2_alt1, loc g2 (rs-protocol `oploc3.rs`; the harness sends
/// only OPLOC1 and 2).
fn op_loc3(client: &mut HarnessClient, x: u16, z: u16, loc: u16) {
    let mut buf = rs_io::Packet::new(7);
    buf.p2_alt2(x);
    buf.p1_alt3(0);
    buf.p2_alt1(z);
    buf.p2(loc);
    client.send(ClientProt::OpLoc3, &buf.data[..7]);
}

fn no_script_errors(engine: &mut Engine) {
    let errors: Vec<String> = engine
        .script_errors
        .take()
        .into_iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(errors.is_empty(), "script errors: {errors:?}");
}

#[test]
fn a_bankers_collect_opens_the_collection_box() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "gecollect", false, &[(1, selling_coal())]);
        let packets = op_npc(engine, &mut client, "banker1", 4);
        assert!(
            is_open(engine, &client, "stockcollect"),
            "the collection box is open"
        );
        assert!(!is_open(engine, &client, "bank_v2_main"), "not the bank");
        assert_all_boxes_sent(engine, &packets);
        no_script_errors(engine);
    });
}

#[test]
fn a_booths_collect_opens_the_collection_box() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "geboothcollect", false, &[(1, selling_coal())]);
        // Lumbridge castle's top-floor bank: a 2011 booth (36786), reached
        // from either side (its forceapproach).
        let (loc, level, x, z) = (36786u16, 2u8, 3208u16, 3221u16);
        let mut packets = Vec::new();
        for (dx, dz) in [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)] {
            engine.harness_telejump(
                client.pid,
                (x as i32 + dx) as u16,
                level,
                (z as i32 + dz) as u16,
            );
            ticks(engine, &mut client, 2);
            op_loc3(&mut client, x, z, loc);
            packets = ticks(engine, &mut client, 4);
            if is_open(engine, &client, "stockcollect") {
                break;
            }
        }
        assert!(
            is_open(engine, &client, "stockcollect"),
            "the collection box is open"
        );
        assert_all_boxes_sent(engine, &packets);
        no_script_errors(engine);
    });
}

#[test]
fn a_clerks_exchange_opens_the_exchange_on_its_summary() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "geexchange", true, &[(1, selling_coal())]);
        let packets = op_npc(engine, &mut client, "grand_exchange_clerk", 3);
        assert!(
            is_open(engine, &client, "stockmarket"),
            "the exchange is open"
        );
        let varps = server::varps(&packets);
        assert!(
            varps.contains(&(1112, -1)),
            "no offer looked at: the summary; sent {varps:?}"
        );
        assert!(
            varps.contains(&(1113, -1)),
            "no kind of new offer chosen; sent {varps:?}"
        );
        assert_all_boxes_sent(engine, &packets);
        no_script_errors(engine);
    });
}

#[test]
fn each_window_sends_the_boxes_again_when_it_reopens() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "gereopen", true, &[(1, selling_coal())]);
        op_npc(engine, &mut client, "grand_exchange_clerk", 3);
        assert!(is_open(engine, &client, "stockmarket"));
        engine.harness_close_modal(client.pid);
        ticks(engine, &mut client, 2);
        let packets = op_npc(engine, &mut client, "banker1", 4);
        assert!(is_open(engine, &client, "stockcollect"));
        assert_all_boxes_sent(engine, &packets);
        no_script_errors(engine);
    });
}

#[test]
fn a_clerks_history_opens_the_trade_history() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "gehistory", true, &[]);
        op_npc(engine, &mut client, "grand_exchange_clerk_6529", 4);
        assert!(
            is_open(engine, &client, "exchange_history"),
            "the history is open"
        );
        no_script_errors(engine);
    });
}

#[test]
fn every_clerk_sends_a_player_without_the_lesson_to_brugsen_or_the_tutor() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for clerk in [
            "grand_exchange_clerk",
            "grand_exchange_clerk_6529",
            "grand_exchange_clerk_6530",
            "grand_exchange_clerk_6531",
        ] {
            for op in [1, 3, 4] {
                let mut client = at_ge(engine, "genolesson", false, &[]);
                op_npc(engine, &mut client, clerk, op);
                for window in ["stockmarket", "stockcollect", "exchange_history"] {
                    assert!(
                        !is_open(engine, &client, window),
                        "{clerk} op{op}: no {window} before the lesson"
                    );
                }
                let player = engine.harness_player(client.pid).unwrap();
                assert!(
                    (241..=244).any(|i| player.is_interface_open(i)),
                    "{clerk} op{op}: the clerk speaks"
                );
                no_script_errors(engine);
            }
        }
    });
}

/// Talks to npc `name` from `d` tiles out and answers with `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    d: u16,
    choices: &[&str],
) -> Conversation {
    let (nid, x, z) = npc_near_ge(engine, name);
    let (sx, sz) = out_from(x, z, d);
    engine.harness_telejump(client.pid, sx, 0, sz);
    ticks(engine, client, 2);
    client.op_npc(1, nid);
    converse(engine, client, choices, 120)
}

fn had_lesson(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(EXCHANGE_TUTORIAL)
        .as_int()
}

/// Each line a chat box showed, in order, with its wrap.
fn lines(talk: &Conversation) -> Vec<&str> {
    talk.texts.iter().map(String::as_str).collect()
}

fn said_in_order(talk: &Conversation, expected: &[&str]) {
    let all = lines(talk);
    let mut from = 0;
    for want in expected {
        let at = all[from..]
            .iter()
            .position(|l| l == want)
            .unwrap_or_else(|| panic!("{want:?} after line {from}; said {all:#?}"));
        from += at + 1;
    }
}

/// The lesson's lines as 2010's boxes wrapped them (S0MnrJ9S0Wk @ 46-52,
/// 2010-01-23): "Step N:" is in the speaker's name's colour.
const LESSON: &[&str] = &[
    "The building you see here is the Grand Exchange. You",
    "can simply tell us what you want to buy or sell and for",
    "how much, and we'll pair you up with another player",
    "and make the trade for you!",
    "Buying and selling is done in a very similar way. Let",
    "me describe it in five steps.",
    "<col=800000>Step 1:</col> You decide what to buy or sell and come here",
    "with the items to sell or the money to buy with.",
    "<col=800000>Step 2:</col> Speak with one of the clerks, behind the desk in",
    "the middle of the building and they will guide you",
    "through placing the bid and the finer details of what you",
    "are looking for.",
    "<col=800000>Step 3:</col> The clerks will take the items or money off you",
    "and look for someone to complete the trade.",
    "<col=800000>Step 4:</col> You then need to wait perhaps a matter of",
    "moments or maybe days until someone is looking for",
    "what you have offered.",
    "<col=800000>Step 5:</col> When the trade is complete, we will let you",
    "know with a message and you can pick up your",
    "winnings by talking to the clerks or by visiting any",
    "banker in RuneScape.",
    "There's a lot more information about the Grand",
    "Exchange, all of which you can find out from Brugsen",
    "Bursen, the guy with the megaphone. I would suggest",
    "you speak to him to fully get to grips with the Grand",
    // Its own box (S0MnrJ9S0Wk @ 52.0; 3jpEBIaiRms @ 114).
    "Exchange. Good luck!",
];

#[test]
fn the_clerks_lesson_first_line_breaks_as_2010s_boxes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "genolessonbox", false, &[]);
        let (nid, x, z) = npc_near_ge(engine, "grand_exchange_clerk");
        let (sx, sz) = out_from(x, z, 2);
        engine.harness_telejump(client.pid, sx, 0, sz);
        ticks(engine, &mut client, 2);
        client.op_npc(3, nid);
        let said = converse(engine, &mut client, &[], 60);
        // S0MnrJ9S0Wk @ 19.5-27.5 (2010-01-23): four lines, then the
        // sentence's end in a box of its own.
        said_in_order(
            &said,
            &[
                "Excuse me, sir, but may I ask you to speak with",
                "Brugsen Bursen or the Grand Exchange Tutor near",
                "the entrance for a lesson. Brugsen will give an",
                "interesting, complete lesson on the Grand Exchange and",
                "the Tutor will give a smaller, plain lesson.",
            ],
        );
        assert!(!is_open(engine, &client, "stockmarket"));
        no_script_errors(engine);
    });
}

#[test]
fn the_tutors_lesson_lets_the_player_use_the_exchange() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "gelesson", false, &[(1, selling_coal())]);
        let said = talk(
            engine,
            &mut client,
            "exchange_tutor",
            1,
            &["I want the basics from you."],
        );
        assert_eq!(said.unanswered, None, "every choice answered");
        // S0MnrJ9S0Wk @ 38.6-45.6 (2010-01-23): the player speaks first.
        let mut expected = vec![
            "Can you teach me about the grand exchange?",
            "I most certainly can, but you'll get more complete and",
            "entertaining information if you speak with Brugsen",
            "Bursen who is standing to my side.",
            "I want the basics from you.",
            "I like entertainment, I shall go speak with Brugsen.",
            "I'm not interested in either!",
            "I want the basics from you.",
            "Let's begin, then.",
        ];
        expected.extend_from_slice(LESSON);
        said_in_order(&said, &expected);
        assert_eq!(had_lesson(engine, &client), 1, "the lesson is had");
        no_script_errors(engine);

        let packets = op_npc(engine, &mut client, "grand_exchange_clerk_6530", 3);
        assert!(
            is_open(engine, &client, "stockmarket"),
            "after the lesson, Exchange opens the exchange"
        );
        assert_all_boxes_sent(engine, &packets);
        no_script_errors(engine);
    });
}

#[test]
fn the_tutor_teaches_again_after_the_lesson() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "gelessonagain", true, &[]);
        let said = talk(
            engine,
            &mut client,
            "exchange_tutor",
            1,
            &["Can you teach me about the Grand Exchange again?"],
        );
        // 3jpEBIaiRms @ 95.5-114 (2010-08-16).
        let mut expected = vec![
            "How can I help?",
            "Can you teach me about the Grand Exchange again?",
            "Where can I find out more info?",
            "I'm okay thanks.",
            "Can you teach me about the Grand Exchange again?",
            "Of course.",
        ];
        expected.extend_from_slice(LESSON);
        said_in_order(&said, &expected);
        assert_eq!(had_lesson(engine, &client), 1);
        no_script_errors(engine);
    });
}

#[test]
fn a_clerks_talk_to_offers_2010_11s_five_options() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "geclerktalk", true, &[]);
        let said = talk(engine, &mut client, "grand_exchange_clerk_6531", 2, &[]);
        // UK2KVL9KY @ 109-112 (2010-02-25); QQIu-18wID8 @ 247-258
        // (2011-01-08); M4Sl3DsTtio @ 57 (2010-05-20).
        said_in_order(
            &said,
            &["Hi there.", "Good day to you, sir. How can I help?"],
        );
        assert_eq!(
            said.unanswered,
            Some(vec![
                "I want to access the Grand Exchange, please.".to_owned(),
                "I want to collect my items.".to_owned(),
                "Can I see a history of my offers?".to_owned(),
                "Can you help me with item sets?".to_owned(),
                "I'm fine, actually.".to_owned(),
            ])
        );
        no_script_errors(engine);
    });
}

#[test]
fn a_clerks_talk_to_opens_each_window() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (choice, reply, window) in [
            (
                "I want to access the Grand Exchange, please.",
                Some("Only too happy to help you, sir."),
                "stockmarket",
            ),
            (
                "I want to collect my items.",
                Some("As you wish, sir."),
                "stockcollect",
            ),
            (
                "Can I see a history of my offers?",
                None,
                "exchange_history",
            ),
        ] {
            let mut client = at_ge(engine, "geclerkwindows", true, &[(1, selling_coal())]);
            let said = talk(engine, &mut client, "grand_exchange_clerk", 2, &[choice]);
            let mut expected = vec![choice];
            expected.extend(reply);
            said_in_order(&said, &expected);
            assert!(is_open(engine, &client, window), "{choice}: {window} opens");
            if window != "exchange_history" {
                assert_all_boxes_sent(engine, &said.packets);
            }
            no_script_errors(engine);
        }
    });
}

#[test]
fn the_collection_box_is_titled_as_2011s() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "gecollecttitle", false, &[]);
        let packets = op_npc(engine, &mut client, "banker2", 4);
        let title = com("stockcollect:title");
        // 07PHniIaNZc @ 108 (2011-01-20); M4Sl3DsTtio @ 244 (2010-05-20).
        assert!(
            server::settexts(&packets)
                .contains(&(title, "Grand Exchange - Collection Box".to_owned())),
            "sent {:?}",
            server::settexts(&packets)
        );
    });
}

#[test]
fn the_history_has_no_placeholder_rows() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "gehistoryrows", true, &[]);
        let packets = op_npc(engine, &mut client, "grand_exchange_clerk", 4);
        let texts = server::settexts(&packets);
        for row in 1..=5 {
            for cell in [
                format!("exchange_history:history_{row}_type"),
                format!("exchange_history:history_{row}_name"),
                format!("exchange_history:com_{}", 29 + row),
                format!("exchange_history:com_{}", 39 + row),
            ] {
                assert!(
                    texts.contains(&(com(&cell), String::new())),
                    "{cell} emptied; sent {texts:?}"
                );
            }
        }
        no_script_errors(engine);
    });
}

#[test]
fn every_way_through_the_tutor_and_the_clerks_talk_ends_cleanly() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (npc, d, lesson) in [
            ("exchange_tutor", 1, false),
            ("exchange_tutor", 1, true),
            ("grand_exchange_clerk", 2, true),
            ("grand_exchange_clerk", 2, false),
        ] {
            let _ = engine.script_errors.take();
            let branches = explore(
                engine,
                |engine| {
                    let mut client = at_ge(engine, "gebranches", lesson, &[]);
                    let (nid, x, z) = npc_near_ge(engine, npc);
                    let (sx, sz) = out_from(x, z, d);
                    engine.harness_telejump(client.pid, sx, 0, sz);
                    ticks(engine, &mut client, 2);
                    client.op_npc(1, nid);
                    client
                },
                24,
            );
            no_script_errors(engine);
            assert!(!branches.is_empty(), "{npc} (lesson {lesson}) talks");
            for branch in &branches {
                assert!(
                    !branch.conversation.texts.is_empty(),
                    "{npc} (lesson {lesson}), path {:?}: nothing said",
                    branch.path
                );
            }
        }
    });
}

#[test]
fn the_lesson_is_kept_in_varp_1117() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert_eq!(varp(engine, "exchange_tutorial"), EXCHANGE_TUTORIAL);
        for name in ["stockmarket:title", "stockcollect:title"] {
            assert!(com(name) > 0, "{name}");
        }
    });
}

/// The Grand Exchange's guide prices, as the database sends them when the
/// world connects: 2011-05-12's (migration 0053). A note has its obj's
/// price; coins, which are not on the exchange, have none.
#[test]
fn a_note_has_its_objs_guide_price() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        engine.harness_stockmarket_prices(&[(COAL, 214), (1333, 15_300)]);
        let obj = |n: u16| rs_ver::TypeId::new(n);
        assert_eq!(engine.guide_price(obj(COAL)), Some(214), "coal");
        assert_eq!(engine.guide_price(obj(454)), Some(214), "noted coal");
        assert_eq!(
            engine.guide_price(obj(1334)),
            Some(15_300),
            "a noted rune scimitar"
        );
        assert_eq!(engine.guide_price(obj(COINS)), None, "coins");

        // A reconnect's prices replace the last.
        engine.harness_stockmarket_prices(&[(COAL, 228)]);
        assert_eq!(engine.guide_price(obj(COAL)), Some(228));
        assert_eq!(engine.guide_price(obj(1333)), None);
    });
}

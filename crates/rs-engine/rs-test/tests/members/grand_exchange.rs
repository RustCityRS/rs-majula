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
//! - Making and aborting offers: Buy opens 2011's item search, Sell the
//!   backpack beside the window; the page's buttons set varps 1109-1113 as
//!   2011's client's own scripts do; Confirm takes the coins or the objs and
//!   places the offer, which is submitted for a tick, then trades; Abort puts
//!   what was not traded in the offer's box. A free player has two boxes.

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
use rs_util::Nid;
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
        engine.tick();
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
fn npc_near_ge(engine: &Engine, name: &str) -> (Nid, u16, u16) {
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
    arrive(engine, name, lesson, slots)
}

/// [`at_ge`] for one more player, the world as it is.
fn arrive(
    engine: &mut Engine,
    name: &str,
    lesson: bool,
    slots: &[(usize, StockSlot)],
) -> HarnessClient {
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
fn the_collection_box_is_titled_as_may_2011s() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "gecollecttitle", false, &[]);
        let packets = op_npc(engine, &mut client, "banker2", 4);
        let title = com("stockcollect:title");
        // The cache's own title, " Collection Box": "Collection Box" in May
        // 2011 (3ussM7P1j00 @ 398.2, 2011-05-13). "Grand Exchange -
        // Collection Box" is January 2011's and earlier.
        assert!(
            !server::settexts(&packets).iter().any(|(c, _)| *c == title),
            "the title is left as the cache has it; sent {:?}",
            server::settexts(&packets)
        );
        let source = std::fs::read_to_string(format!(
            "{}/interfaces/stockcollect.if3",
            rs_pack::CONTENT_DIR
        ))
        .expect("stockcollect.if3");
        let cache_title = source
            .split("\n[title]\n")
            .nth(1)
            .and_then(|com| com.lines().find_map(|l| l.strip_prefix("text=")));
        assert_eq!(cache_title, Some(" Collection Box"));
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

// Making and aborting offers (PR 4). The window draws itself from varps
// 1109 (obj), 1110 (quantity), 1111 (price), 1112 (the offer looked at),
// 1113 (0 buy, 1 sell, -1 none) and 1114 (guide price): each button sets
// them as its clientscript does (stockmarket_offers.rs2).

const NOTED_COAL: u16 = 454;
const COAL_GUIDE: i32 = 214;
const OBJ: u16 = 1109;
const COUNT: u16 = 1110;
const PRICE: u16 = 1111;
const LOOKED_AT: u16 = 1112;
const KIND: u16 = 1113;
const GUIDE: u16 = 1114;
const ABORT_ACK: &str =
    "Abort request acknowledged. Please be aware that your offer may have already been completed.";

/// A player (a member, or not) at the exchange, its summary open, with
/// `held` in their backpack's first slots and `slots` saved; coal's guide
/// price is 214 gp.
fn exchange(
    engine: &mut Engine,
    name: &str,
    member: bool,
    held: &[(u16, i32)],
    slots: &[(usize, StockSlot)],
) -> HarnessClient {
    let client = at_ge(engine, name, true, slots);
    open_exchange(engine, client, member, held)
}

/// [`exchange`] for one more player, the world as it is.
fn exchange_too(
    engine: &mut Engine,
    name: &str,
    member: bool,
    held: &[(u16, i32)],
) -> HarnessClient {
    let client = arrive(engine, name, true, &[]);
    open_exchange(engine, client, member, held)
}

fn open_exchange(
    engine: &mut Engine,
    mut client: HarnessClient,
    member: bool,
    held: &[(u16, i32)],
) -> HarnessClient {
    engine.harness_stockmarket_prices(&[(COAL, COAL_GUIDE)]);
    let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.is_member = member;
    for (slot, &(obj, count)) in held.iter().enumerate() {
        player
            .invs
            .get_mut(&backpack)
            .unwrap()
            .set(slot as u16, rs_ver::TypeId::new(obj), count as u32);
    }
    op_npc(engine, &mut client, "grand_exchange_clerk", 3);
    assert!(
        is_open(engine, &client, "stockmarket"),
        "the exchange is open"
    );
    no_script_errors(engine);
    client
}

/// Op `op` on the exchange's component `name`, then a tick.
fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    op: u8,
) -> Vec<(u16, Vec<u8>)> {
    client.if_button(
        op,
        com(&format!("stockmarket:{name}")),
        0xFFFF,
        rs_ver::TypeId::NULL,
    );
    ticks(engine, client, 1)
}

/// The obj picked in the item search (RESUME_P_OBJDIALOG), then a tick.
fn pick(engine: &mut Engine, client: &mut HarnessClient, obj: u16) -> Vec<(u16, Vec<u8>)> {
    let mut buf = rs_io::Packet::new(2);
    buf.p2(obj);
    client.send(ClientProt::ResumePObjDialog, &buf.data[..2]);
    ticks(engine, client, 1)
}

fn var(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

/// Varps 1109-1113 as (obj, quantity, price, looked at, kind).
fn page(engine: &Engine, client: &HarnessClient) -> (i32, i32, i32, i32, i32) {
    (
        var(engine, client, OBJ),
        var(engine, client, COUNT),
        var(engine, client, PRICE),
        var(engine, client, LOOKED_AT),
        var(engine, client, KIND),
    )
}

/// How many of `obj` the backpack holds.
fn held(engine: &Engine, client: &HarnessClient, obj: u16) -> i32 {
    let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&backpack)
        .unwrap()
        .total(rs_ver::TypeId::new(obj)) as i32
}

fn game_messages(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, text)| text)
        .collect()
}

/// Clientscripts, by their cache ids (clientscript.pack).
const MESLAYER_MODE7: i32 = 108;
const INTERFACE_INV_INIT_BIG: i32 = 150;
const OBJDIALOG_RESET: i32 = 570;

/// The texts of every RUNCLIENTSCRIPT `id` sent.
fn script_texts(packets: &[(u16, Vec<u8>)], id: i32) -> Vec<String> {
    server::scripts(packets)
        .into_iter()
        .filter(|(script, _)| *script == id)
        .flat_map(|(_, args)| {
            args.into_iter().filter_map(|arg| match arg {
                server::Arg::Str(s) => Some(s),
                _ => None,
            })
        })
        .collect()
}

fn buying_coal() -> StockSlot {
    StockSlot {
        offer: Some(StockOffer {
            state: status::IN_PROGRESS,
            obj: COAL,
            price: 200,
            count: 100,
            completed_count: 30,
            completed_gold: 6_000,
            seq: 9,
        }),
        collect: [Some((COAL, 30)), None],
    }
}

/// Buy opens 2011's item search; the obj picked comes with its guide price;
/// Confirm takes the coins, places the offer and goes back to the summary.
/// The box is being submitted (status 1) for a tick, then trades (status 2),
/// and the save carries it.
#[test]
fn a_buy_offer_takes_the_coins_and_trades_from_the_next_tick() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = exchange(engine, "gebuy", true, &[(COINS, 10_000)], &[]);

        let packets = click(engine, &mut client, "choosebuy0", 1);
        assert_eq!(
            page(engine, &client),
            (-1, 0, 1, 0, 0),
            "a new buy offer in box 1"
        );
        assert_eq!(
            script_texts(&packets, OBJDIALOG_RESET),
            ["Grand Exchange Item Search"]
        );
        let search = server::subs(&packets);
        assert!(
            search.contains(&(iface("objdialog"), com("chattop:mes_layer_large"))),
            "the search fills the chatbox's large message layer; opened {search:?}"
        );

        let packets = pick(engine, &mut client, COAL);
        assert_eq!(var(engine, &client, GUIDE), COAL_GUIDE);
        assert_eq!(page(engine, &client), (COAL as i32, 0, COAL_GUIDE, 0, 0));
        let desc = com("stockmarket:offeritem_desc");
        assert!(
            server::settexts(&packets)
                .iter()
                .any(|(c, t)| *c == desc && !t.is_empty()),
            "the page shows coal's examine text"
        );

        click(engine, &mut client, "offercount_10", 1);
        let packets = click(engine, &mut client, "makeofferbutton", 1);
        assert!(
            game_messages(&packets).is_empty(),
            "no chat message on confirm"
        );
        assert_eq!(held(engine, &client, COINS), 10_000 - 10 * COAL_GUIDE);
        assert_eq!(
            page(engine, &client),
            (-1, 10, COAL_GUIDE, -1, -1),
            "the summary"
        );
        let placed = engine.harness_stockmarket(client.pid)[0]
            .offer
            .expect("an offer");
        assert_eq!(
            (
                placed.state,
                placed.obj,
                placed.count,
                placed.price,
                placed.completed_count
            ),
            (status::ADDING, COAL, 10, COAL_GUIDE, 0),
            "submitting"
        );
        let sent = server::stockmarket_slots(&packets);
        assert!(
            sent.iter()
                .any(|s| s.slot == 0 && s.offer.is_some_and(|o| o.flags == 1)),
            "box 1 sent as submitting; sent {sent:?}"
        );

        let packets = ticks(engine, &mut client, 1);
        let trading = engine.harness_stockmarket(client.pid)[0].offer.unwrap();
        assert_eq!(trading.state, status::IN_PROGRESS, "trading a tick later");
        let sent = server::stockmarket_slots(&packets);
        assert!(
            sent.iter()
                .any(|s| s.slot == 0 && s.offer.is_some_and(|o| o.flags == 2)),
            "box 1 sent as trading; sent {sent:?}"
        );
        let (row, file) = engine.harness_saved_stockmarket(client.pid).unwrap();
        assert_eq!(row[0].offer.unwrap().state, status::IN_PROGRESS);
        assert_eq!(file[0].offer.unwrap().state, status::IN_PROGRESS);
        no_script_errors(engine);
    });
}

/// Sell shows the backpack beside the window with one option, Offer. An
/// offered note gives its obj, the stack's quantity and the guide price; ALL
/// counts the objs and their notes; Confirm takes the objs, then the notes,
/// and closes the backpack panel.
#[test]
fn a_sell_offer_takes_the_objs_then_their_notes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let held_at_start = [(COAL, 1), (COAL, 1), (COAL, 1), (NOTED_COAL, 5)];
        let mut client = exchange(engine, "gesell", true, &held_at_start, &[]);

        let packets = click(engine, &mut client, "choosesell1", 1);
        assert_eq!(
            page(engine, &client),
            (-1, 0, 1, 1, 1),
            "a new sell offer in box 2"
        );
        let side_parent = server::subs(&packets)
            .into_iter()
            .find(|&(sub, _)| sub == iface("stockside"))
            .map(|(_, parent)| parent)
            .expect("the backpack panel opens");
        let side = com("stockside:inventory_layer");
        assert!(
            server::events(&packets)
                .iter()
                .any(|&(c, from, to, events)| c == side
                    && (from, to) == (0, 27)
                    && events & 0x2 != 0),
            "its 28 objs have op1"
        );
        assert_eq!(
            script_texts(&packets, INTERFACE_INV_INIT_BIG),
            ["Offer", "", "", "", "", "", "", "", ""],
            "one option, Offer"
        );

        client.if_button(1, side, 3, rs_ver::TypeId::new(NOTED_COAL));
        ticks(engine, &mut client, 1);
        assert_eq!(page(engine, &client), (COAL as i32, 5, COAL_GUIDE, 1, 1));

        click(engine, &mut client, "offercount_1000", 1);
        assert_eq!(var(engine, &client, COUNT), 8, "ALL: 3 coal and 5 noted");

        let packets = click(engine, &mut client, "makeofferbutton", 1);
        assert_eq!(held(engine, &client, COAL), 0);
        assert_eq!(held(engine, &client, NOTED_COAL), 0);
        let placed = engine.harness_stockmarket(client.pid)[1]
            .offer
            .expect("an offer");
        assert_eq!(
            (placed.state, placed.obj, placed.count, placed.price),
            (status::ADDING | SELL, COAL, 8, COAL_GUIDE)
        );
        assert_eq!(
            page(engine, &client),
            (-1, 8, COAL_GUIDE, -1, -1),
            "the summary"
        );
        let closed = server::closes(&packets);
        assert!(
            closed.contains(&side_parent),
            "the backpack panel ({side_parent}) closes; closed {closed:?}"
        );
        no_script_errors(engine);
    });
}

/// Coins are not on the exchange: offering them is refused.
#[test]
fn coins_cannot_be_offered() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = exchange(engine, "gecoins", true, &[(COINS, 500)], &[]);
        click(engine, &mut client, "choosesell0", 1);
        client.if_button(
            1,
            com("stockside:inventory_layer"),
            0,
            rs_ver::TypeId::new(COINS),
        );
        let packets = ticks(engine, &mut client, 1);
        assert_eq!(
            game_messages(&packets),
            ["You can't trade that item on the Grand Exchange."]
        );
        assert_eq!(var(engine, &client, OBJ), -1, "no obj chosen");
        no_script_errors(engine);
    });
}

/// Confirm with no obj chosen, or a buy without the coins, places nothing.
#[test]
fn an_offer_needs_an_obj_and_the_coins() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = exchange(engine, "genocoins", true, &[(COINS, 100)], &[]);
        click(engine, &mut client, "choosesell0", 1);
        let packets = click(engine, &mut client, "makeofferbutton", 1);
        assert_eq!(game_messages(&packets), ["You must choose an item first."]);
        click(engine, &mut client, "backbutton", 1);

        click(engine, &mut client, "choosebuy0", 1);
        pick(engine, &mut client, COAL);
        click(engine, &mut client, "offercount_1", 1);
        let packets = click(engine, &mut client, "makeofferbutton", 1);
        assert_eq!(
            game_messages(&packets),
            ["You do not have enough coins in your inventory to cover the offer."]
        );
        assert_eq!(held(engine, &client, COINS), 100, "nothing taken");
        assert!(engine.harness_stockmarket(client.pid)[0].is_empty());
        assert_eq!(page(engine, &client).3, 0, "still on the offer's page");
        no_script_errors(engine);
    });
}

/// Abort, from a box's op2 or the offer's page: 2011's message, the offer
/// finished, and what it had not traded in its box: a sell's objs, a buy's
/// coins at its price. A finished offer cannot be aborted again.
#[test]
fn an_aborted_offers_rest_goes_to_its_box() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let slots = [(1, selling_coal()), (2, buying_coal())];
        let mut client = exchange(engine, "geabort", true, &[], &slots);

        let packets = click(engine, &mut client, "offersummary1", 2);
        assert_eq!(game_messages(&packets), [ABORT_ACK]);
        // A request, as 2011's line says: the book applies it, here a tick
        // later, and the player is told, in the chat type Filter hides.
        let packets = ticks(engine, &mut client, 1);
        assert_eq!(
            HarnessClient::game_messages(&packets),
            [(109, UPDATED.to_owned())]
        );
        let sell = engine.harness_stockmarket(client.pid)[1];
        assert_eq!(sell.offer.unwrap().state, status::FINISHED | SELL);
        assert_eq!(sell.collect, [Some((COINS, 91_200)), Some((COAL, 600))]);

        let packets = click(engine, &mut client, "offersummary1", 2);
        assert!(game_messages(&packets).is_empty(), "finished: no abort");

        click(engine, &mut client, "offersummary2", 1);
        assert_eq!(page(engine, &client).3, 2, "box 3's page");
        assert_eq!(
            var(engine, &client, OBJ),
            COAL as i32,
            "its obj, for its details"
        );
        let packets = click(engine, &mut client, "offerabort", 1);
        assert_eq!(game_messages(&packets), [ABORT_ACK]);
        ticks(engine, &mut client, 1);
        let buy = engine.harness_stockmarket(client.pid)[2];
        assert_eq!(buy.offer.unwrap().state, status::FINISHED);
        assert_eq!(buy.collect, [Some((COAL, 30)), Some((COINS, 70 * 200))]);
        assert_eq!(page(engine, &client).3, 2, "the page stays open");
        no_script_errors(engine);
    });
}

/// The quantity and price buttons, as 2011's client's own scripts change
/// them (stock_offercount_*, stock_offerprice_*, clientscript_4112).
#[test]
fn the_quantity_and_price_buttons_do_what_2011s_client_does() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = exchange(engine, "gebuttons", true, &[], &[]);
        click(engine, &mut client, "choosebuy0", 1);
        pick(engine, &mut client, COAL);

        let count = |engine: &mut Engine, client: &mut HarnessClient, name: &str| {
            click(engine, client, name, 1);
            var(engine, client, COUNT)
        };
        assert_eq!(
            count(engine, &mut client, "offercount_minus"),
            0,
            "not under 0"
        );
        assert_eq!(count(engine, &mut client, "offercount_plus"), 1);
        assert_eq!(count(engine, &mut client, "offercount_1"), 2);
        assert_eq!(count(engine, &mut client, "offercount_10"), 12);
        assert_eq!(count(engine, &mut client, "offercount_100"), 112);
        assert_eq!(count(engine, &mut client, "offercount_1000"), 1112);
        assert_eq!(count(engine, &mut client, "offercount_minus"), 1111);

        let price = |engine: &mut Engine, client: &mut HarnessClient, name: &str| {
            click(engine, client, name, 1);
            var(engine, client, PRICE)
        };
        assert_eq!(price(engine, &mut client, "offerprice_plus"), 215);
        assert_eq!(price(engine, &mut client, "offerprice_minus"), 214);
        assert_eq!(
            price(engine, &mut client, "offerprice_bigraise"),
            224,
            "214 * 105%"
        );
        assert_eq!(
            price(engine, &mut client, "offerprice_bigdecrease"),
            212,
            "224 * 95%"
        );
        assert_eq!(price(engine, &mut client, "offerprice_market"), COAL_GUIDE);

        // A price of 1 gp: -5% leaves it, -1 too; +5% of 1 is still 1, so 2.
        let packets = click(engine, &mut client, "offerprice_set", 1);
        assert_eq!(
            script_texts(&packets, MESLAYER_MODE7),
            ["Enter the price you wish to buy for:"],
            "2011's prompt, sent once"
        );
        client.resume_p_countdialog(1);
        ticks(engine, &mut client, 1);
        assert_eq!(var(engine, &client, PRICE), 1);
        assert_eq!(price(engine, &mut client, "offerprice_bigdecrease"), 1);
        assert_eq!(price(engine, &mut client, "offerprice_minus"), 1);
        assert_eq!(price(engine, &mut client, "offerprice_bigraise"), 2);

        // "Edit Quantity": the count dialog's own prompt.
        let packets = click(engine, &mut client, "offercount_set", 1);
        assert_eq!(script_texts(&packets, MESLAYER_MODE7), ["Enter amount:"]);
        client.resume_p_countdialog(25);
        ticks(engine, &mut client, 1);
        assert_eq!(var(engine, &client, COUNT), 25);

        // A sell's 1, 10 and 100 set the quantity.
        click(engine, &mut client, "backbutton", 1);
        assert_eq!(page(engine, &client).3, -1, "back to the summary");
        click(engine, &mut client, "choosesell0", 1);
        assert_eq!(count(engine, &mut client, "offercount_100"), 100);
        assert_eq!(count(engine, &mut client, "offercount_10"), 10);
        assert_eq!(count(engine, &mut client, "offercount_1"), 1);
        // No obj yet: the price buttons do nothing.
        let packets = click(engine, &mut client, "offerprice_set", 1);
        assert!(
            script_texts(&packets, MESLAYER_MODE7).is_empty(),
            "no obj chosen: no price to set"
        );
        click(engine, &mut client, "offerprice_plus", 1);
        assert_eq!(var(engine, &client, PRICE), 1);
        no_script_errors(engine);
    });
}

/// A free player has two boxes: Buy and Sell on boxes 3-6 do nothing.
#[test]
fn a_free_player_has_two_boxes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = exchange(engine, "gefree", false, &[], &[]);
        for name in ["choosebuy2", "choosesell5"] {
            click(engine, &mut client, name, 1);
            assert_eq!(page(engine, &client).3, -1, "{name}: still the summary");
        }
        click(engine, &mut client, "choosebuy1", 1);
        assert_eq!(page(engine, &client).3, 1, "box 2 is a free player's");

        let mut member = exchange(engine, "gemember", true, &[], &[]);
        click(engine, &mut member, "choosesell5", 1);
        assert_eq!(page(engine, &member).3, 5, "a member's sixth box");
        no_script_errors(engine);
    });
}

// Collecting (PR 5). Each offer's two-space box, from the offer's page or
// the collection box; the client names the options from what a space holds
// (proc 593, proc 662).

/// An aborted sale of coal: 400 sold for 91,200 gp, 600 back.
fn aborted_coal_sale() -> StockSlot {
    StockSlot {
        offer: Some(StockOffer {
            state: status::FINISHED | SELL,
            obj: COAL,
            price: 228,
            count: 1000,
            completed_count: 400,
            completed_gold: 91_200,
            seq: 7,
        }),
        collect: [Some((COINS, 91_200)), Some((COAL, 600))],
    }
}

/// A buy of coal still trading, with `coal` bought so far in its box.
fn buying_coal_with(coal: i32) -> StockSlot {
    let mut slot = buying_coal();
    slot.collect = [Some((COAL, coal)), None];
    slot
}

/// Op `op` on the collection box's space `space` (sub-component 0 or 2) of
/// offer `slot`, then a tick.
fn collect_in_box(
    engine: &mut Engine,
    client: &mut HarnessClient,
    slot: usize,
    space: u16,
    op: u8,
) -> Vec<(u16, Vec<u8>)> {
    let summary = com(&format!("stockcollect:offersummary{slot}"));
    client.if_button(op, summary, space * 2, rs_ver::TypeId::NULL);
    ticks(engine, client, 1)
}

/// From an offer's page: Collect takes the coins; Collect-notes, op1 for more
/// than one, the coal as notes. Once the finished offer's box is empty, the
/// offer is gone: its slot is sent empty, and saved.
#[test]
fn collecting_a_finished_offers_box_clears_the_offer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = exchange(
            engine,
            "gecollected",
            true,
            &[],
            &[(1, aborted_coal_sale())],
        );
        click(engine, &mut client, "offersummary1", 1);
        assert_eq!(page(engine, &client).3, 1, "offer 2's page");

        let packets = click(engine, &mut client, "offercollect_a", 1);
        assert!(game_messages(&packets).is_empty(), "nothing said");
        assert_eq!(held(engine, &client, COINS), 91_200);
        let slot = engine.harness_stockmarket(client.pid)[1];
        assert_eq!(slot.collect, [None, Some((COAL, 600))]);
        assert!(slot.offer.is_some(), "the coal is still to collect");
        assert_eq!(page(engine, &client).3, 1, "the page stays open");

        click(engine, &mut client, "offercollect_b", 1);
        assert_eq!(held(engine, &client, NOTED_COAL), 600, "Collect-notes");
        assert_eq!(held(engine, &client, COAL), 0);
        assert_eq!(page(engine, &client).3, -1, "back to the summary");
        let packets = ticks(engine, &mut client, 1);
        assert!(
            engine.harness_stockmarket(client.pid)[1].is_empty(),
            "the offer is gone"
        );
        let sent = server::stockmarket_slots(&packets);
        assert!(
            sent.iter().any(|s| s.slot == 1 && s.offer.is_none()),
            "slot 2 sent empty; sent {sent:?}"
        );
        let (row, file) = engine.harness_saved_stockmarket(client.pid).unwrap();
        assert!(row[1].is_empty() && file[1].is_empty(), "saved empty");
        no_script_errors(engine);
    });
}

/// A space of one obj that has a note collects it on op1 as an item, and on
/// op2 as a note; of more than one, op1 is the note, op2 the items. A
/// running offer keeps trading.
#[test]
fn collect_items_and_notes_follow_the_clients_options() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let slots = [(0, buying_coal_with(1)), (2, buying_coal_with(5))];
        let mut client = exchange(engine, "geitems", true, &[], &slots);

        click(engine, &mut client, "offersummary0", 1);
        click(engine, &mut client, "offercollect_a", 1);
        assert_eq!(
            (
                held(engine, &client, COAL),
                held(engine, &client, NOTED_COAL)
            ),
            (1, 0)
        );

        click(engine, &mut client, "backbutton", 1);
        click(engine, &mut client, "offersummary2", 1);
        click(engine, &mut client, "offercollect_a", 2);
        assert_eq!(
            (
                held(engine, &client, COAL),
                held(engine, &client, NOTED_COAL)
            ),
            (6, 0),
            "Collect-items, op2 for 5"
        );
        ticks(engine, &mut client, 1);
        for slot in [0, 2] {
            let offer = engine.harness_stockmarket(client.pid)[slot].offer.unwrap();
            assert_eq!(
                offer.state,
                status::IN_PROGRESS,
                "offer {slot} still trading"
            );
        }
        no_script_errors(engine);
    });
}

/// The collection box collects each offer's spaces: sub-component 0 is the
/// first, 2 the second.
#[test]
fn the_collection_box_collects_each_offers_two_spaces() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = at_ge(engine, "geboxcollect", true, &[(3, aborted_coal_sale())]);
        let packets = op_npc(engine, &mut client, "banker1", 4);
        assert!(is_open(engine, &client, "stockcollect"));
        let summary = com("stockcollect:offersummary3");
        assert!(
            server::events(&packets)
                .iter()
                .any(|&(c, from, to, events)| c == summary
                    && (from, to) == (0, 2)
                    && events & 0x6 == 0x6),
            "offer 4's spaces have op1 and op2"
        );

        let packets = collect_in_box(engine, &mut client, 3, 0, 1);
        assert_eq!(held(engine, &client, COINS), 91_200, "Collect: the coins");
        assert!(game_messages(&packets).is_empty(), "nothing said");

        // Collect-items (op2 for 600): as many as fit, 27; the rest stays.
        collect_in_box(engine, &mut client, 3, 1, 2);
        assert_eq!(held(engine, &client, COAL), 27);
        let slot = engine.harness_stockmarket(client.pid)[3];
        assert_eq!(slot.collect, [None, Some((COAL, 573))]);

        // A full backpack: Collect-notes collects nothing.
        let packets = collect_in_box(engine, &mut client, 3, 1, 1);
        assert_eq!(held(engine, &client, NOTED_COAL), 0);
        assert!(game_messages(&packets).is_empty(), "nothing said");
        assert_eq!(
            engine.harness_stockmarket(client.pid)[3].collect[1],
            Some((COAL, 573))
        );
        no_script_errors(engine);
    });
}

/// The cache shows the "far less than its guide price" warning over the sell
/// page from the start; it shows only when Confirm triggers it. The exchange
/// hides it each time it opens, and a new sell offer's page starts without
/// it.
#[test]
fn the_sell_pages_price_warning_starts_hidden() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let warning = com("stockmarket:warning_layer");
        let mut client = at_ge(engine, "gewarning", true, &[]);
        for opening in 0..2 {
            let packets = op_npc(engine, &mut client, "grand_exchange_clerk", 3);
            assert!(is_open(engine, &client, "stockmarket"));
            let hides = server::hides(&packets);
            assert!(
                hides.contains(&(warning, true)),
                "opening {opening}: hidden"
            );
            assert!(
                !hides.contains(&(warning, false)),
                "opening {opening}: never shown"
            );
            engine.harness_close_modal(client.pid);
            ticks(engine, &mut client, 2);
        }

        let mut client = exchange(engine, "gewarnsell", true, &[(COAL, 1)], &[]);
        let packets = click(engine, &mut client, "choosesell0", 1);
        assert_eq!(page(engine, &client), (-1, 0, 1, 0, 1), "a new sell offer");
        let hides = server::hides(&packets);
        assert!(hides.contains(&(warning, true)) && !hides.contains(&(warning, false)));
        no_script_errors(engine);
    });
}

/// Confirm on a sell at under half the guide price of an obj worth at least
/// 10,000 gp shows the warning and places nothing; Dismiss closes it and the
/// page stays; Confirm again places the offer (CRKhaGQVVBM @ 19-26,
/// 2012-06-20). Half the guide price exactly, or a cheap obj at 1 gp (May
/// 2011's Pure essence at 1 gp, -Gn-5jo_nAI @ 118-120), places at once.
#[test]
fn a_sell_far_below_an_expensive_objs_guide_price_warns_first() {
    const RUNE_SCIMITAR: u16 = 1333;
    const GUIDE_15300: i32 = 15_300;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let warning = com("stockmarket:warning_layer");
        let backpack = [(RUNE_SCIMITAR, 1), (RUNE_SCIMITAR, 1), (COAL, 1)];
        let mut client = exchange(engine, "gewarnwhip", true, &backpack, &[]);
        engine.harness_stockmarket_prices(&[(COAL, COAL_GUIDE), (RUNE_SCIMITAR, GUIDE_15300)]);
        let side = com("stockside:inventory_layer");
        let sell = |engine: &mut Engine,
                    client: &mut HarnessClient,
                    box_: usize,
                    slot: u16,
                    obj: u16,
                    price: i32| {
            click(engine, client, &format!("choosesell{box_}"), 1);
            client.if_button(1, side, slot, rs_ver::TypeId::new(obj));
            ticks(engine, client, 1);
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .vars
                .set(PRICE, VarValue::Int(price));
        };

        // 7,649 gp: under half of 15,300.
        sell(engine, &mut client, 0, 0, RUNE_SCIMITAR, 7_649);
        let packets = click(engine, &mut client, "makeofferbutton", 1);
        assert!(
            server::hides(&packets).contains(&(warning, false)),
            "the warning shows"
        );
        assert!(
            engine.harness_stockmarket(client.pid)[0].is_empty(),
            "nothing placed"
        );
        assert_eq!(held(engine, &client, RUNE_SCIMITAR), 2);
        assert!(game_messages(&packets).is_empty(), "nothing said");

        let packets = click(engine, &mut client, "dismiss_button", 1);
        assert!(
            server::hides(&packets).contains(&(warning, true)),
            "Dismiss closes it"
        );
        assert_eq!(
            page(engine, &client),
            (RUNE_SCIMITAR as i32, 1, 7_649, 0, 1),
            "the page stays"
        );
        assert!(engine.harness_stockmarket(client.pid)[0].is_empty());

        let packets = click(engine, &mut client, "makeofferbutton", 1);
        assert!(
            !server::hides(&packets).contains(&(warning, false)),
            "no second warning"
        );
        let placed = engine.harness_stockmarket(client.pid)[0]
            .offer
            .expect("placed");
        assert_eq!((placed.obj, placed.price), (RUNE_SCIMITAR, 7_649));
        assert_eq!(held(engine, &client, RUNE_SCIMITAR), 1);

        // Half exactly: no warning.
        sell(engine, &mut client, 1, 1, RUNE_SCIMITAR, 7_650);
        let packets = click(engine, &mut client, "makeofferbutton", 1);
        assert!(!server::hides(&packets).contains(&(warning, false)));
        assert!(
            engine.harness_stockmarket(client.pid)[1].offer.is_some(),
            "placed at once"
        );

        // Coal, 214 gp, at 1 gp: cheap, no warning.
        sell(engine, &mut client, 2, 2, COAL, 1);
        let packets = click(engine, &mut client, "makeofferbutton", 1);
        assert!(!server::hides(&packets).contains(&(warning, false)));
        assert!(
            engine.harness_stockmarket(client.pid)[2].offer.is_some(),
            "placed at once"
        );
        no_script_errors(engine);
    });
}

/// May 2011's line when an abort is applied (3ussM7P1j00 @ 397.5,
/// 2011-05-13), in chat type 109, which the Game "Filter" hides.
const UPDATED: &str = "One or more of your Grand Exchange offers have been updated.";

/// May 2011's lines when an offer trades (vxZTur6E5QE, 2011-04-23;
/// mBvmKIsn044, 2011-05-15): part-way in black, done in lavender (measured
/// from video).
fn finished(what: &str) -> String {
    format!("<col=7f7fff>Grand Exchange: Finished {what}")
}

/// Two players' offers that cross trade, at the earlier offer's price
/// ("All offers are completed using the earlier offer's price", wiki "Grand
/// Exchange" rev 535135, 2011-05-22): the buyer offered 214 gp each for coal
/// on sale at 213, so they pay 213 and get the difference back. The buyer's
/// box gets the change, then the coal; the seller's, the coins. Each player
/// is told.
#[test]
fn offers_that_cross_trade_at_the_earlier_offers_price() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // 10 noted coal on sale at 213 gp.
        let mut seller = exchange(engine, "geseller", true, &[(NOTED_COAL, 10)], &[]);
        click(engine, &mut seller, "choosesell0", 1);
        let side = com("stockside:inventory_layer");
        seller.if_button(1, side, 0, rs_ver::TypeId::new(NOTED_COAL));
        ticks(engine, &mut seller, 1);
        click(engine, &mut seller, "offerprice_minus", 1);
        assert_eq!(page(engine, &seller), (COAL as i32, 10, 213, 0, 1));
        click(engine, &mut seller, "makeofferbutton", 1);
        ticks(engine, &mut seller, 1);
        let selling = engine.harness_stockmarket(seller.pid)[0].offer.unwrap();
        assert_eq!(selling.state, status::IN_PROGRESS | SELL, "no buyer yet");
        seller.packets();

        // 4 coal wanted at 214 gp.
        let mut buyer = exchange_too(engine, "gebuyer", true, &[(COINS, 1_000)]);
        click(engine, &mut buyer, "choosebuy0", 1);
        pick(engine, &mut buyer, COAL);
        for _ in 0..4 {
            click(engine, &mut buyer, "offercount_1", 1);
        }
        assert_eq!(page(engine, &buyer), (COAL as i32, 4, COAL_GUIDE, 0, 0));
        click(engine, &mut buyer, "makeofferbutton", 1);
        assert_eq!(held(engine, &buyer, COINS), 1_000 - 4 * 214);
        seller.packets();

        // The book takes the buy, and it trades with the older sale.
        let packets = ticks(engine, &mut buyer, 1);
        let bought = engine.harness_stockmarket(buyer.pid)[0];
        let offer = bought.offer.unwrap();
        assert_eq!(
            (offer.state, offer.completed_count, offer.completed_gold),
            (status::FINISHED, 4, 4 * 213),
            "all 4 bought, at the sale's price"
        );
        assert_eq!(
            bought.collect,
            [Some((COINS, 4)), Some((COAL, 4))],
            "the change, then the coal"
        );
        assert_eq!(game_messages(&packets), [finished("buying 4 x Coal")]);

        let sold = engine.harness_stockmarket(seller.pid)[0];
        let offer = sold.offer.unwrap();
        assert_eq!(
            (offer.state, offer.completed_count, offer.completed_gold),
            (status::IN_PROGRESS | SELL, 4, 4 * 213),
            "6 still on sale"
        );
        assert_eq!(sold.collect, [Some((COINS, 4 * 213)), None]);
        assert_eq!(
            game_messages(&seller.packets()),
            ["Grand Exchange: Sold 4/10 x Coal"]
        );

        // No more to trade: nothing changes, nobody is told.
        let packets = ticks(engine, &mut buyer, 2);
        assert!(game_messages(&packets).is_empty());
        assert!(game_messages(&seller.packets()).is_empty());
        no_script_errors(engine);
    });
}

/// A player's buy and sell of the same obj trade with each other, as any two
/// offers do (stlVcup4HJw @ 23-50, 2011-02-04: "Buying My Own Stuff Through
/// Grand Exchange").
#[test]
fn a_players_own_offers_trade_with_each_other() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = exchange(
            engine,
            "geboth",
            true,
            &[(NOTED_COAL, 2), (COINS, 1_000)],
            &[],
        );
        click(engine, &mut client, "choosesell0", 1);
        let side = com("stockside:inventory_layer");
        client.if_button(1, side, 0, rs_ver::TypeId::new(NOTED_COAL));
        ticks(engine, &mut client, 1);
        click(engine, &mut client, "makeofferbutton", 1);
        ticks(engine, &mut client, 1);

        click(engine, &mut client, "choosebuy1", 1);
        pick(engine, &mut client, COAL);
        click(engine, &mut client, "offercount_1", 1);
        click(engine, &mut client, "offercount_1", 1);
        click(engine, &mut client, "makeofferbutton", 1);
        let packets = ticks(engine, &mut client, 1);
        assert_eq!(
            game_messages(&packets),
            [finished("selling 2 x Coal"), finished("buying 2 x Coal")],
            "each offer, in slot order"
        );

        let slots = engine.harness_stockmarket(client.pid);
        assert_eq!(slots[0].collect, [Some((COINS, 2 * COAL_GUIDE)), None]);
        assert_eq!(slots[1].collect, [Some((COAL, 2)), None]);
        assert_eq!(slots[0].offer.unwrap().state, status::FINISHED | SELL);
        assert_eq!(slots[1].offer.unwrap().state, status::FINISHED);
        no_script_errors(engine);
    });
}

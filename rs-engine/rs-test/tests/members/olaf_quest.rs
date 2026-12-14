//! Olaf's Quest at 2011: the start, the windswept tree and Olaf's carvings.
//!
//! Lines and messages are the 2011 wiki's (Olaf's Quest, dialogue transcript). Stage numbers
//! 10 (started) and 20 (carvings given) are content's own; the finished stage 80 is the cache's
//! (`masterquestvarpbit=olaf_quest_var,10,80`).

// 647 only: the quest's scripts live in content/647 alone.
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const QUEST_INTRO: u16 = 178;
const YES: u16 = 73;
const WOODCUTTING: usize = 8;
const FIREMAKING: usize = 11;
/// The windswept tree, a 2x2 loc at l42_58 local (60, 22).
const TREE: (u16, u16) = (2748, 3734);
/// A tile west of the tree.
const BESIDE_TREE: (u16, u16) = (2747, 3734);
/// Olaf's spawn, l42_58 local (36, 17).
const OLAF: (u16, u16) = (2724, 3729);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "olaf_var") & 0x3FF
}

fn npc_nid(engine: &Engine, name: &str) -> u16 {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    {
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[WOODCUTTING] = 50;
        player.stats.base_levels[FIREMAKING] = 40;
    }
    give(engine, &client, 0, "bronze_axe", 1);
    client
}

fn go(engine: &mut Engine, client: &HarnessClient, at: (u16, u16)) {
    engine.harness_telejump(client.pid, at.0, 0, at.1);
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let nid = npc_nid(engine, "olaf");
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 wiki shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

/// Clicks the tree and returns the game messages of the next `ticks`.
fn chop(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<String> {
    let tree = id(engine, "loc", "olaf_windswept_tree");
    client.op_loc(1, TREE.0, TREE.1, tree);
    let mut out = Vec::new();
    for _ in 0..ticks {
        engine.cycle();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

#[test]
fn olaf_start_to_carvings() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors_before = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "olaf_a");
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        assert_eq!(stage(engine, &client), 0);

        // The start: Olaf's story, then the quest-start window, then Yes.
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Who is that? Identify yourself!",
                "Nothing... Just carving these horribly broken pieces of driftwood.",
                "Wait! Would you do me a favour?",
            ],
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(QUEST_INTRO),
            "the quest-start window opens; {:?}",
            t.texts
        );
        client.if_button(
            1,
            (i32::from(QUEST_INTRO) << 16) | i32::from(YES),
            0xFFFF,
            TypeId::NULL,
        );
        let t = converse(engine, &mut client, &[], 200);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors_before,
            "script errors in the start: {:?}",
            t.messages
        );
        says(
            &t,
            &[
                "Okay, I'll help you out.",
                "If you help me out, then I'll gladly hand it over.",
                "Could you bring me some of that wood so I can work it?",
                "Yes...great eyes...they run in the family.",
            ],
        );
        assert_eq!(stage(engine, &client), 10, "Olaf's Quest started");

        // Before the logs.
        let t = talk(engine, &mut client, &[]);
        says(&t, &["So... Got the logs for me yet?"]);

        // The windswept tree.
        go(engine, &client, BESIDE_TREE);
        settle(engine, &mut client, 2);
        let msgs = chop(engine, &mut client, 30);
        assert!(
            msgs.iter().any(|m| m == "You swing your hatchet at the tree."),
            "{msgs:?}"
        );
        assert!(
            msgs.iter()
                .any(|m| m == "You get some logs from the windswept tree."),
            "{msgs:?}"
        );
        assert_eq!(held(engine, &client, "olaf_windswept_logs"), 1);
        let msgs = chop(engine, &mut client, 6);
        assert!(
            msgs.iter()
                .any(|m| m == "You do not think you will need more logs than you already have."),
            "{msgs:?}"
        );
        assert_eq!(held(engine, &client, "olaf_windswept_logs"), 1);

        // Olaf carves.
        go(engine, &client, (OLAF.0 + 1, OLAF.1));
        settle(engine, &mut client, 2);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Olaf. I cut some logs from the tree. Here's the wood.",
                "Wonderful! I'll carve them up now.",
                "Olaf carves furiously.",
                "Done!",
                "This is for my wife, Ingrid. I'm sure she will love it. Tell her it's tribal or something.",
                "Yes. Hurry back! And don't forget the story: I'm not here, I'm someplace far away.",
            ],
        );
        assert_eq!(held(engine, &client, "olaf_windswept_logs"), 0);
        assert_eq!(held(engine, &client, "olaf_woodcarvinga"), 1);
        assert_eq!(held(engine, &client, "olaf_woodcarvingb"), 1);
        assert_eq!(stage(engine, &client), 20);
        no_script_errors(engine, "olaf_start_to_carvings");
    });
}

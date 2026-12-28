//! Lumbridge and Draynor Tasks done by asking: the Lumbridge Sage's history (69) and the Draynor town crier's book of
//! the rules (72). The words are 2011 recordings' (the scripts name them).

// 2009 has no task system, and 742 has its own task set.
#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::com;
use rs_util::Nid;
use rs_test::runner;
use rs_test::server::settexts;
use rs_test::talk::{Conversation, converse, talk_to, task_done};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn tick_said(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
        let messages = HarnessClient::game_messages(&client.packets());
        said.extend(messages.into_iter().map(|(_, t)| t));
    }
    said
}

/// A player past the tutorial beside npc `npc`, and the npc.
fn beside(engine: &mut Engine, name: &str, npc: &str) -> (HarnessClient, Nid) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3222, 3218)
        .expect("login");
    tick_said(engine, &mut client, 10);
    let id = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
    let (nid, c) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
        .unwrap_or_else(|| panic!("{npc} is on the map"));
    engine.harness_telejump(client.pid, c.x(), c.y(), c.z());
    tick_said(engine, &mut client, 3);
    (client, nid)
}

/// The rest of the conversation, and the Tasks it completed.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
) -> (Conversation, Vec<String>) {
    let talk = converse(engine, client, choices, 80);
    let mut said = talk.messages.clone();
    said.extend(tick_said(engine, client, 3));
    let done = said.iter().filter_map(|m| task_done(m));
    let done = done.map(str::to_owned).collect();
    (talk, done)
}

#[test]
fn the_sage_tells_of_lumbridge() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t9_sage", "lumbridge_guide");
        talk_to(&mut client, nid);
        let choices = ["Tell me about the town of Lumbridge.", "Goodbye."];
        let (talk, done) = talk(engine, &mut client, &choices);
        assert!(
            talk.said("Greetings, adventurer. How may I help you?"),
            "{talk:?}"
        );
        assert!(
            talk.said("Lumbridge is one of the older towns in the human-controlled kingdoms."),
            "{talk:?}"
        );
        assert!(talk.said("Good adventuring, traveller."), "{talk:?}");
        assert_eq!(done, ["Sage Advice"], "{talk:?}");
    });
}

#[test]
fn the_sage_left_at_once_gives_no_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t9_sage_no", "lumbridge_guide");
        talk_to(&mut client, nid);
        let (talk, done) = talk(engine, &mut client, &["I'm fine for now, thanks."]);
        assert!(talk.said("I'm fine for now, thanks."), "{talk:?}");
        assert!(done.is_empty(), "{talk:?}");
    });
}

/// What the book shows after pressing `button`: the texts sent.
fn press(engine: &mut Engine, client: &mut HarnessClient, button: &str) -> Vec<(i32, String)> {
    client.resume_pausebutton(com(&format!("book_indexed:{button}")), 0xFFFF);
    engine.tick();
    settexts(&client.packets())
}

fn shown<'a>(texts: &'a [(i32, String)], name: &str) -> &'a str {
    let com = com(&format!("book_indexed:{name}"));
    let text = texts.iter().rev().find(|(c, _)| *c == com);
    text.map_or("(not sent)", |(_, t)| t)
}

#[test]
fn the_town_crier_lends_the_rules() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t9_crier", "pmod_town_crier_draynor");
        talk_to(&mut client, nid);
        let choices = [
            "Talk about something else.",
            "Tell me about the Rules of RuneScape.",
        ];
        let (talk, done) = talk(engine, &mut client, &choices);
        assert!(
            talk.said("BEWARE THE VAMPIRE, EVERYONE IN BY NIGHTFALL..."),
            "{talk:?}"
        );
        assert!(
            talk.said("At once. Take a look at my book here."),
            "{talk:?}"
        );
        assert!(talk.said("Rules of RuneScape"), "{talk:?}");
        assert!(done.is_empty(), "not before the book closes: {talk:?}");

        // Each spread of the 2011-02-10 recording, by its page number and a line of each page.
        let spreads = [
            (
                "right_arrow",
                "3",
                "circumstances, however, you",
                "punishments get longer and",
            ),
            (
                "right_arrow",
                "5",
                "<col=000080>Honour</col>",
                "chosen skills should feel proud",
            ),
            (
                "right_arrow",
                "7",
                "- Jagex staff impersonation;",
                "<col=000080>Respect</col>",
            ),
            (
                "right_arrow",
                "9",
                "altogether; our community is",
                "- Referencing illegal drugs;",
            ),
            (
                "right_arrow",
                "11",
                "<col=000080>Security</col>",
                "don't do any of the following:",
            ),
            (
                "left_arrow",
                "9",
                "altogether; our community is",
                "- Referencing illegal drugs;",
            ),
            ("jumpindex", "1", "", "<col=000080>Introduction</col>"),
            (
                "button10",
                "11",
                "<col=000080>Security</col>",
                "don't do any of the following:",
            ),
            ("jumpindex", "1", "", "<col=000080>Introduction</col>"),
            (
                "button6",
                "5",
                "<col=000080>Honour</col>",
                "chosen skills should feel proud",
            ),
            ("jumpindex", "1", "", "<col=000080>Introduction</col>"),
            (
                "button8",
                "7",
                "- Jagex staff impersonation;",
                "<col=000080>Respect</col>",
            ),
        ];
        for (button, page, left, right) in spreads {
            let texts = press(engine, &mut client, button);
            assert_eq!(shown(&texts, "pagenum_left"), page, "{button}: {texts:?}");
            assert_eq!(shown(&texts, "line1a"), left, "{button}");
            assert_eq!(shown(&texts, "line2a"), right, "{button}");
        }

        client.if_button(
            1,
            com("book_indexed:close_btn"),
            0xFFFF,
            rs_ver::TypeId::from_int(-1),
        );
        let said = tick_said(engine, &mut client, 3);
        let done: Vec<_> = said.iter().filter_map(|m| task_done(m)).collect();
        assert_eq!(done, ["The Rules of Engagement"], "{said:?}");
        assert!(engine.harness_player(client.pid).is_some());
    });
}

#[test]
fn the_town_crier_s_other_talk_gives_no_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = beside(engine, "t9_crier_no", "pmod_town_crier_draynor");
        talk_to(&mut client, nid);
        let choices = [
            "Talk about something else.",
            "Tell me about Player Moderators.",
        ];
        let (talk, done) = talk(engine, &mut client, &choices);
        assert!(talk.said("Tell me about Player Moderators."), "{talk:?}");
        assert!(done.is_empty(), "{talk:?}");
    });
}

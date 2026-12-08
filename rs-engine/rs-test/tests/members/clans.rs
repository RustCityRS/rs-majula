//! Clans at 647 (the Clan Camp update of 12 April 2011): what a clan member's
//! client is told of their clan at login.

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::{ClanMember, ClanRecord, ClanVar, DbRequest, DbResponse, Engine, with_engine};
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::runner;
use rs_util::base37::to_userhash;
use std::iter;
use std::time::Instant;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

fn member(name: &str, rank: i16) -> ClanMember {
    ClanMember {
        name_hash: to_userhash(name),
        display_name: name.into(),
        rank,
        recruiter: false,
        rcw_leader: false,
        job: String::new(),
    }
}

fn clan() -> ClanRecord {
    ClanRecord {
        id: 3,
        name: "The Spoons".into(),
        allow_guests: false,
        rank_talk: 0,
        rank_kick: 0,
        members: vec![member("Clan Owner", 126), member("Clan Recruit", 0)],
        banned: vec![],
        vars: vec![(1, ClanVar::Text("Eat soup".into()))],
    }
}

/// The world's channels to the database task, as a login uses them.
fn database(engine: &mut Engine) -> (UnboundedReceiver<DbRequest>, UnboundedSender<DbResponse>) {
    let (request_tx, request_rx) = unbounded_channel();
    let (response_tx, response_rx) = unbounded_channel();
    engine.db_tx = Some(request_tx);
    engine.db_rx = response_rx;
    // A world with a database serves no one without a fresh lease on them.
    engine.db_lease = Some(Instant::now());
    (request_rx, response_tx)
}

fn settings(client: &mut HarnessClient) -> Vec<Vec<u8>> {
    client
        .packets()
        .into_iter()
        .filter(|(op, _)| *op == ServerProt::ClansettingsFull as u16)
        .map(|(_, payload)| payload)
        .collect()
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

/// A login asks the database for the player's clan, and the table that comes
/// back reaches their client whole: the clan's name, its members and its
/// settings (`Class169.method1134`; the table's layout is checked in
/// rs-engine's `clan` module).
#[test]
fn a_clan_member_is_sent_their_clan_settings_at_login() {
    runner::on_loaded_engine(|engine| {
        with_engine(engine, |engine| {
            engine.harness_reset();
            let (mut requests, responses) = database(engine);
            let mut client = engine
                .harness_login_returning("clan_recruit")
                .expect("login");
            let user37 = to_userhash("clan_recruit");
            let asked = iter::from_fn(|| requests.try_recv().ok())
                .any(|r| matches!(r, DbRequest::LoadClan { user37: u } if u == user37));
            assert!(asked, "the login asks for the player's clan");
            client.packets();

            responses
                .send(DbResponse::Clan {
                    user37,
                    clan: Some(Box::new(clan())),
                })
                .unwrap();
            client.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            let tables = settings(&mut client);
            assert_eq!(tables.len(), 1, "one table");
            let table = &tables[0];
            // Its own clan (affined), version 3, display names.
            assert_eq!(&table[..3], [1, 3, 2]);
            for text in ["The Spoons", "Clan Owner", "Clan Recruit", "Eat soup"] {
                assert!(contains(table, text), "{text}");
            }

            // Leaving the clan clears it.
            responses
                .send(DbResponse::Clan { user37, clan: None })
                .unwrap();
            client.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            assert_eq!(settings(&mut client), [[1u8]]);
            engine.db_tx = None;
        });
    });
}

/// A player in no clan is sent no table.
#[test]
fn a_player_in_no_clan_is_sent_no_clan_settings() {
    runner::on_loaded_engine(|engine| {
        with_engine(engine, |engine| {
            engine.harness_reset();
            let (_requests, responses) = database(engine);
            let mut client = engine.harness_login_returning("clan_none").expect("login");
            client.packets();
            responses
                .send(DbResponse::Clan {
                    user37: to_userhash("clan_none"),
                    clan: None,
                })
                .unwrap();
            client.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            assert!(settings(&mut client).is_empty());
            engine.db_tx = None;
        });
    });
}

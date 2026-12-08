//! Clan Settings, ranks and invitations at 647 (the clans update of 12 April
//! 2011): the clan chat tab's buttons, the Clan Settings interface (1096) and
//! the invitation (1095) are IF_BUTTON1s the engine takes itself, asks the
//! database for the change and sends every clanmate on the world the settings
//! table whole again.

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::{
    ClanEdit, ClanEdited, ClanMember, ClanRecord, ClanSetting, DbRequest, DbResponse, Engine,
    with_engine,
};
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::com;
use rs_test::{runner, server};
use rs_util::base37::to_userhash;
use rs_ver::TypeId;
use std::iter;
use std::sync::Mutex;
use std::time::Instant;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

static TURN: Mutex<()> = Mutex::new(());

const NONE: u16 = u16::MAX;

fn member(name: &str, rank: i16, recruiter: bool) -> ClanMember {
    ClanMember {
        name_hash: to_userhash(name),
        display_name: name.into(),
        rank,
        recruiter,
        rcw_leader: false,
        job: String::new(),
    }
}

/// The owner and an admin, a recruit, and a recruit who recruits.
fn clan() -> ClanRecord {
    ClanRecord {
        id: 3,
        name: "The Spoons".into(),
        allow_guests: false,
        rank_talk: 0,
        rank_kick: 0,
        members: vec![
            member("clan_owner", 126, false),
            member("clan_admin", 100, false),
            member("clan_recruit", 0, false),
            member("clan_scout", 0, true),
        ],
        banned: vec![],
        vars: vec![],
    }
}

struct World {
    requests: UnboundedReceiver<DbRequest>,
    responses: UnboundedSender<DbResponse>,
}

impl World {
    fn new(engine: &mut Engine) -> World {
        let (request_tx, requests) = unbounded_channel();
        let (responses, response_rx) = unbounded_channel();
        engine.db_tx = Some(request_tx);
        engine.db_rx = response_rx;
        engine.db_lease = Some(Instant::now());
        World {
            requests,
            responses,
        }
    }

    /// Logs a player in as a member of the clan (or of none), with the clan's
    /// settings table delivered.
    fn login(
        &mut self,
        engine: &mut Engine,
        name: &str,
        clan: Option<ClanRecord>,
    ) -> HarnessClient {
        let mut client = engine.harness_login_returning(name).expect("login");
        let user37 = to_userhash(name);
        self.responses
            .send(DbResponse::Clan {
                user37,
                clan: clan.map(Box::new),
            })
            .unwrap();
        client.send(ClientProt::NoTimeout, &[]);
        engine.cycle();
        client.packets();
        // The login's own request for the clan.
        self.take();
        client
    }

    fn take(&mut self) -> Vec<DbRequest> {
        // The world asks the database for other things too (saves, logs).
        iter::from_fn(|| self.requests.try_recv().ok())
            .filter(|request| {
                matches!(
                    request,
                    DbRequest::ClanEdit { .. } | DbRequest::ClanJoin { .. }
                )
            })
            .collect()
    }

    fn answer(&self, user37: u64, edited: ClanEdited) {
        self.responses
            .send(DbResponse::ClanEdited {
                user37,
                edited: Box::new(edited),
            })
            .unwrap();
    }
}

fn kind(request: &DbRequest) -> String {
    match request {
        DbRequest::ClanEdit { edit, .. } => format!("{edit:?}"),
        DbRequest::ClanJoin { .. } => "join".into(),
        DbRequest::LoadClan { .. } => "load".into(),
        _ => "other".into(),
    }
}

fn tables(client: &mut HarnessClient) -> Vec<Vec<u8>> {
    tables_of(&client.packets())
}

fn tables_of(packets: &[(u16, Vec<u8>)]) -> Vec<Vec<u8>> {
    packets
        .iter()
        .filter(|(op, _)| *op == ServerProt::ClansettingsFull as u16)
        .map(|(_, payload)| payload.clone())
        .collect()
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

fn click(engine: &mut Engine, client: &mut HarnessClient, component: &str, slot: u16) {
    client.if_button(1, com(component), slot, TypeId::NULL);
    engine.cycle();
}

/// Opens Clan Settings by the clan chat tab's button.
fn open_settings(engine: &mut Engine, client: &mut HarnessClient) -> Vec<(u16, Vec<u8>)> {
    click(
        engine,
        client,
        "clan_chat:clan_settings_button_active_layer",
        NONE,
    );
    let packets = client.packets();
    assert!(
        server::subs(&packets)
            .iter()
            .any(|&(interface, _)| interface == 1096),
        "interface 1096 opens"
    );
    packets
}

/// Every test has the player in the clan, the tab open and the interface
/// reachable, and turns on the shared engine one at a time.
fn with_clan(
    names: &[&str],
    run: impl FnOnce(&mut Engine, &mut World, Vec<HarnessClient>) + Send + 'static,
) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    runner::on_loaded_engine(move |engine| {
        with_engine(engine, |engine| {
            engine.harness_reset();
            let mut world = World::new(engine);
            let clients = names
                .iter()
                .map(|name| world.login(engine, name, Some(clan())))
                .collect();
            run(engine, &mut world, clients);
            engine.db_tx = None;
        });
    });
}

/// The clan chat tab's "Clan Settings" opens the interface, and the lists the
/// client builds at runtime (its drop-down entries, its "Show details"
/// buttons) are given the events that send their clicks.
#[test]
fn the_clan_settings_button_opens_clan_settings_and_its_lists_take_clicks() {
    with_clan(&["clan_admin"], |engine, world, mut clients| {
        let client = &mut clients[0];
        let packets = open_settings(engine, client);
        let events = server::events(&packets);
        for (list, last) in [
            ("clansettings:list_button_layer", 499),
            ("clansettings:com_139", 127),
            ("clansettings:com_153", 126),
            ("clansettings:com_167", 1),
            ("clansettings:com_232", 144),
            ("clansettings:com_286", 200),
            ("clansettings:com_272", 125),
            ("clansettings:com_258", 226),
        ] {
            assert!(
                events.contains(&(com(list), 0, last, 2)),
                "{list} takes op 1 up to {last}"
            );
        }
        assert!(world.take().is_empty());
        assert!(engine.script_errors.take().is_empty());
    });
}

/// A player in no clan has no Clan Settings to open.
#[test]
fn a_player_in_no_clan_opens_nothing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        with_engine(engine, |engine| {
            engine.harness_reset();
            let mut world = World::new(engine);
            let mut client = world.login(engine, "clan_nobody", None);
            click(
                engine,
                &mut client,
                "clan_chat:clan_settings_button_active_layer",
                NONE,
            );
            assert!(
                client
                    .packets()
                    .iter()
                    .all(|(op, _)| *op != ServerProt::IfOpensub as u16)
            );
            engine.db_tx = None;
        });
    });
}

/// "Show details" fills the five variables the details panel waits on; an
/// admin's picks (rank, job, recruiter) change them, and Save asks the
/// database for all of them at once. What comes back is sent to every clanmate
/// as the table whole.
#[test]
fn an_admin_changes_a_clanmates_rank_job_and_recruiter_and_saves() {
    with_clan(
        &["clan_admin", "clan_recruit"],
        |engine, world, mut clients| {
            let mut recruit = clients.pop().unwrap();
            let mut admin = clients.pop().unwrap();
            open_settings(engine, &mut admin);

            // Slot 2 of the table is clan_recruit.
            click(engine, &mut admin, "clansettings:list_button_layer", 2);
            let packets = admin.packets();
            assert_eq!(
                server::varcs(&packets),
                [(1500, 0), (1501, 0), (1502, 0), (1503, 0)]
            );
            assert_eq!(
                server::varcstrs(&packets),
                [(347, "clan_recruit".to_string())]
            );

            // Lieutenant (key 3 of the rank list), the job "Council" (key 1 of
            // enum 3720) and the Recruiter box.
            click(engine, &mut admin, "clansettings:com_272", 3);
            click(engine, &mut admin, "clansettings:com_258", 1);
            click(engine, &mut admin, "clansettings:com_21", NONE);
            assert_eq!(
                server::varcs(&admin.packets()),
                [(1500, 3), (1501, 1), (1502, 1)]
            );
            assert!(world.take().is_empty(), "nothing is asked until Save");

            click(engine, &mut admin, "clansettings:com_328", NONE);
            let requests = world.take();
            let expected = ClanEdit::Member {
                target: to_userhash("clan_recruit"),
                rank: 3,
                job: "Council".into(),
                recruiter: true,
                rcw_leader: false,
            };
            assert!(
                matches!(
                    &requests[..],
                    [DbRequest::ClanEdit { user37, edit }]
                        if *user37 == to_userhash("clan_admin") && *edit == expected
                ),
                "{} requests",
                requests.len()
            );

            // The database applied it: both clanmates are sent the table.
            let mut changed = clan();
            changed.members[2].rank = 3;
            changed.members[2].job = "Council".into();
            changed.members[2].recruiter = true;
            admin.packets();
            recruit.packets();
            world.answer(
                to_userhash("clan_admin"),
                ClanEdited {
                    applied: true,
                    clan: Some(changed),
                    departed: vec![],
                },
            );
            admin.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            for client in [&mut admin, &mut recruit] {
                let sent = tables(client);
                assert_eq!(sent.len(), 1, "the table is sent whole, once");
                assert_eq!(&sent[0][..3], [1, 3, 2]);
                assert!(contains(&sent[0], "clan_recruit"));
            }
            assert!(engine.script_errors.take().is_empty());
        },
    );
}

/// Below admin the controls are disabled in the client, and the server
/// refuses what a modified client sends: nothing reaches the database.
#[test]
fn a_recruit_and_an_admin_without_rank_over_the_target_change_nothing() {
    with_clan(
        &["clan_recruit", "clan_admin"],
        |engine, world, mut clients| {
            let mut admin = clients.pop().unwrap();
            let mut recruit = clients.pop().unwrap();

            // A recruit may look at a clanmate, not change one.
            open_settings(engine, &mut recruit);
            click(engine, &mut recruit, "clansettings:list_button_layer", 1);
            assert_eq!(server::varcs(&recruit.packets())[0], (1500, 100));
            for (component, slot) in [
                ("clansettings:com_272", 3),
                ("clansettings:com_258", 1),
                ("clansettings:com_21", NONE),
                ("clansettings:com_25", NONE),
                ("clansettings:com_328", NONE),
                ("clansettings:com_315", NONE),
                ("clansettings:com_139", 3),
                ("clansettings:com_153", 3),
                ("clansettings:com_167", 1),
                ("clansettings:com_232", 78),
                ("clansettings:com_286", 25),
                ("clansettings:com_51", NONE),
                ("clansettings:com_52", NONE),
                ("clansettings:com_53", NONE),
            ] {
                click(engine, &mut recruit, component, slot);
            }
            assert!(recruit.packets().iter().all(|(op, _)| {
                *op != ServerProt::VarcSmall as u16 && *op != ServerProt::VarcLarge as u16
            }));
            let asked = world.take();
            assert!(
                asked.is_empty(),
                "a recruit asks for nothing: {:?}",
                asked.iter().map(kind).collect::<Vec<_>>()
            );

            // An admin does not change the owner, nor an equal.
            open_settings(engine, &mut admin);
            click(engine, &mut admin, "clansettings:list_button_layer", 0);
            admin.packets();
            click(engine, &mut admin, "clansettings:com_272", 3);
            click(engine, &mut admin, "clansettings:com_328", NONE);
            click(engine, &mut admin, "clansettings:com_315", NONE);
            assert!(world.take().is_empty(), "the owner is above an admin");
            assert!(engine.script_errors.take().is_empty());
        },
    );
}

/// Kick takes the clanmate out of the clan, and the panel goes back to asking
/// for a clanmate to view.
#[test]
fn an_admin_kicks_a_clanmate_from_the_clan() {
    with_clan(
        &["clan_admin", "clan_recruit"],
        |engine, world, mut clients| {
            let mut recruit = clients.pop().unwrap();
            let mut admin = clients.pop().unwrap();
            open_settings(engine, &mut admin);
            click(engine, &mut admin, "clansettings:list_button_layer", 2);
            admin.packets();

            click(engine, &mut admin, "clansettings:com_315", NONE);
            let requests = world.take();
            assert!(
                matches!(
                    &requests[..],
                    [DbRequest::ClanEdit { edit: ClanEdit::Remove { target }, .. }]
                        if *target == to_userhash("clan_recruit")
                ),
                "{} requests",
                requests.len()
            );
            // clansettings_clanmate_has_left.
            assert_eq!(
                server::scripts(&admin.packets())
                    .iter()
                    .map(|(id, _)| *id)
                    .collect::<Vec<_>>(),
                [4320]
            );

            let mut left = clan();
            left.members.remove(2);
            recruit.packets();
            world.answer(
                to_userhash("clan_admin"),
                ClanEdited {
                    applied: true,
                    clan: Some(left),
                    departed: vec![to_userhash("clan_recruit")],
                },
            );
            admin.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            let sent = tables(&mut admin);
            assert_eq!(sent.len(), 1);
            assert!(!contains(&sent[0], "clan_recruit"));
            // The one who was kicked is told they are in no clan.
            assert_eq!(tables(&mut recruit), [[1u8]]);
        },
    );
}

/// The Clan Settings tab: each drop-down entry (numbered by its enum key) and
/// box becomes one change the admin asks for.
#[test]
fn an_admin_changes_the_clans_settings() {
    with_clan(&["clan_admin"], |engine, world, mut clients| {
        let mut admin = clients.pop().unwrap();
        open_settings(engine, &mut admin);
        for (component, slot) in [
            // Who can talk: enum 3725 key 3 is Sergeant+.
            ("clansettings:com_139", 3),
            // Who can kick: enum 3716 key 100 is Admin+.
            ("clansettings:com_153", 100),
            // Who can enter: enum 3718 key 1 is Anyone.
            ("clansettings:com_167", 1),
            // Time zone: enum 3711 key 78 is +01:00.
            ("clansettings:com_232", 78),
            ("clansettings:com_286", 25),
            ("clansettings:com_51", NONE),
            ("clansettings:com_52", NONE),
            ("clansettings:com_53", NONE),
        ] {
            click(engine, &mut admin, component, slot);
        }
        let asked: Vec<_> = world
            .take()
            .into_iter()
            .map(|request| match request {
                DbRequest::ClanEdit {
                    edit: ClanEdit::Setting(setting),
                    ..
                } => setting,
                _ => panic!("not a setting"),
            })
            .collect();
        assert_eq!(
            asked,
            [
                ClanSetting::RankTalk(2),
                ClanSetting::RankKick(100),
                ClanSetting::AllowGuests(true),
                ClanSetting::TimeOffset(60),
                ClanSetting::HomeWorld(25),
                ClanSetting::Recruiting(true),
                ClanSetting::ClanTime(false),
                ClanSetting::ClanTime(true),
            ]
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// "Invite": a recruiter uses the button on another player, who is shown the
/// invitation with the clan's settings (as a clan they only visit) and
/// accepts; the database adds them, and the whole clan is sent its table.
#[test]
fn a_recruiter_invites_a_player_who_accepts() {
    with_clan(
        &["clan_scout", "clan_recruit"],
        |engine, world, mut clients| {
            let mut recruit = clients.pop().unwrap();
            let mut scout = clients.pop().unwrap();
            let mut guest = {
                let mut guest = engine.harness_login_returning("clan_guest").unwrap();
                world
                    .responses
                    .send(DbResponse::Clan {
                        user37: to_userhash("clan_guest"),
                        clan: None,
                    })
                    .unwrap();
                guest.send(ClientProt::NoTimeout, &[]);
                engine.cycle();
                guest.packets();
                world.take();
                guest
            };
            scout.packets();
            recruit.packets();

            // A recruit who is not a recruiter does not bring anyone in.
            recruit.op_player_t(
                guest.pid,
                com("clan_chat:clan_invite_button"),
                NONE,
                TypeId::NULL,
            );
            engine.cycle();
            assert!(guest.packets().iter().all(|(op, _)| {
                *op != ServerProt::ClansettingsFull as u16 && *op != ServerProt::IfOpensub as u16
            }));

            scout.op_player_t(
                guest.pid,
                com("clan_chat:clan_invite_button"),
                NONE,
                TypeId::NULL,
            );
            engine.cycle();
            let packets = guest.packets();
            let shown = tables_of(&packets);
            assert_eq!(shown.len(), 1);
            assert_eq!(shown[0][0], 0, "the clan they are shown is a visited one");
            assert!(contains(&shown[0], "The Spoons"));
            assert!(
                server::subs(&packets)
                    .iter()
                    .any(|&(interface, _)| interface == 1095),
                "interface 1095 opens"
            );

            guest.resume_pausebutton(com("clan_join_invite:com_36"), NONE);
            engine.cycle();
            let requests = world.take();
            assert!(
                matches!(
                    &requests[..],
                    [DbRequest::ClanJoin { user37, clan: 3, inviter }]
                        if *user37 == to_userhash("clan_guest")
                            && *inviter == to_userhash("clan_scout")
                ),
                "{} requests",
                requests.len()
            );
            // The visited clan is let go, and the interface closes.
            assert_eq!(tables(&mut guest), [[0u8]]);

            let mut joined = clan();
            joined.members.push(member("clan_guest", 0, false));
            world.answer(
                to_userhash("clan_guest"),
                ClanEdited {
                    applied: true,
                    clan: Some(joined),
                    departed: vec![],
                },
            );
            guest.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            for client in [&mut guest, &mut scout, &mut recruit] {
                let sent = tables(client);
                assert_eq!(sent.len(), 1);
                assert_eq!(sent[0][0], 1, "their own clan");
                assert!(contains(&sent[0], "clan_guest"));
            }

            // A second press of Accept has nothing to accept.
            guest.resume_pausebutton(com("clan_join_invite:com_36"), NONE);
            engine.cycle();
            assert!(world.take().is_empty());
            assert!(engine.script_errors.take().is_empty());
        },
    );
}

/// Decline lets the visited clan go, and a player already in a clan is not
/// shown another's invitation.
#[test]
fn a_declined_invitation_asks_for_nothing_and_clanmates_are_not_invited() {
    with_clan(
        &["clan_scout", "clan_recruit"],
        |engine, world, mut clients| {
            let mut recruit = clients.pop().unwrap();
            let mut scout = clients.pop().unwrap();
            scout.packets();
            recruit.packets();
            scout.op_player_t(
                recruit.pid,
                com("clan_chat:clan_invite_button"),
                NONE,
                TypeId::NULL,
            );
            engine.cycle();
            assert!(tables(&mut recruit).is_empty(), "already in a clan");

            let mut guest = engine.harness_login_returning("clan_guest2").unwrap();
            world
                .responses
                .send(DbResponse::Clan {
                    user37: to_userhash("clan_guest2"),
                    clan: None,
                })
                .unwrap();
            guest.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            guest.packets();
            world.take();

            scout.op_player_t(
                guest.pid,
                com("clan_chat:clan_invite_button"),
                NONE,
                TypeId::NULL,
            );
            engine.cycle();
            guest.packets();
            click(engine, &mut guest, "clan_join_invite:com_46", NONE);
            assert_eq!(tables(&mut guest), [[0u8]]);
            guest.resume_pausebutton(com("clan_join_invite:com_36"), NONE);
            engine.cycle();
            assert!(world.take().is_empty());
        },
    );
}

/// Leave Clan, on the clan chat tab: the database takes the player out, and
/// they are told they are in no clan.
#[test]
fn leaving_the_clan_asks_the_database_and_clears_the_table() {
    with_clan(&["clan_recruit"], |engine, world, mut clients| {
        let mut recruit = clients.pop().unwrap();
        click(
            engine,
            &mut recruit,
            "clan_chat:leave_clan_button_active_layer",
            NONE,
        );
        let requests = world.take();
        assert!(
            matches!(
                &requests[..],
                [DbRequest::ClanEdit { user37, edit: ClanEdit::Leave }]
                    if *user37 == to_userhash("clan_recruit")
            ),
            "{} requests",
            requests.len()
        );
        recruit.packets();
        let mut left = clan();
        left.members.remove(2);
        world.answer(
            to_userhash("clan_recruit"),
            ClanEdited {
                applied: true,
                clan: Some(left),
                departed: vec![to_userhash("clan_recruit")],
            },
        );
        recruit.send(ClientProt::NoTimeout, &[]);
        engine.cycle();
        assert_eq!(tables(&mut recruit), [[1u8]]);
    });
}

/// A change the database refused is still answered with the clan as it is, so
/// that a drop-down the client changed on its own goes back.
#[test]
fn a_refused_change_resends_the_table_to_the_asker_only() {
    with_clan(
        &["clan_admin", "clan_recruit"],
        |engine, world, mut clients| {
            let mut recruit = clients.pop().unwrap();
            let mut admin = clients.pop().unwrap();
            admin.packets();
            recruit.packets();
            world.answer(
                to_userhash("clan_admin"),
                ClanEdited {
                    applied: false,
                    clan: Some(clan()),
                    departed: vec![],
                },
            );
            admin.send(ClientProt::NoTimeout, &[]);
            engine.cycle();
            assert_eq!(tables(&mut admin).len(), 1);
            assert!(tables(&mut recruit).is_empty());
        },
    );
}

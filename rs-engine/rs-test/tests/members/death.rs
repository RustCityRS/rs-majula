//! The backpack keeps its ops after a death.
//!
//! 289's death runs `~initalltabs` again, which at 647 re-opens every tab.
//! Opening a sub where one is open closes it first, and the client's close
//! drops every event the server set on that interface (`Class83.method563`),
//! so a tab's IF_SETEVENTS must follow its IF_OPENSUB. The case keeps the
//! client's event table from the packets the server sends, as the client
//! does, and kills the player.
//!
//! 647's death opens the Items Kept on Death screen (interface 18): the
//! client's clicks and drags on its lists, and Confirm, are what the cases
//! below drive, over the real packets. The `#testscript` labels of
//! `death_tests.rs2` and `deathkeep_tests.rs2` run here too.
//!
//! The death plays 289's death jingle, `death2`: 2011's jingle 90 by 647's
//! midi.pack (void-634's `death`).

#![cfg(since_530)]

use std::collections::{HashMap, HashSet};

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
#[cfg(since_647)]
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::server;
use rs_vm::ops::test::{calls_for, forget_calls};
use rs_vm::subject::ScriptSubject;

/// The client's open subs (parent -> interface) and server-set events
/// (component, slot), kept as `MapAreaConfig` keeps them.
#[derive(Default)]
struct ClientInterfaces {
    subs: HashMap<i32, i32>,
    events: HashSet<(i32, i32)>,
}

impl ClientInterfaces {
    fn close(&mut self, iface: i32) {
        self.events
            .retain(|(com, _)| (*com as u32 >> 16) as i32 != iface);
    }

    fn read(&mut self, packets: &[(u16, Vec<u8>)]) {
        for packet in packets {
            let one = std::slice::from_ref(packet);
            for (iface, parent) in server::subs(one) {
                if let Some(old) = self.subs.insert(parent, iface as i32) {
                    self.close(old);
                }
            }
            for parent in server::closes(one) {
                if let Some(old) = self.subs.remove(&parent) {
                    self.close(old);
                }
            }
            for (com, from, to, _) in server::events(one) {
                for slot in from..=to {
                    self.events.insert((com, slot as i32));
                }
            }
        }
    }
}

fn ticks(
    engine: &mut Engine,
    client: &mut HarnessClient,
    ui: &mut ClientInterfaces,
    n: usize,
) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.cycle();
        let packets = client.packets();
        ui.read(&packets);
        said.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

#[cfg(since_647)]
#[test]
fn the_backpack_keeps_its_ops_after_a_death() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("mortal").expect("login");
        let mut ui = ClientInterfaces::default();
        ticks(engine, &mut client, &mut ui, 2);
        assert!(
            ui.events.contains(&(BACKPACK, 0)),
            "login gives the backpack its ops"
        );

        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[queue,player_death]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("death");
        let said = ticks(engine, &mut client, &mut ui, 8);
        assert!(
            said.iter().any(|m| m == "Oh dear, you are dead!"),
            "the player died; the game said {said:?}"
        );
        assert!(
            (0..28).all(|slot| ui.events.contains(&(BACKPACK, slot))),
            "every backpack slot keeps its ops after the death"
        );
    });
}

#[test]
fn a_death_plays_the_death_jingle() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("mortal2").expect("login");
        let mut ui = ClientInterfaces::default();
        ticks(engine, &mut client, &mut ui, 2);
        forget_calls();
        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[queue,player_death]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("death");
        let said = ticks(engine, &mut client, &mut ui, 8);
        assert!(
            said.iter().any(|m| m == "Oh dear, you are dead!"),
            "the player died; the game said {said:?}"
        );
        let jingles = calls_for("midi_jingle");
        assert!(
            jingles.iter().any(|a| a == "90"),
            "jingle 90 played; midi_jingle calls {jingles:?}"
        );
    });
}

/// The death screen's labels (647's content, `deathkeep_tests.rs2` and
/// `death_tests.rs2`).
#[cfg(all(since_647, before_742))]
#[test]
fn the_death_labels_pass() {
    let passed = runner::on_loaded_engine(|engine| {
        let dir = runner::content_dir().join("scripts/_test/scripts/player");
        let mut names = Vec::new();
        for file in ["deathkeep_tests.rs2", "death_tests.rs2"] {
            let source = std::fs::read_to_string(dir.join(file)).expect("tests");
            names.extend(source.lines().filter_map(|l| {
                let rest = l.trim().strip_prefix("[label,")?;
                Some(rest[..rest.find(']')?].to_owned())
            }));
        }
        assert!(names.len() > 10, "found {} labels", names.len());
        let results: Vec<_> = names
            .iter()
            .map(|n| {
                let result = runner::run_label(engine, n);
                for error in engine.script_errors.take() {
                    println!("  script error in {n}: {error:?}");
                }
                result
            })
            .collect();
        runner::report(&results)
    });
    assert!(passed, "some death labels failed; see the report above");
}

/// varplayer 1747's value as the client was last told it.
#[cfg(all(since_647, before_742))]
fn varp_1747(packets: &[(u16, Vec<u8>)], last: &mut i32) -> i32 {
    for (id, value) in server::varps(packets) {
        if id == 1747 {
            *last = value;
        }
    }
    *last
}

/// The four protected slots of varplayer 1747 (varbits 9222 to 9225).
#[cfg(all(since_647, before_742))]
fn slots(varp: i32) -> [i32; 4] {
    [0, 1, 2, 3].map(|n| (varp >> (6 * n)) & 63)
}

/// Dies with four objs and drives the screen as a client: unprotect the
/// whip, protect the lobster from "available", drag the whip back onto the
/// second slot, pick the Lumbridge Castle respawn, Confirm.
#[cfg(all(since_647, before_742))]
#[test]
fn the_death_screen_takes_clicks_and_drags_and_confirm_respawns() {
    use rs_protocol::network::game::client::close_modal::CloseModal;
    use rs_test::names::com;
    use rs_ver::TypeId;

    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("dying").expect("login");
        let mut ui = ClientInterfaces::default();
        ticks(engine, &mut client, &mut ui, 2);
        let obj =
            |engine: &Engine, name: &str| engine.cache.objs.get_by_debugname(name).unwrap().id;
        let (whip, plate, scim, lobster) = (
            obj(engine, "abyssal_whip"),
            obj(engine, "rune_platebody"),
            obj(engine, "rune_scimitar"),
            obj(engine, "lobster"),
        );
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let worn_size = engine.harness_player(client.pid).unwrap().invs[&worn]
            .slots
            .len() as i32;
        {
            let held = engine
                .harness_player_mut(client.pid)
                .unwrap()
                .invs
                .get_mut(&inv)
                .unwrap();
            held.set(0, whip, 1);
            held.set(1, plate, 1);
            held.set(2, scim, 1);
            held.set(3, lobster, 1);
        }
        let first = worn_size + 1;
        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[queue,player_death]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("death");
        let mut varp = 0;
        let mut subs = Vec::new();
        let mut minimap = Vec::new();
        for _ in 0..10 {
            engine.cycle();
            let packets = client.packets();
            minimap.extend(server::minimap_states(&packets));
            ui.read(&packets);
            subs.extend(server::subs(&packets));
            varp_1747(&packets, &mut varp);
        }
        assert!(
            subs.iter()
                .any(|(iface, _)| *iface == rs_test::names::iface("deathkeep_select")),
            "the death opened the screen; subs {subs:?}"
        );
        // SWAtOlftPmM, 25-35s: the minimap is black while the screen is open.
        assert_eq!(minimap.last(), Some(&2), "the minimap is blacked out; {minimap:?}");
        let available = com("deathkeep_select:available");
        let protected = com("deathkeep_select:protected");
        let respawns = com("deathkeep_select:com_45");
        assert!(ui.events.contains(&(available, 0)) && ui.events.contains(&(protected, 3)));
        assert!(
            ui.events.contains(&(respawns, 4)),
            "the respawn list takes clicks"
        );
        assert_eq!(
            slots(varp),
            [first, first + 1, first + 2, 0],
            "the three dearest"
        );
        assert_eq!(
            engine.harness_player(client.pid).unwrap().invs[&inv]
                .get(3)
                .map(|i| i.obj),
            Some(lobster),
            "nothing moves before Confirm"
        );

        let mut step =
            |engine: &mut Engine, client: &mut HarnessClient, ui: &mut ClientInterfaces| {
                engine.cycle();
                let packets = client.packets();
                ui.read(&packets);
                varp_1747(&packets, &mut varp);
                let errors = engine.script_errors.take();
                assert!(errors.is_empty(), "script errors {errors:?}");
                varp
            };
        client.if_button(1, protected, 0, whip);
        let v = step(engine, &mut client, &mut ui);
        assert_eq!(
            slots(v),
            [0, first + 1, first + 2, 0],
            "Unprotect empties the slot"
        );
        client.if_button(1, available, (first + 3) as u16, lobster);
        let v = step(engine, &mut client, &mut ui);
        assert_eq!(
            slots(v),
            [first + 3, first + 1, first + 2, 0],
            "Protect fills the first free slot"
        );
        // The whip dragged from "available" onto the second slot replaces the platebody.
        client.if_button_d(available, first as u16, whip, protected, 1, plate);
        let v = step(engine, &mut client, &mut ui);
        assert_eq!(
            slots(v),
            [first + 3, first, first + 2, 0],
            "a drag fills the slot it lands on"
        );
        // A click with no obj of that slot, or on a slot past the list, changes nothing.
        client.if_button(1, available, (first + 20) as u16, TypeId::NULL);
        let v = step(engine, &mut client, &mut ui);
        assert_eq!(slots(v), [first + 3, first, first + 2, 0]);
        client.if_button(1, respawns, 1, TypeId::NULL);
        engine.cycle();
        client.packets();
        assert_eq!(
            engine.harness_player(client.pid).unwrap().invs[&inv]
                .get(0)
                .map(|i| i.obj),
            Some(whip),
            "clicks move nothing either"
        );

        client.send_msg(&CloseModal);
        for _ in 0..6 {
            engine.cycle();
            let packets = client.packets();
            minimap.extend(server::minimap_states(&packets));
            ui.read(&packets);
        }
        assert_eq!(minimap.last(), Some(&0), "Confirm gives the minimap back; {minimap:?}");
        let held = &engine.harness_player(client.pid).unwrap().invs[&inv];
        let have = |o: TypeId| held.slots.iter().flatten().any(|i| i.obj == o);
        assert!(
            have(lobster) && have(whip) && have(scim),
            "the chosen three are kept"
        );
        assert!(!have(plate), "the platebody the player left out dropped");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "script errors {errors:?}");
    });
}

/// The worn tab's button opens the screen of what a death would keep, and its
/// toggle shows the Wilderness's.
#[cfg(all(since_647, before_742))]
#[test]
fn the_worn_tabs_button_opens_the_items_kept_screen() {
    use rs_test::names::{com, iface};
    use rs_ver::TypeId;

    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("kept_view").expect("login");
        let mut ui = ClientInterfaces::default();
        ticks(engine, &mut client, &mut ui, 2);
        let whip = engine
            .cache
            .objs
            .get_by_debugname("abyssal_whip")
            .unwrap()
            .id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, whip, 1);
        client.if_button(
            1,
            com("wornitems:deathkeep_container"),
            u16::MAX,
            TypeId::NULL,
        );
        let mut varp = 0;
        let mut subs = Vec::new();
        for _ in 0..3 {
            engine.cycle();
            let packets = client.packets();
            subs.extend(server::subs(&packets));
            varp_1747(&packets, &mut varp);
        }
        assert!(
            subs.iter().any(|(i, _)| *i == iface("deathkeep_info")),
            "opened; subs {subs:?}"
        );
        assert_eq!(varp >> 26 & 7, 3, "three to keep");
        assert_eq!(varp >> 24 & 3, 0, "the usual screen");
        client.if_button(1, com("deathkeep_info:com_28"), u16::MAX, TypeId::NULL);
        for _ in 0..2 {
            engine.cycle();
            varp_1747(&client.packets(), &mut varp);
        }
        assert_eq!(varp >> 24 & 3, 1, "the Wilderness's screen");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "script errors {errors:?}");
    });
}

//! 2011's world map: interface 755 (worldmap), opened over the whole screen.
//!
//! The globe beside the minimap (548:179 worldmap_icon fixed, 746:179
//! worldmap_button resizable) swaps the gameframe for 755 with IF_OPENTOP.
//! The client draws everything on it (zoom, panning, the key, search); the
//! server tells it where the player is through two varcs it reads when the
//! map loads: 622, the map's centre (clientscript 1369 worldmap_init), and
//! 674, "You are here" (clientscript 2045 worldmap_overlay). The close
//! button (755:44) puts the player's frame back. "World map view cannot be
//! accessed during combat" (2011 wiki, World map, rev 2011-05-10; Jagex
//! Knowledge Base, Controls - World Map View, snapshot 2011-05-20).
//!
//! IF_OPENTOP is `p2_alt1(interface) p1_alt1(mode)`; CLIENT_SETVARC_LARGE is
//! `p4_alt1(value) p2_alt3(id)`.

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_protocol::network::game::client::click_world_map::ClickWorldMap;
use rs_protocol::network::game::client::window_status::WindowStatus;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::INVENTORY as BACKPACK;
use rs_test::names::com;
use rs_test::runner;
use rs_test::server;
use rs_util::{Clock, Pid};
use rs_ver::TypeId;
use rs_vm::ops::test::{calls_for, forget_calls, set_recording};

const FIXED: u16 = 548;
const RESIZABLE: u16 = 746;
const WORLDMAP: u16 = 755;
/// The globe: toplevel:worldmap_icon, toplevel_fullscreen:worldmap_button.
fn globe_fixed() -> i32 {
    com("toplevel:worldmap_icon")
}

fn globe_resizable() -> i32 {
    com("toplevel_fullscreen:worldmap_button")
}

/// worldmap:close, worldmap:sort_button.
fn close() -> i32 {
    com("worldmap:close")
}

fn sort() -> i32 {
    com("worldmap:sort_button")
}

/// worldmap:com_49, the key: its option lines are dynamic slots 0-19.
fn key_list() -> i32 {
    com("worldmap:com_49")
}

/// The key's order (varpbit 5367, bits 0-1) and options (6174-6177, bits 2-5).
const KEY_VARP: u16 = 463;
/// worldmap:arrow_waypoint, the marker on the map ("Clear marker", op10).
fn waypoint() -> i32 {
    com("worldmap:arrow_waypoint")
}

/// "Your marker", a coord.
const MARKER: u16 = 1159;
/// The map's centre and "You are here".
const VARC_CENTRE: u16 = 622;
const VARC_YOU_ARE_HERE: u16 = 674;
/// %lastcombat.
const LASTCOMBAT: u16 = 38;
/// Lumbridge, outside the castle.
const TILE: (u16, u16) = (3222, 3218);
const BUSY: &str = "Please finish what you are doing before opening the world map.";

type Packets = Vec<(u16, Vec<u8>)>;

fn packed(level: i32, x: u16, z: u16) -> i32 {
    (level << 28) | ((x as i32) << 14) | z as i32
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Packets {
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.tick();
        packets.extend(client.packets());
    }
    packets
}

fn button(client: &mut HarnessClient, op: u8, com: i32, slot: u16) {
    client.if_button(op, com, slot, TypeId::NULL);
}

/// Each IF_OPENTOP's interface, in the order sent.
fn tops(packets: &[(u16, Vec<u8>)]) -> Vec<u16> {
    top_modes(packets).into_iter().map(|(top, _)| top).collect()
}

/// Each IF_OPENTOP as `(interface, mode)`.
fn top_modes(packets: &[(u16, Vec<u8>)]) -> Vec<(u16, u8)> {
    server::tops(packets)
}

/// Each varc set as `(id, value)`.
fn varcs(packets: &[(u16, Vec<u8>)]) -> Vec<(u16, i32)> {
    server::varcs(packets)
}

/// Where a packet first appears among `packets`.
fn first(packets: &[(u16, Vec<u8>)], prot: ServerProt) -> Option<usize> {
    let opcode = prot as u16;
    packets.iter().position(|(op, _)| *op == opcode)
}

fn messages(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// A returning player at Lumbridge, in `mode` (1 fixed, 2 resizable).
fn player(engine: &mut Engine, name: &str, mode: u8) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, TILE.0, TILE.1)
        .expect("login");
    engine.tick();
    if mode != 1 {
        client.send_msg(&WindowStatus {
            mode,
            width: 1024,
            height: 768,
            antialias: 0,
        });
    }
    // A new player's %lastcombat is 0: on a fresh engine's first eight ticks
    // that reads as a fight that has just ended.
    let settle = 2 + Clock::new(10).saturating_sub(engine.clock) as usize;
    ticks(engine, &mut client, settle);
    client
}

fn toplevel(engine: &Engine, pid: Pid) -> u16 {
    engine.harness_player(pid).unwrap().toplevel
}

/// The globe, fixed: the map's centre and "You are here" are the player's
/// tile, and both arrive before the IF_OPENTOP that loads the map, since
/// worldmap_init reads varc 622 as 755 loads.
#[test]
fn globe_opens_the_map_on_the_players_tile() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_open", 1);
        assert_eq!(toplevel(engine, client.pid), FIXED);
        button(&mut client, 1, globe_fixed(), 0xFFFF);
        let packets = ticks(engine, &mut client, 1);
        let here = packed(0, TILE.0, TILE.1);
        let sent = varcs(&packets);
        assert!(
            sent.contains(&(VARC_CENTRE, here)),
            "varc 622 = the player's tile; sent {sent:?}, said {:?}",
            messages(&packets)
        );
        assert!(
            sent.contains(&(VARC_YOU_ARE_HERE, here)),
            "varc 674 = the player's tile; sent {sent:?}"
        );
        assert_eq!(tops(&packets), vec![WORLDMAP], "the map opens on top");
        assert!(
            first(&packets, ServerProt::VarcLarge) < first(&packets, ServerProt::IfOpentop),
            "the varcs reach the client before the map loads"
        );
        assert_eq!(toplevel(engine, client.pid), WORLDMAP);
        assert!(
            !engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(BACKPACK),
            "the map replaces the whole screen"
        );
    });
}

#[test]
fn resizable_globe_opens_the_map() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_resizable", 2);
        assert_eq!(toplevel(engine, client.pid), RESIZABLE);
        button(&mut client, 1, globe_resizable(), 0xFFFF);
        let packets = ticks(engine, &mut client, 1);
        let here = packed(0, TILE.0, TILE.1);
        assert!(varcs(&packets).contains(&(VARC_CENTRE, here)));
        assert!(varcs(&packets).contains(&(VARC_YOU_ARE_HERE, here)));
        assert_eq!(tops(&packets), vec![WORLDMAP]);
    });
}

/// The close button puts back the frame the player plays in. The client
/// keeps every sub-interface across IF_OPENTOP, so nothing is re-sent. Mode 2
/// has the client rebuild the scene behind "Loading - please wait.", as 2011
/// shows after the map (YouTube 0PgitXjVAiU, 2011-02-09, 09:24).
#[test]
fn close_returns_to_the_players_frame() {
    runner::on_loaded_engine(|engine| {
        for (name, mode, frame, globe) in [
            ("wm_close_fixed", 1, FIXED, globe_fixed()),
            ("wm_close_resizable", 2, RESIZABLE, globe_resizable()),
        ] {
            let mut client = player(engine, name, mode);
            button(&mut client, 1, globe, 0xFFFF);
            ticks(engine, &mut client, 1);
            assert_eq!(toplevel(engine, client.pid), WORLDMAP, "{name}: open");
            button(&mut client, 1, close(), 0xFFFF);
            let packets = ticks(engine, &mut client, 1);
            assert_eq!(
                top_modes(&packets),
                vec![(frame, 2)],
                "{name}: back to {frame}, rebuilding the scene"
            );
            assert_eq!(
                first(&packets, ServerProt::IfOpensub),
                None,
                "{name}: no sub re-sent"
            );
            assert!(
                engine
                    .harness_player(client.pid)
                    .unwrap()
                    .is_interface_open(BACKPACK),
                "{name}: the backpack is back"
            );
        }
    });
}

/// "you will not be able to load the world map while you are in combat"
/// (Jagex Knowledge Base, Controls - World Map View, snapshot 2011-05-20).
/// The refusal's text is not sourced: the magic carpet's is used (2011 wiki,
/// Magic carpet, rev 2011-04-17).
#[test]
fn the_map_will_not_open_in_combat() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_combat", 1);
        let clock = engine.clock;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(LASTCOMBAT, VarValue::Int(clock.int()));
        button(&mut client, 1, globe_fixed(), 0xFFFF);
        let packets = ticks(engine, &mut client, 1);
        assert_eq!(tops(&packets), Vec::<u16>::new(), "not in combat");
        assert_eq!(toplevel(engine, client.pid), FIXED);
        assert!(
            messages(&packets).iter().any(|m| m == BUSY),
            "the refusal; said {:?}",
            messages(&packets)
        );

        // Eight ticks after the last hit, it opens.
        ticks(engine, &mut client, 8);
        button(&mut client, 1, globe_fixed(), 0xFFFF);
        let packets = ticks(engine, &mut client, 1);
        assert_eq!(tops(&packets), vec![WORLDMAP], "out of combat");
    });
}

#[test]
fn the_map_will_not_open_while_busy() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_busy", 1);
        let clock = engine.clock;
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.state.delayed = true;
            player.state.delayed_until = clock + 5;
        }
        button(&mut client, 1, globe_fixed(), 0xFFFF);
        let packets = ticks(engine, &mut client, 1);
        assert_eq!(tops(&packets), Vec::<u16>::new(), "not while delayed");
        assert!(
            messages(&packets).iter().any(|m| m == BUSY),
            "the refusal; said {:?}",
            messages(&packets)
        );
    });
}

/// After the map closes, its buttons are not on screen: a press on one (a
/// stale or forged click) runs nothing.
#[test]
fn map_buttons_are_refused_when_the_map_is_shut() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_shut", 1);
        button(&mut client, 1, globe_fixed(), 0xFFFF);
        ticks(engine, &mut client, 1);
        assert_eq!(toplevel(engine, client.pid), WORLDMAP, "open");
        button(&mut client, 1, close(), 0xFFFF);
        ticks(engine, &mut client, 1);
        assert_eq!(toplevel(engine, client.pid), FIXED, "shut");

        button(&mut client, 1, close(), 0xFFFF);
        button(&mut client, 1, sort(), 0xFFFF);
        let packets = ticks(engine, &mut client, 1);
        assert_eq!(tops(&packets), Vec::<u16>::new(), "nothing re-opens");
        assert_eq!(toplevel(engine, client.pid), FIXED);
    });
}

/// Others see the player reading the map while it is open (Jagex news 2419,
/// 9 November 2009): seq 5354, void-634's open_map. Closing it ends the pose.
#[test]
fn the_map_shows_the_player_reading() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_reading", 1);
        set_recording(true);
        forget_calls();
        button(&mut client, 1, globe_fixed(), 0xFFFF);
        ticks(engine, &mut client, 1);
        let opened = calls_for("anim");
        forget_calls();
        button(&mut client, 1, close(), 0xFFFF);
        ticks(engine, &mut client, 1);
        let closed = calls_for("anim");
        set_recording(false);
        assert_eq!(opened, vec!["5354"], "reading the map");
        assert_eq!(closed, vec!["-1"], "and no longer");
    });
}
/// Each IF_SETEVENTS as `(com, from, to, events)`: `p2_alt2(from)
/// p4_alt3(events) p4_alt3(com) p2_alt3(to)`.
fn events(packets: &[(u16, Vec<u8>)]) -> Vec<(i32, u16, u16, i32)> {
    server::events(packets)
}

fn varp(engine: &Engine, pid: Pid, id: u16) -> i32 {
    engine.harness_player(pid).unwrap().vars.get(id).as_int()
}

/// Opens the map from the fixed globe.
fn open_map(engine: &mut Engine, client: &mut HarnessClient) -> Packets {
    button(client, 1, globe_fixed(), 0xFFFF);
    let packets = ticks(engine, client, 1);
    assert_eq!(toplevel(engine, client.pid), WORLDMAP, "the map is open");
    packets
}

/// The key's option lines are dynamic children of 755:49 (clientscript_285), slots
/// 0-19; the client sends their ops only for the slots the server enables.
#[test]
fn opening_allows_the_key_options() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_events", 1);
        let packets = open_map(engine, &mut client);
        let ev = events(&packets);
        assert!(
            ev.iter()
                .any(|&(c, f, t, ops)| c == key_list() && f == 0 && t == 19 && ops & (1 << 1) != 0),
            "755:49 slots 0-19, op1; sent {ev:?}"
        );
    });
}

/// "Re-sort key" steps Traditional (0), Alphabetical (1), Categorised (2) and
/// back (clientscripts 692 worldmap_keysort_button, 1839), in varpbit 5367.
#[test]
fn resort_steps_traditional_alphabetical_categorised() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_sort", 1);
        open_map(engine, &mut client);
        assert_eq!(varp(engine, client.pid, KEY_VARP) & 3, 0, "Traditional");
        for want in [1, 2, 0] {
            button(&mut client, 1, sort(), 0xFFFF);
            ticks(engine, &mut client, 1);
            assert_eq!(varp(engine, client.pid, KEY_VARP) & 3, want);
        }
    });
}

/// clientscript_285 lays each option line out as two clickable children: "You are
/// here" 0 and 1 (varpbit 6174, bit 2), intra-map links 3 and 4 (6175, bit 3),
/// map labels 11 and 12 (6176, bit 4), icon tooltips 14 and 16 (6177, bit 5).
/// The client relabels the line; the server flips the bit.
#[test]
fn each_key_option_flips_its_own_bit() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_options", 1);
        open_map(engine, &mut client);
        for (slot, bit) in [
            (0, 2),
            (1, 2),
            (3, 3),
            (4, 3),
            (11, 4),
            (12, 4),
            (14, 5),
            (16, 5),
        ] {
            let before = varp(engine, client.pid, KEY_VARP);
            button(&mut client, 1, key_list(), slot);
            ticks(engine, &mut client, 1);
            let after = varp(engine, client.pid, KEY_VARP);
            assert_eq!(after ^ before, 1 << bit, "slot {slot} flips bit {bit}");
        }
        for slot in [2, 5, 6, 7, 8, 9, 10, 13, 15, 17, 20, 40] {
            let before = varp(engine, client.pid, KEY_VARP);
            button(&mut client, 1, key_list(), slot);
            ticks(engine, &mut client, 1);
            assert_eq!(
                varp(engine, client.pid, KEY_VARP),
                before,
                "slot {slot} changes nothing"
            );
        }
    });
}

/// The key's order and options last the session, as cache 786 has varp 463:
/// nothing from 2011 shows them outliving a logout (void-634 saves them).
#[test]
fn the_key_settings_last_the_session() {
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_id(TypeId::new(KEY_VARP))
            .expect("varp 463");
        assert!(varp.scope == VarPlayerScope::Temp, "not saved");
    });
}

/// Each HINT_ARROW as the client reads it: `(slot, type, icon, tile)`, the
/// tile `(level, x, z, height, range)` for types 2-6.
type Hint = (u8, u8, u8, Option<(u8, u16, u16, u8, u16)>);

fn hints(packets: &[(u16, Vec<u8>)]) -> Vec<Hint> {
    packets
        .iter()
        .filter(|(op, _)| *op == ServerProt::HintArrow as u16)
        .map(|(_, p)| {
            let (slot, kind) = (p[0] >> 5, p[0] & 0x1F);
            let tile = (2..=6).contains(&kind).then(|| {
                (
                    p[2],
                    u16::from_be_bytes([p[3], p[4]]),
                    u16::from_be_bytes([p[5], p[6]]),
                    p[7],
                    u16::from_be_bytes([p[8], p[9]]),
                )
            });
            (slot, kind, p[1], tile)
        })
        .collect()
}

/// Each varp the client was sent, as `(varp, value)`.
fn varp_sends(packets: &[(u16, Vec<u8>)]) -> Vec<(u16, i32)> {
    server::varps(packets)
}

/// CLICKWORLDMAP: `level << 28 | x << 14 | z`.
fn press(client: &mut HarnessClient, coord: i32) {
    client.send_msg(&ClickWorldMap {
        coord: coord as u32,
    });
}

/// A press on the map at `x`, `z`.
fn click_map(client: &mut HarnessClient, x: u16, z: u16) {
    press(client, packed(0, x, z));
}

/// A double-click on the map at `x`, `z`: two presses in one tick.
fn double_click(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) -> Packets {
    click_map(client, x, z);
    click_map(client, x, z);
    ticks(engine, client, 1)
}

const SPOT: (u16, u16) = (3165, 3305);

/// Two presses on one tile within a tick set the marker (varp 1159) and its
/// hint arrow: slot 7, the blue icon 2, the tile's centre, the largest range.
#[test]
fn a_double_click_sets_the_marker() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_marker", 1);
        open_map(engine, &mut client);
        let packets = double_click(engine, &mut client, SPOT.0, SPOT.1);
        assert_eq!(
            varp(engine, client.pid, MARKER),
            packed(0, SPOT.0, SPOT.1),
            "Your marker"
        );
        assert!(
            varp_sends(&packets).contains(&(MARKER, packed(0, SPOT.0, SPOT.1))),
            "the client is told, and draws it on the map"
        );
        assert_eq!(
            hints(&packets),
            vec![(7, 2, 2, Some((0, SPOT.0, SPOT.1, 0, 65535)))],
            "its arrow"
        );

        // The second press on the next tick counts too.
        let other = (SPOT.0 + 10, SPOT.1);
        click_map(&mut client, other.0, other.1);
        ticks(engine, &mut client, 1);
        click_map(&mut client, other.0, other.1);
        ticks(engine, &mut client, 1);
        assert_eq!(
            varp(engine, client.pid, MARKER),
            packed(0, other.0, other.1)
        );
    });
}

/// One press, presses on two tiles, or two on one tile two ticks apart set
/// nothing.
#[test]
fn single_or_scattered_clicks_set_nothing() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_scatter", 1);
        open_map(engine, &mut client);
        let mut sent = Vec::new();
        click_map(&mut client, SPOT.0, SPOT.1);
        sent.extend(ticks(engine, &mut client, 3));
        click_map(&mut client, SPOT.0, SPOT.1);
        click_map(&mut client, SPOT.0 + 1, SPOT.1);
        sent.extend(ticks(engine, &mut client, 1));
        click_map(&mut client, SPOT.0 + 5, SPOT.1);
        sent.extend(ticks(engine, &mut client, 2));
        click_map(&mut client, SPOT.0 + 5, SPOT.1);
        sent.extend(ticks(engine, &mut client, 1));
        assert_eq!(varp(engine, client.pid, MARKER), -1, "no marker");
        assert_eq!(hints(&sent), Vec::<Hint>::new(), "no arrow");
    });
}

/// "Clear your marker" on the globe (op2), in the key (slots 18 and 19) and
/// "Clear marker" on the marker itself (755:42 op10) each clear the varp and
/// stop the marker's slot, only that one.
#[test]
fn every_clear_path_clears_the_marker() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_clear", 1);
        for (what, op, com, slot, map_up) in [
            ("poh_globe_1", 2, globe_fixed(), 0xFFFF, false),
            ("key 18", 1, key_list(), 18, true),
            ("key 19", 1, key_list(), 19, true),
            ("marker", 10, waypoint(), 0xFFFF, true),
        ] {
            open_map(engine, &mut client);
            double_click(engine, &mut client, SPOT.0, SPOT.1);
            assert_eq!(varp(engine, client.pid, MARKER), packed(0, SPOT.0, SPOT.1));
            if !map_up {
                button(&mut client, 1, close(), 0xFFFF);
                ticks(engine, &mut client, 1);
            }
            button(&mut client, op, com, slot);
            let packets = ticks(engine, &mut client, 1);
            assert_eq!(varp(engine, client.pid, MARKER), -1, "{what} clears it");
            assert!(
                varp_sends(&packets).contains(&(MARKER, -1)),
                "{what}: the client is told (clientscript 334 drops the globe's op2)"
            );
            assert_eq!(
                hints(&packets),
                vec![(7, 0, 0, None)],
                "{what} stops slot 7"
            );
            if map_up {
                button(&mut client, 1, close(), 0xFFFF);
                ticks(engine, &mut client, 1);
            }
        }
    });
}

/// The marker's arrow lives in its own slot: setting and clearing it never
/// sends anything for slot 0, where quests and the tutorial put theirs
/// (hint_coord), so the client keeps those.
#[test]
fn the_marker_arrow_leaves_quest_arrows_alone() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_slots", 1);
        open_map(engine, &mut client);
        let mut sent = double_click(engine, &mut client, SPOT.0, SPOT.1);
        button(&mut client, 1, key_list(), 19);
        sent.extend(ticks(engine, &mut client, 1));
        let slots: Vec<u8> = hints(&sent).iter().map(|h| h.0).collect();
        assert_eq!(slots, vec![7, 7], "set and stop, both in slot 7");
    });
}

/// The marker lasts the session, as cache 786 has varp 1159: nothing from
/// 2011 shows one outliving a logout (void-634 saves it).
#[test]
fn the_marker_lasts_the_session() {
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_id(TypeId::new(MARKER))
            .expect("varp 1159");
        assert!(varp.scope == VarPlayerScope::Temp, "not saved");
    });
}

/// Content without [proc,clickworldmap] (any other revision's, or 647's
/// before it) ignores CLICKWORLDMAP: no error, nothing changes.
#[test]
fn a_map_press_without_the_proc_is_ignored() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_noproc", 1);
        open_map(engine, &mut client);
        let id = engine
            .scripts
            .names
            .remove("[proc,clickworldmap]")
            .expect("647's content has the proc");
        let packets = double_click(engine, &mut client, SPOT.0, SPOT.1);
        engine
            .scripts
            .names
            .insert("[proc,clickworldmap]".into(), id);
        assert_eq!(messages(&packets), Vec::<String>::new(), "no error");
        assert_eq!(varp(engine, client.pid, MARKER), -1, "no marker");
    });
}

/// A press with the map shut (stale or forged) runs nothing.
#[test]
fn a_map_press_with_the_map_shut_is_refused() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_press_shut", 1);
        let packets = double_click(engine, &mut client, SPOT.0, SPOT.1);
        assert_eq!(varp(engine, client.pid, MARKER), -1, "no marker");
        assert_eq!(hints(&packets), Vec::<Hint>::new(), "no arrow");
    });
}

/// A level above 3 is not a coord, and coord 0 is a press off the map.
#[test]
fn a_bad_coord_sets_nothing() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, "wm_bad_coord", 1);
        open_map(engine, &mut client);
        for coord in [packed(4, SPOT.0, SPOT.1), 0] {
            press(&mut client, coord);
            press(&mut client, coord);
            let packets = ticks(engine, &mut client, 1);
            assert_eq!(varp(engine, client.pid, MARKER), -1, "{coord}: no marker");
            assert_eq!(hints(&packets), Vec::<Hint>::new(), "{coord}: no arrow");
        }
    });
}

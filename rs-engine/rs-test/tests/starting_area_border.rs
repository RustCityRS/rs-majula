//! 2011's starting-area border (the Advisors and Objectives update of 17 September 2009): each gap
//! in the fence round Lumbridge, Draynor and Varrock has two Border guard locs (cache 786:
//! 45857-45863) over cache 786's `inviswall_serverside` walls, which block every player. The
//! wall stays; content (`general_use/scripts/starting_area_border.rs2`, 647 only) walks a player
//! through it.
//!
//! What dated footage shows (DaXAVfCNmdc, 2009-09-17; brWg6J4IOiI, 2011-04-03): standing next to
//! the gap does nothing; a walk heading through it opens both guards' halberds about 1-2 tiles
//! before the wall, and the player carries on through at walking pace, facing the way they go,
//! about 2-3 tiles, and then walks on to the tile they clicked with no second click (DaXAVfCNmdc
//! 113-116 s); several players cross at once with no queue; no message. Leaving, a player
//! under 60 total level on an account less than 3 days old is asked first (Starting area, 2011
//! wiki rev 555220, 2011-05-17; Border Guard, rev 522942, 2011-04-17); coming back in, nobody is
//! asked.
//!
//! 647 only: 742 (November 2012) keeps main's behaviour until a 2012 source shows the border
//! there.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_grid::CoordGrid;
use rs_io::Packet;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::server::loc_add_change::LocAddChange;
use rs_protocol::network::game::server::{ServerProtMessage, ServerProtMessageInfo};
use rs_protocol::network::game::server_prot::ServerProt;
use rs_protocol::network::game::zone_prot::ZoneProt;
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{Conversation, converse, converse_until};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const LEAVING: &str = "You are now leaving the starting area. Outside the starting area, things can get more dangerous and you won't be able to access the tutorials.";
const LEAVE: &str = "Leave the starting area";
const STAY: &str = "Stay inside the starting area";

/// The loc a Border guard changes into while its halberd is up: its unplaced twin (see
/// `starting_area_border.rs2` for the recording that proves it).
fn open_loc(loc: u16) -> u16 {
    loc - 1
}

/// One gap: the guards (tile, angle), their loc, a lane through the gap, and which way is out.
struct Gap {
    guards: [(u16, u16, u8); 2],
    loc: u16,
    /// The tile next to the wall on the inside, in the lane the cases walk.
    inside: (u16, u16),
    /// One step from inside to outside.
    out: (i16, i16),
}

impl Gap {
    /// The tile `n` steps from the inside tile next to the wall: 0 is that tile, -1 the tile
    /// before it, 1 the first tile past the wall (outside).
    fn tile(&self, n: i16) -> (u16, u16) {
        (
            (self.inside.0 as i16 + self.out.0 * n) as u16,
            (self.inside.1 as i16 + self.out.1 * n) as u16,
        )
    }

    /// The walkable tile nearest `n` steps out (or in, when negative) on the way to the wall:
    /// a click on a blocked tile would end beside it, not on it.
    fn clear(&self, n: i16) -> (u16, u16) {
        let step = if n < 0 { 1 } else { -1 };
        let mut n = n;
        loop {
            let (x, z) = self.tile(n);
            if !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000) {
                return (x, z);
            }
            n += step;
        }
    }
}

/// Cache 786's eight walled gaps (the guard locs and `inviswall_serverside` walls in
/// `content/647/maps`; which side is inside: a flood fill from Lumbridge).
const GAPS: [Gap; 8] = [
    // 3070,3275-3278, the wall on the west edge; inside east.
    Gap {
        guards: [(3070, 3275, 3), (3070, 3277, 1)],
        loc: 45861,
        inside: (3070, 3276),
        out: (-1, 0),
    },
    // 3076-3079,3333, the wall on the north edge; inside south.
    Gap {
        guards: [(3076, 3333, 0), (3078, 3333, 2)],
        loc: 45861,
        inside: (3077, 3333),
        out: (0, 1),
    },
    // 3109,3420-3421 (Barbarian Village bridge), the wall on the west edge; inside east.
    Gap {
        guards: [(3109, 3419, 3), (3109, 3421, 1)],
        loc: 45863,
        inside: (3109, 3420),
        out: (-1, 0),
    },
    // 3145-3148,3337, the wall on the south edge; inside south.
    Gap {
        guards: [(3145, 3336, 0), (3147, 3336, 2)],
        loc: 45861,
        inside: (3146, 3336),
        out: (0, 1),
    },
    // 3138-3139,3467, the wall on the north edge; inside south.
    Gap {
        guards: [(3137, 3467, 0), (3139, 3467, 2)],
        loc: 45861,
        inside: (3138, 3467),
        out: (0, 1),
    },
    // 3261,3173-3174, the wall on the west edge; inside west.
    Gap {
        guards: [(3261, 3172, 3), (3261, 3174, 1)],
        loc: 45857,
        inside: (3260, 3173),
        out: (1, 0),
    },
    // 3282-3285,3329 (south-east of Varrock), the wall on the north edge; inside north.
    Gap {
        guards: [(3282, 3330, 0), (3284, 3330, 2)],
        loc: 45857,
        inside: (3283, 3330),
        out: (0, -1),
    },
    // 3291-3294,3385 (east of Varrock), the wall on the north edge; inside south.
    Gap {
        guards: [(3291, 3385, 0), (3293, 3385, 2)],
        loc: 45859,
        inside: (3292, 3385),
        out: (0, 1),
    },
];

/// The gap east of Varrock, where most cases walk.
const EAST: &Gap = &GAPS[7];

type Track = Vec<Vec<((u16, u16), Vec<(u16, Vec<u8>)>)>>;

fn varp(engine: &Engine, name: &str) -> u16 {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
        .g2()
}

/// Logs a player in at `from`; `levels` raises that many skills to 99 (a new account's total is
/// 25), `old` dates the account back past three days.
fn login(
    engine: &mut Engine,
    name: &str,
    from: (u16, u16),
    levels: usize,
    old: bool,
) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    login_more(engine, name, from, levels, old)
}

/// As [`login`], without resetting the engine: a second player beside the first.
fn login_more(
    engine: &mut Engine,
    name: &str,
    from: (u16, u16),
    levels: usize,
    old: bool,
) -> HarnessClient {
    let mut client = engine
        .harness_login_returning_at(name, from.0, from.1)
        .expect("login");
    for _ in 0..4 {
        engine.cycle();
    }
    let player = engine.harness_player_mut(client.pid).unwrap();
    for stat in 0..levels {
        player.stats.levels[stat] = 99;
        player.stats.base_levels[stat] = 99;
    }
    if old {
        let created = varp(engine, "starting_area_account_day");
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.vars.set(created, VarValue::Int(1));
    }
    client.packets();
    client
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Clicks `to` and answers whatever is asked with `choices`; returns what was said.
fn walk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    to: (u16, u16),
    choices: &[&str],
) -> Conversation {
    client.move_gameclick(to.0, to.1);
    let mut t = converse(engine, client, choices, 40);
    for _ in 0..12 {
        engine.cycle();
        t.packets.extend(client.packets());
    }
    t
}

/// Each tick for `n` ticks: every client's tile after the tick and the packets it was sent.
fn ticks(engine: &mut Engine, clients: &mut [&mut HarnessClient], n: usize) -> Track {
    (0..n)
        .map(|_| {
            engine.cycle();
            clients
                .iter_mut()
                .map(|c| (at(engine, c), c.packets()))
                .collect()
        })
        .collect()
}

/// Whether `packets` change the guard at `guard` of `gap` into `id`.
fn guard_becomes(packets: &[(u16, Vec<u8>)], gap: &Gap, guard: usize, id: u16) -> bool {
    let (x, z, angle) = gap.guards[guard];
    let message = LocAddChange {
        coord: CoordGrid::packed_zone_coord(x, z),
        shape_angle: (10 << 2) | angle,
        id: TypeId::new(id),
    };
    let mut expected = Packet::new(1 + message.sizeof());
    expected.p1(ZoneProt::LocAddChange as u8);
    message.encode(&mut expected);
    let event = &expected.data[..expected.pos];
    server::of(packets, LocAddChange::PROT).any(|payload| payload == &event[1..])
        || server::of(packets, ServerProt::UpdateZonePartialEnclosed)
            .any(|zone| zone.windows(event.len()).any(|part| part == event))
}

/// Whether `packets` raise the halberd of the guard at `guard` of `gap`.
fn guard_opens(packets: &[(u16, Vec<u8>)], gap: &Gap, guard: usize) -> bool {
    guard_becomes(packets, gap, guard, open_loc(gap.loc))
}

/// Whether `packets` put the guard at `guard` of `gap` back to its own loc.
fn guard_closes(packets: &[(u16, Vec<u8>)], gap: &Gap, guard: usize) -> bool {
    guard_becomes(packets, gap, guard, gap.loc)
}

/// Whether `packets` raise either guard's halberd at `gap`.
fn any_guard_anim(packets: &[(u16, Vec<u8>)], gap: &Gap) -> bool {
    (0..2).any(|g| guard_opens(packets, gap, g))
}

/// The ticks (indexes into `track`, for client `c`) on which both guards of `gap` opened.
fn openings(track: &Track, c: usize, gap: &Gap) -> Vec<usize> {
    track
        .iter()
        .enumerate()
        .filter(|(_, t)| guard_opens(&t[c].1, gap, 0) && guard_opens(&t[c].1, gap, 1))
        .map(|(i, _)| i)
        .collect()
}

fn path(track: &Track, c: usize) -> Vec<(u16, u16)> {
    track.iter().map(|t| t[c].0).collect()
}

fn messages(track: &Track, c: usize) -> Vec<String> {
    track
        .iter()
        .flat_map(|t| {
            HarnessClient::game_messages(&t[c].1)
                .into_iter()
                .map(|(_, m)| m)
        })
        .collect()
}

/// A walk out through the gap east of Varrock, from four tiles back: the guards open when the
/// player is on the tile two before the wall, the player is walked on through without stopping,
/// one tile a tick, and carries on to the tile they clicked, six past the wall's inside tile,
/// facing out. No message.
#[test]
fn a_walk_out_opens_the_guards_two_tiles_back_and_carries_on_through() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderwalk", EAST.tile(-3), 1, false);
        client.move_gameclick(EAST.tile(6).0, EAST.tile(6).1);
        let track = ticks(engine, &mut [&mut client], 16);
        let path = path(&track, 0);
        let opened = openings(&track, 0, EAST);
        assert_eq!(
            opened.len(),
            1,
            "the guards open once: {opened:?}, {path:?}"
        );
        let o = opened[0];
        assert!(o > 0, "{path:?}");
        assert_eq!(
            path[o - 1],
            EAST.tile(-1),
            "opened from two tiles back: {path:?}"
        );
        // One tile a tick (walking pace), no pause, to two tiles past the wall.
        let mut walked = vec![EAST.tile(-3)];
        for &c in &path {
            if walked.last() != Some(&c) {
                walked.push(c);
            }
        }
        let expected: Vec<_> = (-3..=6).map(|n| EAST.tile(n)).collect();
        assert_eq!(walked, expected, "the tiles walked: {path:?}");
        let arrived = path.iter().position(|&c| c == EAST.tile(2)).unwrap();
        assert_eq!(arrived, 4, "one tile a tick: {path:?}");
        assert_eq!(
            arrived,
            o + 2,
            "three tiles in three ticks from two back: {path:?}"
        );
        // No pause on the way on to the click: one tile a tick the whole way.
        assert_eq!(
            path.iter().position(|&c| c == EAST.tile(6)),
            Some(8),
            "{path:?}"
        );
        assert!(
            path[8..].iter().all(|&c| c == EAST.tile(6)),
            "stops on the clicked tile: {path:?}"
        );
        let player = engine.harness_player(client.pid).unwrap();
        let (x, z) = EAST.tile(7);
        assert_eq!(
            player.info.orientation_x.zip(player.info.orientation_z),
            Some((CoordGrid::fine(x, 1), CoordGrid::fine(z, 1))),
            "facing out"
        );
        assert!(messages(&track, 0).is_empty(), "{:?}", messages(&track, 0));
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Standing next to the gap does nothing (DaXAVfCNmdc 96-110.8 s), nor does walking along the
/// fence past it.
#[test]
fn standing_at_the_gap_or_walking_along_it_does_nothing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderstand", EAST.tile(0), 1, false);
        let track = ticks(engine, &mut [&mut client], 10);
        assert!(path(&track, 0).iter().all(|&c| c == EAST.tile(0)));
        assert!(track.iter().all(|t| !any_guard_anim(&t[0].1, EAST)));
        // Along the row next to the wall, then along the row two back.
        for to in [(3293, 3385), (3292, 3384), (3293, 3384), (3292, 3384)] {
            client.move_gameclick(to.0, to.1);
            let track = ticks(engine, &mut [&mut client], 8);
            assert!(
                track.iter().all(|t| !any_guard_anim(&t[0].1, EAST)),
                "to {to:?}"
            );
            assert!(path(&track, 0).iter().all(|&(_, z)| z <= 3385), "to {to:?}");
            assert_eq!(at(engine, &client), to, "{:?}", path(&track, 0));
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

/// A player standing at the gap who clicks beyond it goes through (DaXAVfCNmdc 110.96-112.9 s).
#[test]
fn a_player_standing_at_the_gap_who_clicks_out_goes_through() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderclick", EAST.tile(0), 1, false);
        ticks(engine, &mut [&mut client], 3);
        client.move_gameclick(EAST.tile(6).0, EAST.tile(6).1);
        let track = ticks(engine, &mut [&mut client], 14);
        let path = path(&track, 0);
        assert_eq!(openings(&track, 0, EAST).len(), 1, "{path:?}");
        assert_eq!(at(engine, &client), EAST.tile(6), "{path:?}");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Under 60 total level on a new account: the wall stops the player at the gap, the prompt shows
/// and the guards wait. Leave opens them and walks the player through.
#[test]
fn a_new_player_is_stopped_asked_and_leaves() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "bordernew", EAST.tile(-3), 0, false);
        client.move_gameclick(EAST.tile(6).0, EAST.tile(6).1);
        let t = converse_until(engine, &mut client, LEAVING, 20);
        assert!(t.said(LEAVING), "{:?}", t.texts);
        assert_eq!(at(engine, &client), EAST.tile(0), "stopped at the gap");
        assert!(!any_guard_anim(&t.packets, EAST), "the guards wait");
        let mut t = converse(engine, &mut client, &[LEAVE], 20);
        for _ in 0..4 {
            engine.cycle();
            t.packets.extend(client.packets());
        }
        assert!(t.said("What would you like to do?"), "{:?}", t.texts);
        assert!(t.said(STAY), "{:?}", t.texts);
        assert!(guard_opens(&t.packets, EAST, 0) && guard_opens(&t.packets, EAST, 1));
        // Leaving is the click's walk, finished: on to the tile they clicked, no second click.
        ticks(engine, &mut [&mut client], 10);
        assert_eq!(at(engine, &client), EAST.tile(6), "on to the clicked tile");
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn a_new_player_who_stays_stays_inside() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderstay", EAST.tile(-3), 0, false);
        let t = walk(engine, &mut client, EAST.tile(6), &[STAY]);
        assert!(t.said(LEAVING), "{:?}", t.texts);
        assert!(!any_guard_anim(&t.packets, EAST), "the guards stay shut");
        assert_eq!(at(engine, &client), EAST.tile(0), "still inside");
        // Standing there, nobody asks again.
        let t = converse(engine, &mut client, &[], 10);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        // A second click out asks again.
        let t = walk(engine, &mut client, EAST.tile(6), &[LEAVE]);
        assert!(t.said(LEAVING), "{:?}", t.texts);
        assert_eq!(
            at(engine, &client),
            EAST.tile(6),
            "outside, on the clicked tile"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn sixty_total_level_passes_without_asking() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // One skill at 99 on a new account: 24 + 99 = 123 total.
        let mut client = login(engine, "border60", EAST.tile(-3), 1, false);
        let t = walk(engine, &mut client, EAST.tile(6), &[]);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        assert_eq!(
            at(engine, &client),
            EAST.tile(6),
            "outside, on the clicked tile"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn an_account_three_days_old_passes_without_asking() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderold", EAST.tile(-3), 0, true);
        let t = walk(engine, &mut client, EAST.tile(6), &[]);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        assert_eq!(
            at(engine, &client),
            EAST.tile(6),
            "outside, on the clicked tile"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn coming_in_needs_no_prompt() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderin", EAST.tile(4), 0, false);
        let t = walk(engine, &mut client, EAST.clear(-5), &[]);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        assert!(any_guard_anim(&t.packets, EAST));
        assert_eq!(
            at(engine, &client),
            EAST.clear(-5),
            "inside, on the clicked tile"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Two players walk out side by side on the same tick: each is walked through on their own, on
/// the same ticks, nobody waits (brWg6J4IOiI 121.6-125.5 s).
#[test]
fn two_players_cross_on_the_same_tick() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut a = login(engine, "borderpaira", EAST.tile(-3), 1, false);
        let b_from = (EAST.tile(-3).0 + 1, EAST.tile(-3).1);
        let mut b = login_more(engine, "borderpairb", b_from, 1, false);
        a.move_gameclick(EAST.tile(6).0, EAST.tile(6).1);
        b.move_gameclick(EAST.tile(6).0 + 1, EAST.tile(6).1);
        let track = ticks(engine, &mut [&mut a, &mut b], 16);
        let (pa, pb) = (path(&track, 0), path(&track, 1));
        let end_b = (EAST.tile(6).0 + 1, EAST.tile(6).1);
        assert_eq!(*pa.last().unwrap(), EAST.tile(6), "{pa:?}");
        assert_eq!(*pb.last().unwrap(), end_b, "{pb:?}");
        let arrived_a = pa.iter().position(|&c| c == EAST.tile(2));
        let arrived_b = pb
            .iter()
            .position(|&c| c == (EAST.tile(2).0 + 1, EAST.tile(2).1));
        assert_eq!(arrived_a, Some(4), "{pa:?}");
        assert_eq!(arrived_a, arrived_b, "{pa:?} {pb:?}");
        assert!(!openings(&track, 0, EAST).is_empty());
        assert!(!openings(&track, 1, EAST).is_empty());
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Whether a walk to `to` through `gap` ended at `end` well on its way: on the clicked side of
/// the wall, further than the two tiles the guards carry them (3 out, 2 in), and within three
/// tiles of the click.
fn went_on(gap: &Gap, end: (u16, u16), to: (u16, u16)) -> bool {
    // Tiles on from the inside tile next to the wall, out positive.
    let on = |c: (u16, u16)| {
        (c.0 as i16 - gap.inside.0 as i16) * gap.out.0
            + (c.1 as i16 - gap.inside.1 as i16) * gap.out.1
    };
    let (end_on, to_on) = (on(end), on(to));
    if to_on > 0 {
        end_on >= 3 && end_on >= to_on - 3
    } else {
        end_on <= -2 && end_on <= to_on + 3
    }
}

/// Every walled gap, out and back in, with both guards opening each way, and the walk going on
/// well past the wall toward the clicked tile (the cache's land beyond some gaps is rough: the
/// exact tile is the Varrock gap's case, `the_walk_goes_on_to_the_clicked_tile`).
#[test]
fn every_gap_lets_a_player_out_and_back_in() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (i, gap) in GAPS.iter().enumerate() {
            let mut client = login(engine, &format!("bordergap{i}"), gap.tile(-2), 1, false);
            let mut ways = vec![];
            for to in [6, -6] {
                let to = gap.clear(to);
                client.move_gameclick(to.0, to.1);
                let track = ticks(engine, &mut [&mut client], 20);
                ways.push((
                    path(&track, 0),
                    openings(&track, 0, gap).len(),
                    went_on(gap, at(engine, &client), to),
                ));
            }
            assert!(
                ways.iter()
                    .all(|(_, opened, arrived)| *opened == 1 && *arrived),
                "gap {i}: {ways:?}"
            );
            assert!(engine.script_errors.take().is_empty(), "gap {i}");
        }
    });
}

/// A second player crossing while the guards are still open keeps them open: they go back to
/// their own loc 3 ticks after the last player started through (the change's own tick counted),
/// once.
#[test]
fn the_guards_stay_open_while_players_keep_crossing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut a = login(engine, "borderfirst", EAST.tile(-3), 1, false);
        let b_from = (EAST.tile(-5).0 + 1, EAST.tile(-5).1);
        let mut b = login_more(engine, "bordersecond", b_from, 1, false);
        a.move_gameclick(EAST.tile(6).0, EAST.tile(6).1);
        b.move_gameclick(EAST.tile(6).0 + 1, EAST.tile(6).1);
        let track = ticks(engine, &mut [&mut a, &mut b], 20);
        let opened: Vec<usize> = (0..track.len())
            .filter(|&i| guard_opens(&track[i][0].1, EAST, 0))
            .collect();
        let closed: Vec<usize> = (0..track.len())
            .filter(|&i| guard_closes(&track[i][0].1, EAST, 0))
            .collect();
        assert_eq!(opened.len(), 2, "opened {opened:?} closed {closed:?}");
        assert_eq!(opened[1], opened[0] + 2, "{opened:?}");
        assert_eq!(closed, [opened[1] + 2], "opened {opened:?}");
        assert_eq!(at(engine, &a), EAST.tile(6));
        assert_eq!(at(engine, &b), (EAST.tile(6).0 + 1, EAST.tile(6).1));
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The walk goes on to the clicked tile wherever it is past the gap (DaXAVfCNmdc 113-116 s: no
/// second click): a click far past it, from far before it (the route was made long before the
/// timer started watching), one off the lane, the same walking back in, a click on the first tile
/// past the wall (the carry stops there, not two tiles on) and on the second.
#[test]
fn the_walk_goes_on_to_the_clicked_tile() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderdest", EAST.clear(-8), 1, false);
        let beside = EAST.clear(5);
        let beside = (beside.0 + 2, beside.1);
        let clicks = [
            EAST.clear(7),
            beside,
            EAST.clear(-6),
            EAST.tile(1),
            EAST.tile(2),
            EAST.clear(7),
            EAST.clear(-4),
        ];
        for to in clicks {
            let from = at(engine, &client);
            client.move_gameclick(to.0, to.1);
            let track = ticks(engine, &mut [&mut client], 26);
            assert_eq!(
                at(engine, &client),
                to,
                "from {from:?}: {:?}",
                path(&track, 0)
            );
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

/// A click made before the walk does not follow a later one: a second click while walking
/// through, to another tile past the gap, is the one walked to.
#[test]
fn a_second_click_while_walking_through_is_the_one_walked_to() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderretarget", EAST.tile(-3), 1, false);
        client.move_gameclick(EAST.tile(7).0, EAST.tile(7).1);
        ticks(engine, &mut [&mut client], 3);
        client.move_gameclick(EAST.tile(4).0 + 2, EAST.tile(4).1);
        ticks(engine, &mut [&mut client], 16);
        assert_eq!(at(engine, &client), (EAST.tile(4).0 + 2, EAST.tile(4).1));
        assert!(engine.script_errors.take().is_empty());
    });
}

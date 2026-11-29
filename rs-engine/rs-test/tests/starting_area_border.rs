//! 2011's starting-area border (the Advisors and Objectives update of 17 September 2009): each gap
//! in the fence round Lumbridge, Draynor and Varrock has two Border guard locs (cache 786:
//! 45857-45863) over cache 786's `inviswall_serverside` walls, which block every player. Content
//! (`general_use/scripts/starting_area_border.rs2`, 647 only) moves a player through a gap they walk into:
//! leaving, a player under 60 total level on an account less than 3 days old is asked first
//! (Starting area, 2011 wiki rev 555220, 2011-05-17; Border Guard, rev 522942, 2011-04-17);
//! coming back in, nobody is asked.
//!
//! 647 only: 742 (November 2012) keeps main's behaviour until a 2012 source shows the border
//! there.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const LEAVING: &str = "You are now leaving the starting area. Outside the starting area, things can get more dangerous and you won't be able to access the tutorials.";
const LEAVE: &str = "Leave the starting area";
const STAY: &str = "Stay inside the starting area";

/// The gap east of Varrock (guards at 3291,3385 and 3293,3385; the wall on 3385's north edge,
/// 3291-3294). The starting area is to the south.
const INSIDE: (u16, u16) = (3292, 3382);
const OUTSIDE: (u16, u16) = (3292, 3389);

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
    let t = converse(engine, client, choices, 40);
    for _ in 0..12 {
        engine.cycle();
    }
    client.packets();
    t
}

#[test]
fn a_new_player_is_asked_and_leaves() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "bordernew", INSIDE, 0, false);
        let t = walk(engine, &mut client, OUTSIDE, &[LEAVE]);
        assert!(t.said(LEAVING), "{:?}", t.texts);
        assert!(t.said("What would you like to do?"), "{:?}", t.texts);
        assert!(t.said(STAY), "{:?}", t.texts);
        let (_, z) = at(engine, &client);
        assert!(
            z > 3385,
            "outside the starting area: {:?}",
            at(engine, &client)
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn a_new_player_who_stays_stays_inside() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderstay", INSIDE, 0, false);
        let t = walk(engine, &mut client, OUTSIDE, &[STAY]);
        assert!(t.said(LEAVING), "{:?}", t.texts);
        let (_, z) = at(engine, &client);
        assert!(z <= 3385, "still inside: {:?}", at(engine, &client));
        // Standing there, nobody asks again.
        let t = converse(engine, &mut client, &[], 10);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        // A second click out asks again.
        let t = walk(engine, &mut client, OUTSIDE, &[LEAVE]);
        assert!(t.said(LEAVING), "{:?}", t.texts);
        let (_, z) = at(engine, &client);
        assert!(z > 3385, "outside: {:?}", at(engine, &client));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn sixty_total_level_passes_without_asking() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // One skill at 99 on a new account: 24 + 99 = 123 total.
        let mut client = login(engine, "border60", INSIDE, 1, false);
        let t = walk(engine, &mut client, OUTSIDE, &[]);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        let (_, z) = at(engine, &client);
        assert!(z > 3385, "outside: {:?}", at(engine, &client));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn an_account_three_days_old_passes_without_asking() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderold", INSIDE, 0, true);
        let t = walk(engine, &mut client, OUTSIDE, &[]);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        let (_, z) = at(engine, &client);
        assert!(z > 3385, "outside: {:?}", at(engine, &client));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn coming_in_needs_no_prompt() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "borderin", OUTSIDE, 0, false);
        let t = walk(engine, &mut client, INSIDE, &[]);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        let (_, z) = at(engine, &client);
        assert!(z <= 3385, "inside: {:?}", at(engine, &client));
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The gap south-east of Varrock, where the world1 bot stood for minutes on 2026-11-29 (guards at
/// 3282,3330 and 3284,3330; the wall on 3329's north edge, 3282-3285). The starting area is to
/// the north.
#[test]
fn the_south_east_varrock_gap_lets_a_new_player_out_and_back_in() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "bordersout", (3283, 3333), 0, false);
        let t = walk(engine, &mut client, (3283, 3326), &[LEAVE]);
        assert!(t.said(LEAVING), "{:?}", t.texts);
        let (_, z) = at(engine, &client);
        assert!(
            z < 3330,
            "outside the starting area: {:?}",
            at(engine, &client)
        );
        let t = walk(engine, &mut client, (3283, 3333), &[]);
        assert!(!t.said(LEAVING), "{:?}", t.texts);
        let (_, z) = at(engine, &client);
        assert!(z >= 3330, "back inside: {:?}", at(engine, &client));
        assert!(engine.script_errors.take().is_empty());
    });
}

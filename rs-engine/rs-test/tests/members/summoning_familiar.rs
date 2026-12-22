//! Summoning's familiars at 2011: the summon from each of the 78 pouches, the familiar's
//! 30-second clock (the hourglass, the special move bar, the points drain, the two warnings and
//! the end), Renew, Dismiss, Call and the catch-up, the orb's ops and its left-click chooser
//! (880), side tab 95 across a window switch, logout and login, and death.
//!
//! Sources are the script's (`skill_animallore/scripts/lore_familiar.rs2`, `lore_orb.rs2`,
//! `lore_areas.rs2`) and `.claude/647-summoning-phase-cd-sources.md`: cache 786, the 23 May
//! 2011 wiki and the 2009-11 recordings; Void's lines where nothing older has one.
//! Per-familiar values are `lore_familiar`'s, read here from its dbrow file.

// 647 only: the Summoning scripts live in content/647 alone; content/742 has none.
#![cfg(all(since_647, before_742))]

use std::collections::HashMap;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_pack::types::ParamValue;
use rs_protocol::network::game::client::window_status::WindowStatus;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::{BACKPACK, com, iface};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::converse;
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::subject::ScriptSubject;

static TURN: Mutex<()> = Mutex::new(());

const ANIMALLORE: usize = 23;
/// `wolf_quest` is bits 1-10 of varp 1178; the cache completes the quest at 110.
const WOLF_COMPLETE: i32 = 110;
/// 99's xp, in tenths.
const XP_99: i32 = 130_344_310;
/// Lumbridge's castle courtyard: open ground on level 0.
const OPEN: (u16, u16) = (3222, 3218);
/// A tile of the Taverley obelisk's cave, south of the obelisk (cache 786's map l34_83).
const CELLAR: (u16, u16) = (2209, 5347);

/// One `lore_familiar` row.
#[derive(Clone, Debug)]
struct Row {
    pouch: String,
    npc: String,
    minutes: i32,
    points: i32,
    summon_xp: i32,
    special_cost: i32,
}

fn rows() -> Vec<Row> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/647/scripts/skill_animallore/configs/lore_familiar.dbrow"
    );
    let text = std::fs::read_to_string(path).expect("lore_familiar.dbrow");
    let mut out = Vec::new();
    let mut f: HashMap<String, String> = HashMap::new();
    for line in text.lines().chain(std::iter::once("[end]")) {
        if line.starts_with('[') {
            if f.contains_key("pouch") {
                let int = |k: &str| f.get(k).map_or(0, |v| v.parse().unwrap());
                out.push(Row {
                    pouch: f["pouch"].clone(),
                    npc: f["npc"].clone(),
                    minutes: int("minutes"),
                    points: int("points"),
                    summon_xp: int("summon_xp"),
                    special_cost: int("special_cost"),
                });
            }
            f.clear();
        } else if let Some((k, v)) = line.strip_prefix("data=").and_then(|l| l.split_once(',')) {
            f.insert(k.to_string(), v.to_string());
        }
    }
    out
}

fn row(name: &str) -> Row {
    rows().into_iter().find(|r| r.pouch == name).unwrap()
}

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// The pouch's Summoning level, its param_394.
fn level_of(engine: &Engine, pouch: &str) -> i32 {
    let o = id(engine, "obj", pouch);
    let params = engine.cache.objs.get_by_id(o).unwrap().params.as_ref();
    match params.and_then(|p| p.get(&TypeId::new(394))) {
        Some(ParamValue::Int(v)) => *v,
        other => panic!("{pouch}'s param_394: {other:?}"),
    }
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

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// Half minutes left: varbit 4534 (bits 7-31 of varp 1176) and 4290 (bit 6).
fn time_left(engine: &Engine, client: &HarnessClient) -> i32 {
    let t = varp(engine, client, "lore_timer_var");
    (t >> 7) * 2 + ((t >> 6) & 1)
}

fn set_time_left(engine: &mut Engine, client: &HarnessClient, halves: i32) {
    let t = varp(engine, client, "lore_timer_var") & 0x3F;
    set_varp(
        engine,
        client,
        "lore_timer_var",
        t | ((halves / 2) << 7) | ((halves % 2) << 6),
    );
}

fn bar(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "lore_spell_points")
}

fn points(engine: &Engine, client: &HarnessClient) -> u16 {
    engine.harness_player(client.pid).unwrap().stats.levels[ANIMALLORE]
}

fn set_points(engine: &mut Engine, client: &HarnessClient, points: u16) {
    engine.harness_player_mut(client.pid).unwrap().stats.levels[ANIMALLORE] = points;
}

fn backpack<'a>(engine: &'a mut Engine, client: &HarnessClient) -> &'a mut rs_inv::Inventory {
    let inv = id(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    backpack(engine, client).set(slot, o, count);
}

fn held(engine: &mut Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    backpack(engine, client).total(o)
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn is_open(engine: &Engine, client: &HarnessClient, iface: u16) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface)
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn messages(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// `ticks` cycles, keeping the client alive: the engine drops one silent for 100 ticks, and
/// logs out a player with no input for 500 (a familiar's life is longer).
fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    for i in 0..ticks {
        if i % 40 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
            let clock = engine.clock;
            if let Some(player) = engine.harness_player_mut(client.pid) {
                player.last_active = clock;
            }
        }
        engine.cycle();
        out.extend(client.packets());
    }
    out
}

/// The player's familiar: (nid, npc type, x, level, z), found by `follower_uid`.
fn familiar(engine: &Engine, client: &HarnessClient) -> Option<(Nid, TypeId, u16, u8, u16)> {
    let uid = varp(engine, client, "follower_uid");
    if uid <= 0 {
        return None;
    }
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.packed() as i32 == uid)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), n.npc.uid.id(), c.x(), c.y(), c.z())
        })
}

/// Logs in a player who has done Wolf Whistle, at 99 Summoning, an empty backpack, standing on
/// open ground, with the special move bar full.
fn summoner(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_varp(engine, &client, "wolf_var", WOLF_COMPLETE << 1);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[ANIMALLORE] = 99;
    player.stats.levels[ANIMALLORE] = 99;
    player.stats.xp[ANIMALLORE] = XP_99;
    backpack(engine, &client).clear();
    set_varp(engine, &client, "lore_spell_points", 60);
    engine.harness_telejump(client.pid, OPEN.0, 0, OPEN.1);
    settle(engine, &mut client, 3);
    client
}

/// Summon on the pouch in backpack slot `slot` (iop4 is the backpack's button 7).
fn summon(
    engine: &mut Engine,
    client: &mut HarnessClient,
    slot: u16,
    pouch: &str,
) -> Vec<(u16, Vec<u8>)> {
    let o = id(engine, "obj", pouch);
    client.if_button(7, BACKPACK, slot, o);
    settle(engine, client, 3)
}

/// Gives `pouch` in slot 0 and summons it; the packets.
fn summoned(engine: &mut Engine, client: &mut HarnessClient, pouch: &str) -> Vec<(u16, Vec<u8>)> {
    give(engine, client, 0, pouch, 1);
    let packets = summon(engine, client, 0, pouch);
    assert!(
        familiar(engine, client).is_some(),
        "{pouch} summoned: {:?}",
        messages(&packets)
    );
    packets
}

fn button(engine: &mut Engine, client: &mut HarnessClient, op: u8, name: &str) -> Vec<String> {
    client.if_button(op, com(name), 0xFFFF, TypeId::NULL);
    messages(&settle(engine, client, 3))
}

fn details_open(engine: &Engine, client: &HarnessClient) -> bool {
    is_open(engine, client, iface("lore_stats_side"))
}

#[test]
fn summoning_a_pouch_brings_its_familiar_and_follower_details() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_yak_herder");
        let yak = row("lore_pack_yak");
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[ANIMALLORE];
        let packets = summoned(engine, &mut client, "lore_pack_yak");
        let (_, npc, x, level, z) = familiar(engine, &client).unwrap();
        assert_eq!(npc, id(engine, "npc", &yak.npc), "the pack yak");
        assert_eq!(level, 0);
        assert!(x.abs_diff(OPEN.0) <= 2 && z.abs_diff(OPEN.1) <= 2, "beside");
        assert_eq!(
            held(engine, &client, "lore_pack_yak"),
            0,
            "the pouch is used"
        );
        assert_eq!(
            points(engine, &client),
            99 - yak.points as u16,
            "its point cost"
        );
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[ANIMALLORE] - xp,
            yak.summon_xp,
            "its summon xp"
        );
        assert_eq!(time_left(engine, &client), yak.minutes * 2, "58.00 left");
        assert_eq!(
            varp(engine, &client, "follower_obj"),
            id(engine, "obj", "lore_pack_yak").int()
        );
        assert_eq!(varp(engine, &client, "lore_npc_head"), npc.int());
        assert_eq!(
            (varp(engine, &client, "lore_npc_stats") >> 23) & 0x1F,
            yak.special_cost,
            "varbit 4288"
        );
        assert_eq!(
            bar(engine, &client),
            60,
            "the bar is the player's, still full"
        );
        assert!(
            server::varcstrs(&packets)
                .iter()
                .any(|(v, s)| *v == 204 && s == "Winter storage"),
            "the special move's name is its scroll's: {:?}",
            server::varcstrs(&packets)
        );
        assert!(
            server::subs(&packets)
                .iter()
                .any(|&(sub, parent)| sub == iface("lore_stats_side")
                    && parent == com("toplevel:side95")),
            "Follower Details in side tab 95"
        );
        no_script_errors(engine, "the summon");
    });
}

#[test]
fn every_pouch_summons_its_own_familiar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_menagerie");
        let all = rows();
        assert_eq!(all.len(), 78);
        let mut wrong = Vec::new();
        for r in &all {
            set_points(engine, &client, 99);
            give(engine, &client, 0, &r.pouch, 1);
            let packets = summon(engine, &mut client, 0, &r.pouch);
            let said = messages(&packets);
            // The phoenix also needs In Pyre Need (param_765), which no one here has done.
            if r.pouch == "lore_phoenix" {
                if familiar(engine, &client).is_some() || held(engine, &client, &r.pouch) != 1 {
                    wrong.push(format!("{}: summoned without In Pyre Need", r.pouch));
                }
                continue;
            }
            match familiar(engine, &client) {
                Some((_, npc, ..)) if npc == id(engine, "npc", &r.npc) => {}
                other => wrong.push(format!("{}: {other:?} {said:?}", r.pouch)),
            }
            if time_left(engine, &client) != r.minutes * 2 {
                wrong.push(format!(
                    "{}: {} half minutes",
                    r.pouch,
                    time_left(engine, &client)
                ));
            }
            if points(engine, &client) != 99 - r.points as u16 {
                wrong.push(format!("{}: {} points", r.pouch, points(engine, &client)));
            }
            button(engine, &mut client, 2, "lore_stats_side:dismiss_button");
            if familiar(engine, &client).is_some() {
                wrong.push(format!("{}: not dismissed", r.pouch));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        no_script_errors(engine, "every pouch");
    });
}

#[test]
fn a_summon_is_refused_without_its_level_or_points_or_with_a_follower_out() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_refused");
        // Level: the pack yak is 96.
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[ANIMALLORE] = 95;
        player.stats.levels[ANIMALLORE] = 95;
        give(engine, &client, 0, "lore_pack_yak", 1);
        let said = messages(&summon(engine, &mut client, 0, "lore_pack_yak"));
        // Void's, unconfirmed.
        assert!(
            said.iter()
                .any(|m| m == "You are not high enough level to use this pouch."),
            "{said:?}"
        );
        assert!(familiar(engine, &client).is_none());
        assert_eq!(
            held(engine, &client, "lore_pack_yak"),
            1,
            "the pouch is kept"
        );

        // Points: the bunyip takes 7.
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[ANIMALLORE] = 99;
        player.stats.levels[ANIMALLORE] = 6;
        give(engine, &client, 1, "lore_bunyip", 1);
        let said = messages(&summon(engine, &mut client, 1, "lore_bunyip"));
        // Void's, unconfirmed (a TODO there).
        assert!(
            said.iter()
                .any(|m| m == "You don't have enough summoning energy to summon this familiar."),
            "{said:?}"
        );
        assert!(familiar(engine, &client).is_none());

        // One follower at a time.
        set_points(engine, &client, 99);
        summon(engine, &mut client, 1, "lore_bunyip");
        assert!(familiar(engine, &client).is_some());
        let said = messages(&summon(engine, &mut client, 0, "lore_pack_yak"));
        assert!(
            said.iter().any(|m| m == "You already have a follower."),
            "{said:?}"
        );
        assert_eq!(held(engine, &client, "lore_pack_yak"), 1);
        button(engine, &mut client, 2, "lore_stats_side:dismiss_button");

        // Summoning-free areas: the area lore_summoning_free, with no tiles until a source
        // gives exact bounds; no case here yet.
        no_script_errors(engine, "the refusals");
    });
}

#[test]
fn the_clock_counts_half_minutes_refills_the_bar_and_drains_the_familiars_level() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_toad_keeper");
        let toad = row("lore_barker_toad");
        let level = level_of(engine, "lore_barker_toad");
        summoned(engine, &mut client, "lore_barker_toad");
        let after_summon = points(engine, &client);
        assert_eq!(after_summon, 99 - toad.points as u16);
        set_varp(engine, &client, "lore_spell_points", 20);

        // 30 seconds: one half minute gone, 15 special move points back.
        settle(engine, &mut client, 50);
        assert_eq!(time_left(engine, &client), toad.minutes * 2 - 1, "7.30");
        assert_eq!(bar(engine, &client), 35);
        settle(engine, &mut client, 100);
        assert_eq!(bar(engine, &client), 60, "the bar stops at 60");

        // To the end: its level in all, the summon's cost counted (Summoning points, 2011 wiki).
        let mut said = Vec::new();
        let life = (toad.minutes * 2) as usize * 50;
        said.extend(messages(&settle(engine, &mut client, life - 150 + 5)));
        assert!(familiar(engine, &client).is_none(), "gone at 0.00");
        assert!(!details_open(engine, &client), "Follower Details shut");
        assert_eq!(
            (99 - points(engine, &client)) as i32,
            level,
            "the barker toad took {level} points over its life"
        );
        let one = said
            .iter()
            .position(|m| m == "You have 1 minute before your familiar vanishes.");
        let half = said
            .iter()
            .position(|m| m == "You have 30 seconds before your familiar vanishes.");
        assert!(one.is_some() && half.is_some() && one < half, "{said:?}");
        no_script_errors(engine, "the clock");
    });
}

#[test]
fn the_bar_fills_with_no_familiar_out_and_the_points_stop_at_zero() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_drained");
        summoned(engine, &mut client, "lore_barker_toad");
        set_points(engine, &client, 1);
        settle(engine, &mut client, 300);
        assert_eq!(points(engine, &client), 0);
        assert!(
            familiar(engine, &client).is_some(),
            "not dismissed at 0 points (2011 wiki, Summoning points)"
        );
        set_varp(engine, &client, "lore_spell_points", 0);
        button(engine, &mut client, 2, "lore_stats_side:dismiss_button");
        assert_eq!(bar(engine, &client), 0, "the bar stays with the player");
        settle(engine, &mut client, 200);
        assert_eq!(bar(engine, &client), 60, "and fills, 15 a half minute");
        no_script_errors(engine, "the bar");
    });
}

#[test]
fn renew_takes_another_pouch_at_two_and_a_half_minutes_or_less() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_renewer");
        let wolf = row("lore_wolf");
        summoned(engine, &mut client, "lore_wolf");
        give(engine, &client, 1, "lore_wolf", 1);

        // 2011's 2:30 (news 28 Apr 2009; wiki Summoning screen), Void's line.
        set_time_left(engine, &client, 6);
        let said = button(engine, &mut client, 1, "lore_stats_side:lore_renew_button");
        assert!(
            said.iter().any(|m| m
                == "You need to have 2:30 or less remaining before you can renew your familiar."),
            "{said:?}"
        );
        assert_eq!(held(engine, &client, "lore_wolf"), 1);

        set_time_left(engine, &client, 5);
        let said = button(engine, &mut client, 6, "topstat_lore:renew_layer");
        assert!(
            said.iter()
                .any(|m| m == "You use your remaining pouch to renew your familiar."),
            "{said:?}"
        );
        assert_eq!(held(engine, &client, "lore_wolf"), 0, "the pouch is used");
        assert_eq!(time_left(engine, &client), wolf.minutes * 2, "back to 6.00");

        // Void's line with no pouch.
        set_time_left(engine, &client, 3);
        let said = button(engine, &mut client, 1, "topstat_lore:renew_op1");
        assert!(
            said.iter()
                .any(|m| m == "You need a spirit wolf pouch to renew your familiar's timer."),
            "{said:?}"
        );
        assert_eq!(time_left(engine, &client), 3);
        no_script_errors(engine, "renew");
    });
}

#[test]
fn dismiss_familiar_asks_first_and_dismiss_now_does_not() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_dismisser");
        summoned(engine, &mut client, "lore_wolf");
        client.if_button(
            1,
            com("lore_stats_side:dismiss_button"),
            0xFFFF,
            TypeId::NULL,
        );
        let t = converse(engine, &mut client, &["No."], 20);
        assert!(
            t.texts
                .iter()
                .any(|s| s == "Are you sure you want to dismiss your familiar?"),
            "{:?}",
            t.texts
        );
        assert!(familiar(engine, &client).is_some(), "No. keeps it");

        client.if_button(
            1,
            com("lore_stats_side:dismiss_button"),
            0xFFFF,
            TypeId::NULL,
        );
        converse(engine, &mut client, &["Yes."], 20);
        assert!(familiar(engine, &client).is_none(), "Yes. sends it away");
        assert!(!details_open(engine, &client));
        assert_eq!(varp(engine, &client, "lore_npc_head"), -1);

        // The orb's Dismiss asks nothing (KB Nov 2011: "Dismiss now").
        summoned(engine, &mut client, "lore_wolf");
        let packets = {
            client.if_button(6, com("topstat_lore:dismiss_layer"), 0xFFFF, TypeId::NULL);
            settle(engine, &mut client, 3)
        };
        assert!(familiar(engine, &client).is_none());
        assert!(
            server::scripts(&packets).iter().any(|(s, _)| *s == 2471),
            "clientscript 2471 hides the orb's action layer"
        );
        summoned(engine, &mut client, "lore_wolf");
        button(engine, &mut client, 1, "topstat_lore:dismiss_op1");
        assert!(familiar(engine, &client).is_none());
        no_script_errors(engine, "dismiss");
    });
}

#[test]
fn call_brings_the_familiar_and_it_catches_up_after_a_teleport() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_caller");
        summoned(engine, &mut client, "lore_wolf");
        let (nid, ..) = familiar(engine, &client).unwrap();
        // 8 tiles off: one tick of walking would not bring it; the call does.
        engine.harness_telejump(client.pid, OPEN.0 + 8, 0, OPEN.1);
        client.if_button(
            1,
            com("lore_stats_side:call_animal_button"),
            0xFFFF,
            TypeId::NULL,
        );
        settle(engine, &mut client, 1);
        let (_, _, x, _, z) = familiar(engine, &client).unwrap();
        let (px, _, pz) = at(engine, &client);
        assert!(
            x.abs_diff(px) <= 2 && z.abs_diff(pz) <= 2,
            "called to {x},{z}; player {px},{pz}"
        );
        let _ = nid;

        // Far away: it is put back beside the player (289's cat pattern).
        engine.harness_telejump(client.pid, 3165, 0, 3485);
        settle(engine, &mut client, 3);
        let (_, _, x, level, z) = familiar(engine, &client).unwrap();
        assert_eq!(level, 0);
        assert!(
            x.abs_diff(3165) <= 2 && z.abs_diff(3485) <= 2,
            "caught up: {x},{z}"
        );
        no_script_errors(engine, "call");
    });
}

#[test]
fn the_orbs_left_click_chooser_sets_varbit_6454() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_chooser");
        button(
            engine,
            &mut client,
            10,
            "topstat_lore:select_leftclick_layer",
        );
        assert!(is_open(engine, &client, iface("lore_topstat_confirmop")));
        button(engine, &mut client, 1, "lore_topstat_confirmop:renew_radio");
        assert_eq!(
            varp(engine, &client, "varplayer_1494") & 0xF,
            6,
            "pending: renew"
        );
        assert_eq!(
            varp(engine, &client, "lore_general_varp_1") & 0xF,
            0,
            "not yet"
        );
        button(engine, &mut client, 1, "lore_topstat_confirmop:call_label");
        button(
            engine,
            &mut client,
            1,
            "lore_topstat_confirmop:confirm_layer",
        );
        assert_eq!(
            varp(engine, &client, "lore_general_varp_1") & 0xF,
            3,
            "call follower"
        );
        assert!(!is_open(engine, &client, iface("lore_topstat_confirmop")));
        no_script_errors(engine, "the chooser");
    });
}

#[test]
fn interact_on_the_orb_is_the_familiars_interact() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_interactor");
        summoned(engine, &mut client, "lore_wolf");
        // Wolf Whistle's attic wolf answers Interact with a line of its own.
        set_varp(engine, &client, "wolf_var", 50 << 1);
        client.if_button(6, com("topstat_lore:interact_layer"), 0xFFFF, TypeId::NULL);
        let said = messages(&settle(engine, &mut client, 5));
        assert!(
            said.iter().any(|m| m
                == "The wolf is growling at the giant wolpertinger, and will not reply to you."),
            "{said:?}"
        );
        no_script_errors(engine, "interact");
    });
}

#[test]
fn follower_details_moves_with_a_window_switch() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_resizer");
        summoned(engine, &mut client, "lore_wolf");
        client.send_msg(&WindowStatus {
            mode: 2,
            width: 1024,
            height: 768,
            antialias: 0,
        });
        settle(engine, &mut client, 2);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(
            player
                .subs
                .open
                .get(&com("toplevel_fullscreen:side95"))
                .map(|s| s.0),
            Some(iface("lore_stats_side")),
            "662 in 746:104"
        );
        no_script_errors(engine, "the switch");
    });
}

#[test]
fn a_familiar_is_kept_over_a_logout() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let kept = [
            "follower_obj",
            "lore_npc_head",
            "lore_npc_stats",
            "lore_timer_var",
            "lore_spell_points",
            "lore_general_varp_1",
        ];
        for name in kept {
            let v = engine.cache.varps.get_by_debugname(name).unwrap();
            assert_eq!(v.scope, VarPlayerScope::Perm, "{name} is saved");
        }
        let mut client = summoner(engine, "lore_relogger");
        summoned(engine, &mut client, "lore_bunyip");
        settle(engine, &mut client, 60);
        let (nid, npc, ..) = familiar(engine, &client).unwrap();
        let follower = engine.get_npc(nid).unwrap().npc.uid.packed();
        let saved: Vec<(&str, i32)> = kept
            .iter()
            .map(|n| (*n, varp(engine, &client, n)))
            .collect();
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .logout_requested = true;
        settle(engine, &mut client, 4);
        assert!(engine.harness_player(client.pid).is_none(), "logged out");
        assert!(
            engine
                .get_npc(nid)
                .is_none_or(|n| n.npc.uid.packed() != follower),
            "the npc goes with its owner"
        );

        // Back, with what the save kept: [login] brings it back.
        let mut client = engine
            .harness_login_returning("lore_relogger")
            .expect("login");
        settle(engine, &mut client, 2);
        for (name, value) in &saved {
            set_varp(engine, &client, name, *value);
        }
        let uid = engine.harness_player(client.pid).unwrap().uid;
        engine
            .run_script_by_name(
                "[proc,lore_login]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("lore_login");
        let packets = settle(engine, &mut client, 2);
        let (_, again, ..) = familiar(engine, &client).expect("the bunyip is back");
        assert_eq!(again, npc);
        assert_eq!(
            time_left(engine, &client),
            row("lore_bunyip").minutes * 2 - 1
        );
        assert!(details_open(engine, &client));
        assert!(
            server::subs(&packets)
                .iter()
                .any(|&(sub, _)| sub == iface("lore_stats_side")),
            "Follower Details again"
        );
        no_script_errors(engine, "logout and login");
    });
}

#[test]
fn a_death_sends_the_familiar_away_and_fills_the_bar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_mortal");
        summoned(engine, &mut client, "lore_wolf");
        set_varp(engine, &client, "lore_spell_points", 9);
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
        settle(engine, &mut client, 8);
        // 647's death waits at its Items kept screen: confirming it (the close that queues the
        // respawn) is what sends the familiar away.
        engine
            .run_script_by_name(
                "[queue,death_respawn]",
                Some(ScriptSubject::Player(uid)),
                None,
                Some(true),
                Some(true),
                None,
            )
            .expect("respawn");
        settle(engine, &mut client, 8);
        assert!(familiar(engine, &client).is_none(), "dismissed");
        assert_eq!(varp(engine, &client, "lore_npc_head"), -1);
        assert_eq!(
            bar(engine, &client),
            60,
            "the bar fills (2011 wiki, Special moves)"
        );
        no_script_errors(engine, "the death");
    });
}

#[test]
fn renew_points_also_fills_the_special_move_bar() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = summoner(engine, "lore_obelisk_bar");
        set_varp(engine, &client, "lore_spell_points", 12);
        // Full points, the bar not full: the bar is filled.
        engine.harness_telejump(client.pid, CELLAR.0, 0, CELLAR.1);
        settle(engine, &mut client, 3);
        let obelisk = id(engine, "loc", "wolf_obelisk_druid01");
        client.op_loc(2, 2209, 5344, obelisk);
        let said = messages(&settle(engine, &mut client, 6));
        assert!(
            said.iter()
                .any(|m| m == "You have recharged your Summoning skill points."),
            "{said:?}"
        );
        assert_eq!(bar(engine, &client), 60);
        assert_eq!(points(engine, &client), 99);
        no_script_errors(engine, "the obelisk");
    });
}

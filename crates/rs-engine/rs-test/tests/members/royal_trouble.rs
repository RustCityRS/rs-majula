//! Royal Trouble at 2011: the 2009 quest, as cache 786 holds it (quest 127, done at `royal_quest`
//! = 30, 1 quest point). Rewards are the 2011 wiki's (Royal Trouble, 21 May 2011,
//! oldid=550654): 1 quest point, 20,000 coins, 5,000 Agility, Slayer and Constitution XP.
//! The 20,000 coins are Queen Sigrid's, at the crate hand-in (https://youtu.be/2IRkRYI1NdI).
//! The stage values between 10 and 30 are content's own (`quests/quest_royal_trouble`).

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_test::runner;
use rs_test::names::BACKPACK;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// King Vargas in the Miscellania castle, level 1 (n39_60.jm2: 1 5 19); Advisor Ghrim stands at 2499,3857.
const VARGAS: (u16, u16) = (2501, 3859);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// Bits `from..=to` of varp `royal_questvarbits`; `royal_quest` is bits 0-9.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "royal_questvarbits");
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int() & 0x3FF
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "royal_questvarbits");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: &str) {
    let o = id(engine, "obj", obj);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player_mut(client.pid).unwrap().invs.get_mut(&inv).unwrap().set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, obj: &str) -> i32 {
    let o = id(engine, "obj", obj);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine.harness_player(client.pid).unwrap().invs.get(&inv).unwrap().total(o) as i32
}

/// Varp `misc_quest`: Throne of Miscellania is done at 100.
fn set_throne(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = id(engine, "varp", "misc_quest");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    engine.harness_telejump(client.pid, VARGAS.0 + 1, 1, VARGAS.1);
    settle(engine, &mut client, 3);
    client
}

fn npc_nid(engine: &Engine, name: &str) -> Nid {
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

/// Talks to `npc` and answers its boxes with `choices`.
fn talk(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) -> Vec<String> {
    let errors = counters::get(&COUNTERS.script_errors);
    let nid = npc_nid(engine, npc);
    talk_to(client, nid);
    let said = converse(engine, client, choices, 400).texts;
    settle(engine, client, 10);
    assert_eq!(counters::get(&COUNTERS.script_errors), errors, "{npc}");
    said
}

fn heard(said: &[String], line: &str) -> bool {
    // Chat boxes wrap long lines with their own breaks.
    said.join(" ").replace("<br>", " ").contains(line)
}

#[test]
fn advisor_ghrim_starts_the_quest() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_a", 0);
        let choices = ["Has anything been happening", "Very well, I'll sort it out."];
        // Without it Ghrim says nothing. No converse here: with no box to answer it runs on
        // until the idle client is logged out.
        let nid = npc_nid(engine, "misc_advisor_ghrim");
        talk_to(&mut client, nid);
        settle(engine, &mut client, 10);
        assert_eq!(stage(engine, &client), 0, "Throne of Miscellania is needed");
        set_throne(engine, &client, 100);
        let said = talk(engine, &mut client, "misc_advisor_ghrim", &choices);
        assert!(heard(&said, "Interesting that you should ask that"), "{said:?}");
        assert_eq!(stage(engine, &client), 10, "the quest is started");
    });
}

#[test]
fn king_vargas_asks_for_an_investigation() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_d", 10);
        let said = talk(engine, &mut client, "misc_king_vargas", &["Right away"]);
        assert!(heard(&said, "You'll have to excuse me"), "{said:?}");
        assert!(heard(&said, "capable hands"), "{said:?}");
        assert_eq!(stage(engine, &client), 10);
    });
}

#[test]
fn queen_sigrid_pays_then_king_vargas_finishes() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_b", 10);
        give(engine, &client, 0, "royal_box");
        // Queen Sigrid in Etceteria (n40_60.jm2: 1 52 37).
        engine.harness_telejump(client.pid, 2612, 1, 3877);
        settle(engine, &mut client, 3);
        let said = talk(engine, &mut client, "misc_queen_sigrid", &[]);
        assert!(heard(&said, "give my letter to Vargas"), "{said:?}");
        assert_eq!(stage(engine, &client), 20);
        assert_eq!(held(engine, &client, "coins"), 20_000);
        assert_eq!(held(engine, &client, "royal_letter"), 1);
        assert_eq!(held(engine, &client, "royal_box"), 0);
        assert_eq!(held(engine, &client, "royal_box_afterquest"), 1);

        engine.harness_telejump(client.pid, VARGAS.0 + 1, 1, VARGAS.1);
        settle(engine, &mut client, 3);
        talk(engine, &mut client, "misc_king_vargas", &[]);
        assert_eq!(stage(engine, &client), 30, "the quest is complete");
        assert_eq!(held(engine, &client, "royal_letter"), 0);
        assert_eq!(held(engine, &client, "coins"), 20_000, "Vargas pays none");
    });
}

/// Level, then the world coordinate from a map square and its local tile.
type At = (u8, u16, u16);

const fn at(level: u8, sx: u16, sz: u16, lx: u16, lz: u16) -> At {
    (level, sx * 64 + lx, sz * 64 + lz)
}

const NEAR: [(i32, i32); 12] = [
    (0, -1),
    (-1, 0),
    (1, 0),
    (0, 1),
    (0, -2),
    (-2, 0),
    (2, 0),
    (0, 2),
    (0, -3),
    (-3, 0),
    (3, 0),
    (0, 3),
];

fn beside(engine: &mut Engine, client: &mut HarnessClient, to: At, (dx, dz): (i32, i32)) {
    let x = (i32::from(to.1) + dx) as u16;
    let z = (i32::from(to.2) + dz) as u16;
    engine.harness_telejump(client.pid, x, to.0, z);
    settle(engine, client, 3);
}

fn slot_of(engine: &Engine, client: &HarnessClient, obj: &str) -> (u16, TypeId) {
    let o = id(engine, "obj", obj);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let invs = &engine.harness_player(client.pid).unwrap().invs;
    let slot = (0..28)
        .find(|&s| invs.get(&inv).unwrap().get(s).is_some_and(|i| i.obj == o))
        .unwrap_or_else(|| panic!("{obj} is held"));
    (slot, o)
}

/// Clicks `loc` (with `item`, if given) from the tiles around it until `done` holds.
fn loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    to: At,
    item: Option<&str>,
    done: &dyn Fn(&Engine, &HarnessClient) -> bool,
) {
    let lid = engine.cache.locs.get_by_debugname(name).expect(name).id;
    for off in NEAR {
        beside(engine, client, to, off);
        match item {
            Some(item) => {
                let (slot, obj) = slot_of(engine, client, item);
                client.op_loc_t(to.1, to.2, lid, BACKPACK, slot, obj);
            }
            None => client.op_loc(1, to.1, to.2, lid),
        }
        settle(engine, client, 8);
        if done(engine, client) {
            return;
        }
    }
    panic!("{name} with {item:?} did nothing");
}

/// Clicks an npc that has nothing to say until `done` holds.
fn silent(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    done: &dyn Fn(&Engine, &HarnessClient) -> bool,
) {
    for off in NEAR {
        let nid = npc_nid(engine, npc);
        let c = engine.npc_list.npcs.iter().flatten().find(|n| n.npc.uid.nid() == nid).unwrap().npc.pathing.coord;
        beside(engine, client, (c.y(), c.x(), c.z()), off);
        talk_to(client, nid);
        settle(engine, client, 8);
        if done(engine, client) {
            return;
        }
    }
    panic!("{npc} did nothing");
}

/// Talks to an npc from beside it.
fn visit(engine: &mut Engine, client: &mut HarnessClient, npc: &str, choices: &[&str]) {
    let nid = npc_nid(engine, npc);
    let c = engine.npc_list.npcs.iter().flatten().find(|n| n.npc.uid.nid() == nid).unwrap().npc.pathing.coord;
    beside(engine, client, (c.y(), c.x(), c.z()), (0, -1));
    talk(engine, client, npc, choices);
}

fn take(engine: &mut Engine, client: &mut HarnessClient, obj: &str, on: At) {
    let o = id(engine, "obj", obj);
    let before = held(engine, client, obj);
    beside(engine, client, on, (0, 0));
    client.op_obj(3, on.1, on.2, o);
    settle(engine, client, 6);
    assert_eq!(held(engine, client, obj), before + 1, "took {obj}");
}

fn join(engine: &mut Engine, client: &mut HarnessClient, used: &str, on: &str, made: &str) {
    let (s1, o1) = slot_of(engine, client, used);
    let (s2, o2) = slot_of(engine, client, on);
    client.if_button_t(BACKPACK, s1, o1, BACKPACK, s2, o2);
    settle(engine, client, 4);
    assert_eq!(held(engine, client, made), 1, "{used} on {on}");
}

fn varbit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).expect(name);
    let v = engine.harness_player(client.pid).unwrap().vars.get(bit.basevar).as_int();
    let mask = (1i64 << (bit.end_bit - bit.start_bit + 1)) - 1;
    ((v >> bit.start_bit) as i64 & mask) as i32
}

fn misc(n: i32) -> impl Fn(&Engine, &HarnessClient) -> bool {
    move |e, c| varbit(e, c, "royal_misc") == n
}

fn bit(name: &'static str, n: i32) -> impl Fn(&Engine, &HarnessClient) -> bool {
    move |e, c| varbit(e, c, name) == n
}

fn has(obj: &'static str, n: i32) -> impl Fn(&Engine, &HarnessClient) -> bool {
    move |e, c| held(e, c, obj) == n
}

fn there(to: At) -> impl Fn(&Engine, &HarnessClient) -> bool {
    move |e, c| {
        let p = e.harness_player(c.pid).unwrap().pathing.coord;
        (p.y(), p.x(), p.z()) == to
    }
}

/// From Ghrim to the reward, no stage set by hand.
#[test]
fn the_quest_plays_from_start_to_reward() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "royal_all", 0);
        let errors = counters::get(&COUNTERS.script_errors);
        set_throne(engine, &client, 100);
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            for skill in 0..player.stats.levels.len() {
                player.stats.levels[skill] = 99;
                player.stats.base_levels[skill] = 99;
                player.stats.xp[skill] = 13_034_431;
            }
            // %life_points (varbit 7198, bits 1-15 of varp 1240): 99 Constitution is 990.
            let bit0 = player.vars.get(1240).as_int() & 1;
            player.vars.set(1240, VarValue::Int((990 << 1) | bit0));
        }
        // Wielding works the combat varps out from the new levels, as the client does it.
        let scimitar = id(engine, "obj", "rune_scimitar");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&inv).expect("backpack").set(27, scimitar, 1);
        client.if_button(2, BACKPACK, 27, scimitar);
        engine.tick();
        client.packets();
        let c = &mut client;

        // The start, the heirs and the citizens.
        visit(engine, c, "misc_advisor_ghrim", &["Has anything been happening", "Very well, I'll sort it out."]);
        silent(engine, c, "misc_prince_brand", &misc(10));
        visit(engine, c, "misc_king_vargas", &["Right away"]);
        assert_eq!(varbit(engine, c, "royal_misc"), 20);
        silent(engine, c, "misc_gardener", &bit("royal_misc_villagers_aboutthefts", 1));
        silent(engine, c, "misc_king_vargas", &misc(30));
        silent(engine, c, "misc_queen_sigrid", &misc(40));
        silent(engine, c, "misc_etc_woman_2", &bit("royal_etc_villagers_aboutthefts", 1));
        silent(engine, c, "misc_queen_sigrid", &misc(50));
        silent(engine, c, "misc_king_vargas", &misc(60));
        visit(engine, c, "misc_advisor_ghrim", &[]);
        assert_eq!(varbit(engine, c, "royal_misc"), 70);
        silent(engine, c, "misc_sailor", &misc(80));
        silent(engine, c, "misc_king_vargas", &misc(90));

        // Down, and the lift.
        loc(engine, c, "royal_ladder_down", at(0, 39, 60, 13, 6), None, &misc(100));
        silent(engine, c, "royal_dwarf_drunk", &has("royal_mining_prop", 1));
        let crack = at(0, 39, 160, 9, 41);
        loc(engine, c, "royal_cavewall_crack", crack, Some("royal_mining_prop"), &bit("royal_misc_usedminingprop", 1));
        loc(engine, c, "royal_cavewall_crack", crack, None, &there(at(0, 39, 160, 9, 43)));
        let pulley = at(0, 39, 160, 9, 45);
        let planks = at(0, 39, 160, 8, 44);
        take(engine, c, "royal_coal_engine", at(0, 39, 160, 10, 45));
        loc(engine, c, "royal_crate_rope", at(0, 39, 160, 10, 49), None, &has("rope", 1));
        take(engine, c, "royal_plank_pulley", pulley);
        let scaffold = at(0, 39, 160, 12, 46);
        loc(engine, c, "royal_side_scaffold_multiloc", scaffold, Some("royal_plank_pulley"), &bit("royal_liftstage", 1));
        // Out and in again for the next plank, twice.
        let out = at(0, 39, 160, 9, 42);
        loc(engine, c, "royal_cavewall_crack_exit", out, None, &there(at(0, 39, 160, 9, 40)));
        loc(engine, c, "royal_cavewall_crack", crack, None, &there(at(0, 39, 160, 9, 43)));
        take(engine, c, "royal_plank_pulley", pulley);
        loc(engine, c, "royal_crate_planks", planks, None, &has("royal_beam", 1));
        join(engine, c, "royal_beam", "royal_plank_pulley", "royal_plank_pulley_long");
        loc(engine, c, "royal_crate_planks", planks, None, &has("royal_beam", 1));
        join(engine, c, "royal_beam", "royal_plank_pulley_long", "royal_plank_pulley_longer");
        loc(engine, c, "royal_side_scaffold_multiloc", scaffold, Some("royal_plank_pulley_longer"), &bit("royal_liftstage", 2));
        loc(engine, c, "royal_cavewall_crack_exit", out, None, &there(at(0, 39, 160, 9, 40)));
        loc(engine, c, "royal_cavewall_crack", crack, None, &there(at(0, 39, 160, 9, 43)));
        take(engine, c, "royal_plank_pulley", pulley);
        loc(engine, c, "royal_side_scaffold_multiloc", scaffold, Some("royal_plank_pulley"), &bit("royal_liftstage", 3));
        loc(engine, c, "royal_side_scaffold_multiloc", scaffold, Some("rope"), &bit("royal_liftstage", 4));
        loc(engine, c, "royal_crate_planks", planks, None, &has("royal_beam", 1));
        let platform = at(0, 39, 160, 12, 48);
        loc(engine, c, "royal_lift_platform_multiloc", platform, Some("royal_beam"), &bit("royal_liftstage", 5));
        let motor = at(0, 39, 160, 12, 47);
        loc(engine, c, "royal_engine_platform_multiloc", motor, Some("royal_coal_engine"), &bit("royal_liftstage", 6));
        for slot in 10..15 {
            give(engine, c, slot, "coal");
        }
        loc(engine, c, "royal_engine_platform_multiloc", motor, Some("coal"), &bit("royal_liftstage", 7));
        let top = at(1, 39, 160, 13, 47);
        loc(engine, c, "royal_lift_platform_multiloc", platform, None, &there(top));
        take(engine, c, "woodplank", top);

        // The dungeon: the swing, the pages, the teenagers.
        loc(engine, c, "royal_small_cave", at(1, 39, 160, 15, 47), None, &there(at(0, 39, 160, 18, 51)));
        loc(engine, c, "royal_crate_rope", at(0, 39, 160, 10, 49), None, &has("rope", 1));
        let swing = at(0, 39, 160, 43, 59);
        engine.harness_telejump(c.pid, swing.1 - 1, 0, swing.2);
        settle(engine, c, 3);
        loc(engine, c, "royal_ropeswing_multiloc", swing, Some("rope"), &bit("royal_misc_ropeloc", 1));
        loc(engine, c, "royal_ropeswing_multiloc", swing, None, &there(at(0, 39, 160, 45, 56)));
        let fires = [
            at(0, 39, 160, 59, 55),
            at(0, 39, 160, 38, 41),
            at(0, 39, 160, 59, 39),
            at(0, 39, 160, 52, 21),
            at(0, 40, 160, 13, 6),
        ];
        for (n, fire) in fires.into_iter().enumerate() {
            let chapter = n as i32 + 1;
            let name = format!("royal_fire_remains{chapter}");
            loc(engine, c, &name, fire, None, &bit("royal_misc_numberofchapters", chapter));
        }
        assert_eq!(held(engine, c, "royal_diary5"), 1);
        loc(engine, c, "royal_cavewall_crack_fremenniks_in", at(0, 40, 160, 25, 20), None, &there(at(0, 40, 160, 25, 22)));
        silent(engine, c, "royal_fremennik_teen1", &bit("royal_etc_knowaboutteens", 1));
        loc(engine, c, "royal_cavewall_crack_fremenniks_out", at(0, 40, 160, 25, 21), None, &there(at(0, 40, 160, 25, 19)));

        // The sea snake.
        // It attacks at once and the player hits back, walking: anywhere past the crack will do.
        loc(engine, c, "royal_cavewall_crack_seasnake_in", at(0, 40, 160, 57, 32), None, &|e, c| {
            let p = e.harness_player(c.pid).unwrap().pathing.coord;
            let past = at(0, 40, 160, 57, 34).2;
            (past..past + 8).contains(&p.z())
        });
        let snake = npc_nid(engine, "royal_sea_snake_mother_smaller");
        let mut fell = None;
        let mut snake_life = 0;
        for tick in 0..480 {
            let alive = engine.npc_list.npcs.iter().flatten().find(|n| n.npc.uid.nid() == snake);
            let Some(n) = alive else { break };
            let p = n.npc.pathing.coord;
            fell = Some((p.y(), p.x(), p.z()));
            snake_life = n.npc.stats.levels[NpcStat::Hitpoints as usize];
            if tick % 20 == 0 {
                // Stands in for food: the fight can outlast one bar of life points.
                let player = engine.harness_player_mut(client.pid).unwrap();
                let bit0 = player.vars.get(1240).as_int() & 1;
                player.vars.set(1240, VarValue::Int((990 << 1) | bit0));
                client.op_npc(2, snake);
            }
            engine.tick();
            client.packets();
        }
        let c = &mut client;
        settle(engine, c, 5);
        assert!(
            !engine.npc_list.npcs.iter().flatten().any(|n| n.npc.uid.nid() == snake),
            "the snake fell: at {fell:?} with {snake_life}, player at {:?}, life {}",
            engine.harness_player(c.pid).unwrap().pathing.coord,
            engine.harness_player(c.pid).unwrap().vars.get(1240).as_int() >> 1,
        );
        take(engine, c, "royal_box", fell.expect("the snake was there"));
        loc(engine, c, "royal_cavewall_crack_seasnake_out", at(0, 40, 160, 57, 33), None, &misc(120));
        loc(engine, c, "royal_light_exit_multiloc", at(0, 40, 160, 58, 25), None, &there(at(0, 40, 60, 60, 24)));

        // The hand-ins.
        visit(engine, c, "misc_queen_sigrid", &[]);
        assert_eq!(stage(engine, c), 20);
        visit(engine, c, "misc_king_vargas", &[]);
        assert_eq!(stage(engine, c), 30, "the quest is complete");
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

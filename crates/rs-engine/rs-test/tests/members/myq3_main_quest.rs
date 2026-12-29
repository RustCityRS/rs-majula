//! The Darkness of Hallowvale at 647 (`quests/quest_myq3`) part 1: start, boat, chute, push.
//! From the wikia transcript of the quest (2011 text).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

#[track_caller]
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    // varbit myq3_main_quest: bits 0-8 of myreque_3_main_var.
    quest_var(engine, client) & 0x1ff
}

fn quest_var(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "myreque_3_main_var");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

#[track_caller]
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
        engine.tick();
    }
    client.packets();
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    let walkable = |tx: u16, tz: u16| !rsmod::is_flagged(tx, tz, level, 0x100 | 0x200000);
    for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)] {
        let (tx, tz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if walkable(tx, tz) {
            return (tx, tz);
        }
    }
    for r in 2i16..=5 {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                let (tx, tz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if walkable(tx, tz) {
                    return (tx, tz);
                }
            }
        }
    }
    panic!("a walkable tile beside {x}, {z}")
}

/// The xp, in tenths, that makes level `level` (the 2011 table: the sum of
/// floor(l + 300 * 2^(l / 7)) / 4).
fn xp_for_level(level: u16) -> i32 {
    let mut points = 0.0_f64;
    for l in 1..level {
        points += (f64::from(l) + 300.0 * 2.0_f64.powf(f64::from(l) / 7.0)).floor();
    }
    ((points / 4.0).floor() as i32) * 10
}

/// Sets every skill to `level` (base and current), with its experience: a reward works the level out again from that.
fn set_levels(engine: &mut Engine, client: &HarnessClient, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = level;
        player.stats.base_levels[skill] = level;
        player.stats.xp[skill] = xp_for_level(level);
    }
}

/// Logs in with the quest at `stage`; skills at 99 unless a test lowers them.
fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let v = id(engine, "varp", "myreque_3_main_var");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage));
    let v = id(engine, "varp", "myreque2_multivar");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(430));
    // In Aid of the Myreque is done, so its 2 points come on top of the tutorial's: the server
    // counts all finished quests again at the next completion (quests.rs2, update_questpoints).
    let v = id(engine, "varp", "qp");
    let vars = &mut engine.harness_player_mut(client.pid).unwrap().vars;
    let points = vars.get(v.g2()).as_int() + 2;
    vars.set(v.g2(), VarValue::Int(points));
    let v = id(engine, "varp", "routequest");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(105));
    set_levels(engine, &client, 99);
    client
}

/// Stands beside the npc of that name and talks to it, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", name);
    let (nid, level, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.y(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = beside(x, level, z);
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

/// As [`talk`], for an npc behind walls: tries the tiles around it, nearest
/// first, until the chat opens.
#[track_caller]
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", name);
    let (nid, level, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.y(), c.x(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let mut stands = Vec::new();
    for dz in -2i16..=2 {
        for dx in -2i16..=2 {
            let (sx, sz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
            if (dx, dz) != (0, 0) && !rsmod::is_flagged(sx, sz, level, 0x100 | 0x200000) {
                stands.push((sx, sz));
            }
        }
    }
    stands.sort_by_key(|&(sx, sz)| sx.abs_diff(x) + sz.abs_diff(z));
    for (sx, sz) in stands {
        engine.harness_telejump(client.pid, sx, level, sz);
        settle(engine, client, 3);
        talk_to(client, nid);
        // Short enough that a tile that cannot reach does not idle the player out.
        let t = converse(engine, client, choices, 40);
        if !t.texts.is_empty() {
            return t;
        }
    }
    panic!("no tile beside {name} at {x},{z},{level} can reach it")
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        let joined = t.texts.join(" ");
        assert!(
            t.said(line) || joined.contains(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}


fn flags(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = id(engine, "varp", "myreque3_multivar");
    engine.harness_player(client.pid).unwrap().vars.get(v.g2()).as_int()
}

fn set_flags(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = id(engine, "varp", "myreque3_multivar");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

const BOAT: (u16, u16) = (3523, 3177);
const CHUTE: (u16, u16) = (3523, 3175);

/// Uses `item` (slot 0) on the loc, or takes `op` on it when `item` is empty, from beside it.
fn at_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    at: (u16, u16),
    loc: &str,
    op: u8,
    item: Option<&str>,
) -> Vec<String> {
    let l = loc_id(engine, loc);
    let mut stands = Vec::new();
    for dz in -3i16..=3 {
        for dx in -3i16..=3 {
            let (x, z) = (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz));
            if !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000) {
                stands.push((x, z));
            }
        }
    }
    stands.sort_by_key(|&(x, z)| x.abs_diff(at.0) + z.abs_diff(at.1));
    let o = item.map(|name| id(engine, "obj", name));
    for (sx, sz) in stands {
        engine.harness_telejump(client.pid, sx, 0, sz);
        settle(engine, client, 2);
        match o {
            Some(o) => client.op_loc_t(at.0, at.1, l, BACKPACK, 0, o),
            None => client.op_loc(op, at.0, at.1, l),
        }
        let mut said = Vec::new();
        for _ in 0..8 {
            engine.tick();
            said.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
        }
        if !said.is_empty() {
            return said;
        }
    }
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    let found: Vec<u8> = (0u8..4)
        .filter(|&y| engine.zones.loc_at(at.0, y, at.1, l).is_some())
        .collect();
    panic!(
        "{loc} (levels with it {found:?}) op {op} at {at:?}: no message from any stand tile; last at {},{},{}; script errors {}",
        c.x(),
        c.y(),
        c.z(),
        rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors)
    );
}

fn fill(engine: &mut Engine, client: &HarnessClient) {
    give(engine, client, 0, "woodplank");
    let o = id(engine, "obj", "nails_bronze");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(1, o, 4);
}

fn said(lines: &[String], want: &str) {
    assert!(lines.iter().any(|l| l == want), "2011 shows {want:?}; got {lines:?}");
}

#[test]
fn veliaf_starts_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 0);
        let _t = talk(
            engine,
            &mut client,
            "veliaf_hurtz_3539",
            &["Is there something I can do to help out?", "Accept Quest", "Okay, thanks."],
        );
        assert_eq!(stage(engine, &client), 10, "quest started");
    });
}

#[test]
fn veliaf_refuses_without_requirements() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 0);
        set_levels(engine, &client, 1);
        let t = talk(
            engine,
            &mut client,
            "veliaf_hurtz_3539",
            &["Is there something I can do to help out?", "Accept Quest"],
        );
        assert_eq!(stage(engine, &client), 0, "no start with low skills");
        says(&t, &["You need at least 5 Construction to take on this quest."]);
        // One missing skill is enough: Strength 39, the rest at 99.
        let mut client = login(engine, "myq3_helper", 0);
        {
            let strength = 2;
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.base_levels[strength] = 39;
            player.stats.levels[strength] = 39;
        }
        let t = talk(
            engine,
            &mut client,
            "veliaf_hurtz_3539",
            &["Is there something I can do to help out?", "Accept Quest"],
        );
        assert_eq!(stage(engine, &client), 0);
        says(&t, &["You need at least 40 Strength to take on this quest."]);
    });
}

#[test]
fn veliaf_repeats_the_task() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        let t = talk(engine, &mut client, "veliaf_hurtz_3539", &[]);
        says(
            &t,
            &["Well, we need you to find a way into the Sanguinesti region and see if you can make contact with any members of the Sanguinesti order of the Myreque."],
        );
    });
}

#[test]
fn the_boat_is_fixed_with_a_plank_and_nails() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        let m = at_loc(engine, &mut client, BOAT, "sang_boat_broken_multiloc", 1, None);
        said(&m, "This boat looks pretty broken and in need of a serious overhaul. It's missing a plank and four nails.");
        fill(engine, &client);
        let m = at_loc(engine, &mut client, BOAT, "sang_boat_broken_multiloc", 1, Some("woodplank"));
        said(&m, "You manage to fix the boat. You feel it's a good job, well done.");
        assert_eq!(flags(engine, &client) & 3, 1, "boat fixed");
        assert_eq!(held(engine, &client, "woodplank"), 0);
        assert_eq!(held(engine, &client, "nails_bronze"), 0);
    });
}

#[test]
fn the_chute_is_fixed_then_the_boat_pushed() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        set_flags(engine, &client, 1);
        let m = at_loc(engine, &mut client, CHUTE, "sang_boathouse_chute_broken_multiloc", 1, None);
        said(&m, "This chute looks like it's in pretty poor condition. You don't think you'll get the boat down it in this state. It looks like it might need one plank and four nails to repair.");
        let m = at_loc(engine, &mut client, BOAT, "sang_boat_broken_multiloc", 2, None);
        said(&m, "The boat slipway down to the sea looks like it will break the boat.");
        fill(engine, &client);
        let m = at_loc(engine, &mut client, CHUTE, "sang_boathouse_chute_broken_multiloc", 1, Some("woodplank"));
        said(&m, "You manage to fix the chute. You feel it's a good job, well done.");
        assert_eq!(flags(engine, &client) >> 2 & 1, 1, "chute fixed");
        let m = at_loc(engine, &mut client, BOAT, "sang_boat_broken_multiloc", 2, None);
        said(&m, "You prepare to push the boat down the slipway.");
        assert_eq!(flags(engine, &client) >> 3 & 1, 1, "boat in the water");
    });
}

// Part 2: Meiyerditch town (wikia transcript: citizens, Old Man Ral, vyrewatch).

fn chat_value(engine: &Engine, client: &HarnessClient) -> i32 {
    // varbit myq3_chat_value: bits 21-23 of myreque_3_main_var.
    (quest_var(engine, client) >> 21) & 7
}

#[test]
fn a_citizen_points_the_way_to_old_man_ral() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        let t = talk(
            engine,
            &mut client,
            "myreque_pt3_male_citizen7",
            &[
                "Do you know about the Myreque?",
                "(whisper) Do you know about the Myreque?",
                "(whisper) I really need to meet the Myreque.",
                "Can you introduce me to Old Man Ral?",
                "Okay, thanks.",
            ],
        );
        says(
            &t,
            &[
                "It's probably best not to talk about that, friend.",
                "As are we all, but I really can't talk about them. It's not a subject easily broached here.",
                "Yes... but I really can't talk about them.",
                "I understand, but you may not like what you find. Go and talk to Old Man Ral - he might help you. He lives in the centre of sector one.",
                "Well, I don't need to do that. Just tell him that a friend has recommended you to him. It makes him feel important.",
            ],
        );
        assert_eq!(chat_value(engine, &client), 4, "told a friend recommended you");
    });
}

#[test]
fn a_citizen_answers_the_first_questions() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        let t = talk(
            engine,
            &mut client,
            "myreque_pt3_female_citizen3",
            &["I'm lost... Can you help me?", "Okay, thanks."],
        );
        says(&t, &["You must be new here, else you'd know for sure. It's where we have to give a blood tithe to the vampyres. They do it on a weekly basis, a different sector each week so they don't kill us all off."]);
    });
}

#[test]
fn old_man_ral_gives_the_hideout_clue_for_the_right_name() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 10);
        let t = talk(
            engine,
            &mut client,
            "sanguinesti_old_man_ral",
            &[
                "Someone said you could help me.",
                "Old Man Ral, he's a very good pal.",
                "Old Man Ral, the nefarious rascal.",
                "Old Man Ral, the Meiyerditch snitch.",
                "Old Man Ral, the sage of Sanguinesti.",
            ],
        );
        says(
            &t,
            &[
                "Hmph! Nope, that can't be me they're talking about, must be someone else.",
                "Hmph! A snitch! Are you trying to insult me? Get out! Go on!",
                "Hmph. Myreque, eh? Well, it'll take a lot to find them. It's not an easy route up to sector three, but that's where they are. You'll need to follow the symbols in order to get there. And, now, you should leave - I have",
                "little tolerance for people and talking to you has tired me out.",
            ],
        );
        assert_eq!(stage(engine, &client), 20, "Ral has told the way");
    });
}

#[test]
fn a_vyrewatch_will_not_chat() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 0);
        let t = talk(engine, &mut client, "sang_myq3_male_flying_ns_vyrewatch_2", &[]);
        says(&t, &["Hello?", "Go about your business, meat sack, before I perforate you real good!"]);
    });
}

#[test]
fn a_vyrewatch_takes_a_bite_out_of_the_player() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 0);
        let _t = talk(
            engine,
            &mut client,
            "veliaf_hurtz_3539",
            &["Is there something I can do to help out?", "Accept Quest", "Okay, thanks."],
        );
        let want = id(engine, "npc", "sang_myq3_male_flying_ns_vyrewatch_2");
        let (level, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.x() == 3595)
            .map(|n| (n.npc.pathing.coord.y(), n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
            .expect("the vyrewatch over the ghetto is spawned");
        let (sx, sz) = beside(x, level, z);
        engine.harness_telejump(client.pid, sx, level, sz);
        let before = life::get(engine, client.pid);
        let t = converse(engine, &mut client, &["Okay, have a bite"], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        says(
            &t,
            &[
                "Slurp! You look positively delicious! Let me help you lose a bit of weight. Either I get a bite or you do my bidding. Which is it to be, meat sack?",
                "Okay, have a bite.",
            ],
        );
        assert!(t.messages.iter().any(|m| m == "The Vyrewatch nearly takes a chunk out of your neck!"), "{:?}", t.messages);
        let after = life::get(engine, client.pid);
        assert!((40..=60).contains(&(before - after)), "lost {} life points", before - after);
    });
}

// Part 3: the route into Meiyerditch and the Sanguinesti hideout.

#[test]
fn the_pots_hold_a_key_only_once() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 20);
        let said1 = at_loc(engine, &mut client, (3608, 3222), "myq3_ghetto_pots_search", 1, None);
        said(&said1, "You search the pots.");
        said(&said1, "You find a key.");
        assert_eq!(held(engine, &client, "myq3_agil_key_1"), 1);
        let said2 = at_loc(engine, &mut client, (3608, 3222), "myq3_ghetto_pots_search", 1, None);
        said(&said2, "You find nothing.");
        assert_eq!(held(engine, &client, "myq3_agil_key_1"), 1);
    });
}

#[test]
fn the_table_hides_a_trapdoor() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 20);
        let lines = at_loc(engine, &mut client, (3598, 3216), "myq3_agil_8_trapdoor_tunnel_multi", 1, None);
        said(&lines, "You search the table and find there is a trapdoor underneath.");
        let lines = at_loc(engine, &mut client, (3598, 3216), "myq3_agil_8_trapdoor_tunnel_multi", 1, None);
        said(&lines, "You open the trapdoor.");
    });
}

#[test]
fn the_locked_door_wants_the_key() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 20);
        let lines = at_loc(engine, &mut client, (3608, 3221), "myq3_agil_14_locked_door", 1, None);
        said(&lines, "The door seems to be locked.");
    });
}

#[test]
fn the_crates_give_papyrus_until_five_are_held() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 30);
        for _ in 0..5 {
            let lines = at_loc(engine, &mut client, (3634, 9644), "myq3_hideout_papyrus_crates", 1, None);
            said(&lines, "You find some papyrus.");
        }
        assert_eq!(held(engine, &client, "papyrus"), 5);
        let lines = at_loc(engine, &mut client, (3634, 9644), "myq3_hideout_papyrus_crates", 1, None);
        said(&lines, "I think I have enough papyrus on me now.");
    });
}

#[test]
fn mekritus_guards_the_base_camp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 30);
        let t = talk(engine, &mut client, "mekritus_a_hara", &[]);
        says(
            &t,
            &[
                "What do you do here?",
                "I'm helpin' ta protect the base camp. How about you, what are you doing here?",
                "Good, we can always use extra help - just make sure you don't go getting into any trouble or you'll have me to deal with!",
            ],
        );
    });
}

#[test]
fn vertida_gives_a_message_and_the_hideout_is_found() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 20);
        let want = id(engine, "npc", "vertida_sefalatis");
        let (nid, level, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| {
                (n.npc.uid.nid(), n.npc.pathing.coord.y(), n.npc.pathing.coord.x(), n.npc.pathing.coord.z())
            })
            .expect("vertida is spawned");
        let mut stands = Vec::new();
        for dz in -2i16..=2 {
            for dx in -2i16..=2 {
                let (sx, sz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if (dx, dz) != (0, 0) && !rsmod::is_flagged(sx, sz, level, 0x100 | 0x200000) {
                    stands.push((sx, sz));
                }
            }
        }
        stands.sort_by_key(|&(sx, sz)| sx.abs_diff(x) + sz.abs_diff(z));
        let mut found = None;
        for (sx, sz) in stands {
            engine.harness_telejump(client.pid, sx, level, sz);
            settle(engine, &mut client, 3);
            talk_to(&mut client, nid);
            let t = converse(
                engine,
                &mut client,
                &["I was asked to make contact with the Myreque.", "Okay, thanks."],
                300,
            );
            if !t.texts.is_empty() {
                found = Some(t);
                break;
            }
        }
        let t = found.expect("some tile beside Vertida can reach her");
        says(
            &t,
            &[
                "Veliaf? Is he still alive? Amazing! Well, you make a convincing story, so I guess I'll have to believe you for now.",
                "Well, it seems like you've done that! I'll tell you what I'll do. I'll write you out a message to give to Veliaf as proof that the Sanguinesti order of the Myreque exists.",
                "This will explain our current situation and give some proof that the Sanguinesti order of the Myreque exists.",
            ],
        );
        assert_eq!(held(engine, &client, "sang_veliaf_message"), 1);
        assert_eq!(stage(engine, &client), 30, "the hideout is found");
    });
}

// Part 2: the Sickle logo agility course.

const AGILITY: usize = 16;

/// Stands at `from` (x, level, z), uses `op` on `loc` at `at` on that level, and
/// returns where the player ends up.
/// Start tile, loc, loc tile, op and the tile the hop ends on.
type Step = (
    (u16, u8, u16),
    &'static str,
    (u16, u16),
    u8,
    (u16, u8, u16),
);

fn hop(
    engine: &mut Engine,
    client: &mut HarnessClient,
    from: (u16, u8, u16),
    loc: &str,
    at: (u16, u16),
    op: u8,
) -> (u16, u8, u16) {
    let l = loc_id(engine, loc);
    engine.harness_telejump(client.pid, from.0, from.1, from.2);
    settle(engine, client, 2);
    client.op_loc(op, at.0, at.1, l);
    settle(engine, client, 12);
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

#[test]
fn sickle_course_walk() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_helper", 20);
        let before = engine.harness_player(client.pid).unwrap().stats.xp[AGILITY];
        // (from, loc, at, op, expected end)
        let steps: [Step; 15] = [
            ((3598, 1, 3201), "myq3_agil_2_jump_north", (3598, 3203), 5, (3598, 1, 3203)),
            ((3599, 1, 3200), "myq3_agil_3_jump_east", (3601, 3200), 5, (3601, 1, 3200)),
            ((3606, 1, 3207), "myq3_agil_5_crawl_wall", (3606, 3208), 5, (3606, 1, 3208)),
            ((3594, 0, 3222), "myq3_agil_10_shelf_climb_up", (3594, 3223), 5, (3594, 1, 3223)),
            ((3595, 1, 3223), "myq3_agil_11_crawl_wall", (3596, 3223), 5, (3597, 1, 3223)),
            ((3598, 1, 3222), "myq3_agil_12_jump_east", (3601, 3222), 5, (3601, 1, 3222)),
            ((3615, 1, 3216), "myq3_agil_17_jump_north", (3615, 3218), 5, (3615, 1, 3218)),
            ((3615, 1, 3209), "myq3_agil_18_shelf_climb_up", (3615, 3210), 5, (3615, 2, 3210)),
            ((3613, 3, 3205), "myq3_agil_20_jump_north", (3613, 3208), 5, (3613, 3, 3208)),
            ((3617, 2, 3202), "myq3_agil_22_tightrope_east", (3621, 3202), 5, (3621, 2, 3202)),
            ((3623, 1, 3216), "myq3_agil_25_shelf_climb_up", (3623, 3217), 5, (3623, 2, 3217)),
            ((3626, 1, 3220), "myq3_agil_26_shelf_climb_up", (3626, 3221), 5, (3626, 2, 3221)),
            ((3623, 1, 3223), "myq3_agil_27_jump_north", (3623, 3226), 5, (3623, 1, 3226)),
            ((3622, 1, 3230), "myq3_agil_29_jump_north", (3622, 3232), 5, (3622, 1, 3232)),
            ((3624, 1, 3240), "myq3_agil_30_jump_east", (3626, 3240), 5, (3626, 1, 3240)),
        ];
        for (from, loc, at, op, end) in steps {
            assert_eq!(hop(engine, &mut client, from, loc, at, op), end, "{loc}");
        }
        // The jump over the gap at 41.
        let end = hop(engine, &mut client, (3633, 1, 3256), "myq3_agil_41_jump_east", (3636, 3256), 5);
        assert_eq!(end, (3636, 1, 3256), "myq3_agil_41_jump_east");
        // The table trapdoor: search, open, then go under.
        for _ in 0..2 {
            at_loc(engine, &mut client, (3598, 3216), "myq3_agil_8_trapdoor_tunnel_multi", 1, None);
        }
        let end = hop(engine, &mut client, (3598, 0, 3215), "myq3_agil_8_trapdoor_tunnel_multi", (3598, 3216), 1);
        assert_eq!(end, (3598, 0, 3217), "under the table");
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[AGILITY] - before;
        assert_eq!(gained, 17 * 50, "17 steps of 5 xp");
        assert_eq!(engine.script_errors.take().len(), 0);
    });
}

/// Where the player stands, as (x, level, z).
fn at_now(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

#[test]
fn envoy_chain() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_envoy", 30);
        give(engine, &client, 0, "sang_veliaf_message");

        // Veliaf takes the message and sets the errand.
        let t = talk(
            engine,
            &mut client,
            "veliaf_hurtz_3539",
            &[
                "I have a message for you from Vertida!",
                "What do you want me to do?",
                "Any tips to offer?",
                "Okay, thanks.",
            ],
        );
        says(
            &t,
            &[
                "Hmm, bad news.",
                "Firstly, we",
                "you could offer",
            ],
        );
        assert_eq!(held(engine, &client, "sang_veliaf_message"), 0, "message handed over");
        assert_eq!(stage(engine, &client), 50, "tips asked, Drezel next");

        // Drezel gives the errand and then the bush hides someone.
        let t = talk(engine, &mut client, "drezel", &["When and where were these sounds heard?", "Okay, thanks."]);
        says(&t, &["Just check around", "Ivan said he heard"]);
        assert_eq!(stage(engine, &client), 50);
        let bush = loc_id(engine, "myq_pt3_cutscene_werewolf_bush");
        engine.harness_telejump(client.pid, 3391, 0, 3480);
        settle(engine, &mut client, 3);
        client.op_loc(1, 3390, 3480, bush);
        let t = converse(engine, &mut client, &[], 300);
        says(&t, &["I told you to", "Of course!"]);
        assert_eq!(stage(engine, &client), 60, "knocked out by the bush");

        // Drezel reports back and gives the runes.
        let t = talk(engine, &mut client, "drezel", &[]);
        says(&t, &["terrible, terrible", "Likewise"]);
        assert_eq!(stage(engine, &client), 70);
        assert!(held(engine, &client, "lawrune") >= 1, "Varrock Teleport runes");
        assert!(held(engine, &client, "airrune") >= 1);
        assert!(held(engine, &client, "firerune") >= 1);

        // King Roald, with Aeonisig, then the free teleport.
        let t = talk(
            engine,
            &mut client,
            "king_roald",
            &["What should I do now?", "Yes thanks, I'll accept the free teleport."],
        );
        says(&t, &["I would beg my", "Prepare yourself"]);
        assert_eq!(stage(engine, &client), 75, "audience held");
        let (x, level, z) = at_now(engine, &client);
        assert!((3400..=3420).contains(&x) && level == 0 && (3480..=3500).contains(&z), "back at Paterdomus {x},{level},{z}");

        // Drezel and the edicts, then Veliaf and the news.
        let t = talk(engine, &mut client, "drezel", &["What should I do now?", "Okay, thanks."]);
        says(&t, &["Oh dear!"]);
        assert_eq!(stage(engine, &client), 80);
        let t = talk(engine, &mut client, "veliaf_hurtz_3539", &["What should we do now?"]);
        says(&t, &["We must inform"]);
        assert_eq!(stage(engine, &client), 90);

        // Vertida in the hideout.
        let t = talk(engine, &mut client, "vertida_sefalatis", &["What do you think this means for us?", "Okay, thanks."]);
        says(&t, &["Myreque prevails", "This is disastrous!"]);
        assert_eq!(stage(engine, &client), 100);
        assert_eq!(engine.script_errors.take().len(), 0);
    });
}

// Part 4: Safalaan, the three sketches, Vanstrom and Sarius.

const LOGO_NORTH: (u16, u16) = (3556, 3383);
const LOGO_WEST: (u16, u16) = (3524, 3348);
const LOGO_SOUTH: (u16, u16) = (3584, 3333);

#[track_caller]
fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let items = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28u16)
        .find(|&s| items.get(s).is_some_and(|i| i.obj == o))
        .unwrap_or_else(|| panic!("{name} is held"))
}

/// Stands on the sickle logo and uses the charcoal on the papyrus.
#[track_caller]
fn sketch(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16)) -> Conversation {
    let logo = loc_id(engine, "myq3_sickle_logo_floor");
    let level = (0u8..4)
        .find(|&y| engine.zones.loc_at(at.0, y, at.1, logo).is_some())
        .expect("a sickle logo is placed");
    engine.harness_telejump(client.pid, at.0, level, at.1);
    settle(engine, client, 3);
    let charcoal = id(engine, "obj", "charcoal");
    let papyrus = id(engine, "obj", "papyrus");
    let (c, p) = (slot_of(engine, client, "charcoal"), slot_of(engine, client, "papyrus"));
    client.if_button_t(BACKPACK, c, charcoal, BACKPACK, p, papyrus);
    // Short of the no-packet logout, for a sketch that does nothing.
    converse(engine, client, &[], 90)
}

fn lines_of(t: &Conversation) -> String {
    format!("{} {}", t.texts.join(" "), t.messages.join(" "))
}

#[track_caller]
fn shows(t: &Conversation, line: &str) {
    assert!(
        lines_of(t).contains(line),
        "2011 shows {line:?}; {:?} (chat {:?})",
        t.texts,
        t.messages
    );
}

#[test]
fn sketches_and_vanstrom() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors);
        let mut client = login(engine, "myq3_sketch", 90);
        talk_near(engine, &mut client, "vertida_sefalatis", &["Okay, thanks."]);
        assert_eq!(stage(engine, &client), 100);

        // Safalaan sets the task.
        let t = talk_near(
            engine,
            &mut client,
            "myreque_pt3_multi_safalaan_castle",
            &[
                "I was attacked near Paterdomus on my travels.",
                "Can I help in some way?",
                "Okay, thanks.",
            ],
        );
        shows(&t, "Ah, Veliaf!");
        shows(&t, "This is dreadful!");
        shows(&t, "northern, western, and southern");
        assert_eq!(stage(engine, &client), 110);
        assert_eq!(held(engine, &client, "charcoal"), 1);
        assert_eq!(held(engine, &client, "papyrus"), 3);

        // Out of order: the south side before the north does nothing.
        sketch(engine, &mut client, LOGO_SOUTH);
        assert_eq!(held(engine, &client, "papyrus"), 3);

        let t = sketch(engine, &mut client, LOGO_NORTH);
        shows(&t, "You make the first sketch of the north facing side.");
        assert_eq!(held(engine, &client, "myq3_castle_sketch_1"), 1);
        assert_eq!(stage(engine, &client), 120);

        let t = sketch(engine, &mut client, LOGO_WEST);
        shows(&t, "You make the sketch of the western approach.");
        shows(&t, "Visciously efficient as ever");
        shows(&t, "Vanstrom flies away.");
        assert_eq!(held(engine, &client, "myq3_castle_sketch_2"), 1);
        assert_eq!(stage(engine, &client), 130);

        // The south side: Vanstrom attacks. He cannot be hurt, and he does not kill.
        let t = sketch(engine, &mut client, LOGO_SOUTH);
        shows(&t, "Prepare to die!");
        let want = id(engine, "npc", "myq3_vanstrom_klause_vampyre_attack");
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .expect("Vanstrom is there")
            .npc
            .uid
            .nid();
        client.op_npc(2, nid);
        let full = 990;
        let mut hurt = false;
        for _ in 0..60 {
            let player = engine.harness_player_mut(client.pid).unwrap();
            hurt |= life::of(player) < full;
            life::set(player, full);
            engine.tick();
        }
        let t = converse(engine, &mut client, &[], 300);
        shows(&t, "Sorry for the interruption");
        shows(&t, "why else would you be here?");
        assert!(hurt || life::get(engine, client.pid) > 0, "alive after the knockout");
        assert_eq!(stage(engine, &client), 135, "Sarius has spoken");
        assert_eq!(held(engine, &client, "myq3_castle_sketch_3"), 0);

        let t = sketch(engine, &mut client, LOGO_SOUTH);
        shows(&t, "You make a sketch of the south facing side.");
        assert_eq!(held(engine, &client, "myq3_castle_sketch_3"), 1);
        assert_eq!(stage(engine, &client), 140);

        // Look-at opens the sketch.
        let s = slot_of(engine, &client, "myq3_castle_sketch_1");
        let o = id(engine, "obj", "myq3_castle_sketch_1");
        client.if_button(2, BACKPACK, s, o);
        settle(engine, &mut client, 3);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(rs_test::names::iface("myq3_castle_sketch_north")),
            "the north sketch interface"
        );
        engine.harness_close_modal(client.pid);

        // Safalaan, back at the base camp, takes the sketches.
        let t = talk_near(
            engine,
            &mut client,
            "myreque_pt3_multi_safalaan_basecamp",
            &["I have all three sketches for you!", "Okay, thanks."],
        );
        shows(&t, "Sarius, you say.");
        shows(&t, "You have my gratitude, friend!");
        assert_eq!(stage(engine, &client), 150);
        // varbit myq3_sketches_given: bit 10.
        assert_eq!((quest_var(engine, &client) >> 10) & 1, 1, "sketches given");
        for n in 1..=3 {
            assert_eq!(held(engine, &client, &format!("myq3_castle_sketch_{n}")), 0);
        }
        let t = talk_near(
            engine,
            &mut client,
            "myreque_pt3_multi_safalaan_basecamp",
            &["How do you like those sketches I did for you?", "Okay, thanks."],
        );
        shows(&t, "really very good");
        assert_eq!(
            rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors),
            errors
        );
    });
}

// Part 5: the message, the laboratory, the book and the finish.

const THIEVING: usize = 17;
const CONSTRUCTION: usize = 22;
const MINING: usize = 14;

/// Stands around `at` and sends `act` for `loc` there until `done` is true.
#[track_caller]
fn lab_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    at: (u16, u16),
    loc: &str,
    act: impl Fn(&mut HarnessClient, TypeId),
    done: impl Fn(&Engine, &HarnessClient, (u16, u16)) -> bool,
) -> Conversation {
    let l = loc_id(engine, loc);
    let level = (0u8..4)
        .find(|&y| engine.zones.loc_at(at.0, y, at.1, l).is_some())
        .unwrap_or_else(|| panic!("no {loc} at {at:?}"));
    let mut stands = Vec::new();
    for dz in -2i16..=2 {
        for dx in -2i16..=2 {
            let (x, z) = (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz));
            if !rsmod::is_flagged(x, z, level, 0x100 | 0x200000) {
                stands.push((x, z));
            }
        }
    }
    stands.sort_by_key(|&(x, z)| x.abs_diff(at.0) + z.abs_diff(at.1));
    for stand in stands {
        engine.harness_telejump(client.pid, stand.0, level, stand.1);
        settle(engine, client, 3);
        act(client, l);
        let t = converse(engine, client, &[], 30);
        if done(engine, client, stand) {
            return t;
        }
    }
    panic!("{loc} at {at:?} level {level}: nothing happened from any tile beside it")
}

fn xz(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let (x, _, z) = at_now(engine, client);
    (x, z)
}

#[test]
fn lab_to_quest_complete() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        // The sketches are handed over: stage 150 and varbit myq3_sketches_given (bit 10).
        let mut client = login(engine, "myq3_lab", 150 | 1024);
        let errors = rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors);
        // Safalaan is at the base camp: varbit myq3_safalaan_visible (bits 12-14) = 2.
        set_flags(engine, &client, 2 << 12);
        give(engine, &client, 0, "knife");
        let knife = id(engine, "obj", "knife");

        let t = lab_loc(
            engine,
            &mut client,
            (3627, 3253),
            "myq3_fireplace_loose_tile",
            |c, l| c.op_loc_t(3627, 3253, l, BACKPACK, 0, knife),
            |e, c, _| held(e, c, "myq3_sarius_message") == 1,
        );
        shows(&t, "stuffed behind a loose tile");
        assert_eq!(stage(engine, &client), 155);
        let s = slot_of(engine, &client, "myq3_sarius_message");
        let message = id(engine, "obj", "myq3_sarius_message");
        client.if_button(1, BACKPACK, s, message);
        settle(engine, &mut client, 3);
        assert_eq!(stage(engine, &client), 160);

        let t = talk_near(
            engine,
            &mut client,
            "myreque_pt3_multi_safalaan_basecamp",
            &["I have a message for you Safalaan - it may be important!"],
        );
        shows(&t, "some sort of laboratory");
        assert_eq!(stage(engine, &client), 170);

        let t = lab_loc(
            engine,
            &mut client,
            (3627, 3248),
            "myq3_statue_painting_multi",
            |c, l| c.op_loc_t(3627, 3248, l, BACKPACK, 0, knife),
            |_, _, _| true,
        );
        shows(&t, "You slash the painting");
        lab_loc(
            engine,
            &mut client,
            (3627, 3248),
            "myq3_statue_painting_multi",
            |c, l| c.op_loc(1, 3627, 3248, l),
            |e, c, _| held(e, c, "myq3_lab_ornate_key") == 1,
        );

        lab_loc(
            engine,
            &mut client,
            (3638, 3304),
            "myq3_lab_tapestry_multi",
            |c, l| c.op_loc_t(3638, 3304, l, BACKPACK, 0, knife),
            |_, _, _| true,
        );
        lab_loc(
            engine,
            &mut client,
            (3638, 3304),
            "myq3_lab_tapestry_multi",
            |c, l| c.op_loc(5, 3638, 3304, l),
            |e, c, from| xz(e, c) != from,
        );

        let key = id(engine, "obj", "myq3_lab_ornate_key");
        let s = slot_of(engine, &client, "myq3_lab_ornate_key");
        lab_loc(
            engine,
            &mut client,
            (3641, 3304),
            "myq3_lab_vamp_statue_multi",
            |c, l| c.op_loc_t(3641, 3304, l, BACKPACK, s, key),
            |e, c, _| held(e, c, "myq3_lab_ornate_key") == 0,
        );
        lab_loc(
            engine,
            &mut client,
            (3641, 3307),
            "myq3_laboratory_door_closed",
            |c, l| c.op_loc(1, 3641, 3307, l),
            |e, c, from| xz(e, c) != from,
        );

        assert!(!rsmod::is_flagged(3637, 9695, 0, 0x100 | 0x200000), "landing below");
        assert!(!rsmod::is_flagged(3643, 3306, 0, 0x100 | 0x200000), "landing above");
        lab_loc(
            engine,
            &mut client,
            (3643, 3304),
            "myq3_lab_stairs_down",
            |c, l| c.op_loc(1, 3643, 3304, l),
            |e, c, _| xz(e, c) == (3637, 9695),
        );
        lab_loc(
            engine,
            &mut client,
            (3629, 9695),
            "myq3_broken_rune_case",
            |c, l| c.op_loc(2, 3629, 9695, l),
            |e, c, _| held(e, c, "lawrune") == 1 && held(e, c, "airrune") == 1,
        );

        let book = id(engine, "obj", "myq3_haemalchemy_vol_1");
        for (dx, dz) in [(0i16, -3i16), (-3, 0), (3, 0), (0, 3), (0, -2), (-2, 0), (2, 0), (0, 2)] {
            let (x, z) = (3627u16.wrapping_add_signed(dx), 9689u16.wrapping_add_signed(dz));
            if rsmod::is_flagged(x, z, 0, 0x100 | 0x200000) {
                continue;
            }
            engine.harness_telejump(client.pid, x, 0, z);
            settle(engine, &mut client, 3);
            client.op_obj_t(3627, 9689, book, rs_test::names::com("magic:sb16"), u16::MAX, TypeId::NULL);
            settle(engine, &mut client, 10);
            if held(engine, &client, "myq3_haemalchemy_vol_1") > 0 {
                break;
            }
        }
        assert_eq!(held(engine, &client, "myq3_haemalchemy_vol_1"), 1, "telegrabbed");

        lab_loc(
            engine,
            &mut client,
            (3637, 9696),
            "myq3_lab_stairs_up",
            |c, l| c.op_loc(1, 3637, 9696, l),
            |e, c, _| xz(e, c) == (3643, 3306),
        );
        let t = talk_near(engine, &mut client, "myreque_pt3_multi_safalaan_basecamp", &[]);
        shows(&t, "a sealed message");
        assert_eq!(stage(engine, &client), 200);
        assert_eq!(held(engine, &client, "myq3_safalaan_message"), 1);
        assert_eq!(held(engine, &client, "myq3_shortcut_rewardkey"), 1);
        assert_eq!(held(engine, &client, "myq3_haemalchemy_vol_1"), 0);

        let qp_varp = id(engine, "varp", "qp");
        let read = |engine: &Engine, client: &HarnessClient| {
            let player = engine.harness_player(client.pid).unwrap();
            (
                player.vars.get(qp_varp.g2()).as_int(),
                player.stats.xp[AGILITY],
                player.stats.xp[THIEVING],
                player.stats.xp[CONSTRUCTION],
            )
        };
        let before = read(engine, &client);
        let t = talk(engine, &mut client, "veliaf_hurtz_3539", &[]);
        shows(&t, "tome of experience");
        settle(engine, &mut client, 5);
        let after = read(engine, &client);
        assert_eq!(stage(engine, &client), 320, "quest complete");
        assert_eq!(after.0 - before.0, 2, "2 quest points");
        assert_eq!(
            (after.1 - before.1, after.2 - before.2, after.3 - before.3),
            (70000, 60000, 20000),
            "experience in tenths"
        );
        assert_eq!(held(engine, &client, "myq3_xp_tome_3"), 1);
        engine.harness_close_modal(client.pid);
        settle(engine, &mut client, 2);

        // One of the tome's three uses.
        let s = slot_of(engine, &client, "myq3_xp_tome_3");
        let tome = id(engine, "obj", "myq3_xp_tome_3");
        let xp = read(engine, &client).1;
        client.if_button(1, BACKPACK, s, tome);
        settle(engine, &mut client, 2);
        let none = TypeId::from_int(0xFFFF);
        client.if_button(1, rs_test::names::com("interface_134:agility"), 0xFFFF, none);
        engine.tick();
        client.if_button(1, rs_test::names::com("interface_134:confirm"), 0xFFFF, none);
        converse(engine, &mut client, &[], 20);
        assert_eq!(read(engine, &client).1 - xp, 20000, "2,000 experience");
        assert_eq!(held(engine, &client, "myq3_xp_tome_2"), 1);

        assert_eq!(
            rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors),
            errors
        );
    });
}

// The Daeyalt mine (map square 35_72, level 2) and the lines after the quest.

const MINE_CART: (u16, u16) = (2264, 4630);
const MINE_ROCK: (u16, u16) = (2253, 4627);

/// Stands on level 2 around `at` and sends `act` until `done` holds.
#[track_caller]
fn mine_act(
    engine: &mut Engine,
    client: &mut HarnessClient,
    at: (u16, u16),
    act: impl Fn(&mut HarnessClient),
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) {
    for (dx, dz) in [(0i16, 0i16), (-1, 0), (1, 0), (0, -1), (0, 1)] {
        let (x, z) = (at.0.wrapping_add_signed(dx), at.1.wrapping_add_signed(dz));
        if rsmod::is_flagged(x, z, 2, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, x, 2, z);
        settle(engine, client, 3);
        act(client);
        for _ in 0..30 {
            settle(engine, client, 1);
            if done(engine, client) {
                return;
            }
        }
    }
    panic!("nothing happened at {at:?}");
}

#[test]
fn the_mines_punishment() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_miner", 0);
        let errors = rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors);
        let _t = talk(
            engine,
            &mut client,
            "veliaf_hurtz_3539",
            &["Is there something I can do to help out?", "Accept Quest", "Okay, thanks."],
        );
        let v = id(engine, "varp", "myreque_3_main_var");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(v.g2(), VarValue::Int(30));
        let want = id(engine, "npc", "sang_myq3_male_flying_ns_vyrewatch_2");
        let (level, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.x() == 3595)
            .map(|n| (n.npc.pathing.coord.y(), n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
            .expect("the vyrewatch over the ghetto is spawned");
        let (sx, sz) = beside(x, level, z);
        engine.harness_telejump(client.pid, sx, level, sz);
        let t = converse(engine, &mut client, &["Send me to the mines!"], 400);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        settle(engine, &mut client, 3);
        let (x, level, z) = at_now(engine, &client);
        assert_eq!((x, level, z), (2252, 2, 4626), "in the mine");
        assert!(!rsmod::is_flagged(x, z, 2, 0x100 | 0x200000));

        let t = talk_near(engine, &mut client, "juvinate_guard_4773", &[]);
        says(
            &t,
            &[
                "Hey! How do I get out of here?",
                "When you've filled the mine cart, we'll think about it.",
            ],
        );
        let t = talk_near(
            engine,
            &mut client,
            "myreque_pt3_miner1",
            &["Where are we?", "What is it that you're mining?"],
        );
        shows(&t, "you must be new here");
        shows(&t, "hit hard on the head");
        shows(&t, "You two shut up and get back to work!");

        give(engine, &client, 0, "rune_pickaxe");
        let rock = loc_id(engine, "area_sanguine_mine_minerocks_01");
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[MINING];
        mine_act(
            engine,
            &mut client,
            MINE_ROCK,
            |c| c.op_loc(1, MINE_ROCK.0, MINE_ROCK.1, rock),
            |e, c| held(e, c, "sang_jas_ore") > 0,
        );
        assert_eq!(engine.harness_player(client.pid).unwrap().stats.xp[MINING] - xp, 176);

        // The mined ore is in slot 1; fourteen more make fifteen.
        for slot in 2..16 {
            give(engine, &client, slot, "sang_jas_ore");
        }
        let cart = loc_id(engine, "area_sanguine_minecart_multiloc");
        let ore = id(engine, "obj", "sang_jas_ore");
        mine_act(
            engine,
            &mut client,
            MINE_CART,
            |c| c.op_loc_t(MINE_CART.0, MINE_CART.1, cart, BACKPACK, 1, ore),
            |e, c| held(e, c, "sang_jas_ore") == 0,
        );
        assert_eq!((flags(engine, &client) >> 4) & 15, 15, "fifteen ores in the cart");

        let t = talk_near(engine, &mut client, "juvinate_guard_4773", &[]);
        says(
            &t,
            &[
                "But I've filled the mine cart.",
                "Okay, I guess you can go then, food sack!",
            ],
        );
        settle(engine, &mut client, 3);
        assert_eq!(at_now(engine, &client), (3622, 0, 3321), "beside the city ladder");
        assert_eq!(quest_var(engine, &client) & (1 << 9), 0, "punishment over");
        assert_eq!((flags(engine, &client) >> 4) & 15, 0, "cart emptied");
        assert_eq!(
            rs_engine::counters::get(&rs_engine::counters::COUNTERS.script_errors),
            errors
        );
    });
}

#[test]
fn polmafi_after_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "myq3_done", 320);
        let t = talk_near(engine, &mut client, "polmafi_ferdygris", &[]);
        shows(&t, "made up into a full member of the Myreque!");
        shows(&t, "Keep up the good work");
    });
}

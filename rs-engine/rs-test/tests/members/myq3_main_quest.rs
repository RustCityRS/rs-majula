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

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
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
        engine.cycle();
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

/// Sets every skill to `level` (base and current).
fn set_levels(engine: &mut Engine, client: &HarnessClient, level: u8) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = level;
        player.stats.base_levels[skill] = level;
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
    stands.sort_by_key(|&(x, z)| (x.abs_diff(at.0) + z.abs_diff(at.1)));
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
            engine.cycle();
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
    (stage(engine, client) >> 21) & 7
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

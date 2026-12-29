//! Monk's Friend at 647 (`quests/quest_drunkmonk`, `areas/area_ardougne_east`): 289's quest with
//! 2011's talk and party, checked against 2011 recordings:
//! - A, YouTube AAdiBcBmy8E (uploaded 2011-07-20): the whole quest, the party and the scroll;
//! - O, YouTube Oclqj8AAjKE (uploaded 2010-09-04): the same talk, and Omad's answer to "Why would
//!   they steal a kid's blanket?".
//!
//! 742 has only the quest's leftovers, so the suite is 647's.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const WOODCUTTING: usize = 8;
/// Cache 786's quest list row for Monk's Friend (questlist.constant ^questlist_drunkmonk).
const MONKS_FRIEND_ROW: u16 = 74;
/// The child's blanket's table in the thieves' den (o40_150.jm2).
const BLANKET: (u16, u16) = (2570, 9604);
/// The party's balloons fall in the monastery's hall (quest_drunkmonk.rs2's two areas).
const HALL: (u16, u16, u16, u16) = (2603, 3207, 2610, 3218);
const BALLOONS: [&str; 7] = [
    "balloon_yellow",
    "balloon_red",
    "balloon_blue",
    "balloon_green",
    "balloon_purple",
    "balloon_white",
    "balloon2",
];

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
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

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = ty(engine, "varp", "drunkmonkquest");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = ty(engine, "varp", "drunkmonkquest");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", "inv");
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// A walkable square beside (x, z) with no wall between it and (x, z): each
/// side with the wall flag it must not have on the side facing (x, z) (the
/// flags as in regions.rs: north 0x2, east 0x8, south 0x20, west 0x80).
/// Brother Omad wanders, and the square west of some of his tiles is behind
/// a wall ("I can't reach that!").
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [
        (x.wrapping_sub(1), z, 0x8),
        (x + 1, z, 0x80),
        (x, z.wrapping_sub(1), 0x2),
        (x, z + 1, 0x20),
    ]
    .into_iter()
    .find(|&(x, z, wall)| walkable(x, level, z) && !rsmod::is_flagged(x, z, level, wall))
    .map(|(x, z, _)| (x, z))
    .unwrap_or_else(|| panic!("a walkable square beside {x}, {z}"))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..n {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

fn find_npc(engine: &Engine, name: &str) -> (Nid, u16, u16) {
    let want = ty(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

/// Logs in beside the npc `name` with Monk's Friend at `value`, and returns its nid.
fn login_by(engine: &mut Engine, who: &str, value: i32, name: &str) -> (HarnessClient, Nid) {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(who).expect("login");
    ticks(engine, &mut client, 10);
    set_stage(engine, &client, value);
    let (_, x, z) = find_npc(engine, name);
    let (sx, sz) = beside(x, 0, z);
    engine.harness_telejump(client.pid, sx, 0, sz);
    ticks(engine, &mut client, 3);
    let (nid, _, _) = find_npc(engine, name);
    (client, nid)
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    choices: &[&str],
) -> Conversation {
    talk_to(client, nid);
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?} {:?}", t.unanswered, t.texts);
    t
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "2011 shows {line:?}; {:?}", t.texts);
    }
}

fn shows_exactly(t: &Conversation, text: &str) -> bool {
    t.texts.iter().any(|x| x.trim() == text)
}

/// The balloons standing in the monastery's hall now.
fn balloons(engine: &Engine) -> Vec<(u16, u16, TypeId)> {
    let ids: Vec<TypeId> = BALLOONS.iter().map(|b| ty(engine, "loc", b)).collect();
    let mut out = Vec::new();
    for x in HALL.0..=HALL.2 {
        for z in HALL.1..=HALL.3 {
            let Some(zone) = engine.zones.zone(x, 0, z) else {
                continue;
            };
            for &id in &ids {
                if zone.get_loc(x, z, id).is_some() {
                    out.push((x, z, id));
                }
            }
        }
    }
    out
}

#[test]
fn omad_starts_the_quest_in_2011s_words() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = login_by(engine, "monks_friend_a", 0, "brother_omad");
        let t = talk(
            engine,
            &mut client,
            nid,
            &[
                "Why can't you sleep?",
                "Why would they steal a kid's blanket?",
                "Can I help at all?",
            ],
        );
        says(
            &t,
            &[
                "Hello there. What's wrong?",
                "*yawn*...oh, hello...*yawn* I'm sorry! I'm just so tired! I haven't slept in a week!",
                "It's Brother Androe's son, with his constant 'Waaaaaah! Waaaaaaaaah!' Androe said it's natural, but it's so annoying!",
                "I suppose that's what kids do.",
                "He was fine, up until last week! Thieves broke in! They stole his favourite sleeping blanket!",
                "Now he won't rest until it's returned... ...and that means neither can I!",
                "Who knows? Young scallywags! You'll find hundreds of people in the city marketplace, pilfering from the stalls while the owners' backs are turned.",
                "Would you? We won't be able to help you as we are peaceful men but we would be grateful for your help!",
                "Do you know where the thieves went?",
                "They hide in a secret cave near the battlefield to the west. It's hidden under a ring of stones.",
                "Please, bring back the blanket!",
            ],
        );
        assert!(
            shows_exactly(&t, "Sorry, I'm too busy to hear your problems!"),
            "A 155s: {:?}",
            t.texts
        );
        assert!(
            shows_exactly(&t, "Good luck finding the blanket."),
            "A 170s: {:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 10, "Monk's Friend is started");
        no_script_errors(engine, "Omad");
    });
}

#[test]
fn the_blanket_lies_on_the_den_table() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("monks_friend_b")
            .expect("login");
        ticks(engine, &mut client, 10);
        set_stage(engine, &client, 10);
        let (sx, sz) = beside(BLANKET.0, 0, BLANKET.1);
        engine.harness_telejump(client.pid, sx, 0, sz);
        ticks(engine, &mut client, 3);
        let blanket = ty(engine, "obj", "childs_blanket");
        // Its op3 is Take (cache 786: cursor1=3,cursor_take).
        client.op_obj(3, BLANKET.0, BLANKET.1, blanket);
        ticks(engine, &mut client, 6);
        assert_eq!(
            total(engine, &client, "childs_blanket"),
            1,
            "the blanket is taken"
        );
        no_script_errors(engine, "the blanket");
    });
}

#[test]
fn omad_takes_the_blanket_and_sends_the_player_for_cedric() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = login_by(engine, "monks_friend_c", 10, "brother_omad");
        give(engine, &client, 0, "childs_blanket");
        let t = talk(
            engine,
            &mut client,
            nid,
            &[
                "Is there anything else I can help with?",
                "Who's Brother Cedric?",
                "Where should I look?",
            ],
        );
        says(
            &t,
            &[
                "Hello.",
                "*yawn*...oh, hello again...*yawn*",
                "Please tell me you have the blanket.",
                "Yes! I've recovered it from the clutches of the evil thieves!",
                "You hand the monk the child's blanket.",
                "Really, that's excellent, well done! Maybe now I'll be able to get some sleep.",
                "I'm glad you asked, you see there's this party...",
                "Ooh! What party?",
                "Brother Androe's son's birthday party. He's going to be one year old!",
                "That's sweet!",
                "It's also a great excuse for a drink!",
                "We just need Brother Cedric to return with the wine.",
                "Cedric is a member of the order too. We sent him out three days ago to collect wine. But he didn't return!",
                "He most probably got drunk and lost in the forest!",
                "I don't suppose you could look for him?",
                "Oh, he won't be far. He might've taken a wrong turn between here and Ardougne.",
                "Ok, I'll go and find him.",
            ],
        );
        assert!(shows_exactly(&t, "Farewell!"), "A 315s: {:?}", t.texts);
        assert!(
            shows_exactly(&t, "Enjoy it! I'll see you soon!"),
            "A 334s: {:?}",
            t.texts
        );
        assert!(
            shows_exactly(&t, "Can I come to the party?"),
            "A 347s: {:?}",
            t.texts
        );
        assert_eq!(total(engine, &client, "childs_blanket"), 0);
        assert_eq!(stage(engine, &client), 30, "Cedric is to be found");
        no_script_errors(engine, "the blanket's return");
    });
}

#[test]
fn cedric_sobers_up_and_mends_his_cart() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = login_by(engine, "monks_friend_d", 30, "brother_cedric");
        let t = talk(engine, &mut client, nid, &[]);
        says(
            &t,
            &[
                "Brother Cedric are you okay?",
                "Yeesshhh, I'm very, very drunk..hic..up..",
                "Pleashhh, find me a jug of water. Once I'm sober I'll 'elp you take the wine back.",
            ],
        );
        assert_eq!(stage(engine, &client), 40);

        give(engine, &client, 0, "jug_water");
        let t = talk(engine, &mut client, nid, &["Yes, I'd be happy to!"]);
        says(
            &t,
            &[
                "Hic up! Oh my head! I need a jug of water.",
                "Cedric! Here, drink! I have some water.",
                "You hand the monk a jug of water.",
                "Aah! That's better!",
                "Now I just need to fix this cart and we can go party.",
                "Excellent, I just need some wood.",
            ],
        );
        assert_eq!(stage(engine, &client), 60);

        give(engine, &client, 0, "logs");
        let t = talk(engine, &mut client, nid, &[]);
        says(
            &t,
            &[
                "You hand Cedric some logs.",
                "Well done! Now I'll fix this cart. You head back to Brother Omad and tell him I'll be there soon.",
            ],
        );
        assert_eq!(stage(engine, &client), 70);
        no_script_errors(engine, "Cedric");
    });
}

#[test]
fn the_party_completes_the_quest_and_a_balloon_bursts_for_the_task() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = login_by(engine, "monks_friend_e", 70, "brother_omad");
        // Woodcutting 99 already, so the reward's xp opens no level-up box over the Burst below.
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[WOODCUTTING] = 99;
            player.stats.base_levels[WOODCUTTING] = 99;
            player.stats.xp[WOODCUTTING] = 130_344_310;
        }
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING];
        let t = talk(engine, &mut client, nid, &[]);
        says(
            &t,
            &[
                "Hi Omad, Brother Cedric is on his way!",
                "Good! Good! Now we can party!",
                "I have little to repay you with, but I'd like to offer you some rune stones. But first, let's party!",
            ],
        );
        assert!(
            !t.said("Brother Omad gives you 8 Law Runes."),
            "289's box is gone (A 484-487s)"
        );
        assert_eq!(stage(engine, &client), 70, "the party comes first");
        let mut texts = Vec::new();
        for _ in 0..30 {
            engine.tick();
            texts.extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert_eq!(stage(engine, &client), 80, "Monk's Friend is complete");
        assert_eq!(total(engine, &client, "lawrune"), 8);
        let gained = engine.harness_player(client.pid).unwrap().stats.xp[WOODCUTTING] - xp;
        assert_eq!(gained, 20_000, "2,000 Woodcutting xp, in tenths");
        for line in [
            "You have completed the Monk's Friend Quest!",
            "8 Law Runes",
            "2000 Woodcutting XP",
        ] {
            assert!(
                texts.iter().any(|t| t == line),
                "A 498s, the scroll: {line:?} in {texts:?}"
            );
        }
        let found = balloons(engine);
        assert!(!found.is_empty(), "balloons fall in the hall");
        no_script_errors(engine, "the party");

        // Bursting one is the Task "Party Pooper". The scroll is closed first, as a player does.
        engine.harness_close_modal(client.pid);
        ticks(engine, &mut client, 2);
        let (x, z, id) = found[0];
        client.op_loc(1, x, z, id);
        let said = ticks(engine, &mut client, 15);
        assert!(
            said.iter().any(
                |m| m == "You have completed the Task 'Party Pooper' in the Easy Ardougne set!"
            ),
            "{said:?}"
        );
        let popped = engine
            .zones
            .zone(x, 0, z)
            .is_some_and(|zone| zone.get_loc(x, z, id).is_none());
        assert!(popped, "the balloon at {x},{z} has burst");
        no_script_errors(engine, "the burst");
    });
}

#[test]
fn after_the_quest_omad_parties_again_without_a_word() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = login_by(engine, "monks_friend_f", 80, "brother_omad");
        let before = balloons(engine).len();
        talk_to(&mut client, nid);
        let t = converse(engine, &mut client, &[], 30);
        assert!(t.texts.is_empty(), "no dialogue box: {:?}", t.texts);
        assert!(balloons(engine).len() > before, "another party's balloons");
        assert_eq!(stage(engine, &client), 80);
        assert_eq!(total(engine, &client, "lawrune"), 0, "no second reward");
        no_script_errors(engine, "the party after the quest");
    });
}

#[test]
fn the_journal_s_first_page_is_2011s() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("monks_friend_g")
            .expect("login");
        ticks(engine, &mut client, 10);
        set_stage(engine, &client, 0);
        client.if_button(
            1,
            com("questlist_v4:quests"),
            MONKS_FRIEND_ROW,
            TypeId::NULL,
        );
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.tick();
            texts.extend(settexts(&client.packets()));
        }
        let line = |n: u32| -> String {
            let c = com("questjournal_scroll:qj1") as u32 + n;
            let raw = texts
                .iter()
                .find(|(x, _)| *x == c)
                .map_or(String::new(), |(_, t)| t.clone());
            let mut plain = String::new();
            let mut tag = false;
            for ch in raw.chars() {
                match ch {
                    '<' => tag = true,
                    '>' => tag = false,
                    _ if !tag => plain.push(ch),
                    _ => {}
                }
            }
            plain
        };
        // A 26-33s.
        assert_eq!(
            line(0),
            "I can start this quest by speaking to Brother Omad in the"
        );
        assert_eq!(line(1), "Monastery south of Ardougne");
        no_script_errors(engine, "the journal");
    });
}

//! The Hand in the Sand at 2011 (cache quest 150, done at `handsand_quest` = 160): Bert's start
//! and the Guard Captain's beer, from the 2011 wiki's transcript (revid 557315, 2011-05-22).
//! The stage values between 10 and 160 are content's own (`quests/quest_handsand`).

// 647 only: the quest's scripts live in content/647 alone.
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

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

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// `handsand_quest`: bits 0-8 of varp 635, `handsand`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "handsand") & 0x1FF
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "handsand");
    let old = varp(engine, client, "handsand");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !0x1FF) | stage));
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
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

/// Fills every backpack slot with bread, the way a full bag is.
fn fill(engine: &mut Engine, client: &HarnessClient) {
    for slot in 0..28 {
        give(engine, client, slot, "bread", 1);
    }
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// The one spawn of the npc: (nid, x, level, z).
fn spawn(engine: &Engine, name: &str) -> (u16, u16, u8, u16) {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .next()
        .unwrap_or_else(|| panic!("{name} is spawned"))
}

/// Logs in with the quest at `stage`, standing beside `npc`.
fn login(engine: &mut Engine, name: &str, stage: i32, npc: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_stage(engine, &client, stage);
    let (_, x, level, z) = spawn(engine, npc);
    let (bx, bz) = beside(x, level, z);
    engine.harness_telejump(client.pid, bx, level, bz);
    settle(engine, &mut client, 3);
    client
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, ..) = spawn(engine, npc);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{errors:?}");
    talk
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "2011 shows {line:?}; {:?}", t.texts);
    }
}

const BERT: &str = "bert";
const CAPTAIN: &str = "handsand_guard_captain";

#[test]
fn the_quests_varp_is_saved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_debugname("handsand")
            .expect("handsand is registered");
        assert_eq!(varp.scope, VarPlayerScope::Perm);
    });
}

#[test]
fn bert_starts_the_quest_and_gives_the_sandy_hand() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_starter", 0, BERT);
        let t = talk(
            engine,
            &mut client,
            BERT,
            &[
                "Eww a hand, in the sand! Why haven't you told the authorities?",
                "Accept Quest",
            ],
        );
        says(
            &t,
            &[
                "Eeee, wha' shall I do! I'll mos' certainly lose tha job...",
                "Lose your job? What's wrong, why?",
                "I w-w-work... over yon sand pit... and weeell... I found... this... hand! T'were buried in't Sand!",
                "They's no' wha' they once was. Tha cap'ain o'the Guard spends near all o'the time drunk in yon pub.",
                "Weeellll... do yer think yer could 'elp me?",
                "Sure, I'll give you a hand.",
                "..... Nae, ye can 'have the 'and as h'evidence.",
                "Bert gives you a rather smelly, sand covered hand.",
                "P'raps tha smell will get t'Guard Cap'ain's nose out o'his beer fer 2 seconds!",
            ],
        );
        assert_eq!(stage(engine, &client), 10);
        assert_eq!(held(engine, &client, "handsand_sandyhand"), 1);
    });
}

#[test]
fn not_right_now_leaves_the_quest_unstarted() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_declines", 0, BERT);
        let t = talk(
            engine,
            &mut client,
            BERT,
            &[
                "Eww a hand, in the sand! Why haven't you told the authorities?",
                "Not Right Now",
            ],
        );
        says(&t, &["I want no part in this!"]);
        assert_eq!(stage(engine, &client), 0);
        assert_eq!(held(engine, &client, "handsand_sandyhand"), 0);
    });
}

#[test]
fn bert_will_not_hand_it_over_to_a_full_backpack() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_full", 0, BERT);
        fill(engine, &client);
        let t = talk(
            engine,
            &mut client,
            BERT,
            &[
                "Eww a hand, in the sand! Why haven't you told the authorities?",
                "Accept Quest",
            ],
        );
        says(
            &t,
            &["I's would be givin' yer tha 'and, but yer can no' be carryin' it. Come back when ye can."],
        );
        assert_eq!(stage(engine, &client), 0);
        assert_eq!(held(engine, &client, "handsand_sandyhand"), 0);
    });
}

#[test]
fn bert_reissues_a_lost_sandy_hand() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_lost", 10, BERT);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &[
                "Did ye see yon Guard Capt'n 'bout hand?",
                "Err, I kind of... lost my grip on it...",
                "Thank t'gods! I tho' I searched up another when I been pickin' this'un up outside... Take tha' blasted thing to yon Guard Captain quick sharp.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_sandyhand"), 1);
        let t = talk(engine, &mut client, BERT, &[]);
        says(&t, &["Not at the moment, but I will be seeing him soon."]);
        assert_eq!(held(engine, &client, "handsand_sandyhand"), 1);
    });
}

#[test]
fn the_guard_captain_wants_the_hand_and_beer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_captain_a", 10, CAPTAIN);
        let t = talk(engine, &mut client, CAPTAIN, &[]);
        says(
            &t,
            &["Perhaps you should be carrying the hand that Bert gave you as evidence of the crime."],
        );
        give(engine, &client, 0, "handsand_sandyhand", 1);
        let t = talk(engine, &mut client, CAPTAIN, &[]);
        says(&t, &["Need more beer..."]);
        assert_eq!(stage(engine, &client), 10);
    });
}

#[test]
fn the_guard_captain_soaks_the_hand_in_beer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_captain_b", 10, CAPTAIN);
        give(engine, &client, 0, "handsand_sandyhand", 1);
        give(engine, &client, 1, "beer", 1);
        let t = talk(engine, &mut client, CAPTAIN, &[]);
        says(
            &t,
            &[
                "Sir? I have some more beer for you...",
                "You give the beer to the Guard Captain who takes a large gulp.",
                "Ahh... jus' wha' I need, now, wha' did you wanna know?",
                "I've come to report that Bert, the sandman, found a hand in the sand pit.",
                "Lucky for him, means he can get even more work done.",
                "But aren't you going to find out who it ... belonged to?",
                "You hand the... hand... to the Guard Captain, he fumbles with it, drops it in his beer, fishes it out and hands it back.",
                "Oops, No 'arm done. S'prob'ly a wizard, i's always the wizards fault, go ask them, jus' ring the bell outshide the guild and talk to the first pointy hatted ninny you shee!",
                "Err... ok, I'll go ring the bell and talk to a wizard then.",
            ],
        );
        assert_eq!(held(engine, &client, "beer"), 0);
        assert_eq!(held(engine, &client, "handsand_sandyhand"), 0);
        assert_eq!(held(engine, &client, "handsand_beerhand"), 1);
        assert_eq!(stage(engine, &client), 20);
    });
}

#[test]
fn the_guard_captain_reissues_a_lost_beer_soaked_hand() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_captain_c", 20, CAPTAIN);
        let t = talk(engine, &mut client, CAPTAIN, &[]);
        says(
            &t,
            &[
                "Hello Sir!",
                "Go 'way! This pint'sh nearly finished! Unnlessh you got more that ish....? Wizards, s'all the wizard's fault...prob'ly that Zavistic one, he'sh the worsht!",
                "E're, you left this 'and in me beer!",
                "The Guard Captain fishes the hand out of his beer and hands it to you.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_beerhand"), 1);
        let t = talk(engine, &mut client, CAPTAIN, &[]);
        says(
            &t,
            &["I think I should go talk to the wizards in the guild before he makes me buy him more beer!"],
        );
        assert_eq!(held(engine, &client, "handsand_beerhand"), 1);
    });
}

#[test]
fn bert_will_not_reissue_the_beer_soaked_hand_to_a_full_backpack() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_bert_c", 20, BERT);
        fill(engine, &client);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &[
                "Yes, the Guard Captain said to see the wizards in the guild.",
                "So why you hangin' abou' 'ere then? Go ring t'bell at t'mage guild just over yonder!",
                "It seems to have slipped through my fingers!",
                "Tha's no' surprisin' with yer bag so full, come back when s'not.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_beerhand"), 0);
    });
}

#[test]
fn bert_reissues_a_lost_beer_soaked_hand() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_bert_d", 20, BERT);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &[
                "Thank t'gods! I tho' I was bein invaded by undead 'ands from t'sand when I found this'un! Take i' to tha mage guild and ring tha' bell to talk ta someone.",
                "Thanks Bert, I'm off to see the wizards, the wonderful wizards of Yanille!",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_beerhand"), 1);
    });
}

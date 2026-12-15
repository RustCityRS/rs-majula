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

const ZAVISTIC: &str = "zogre_human_zavistic_rarve";
const SANDY: &str = "handsand_sandy";
/// `zogre_outdoor_bell` (6847) at (2598, 3085, 0); `handsand_desk` (10805) at (2788, 3174, 0).
const BELL: (i32, u16, u16) = (6847, 2598, 3085);
const DESK: (i32, u16, u16) = (10805, 2788, 3174);

/// Stands the player beside the loc and uses its first option, then runs the dialogue out.
fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (loc, x, z): (i32, u16, u16),
) -> Conversation {
    let (bx, bz) = beside(x, 0, z);
    engine.harness_telejump(client.pid, bx, 0, bz);
    settle(engine, client, 3);
    client.op_loc(1, x, z, TypeId::from_int(loc));
    let t = converse(engine, client, &[], 400);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{errors:?}");
    t
}

#[test]
fn the_bell_calls_zavistic_before_the_hand() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_bell_a", 0, BERT);
        let t = use_loc(engine, &mut client, BELL);
        says(
            &t,
            &[
                "What are you doing ringing that bell?! Don't you think some of us have work to do?",
                "But I was told to ring the bell if I wanted some attention.",
                "Well...anyway...we're very busy here, hurry up what do you want?",
            ],
        );
    });
}

#[test]
fn zavistic_takes_the_beer_soaked_hand() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_zav_a", 20, BERT);
        give(engine, &client, 0, "handsand_beerhand", 1);
        let t = use_loc(engine, &mut client, BELL);
        says(
            &t,
            &[
                "You wave the hand at the wizard.",
                "Ummm... Do you have all your wizards?",
                "That's silly! No one would kill a wizard... would they?",
                "You hand it over.",
                "Oh my! This is most definitely Clarence, my most able student! You must find out who did this!",
                "Well.... Ask Bert about the long hours he's been working, that sounds suspicious to me. Digging things up at all hours of the day isn't natural.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_beerhand"), 0);
        assert_eq!(stage(engine, &client), 30);
        let (_, zx, zl, zz) = spawn(engine, ZAVISTIC);
        let (bx, bz) = beside(zx, zl, zz);
        engine.harness_telejump(client.pid, bx, zl, bz);
        settle(engine, &mut client, 3);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(
            &t,
            &[
                "Did you find out who killed Clarence yet?",
                "Not yet, but don't lose your head over it.",
            ],
        );
    });
}

#[test]
fn zavistic_wants_the_hand_with_you() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_zav_b", 20, BERT);
        let t = use_loc(engine, &mut client, BELL);
        says(
            &t,
            &["Maybe you should have the hand with you before speaking to Zavistic."],
        );
        assert_eq!(stage(engine, &client), 20);
    });
}

#[test]
fn bert_gives_his_rota() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_rota_a", 30, BERT);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &[
                "I dug up quite a lot about the hand. Can you tell me about your job?",
                "Nae! See fer yersel', here's a copy o' me rota tha' be held a' head office - yer can looksee iffin ye talk t' Sandy, me boss.",
                "Thanks for the Rota Bert. I'll go check for the original with Sandy in Brimhaven.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_rota_bert"), 1);
        assert_eq!(stage(engine, &client), 40);
    });
}

#[test]
fn bert_will_not_give_his_rota_to_a_full_backpack() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_rota_b", 30, BERT);
        fill(engine, &client);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &["Yer coul' see fer yerself iffen yer had space in yorn invent'ry, come back when yer do."],
        );
        assert_eq!(held(engine, &client, "handsand_rota_bert"), 0);
        assert_eq!(stage(engine, &client), 30);
    });
}

#[test]
fn bert_reissues_a_lost_rota() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_rota_c", 40, BERT);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &[
                "Err, no, I kind of... lost it...",
                "Lucky fer yorn tha' I's made a copy then ain't it, 'ere 'ave another.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_rota_bert"), 1);
    });
}

#[test]
fn sandy_gets_you_out_of_his_office() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_sandy_a", 40, SANDY);
        let t = talk(engine, &mut client, SANDY, &[]);
        says(
            &t,
            &[
                "Hello Sir, do you run the Sand Corp?",
                "Who wants to know?",
                "Sandy seems very keen to get you out of the office, perhaps you should take a look around.",
            ],
        );
        set_stage(engine, &client, 45);
        let t = talk(engine, &mut client, SANDY, &[]);
        says(&t, &["Perhaps you should look around Sandy's office a bit."]);
        give(engine, &client, 0, "handsand_rota_sandy", 1);
        let t = talk(engine, &mut client, SANDY, &[]);
        says(
            &t,
            &["You already have the rota, perhaps you should take both rotas back to Bert in Yanille."],
        );
    });
}

#[test]
fn the_desk_gives_sandys_rota_after_berts() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_desk_a", 30, SANDY);
        let t = use_loc(engine, &mut client, DESK);
        says(&t, &["You find nothing of interest."]);
        assert_eq!(held(engine, &client, "handsand_rota_sandy"), 0);
        set_stage(engine, &client, 40);
        give(engine, &client, 0, "handsand_rota_bert", 1);
        let t = use_loc(engine, &mut client, DESK);
        says(
            &t,
            &["You quickly sift through some of the papers on Sandy's desk and find a work rota for Bert."],
        );
        assert_eq!(held(engine, &client, "handsand_rota_sandy"), 1);
        assert_eq!(stage(engine, &client), 45);
        let t = use_loc(engine, &mut client, DESK);
        says(&t, &["You already have Sandy's original work rota."]);
    });
}

#[test]
fn bert_swaps_both_rotas_for_the_scroll() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_scroll_a", 45, BERT);
        give(engine, &client, 0, "handsand_rota_bert", 1);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &["Maybe you should have the rota from Sandy's desk with you before confronting Bert."],
        );
        give(engine, &client, 1, "handsand_rota_sandy", 1);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &[
                "I managed to get a copy of the original rota. Your hours changed a week ago!",
                "A scroll appeared? Can I take a look at it while you look at the rotas?",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_rota_bert"), 0);
        assert_eq!(held(engine, &client, "handsand_rota_sandy"), 0);
        assert_eq!(held(engine, &client, "handsand_scroll_magic"), 1);
        assert_eq!(stage(engine, &client), 50);
    });
}

#[test]
fn bert_reissues_a_lost_scroll() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_scroll_b", 50, BERT);
        let t = talk(engine, &mut client, BERT, &[]);
        says(&t, &["Err, no, I kind of... lost the scroll...", "I's be seein' ya drop it on tha' way out, 'ere 'tis."]);
        assert_eq!(held(engine, &client, "handsand_scroll_magic"), 1);
    });
}

#[test]
fn sandys_pocket_gives_sand_to_a_gloved_thief() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_pick_a", 40, SANDY);
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let gloves = id(engine, "obj", "leather_gloves");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&worn)
            .unwrap()
            .set(9, gloves, 1);
        let (nid, ..) = spawn(engine, SANDY);
        let mut got = false;
        for _ in 0..40 {
            client.op_npc(3, nid);
            let t = converse(engine, &mut client, &[], 400);
            assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
            if held(engine, &client, "handsand_sand") > 0 {
                says(
                    &t,
                    &[
                        "You rummage around in Sandy's pockets.....",
                        "You find a small amount of sand.",
                    ],
                );
                got = true;
                break;
            }
            says(&t, &["You felt something but it slipped through your fingers..."]);
        }
        assert!(got, "forty tries and no sand");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn the_desk_will_not_give_sandys_rota_to_a_full_backpack() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_desk_b", 40, SANDY);
        fill(engine, &client);
        let t = use_loc(engine, &mut client, DESK);
        says(&t, &["I'd better make room in my inventory first!"]);
        assert_eq!(held(engine, &client, "handsand_rota_sandy"), 0);
        assert_eq!(stage(engine, &client), 40);
    });
}

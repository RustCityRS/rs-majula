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
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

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
        engine.tick();
    }
    client.packets();
}

/// A walkable tile beside (x, z) on `level`, one with no wall between if there is any: the npcs wander.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    let sides = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)];
    let tile = |(dx, dz): (i8, i8)| (x.wrapping_add_signed(dx as i16), z.wrapping_add_signed(dz as i16));
    let free = |&(x, z): &(u16, u16)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000);
    sides
        .into_iter()
        .filter(|&(dx, dz)| rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal))
        .map(tile)
        .find(free)
        .or_else(|| sides.into_iter().map(tile).find(free))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// The one spawn of the npc: (nid, x, level, z).
fn spawn(engine: &Engine, name: &str) -> (Nid, u16, u8, u16) {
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
                "Sure, I'll give you a hand.",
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
                "I want no part in this!",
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
                "Sure, I'll give you a hand.",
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

// Part 3: the orb, the teleport, Betty's serum and the lens.

const BETTY: &str = "betty";
const BETTY_OPTION: &str = "Talk to Betty about Hand in the Sand.";
/// The shop's door loc, closed.
const DOOR: (u16, u16) = (3017, 3259);
/// The tile the lens is focused from: just inside the door.
const DOORWAY: (u16, u16) = (3016, 3259);
const COUNTER: (u16, u16) = (3013, 3258);

/// A field of the `handsand` varp: `(varp >> shift) & mask`.
fn bits(engine: &Engine, client: &HarnessClient, shift: u32, mask: i32) -> i32 {
    (varp(engine, client, "handsand") >> shift) & mask
}

fn set_bits(engine: &mut Engine, client: &HarnessClient, shift: u32, mask: i32, value: i32) {
    let v = id(engine, "varp", "handsand");
    let old = varp(engine, client, "handsand");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !(mask << shift)) | (value << shift)));
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Uses the backpack item in slot `from` on the one in slot `to`, then lets it play out.
fn use_on(engine: &mut Engine, client: &mut HarnessClient, from: (u16, &str), to: (u16, &str)) -> Vec<String> {
    let (a, b) = (id(engine, "obj", from.1), id(engine, "obj", to.1));
    client.if_button_t(BACKPACK, from.0, a, BACKPACK, to.0, b);
    let mut out = Vec::new();
    for _ in 0..4 {
        engine.tick();
        out.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
    }
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{errors:?}");
    out
}

const SANDY_PROBLEM: &str = "I have a rather sandy problem that I'd like to palm off on you.";

#[test]
fn zavistic_swaps_the_scroll_for_the_orb() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_orb_a", 50, ZAVISTIC);
        let t = talk(engine, &mut client, ZAVISTIC, &[SANDY_PROBLEM]);
        says(&t, &["Perhaps you should have the scroll from Bert with you before you speak to Zavistic."]);
        assert_eq!(stage(engine, &client), 50);
        give(engine, &client, 0, "handsand_scroll_magic", 1);
        let t = talk(engine, &mut client, ZAVISTIC, &["I'm here about the sicks...err Zogres"]);
        says(&t, &["What are you doing...Oh, it's you...sorry...didn't realise...what can I do for you?"]);
        assert_eq!(held(engine, &client, "handsand_scroll_magic"), 1);
        assert_eq!(stage(engine, &client), 50);
        let t = talk(engine, &mut client, ZAVISTIC, &[SANDY_PROBLEM]);
        says(
            &t,
            &[
                "What are you doing...Oh, it's you...sorry...didn't realise...what can I do for you?",
                "I talked to Bert and found something very strange about his hours.",
                "Oh? Did he kill Clarence?",
                "Then you will be equipped to ask Sandy a few questions. Oh Clarence, I will find your murderer!",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_scroll_magic"), 0);
        assert_eq!(held(engine, &client, "handsand_orb_storage"), 1);
        assert_eq!(stage(engine, &client), 60);
    });
}

#[test]
fn zavistic_reissues_a_lost_orb() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_orb_b", 60, ZAVISTIC);
        fill(engine, &client);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(&t, &["I'd give you another magical scrying orb if you had some space in your inventory."]);
        assert_eq!(held(engine, &client, "handsand_orb_storage"), 0);
        // Make room: a player with one slot free.
        let mut client = login(engine, "hs_orb_c", 60, ZAVISTIC);
        for slot in 1..28 {
            give(engine, &client, slot, "bread", 1);
        }
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(&t, &["No matter, here, have another and please hurry, whoever killed Clarence must pay!"]);
        assert_eq!(held(engine, &client, "handsand_orb_storage"), 1);
    });
}

#[test]
fn zavistic_teleports_to_port_sarim_once() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_tele", 60, ZAVISTIC);
        give(engine, &client, 0, "handsand_orb_storage", 1);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(&t, &["Bring me a vial and I'll help you a little more."]);
        assert_eq!(bits(engine, &client, 12, 1), 0);
        give(engine, &client, 1, "vial_empty", 1);
        let t = talk(engine, &mut client, ZAVISTIC, &["No, I prefer using my legs, thanks all the same."]);
        says(&t, &["Ok, suit yourself!"]);
        assert_eq!(held(engine, &client, "vial_empty"), 1);
        assert_eq!(bits(engine, &client, 12, 1), 0);
        let t = talk(engine, &mut client, ZAVISTIC, &["Yes, that would be great!"]);
        says(&t, &["Off you go then, break a leg!"]);
        settle(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "vial_empty"), 0);
        assert_eq!(bits(engine, &client, 12, 1), 1);
        let (x, z) = at(engine, &client);
        assert_eq!((x, z), (3014, 3259));
        // The second ask: the teleport is used up.
        let mut client = login(engine, "hs_tele2", 60, ZAVISTIC);
        set_bits(engine, &client, 12, 1, 1);
        give(engine, &client, 0, "handsand_orb_storage", 1);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(&t, &["Unfortunately I've already helped you with one teleport, get some exercise - your legs won't fall off!"]);
    });
}

#[test]
fn betty_swaps_a_vial_for_bottled_water() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_betty_a", 60, BETTY);
        let t = talk(engine, &mut client, BETTY, &[BETTY_OPTION]);
        says(
            &t,
            &[
                "I've come from Yanille, the wizard says you can make Truth Serum?",
                "This is true deary, I'll need an empty vial.",
                "I'll have to go find one then, I'll be back!",
            ],
        );
        give(engine, &client, 0, "vial_empty", 1);
        let t = talk(engine, &mut client, BETTY, &[BETTY_OPTION]);
        says(&t, &["I have one here!"]);
        assert_eq!(held(engine, &client, "vial_empty"), 0);
        assert_eq!(held(engine, &client, "handsand_bottle_water"), 1);
        assert_eq!(bits(engine, &client, 13, 7), 1);
        // Lost the bottle: Betty gives another.
        give(engine, &client, 0, "bread", 1);
        let t = talk(engine, &mut client, BETTY, &[BETTY_OPTION, "I've lost my bottle!"]);
        says(&t, &["Here, have another."]);
        assert_eq!(held(engine, &client, "handsand_bottle_water"), 1);
    });
}

#[test]
fn berries_dye_and_a_bullseye_lens_make_the_rose_lens() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_craft", 60, BETTY);
        give(engine, &client, 0, "handsand_bottle_water", 1);
        give(engine, &client, 1, "white_berries", 1);
        give(engine, &client, 2, "redberries", 1);
        give(engine, &client, 3, "bullseye_lantern_lens", 1);
        let m = use_on(engine, &mut client, (1, "white_berries"), (0, "handsand_bottle_water"));
        assert!(m.iter().any(|l| l == "You'll need to use red berries first."), "{m:?}");
        let m = use_on(engine, &mut client, (2, "redberries"), (0, "handsand_bottle_water"));
        assert!(m.iter().any(|l| l == "Now you just need to add white berries to make the pink dye."), "{m:?}");
        assert_eq!(held(engine, &client, "handsand_redberry_juice"), 1);
        assert_eq!(held(engine, &client, "handsand_bottle_water"), 0);
        use_on(engine, &mut client, (1, "white_berries"), (0, "handsand_redberry_juice"));
        assert_eq!(held(engine, &client, "handsand_pink_dye"), 1);
        assert_eq!(held(engine, &client, "white_berries"), 0);
        // Dye on the lens, in the other order from the berries.
        let (dye, lens) = (id(engine, "obj", "handsand_pink_dye"), id(engine, "obj", "bullseye_lantern_lens"));
        client.if_button_t(BACKPACK, 0, dye, BACKPACK, 3, lens);
        converse(engine, &mut client, &[], 400);
        assert_eq!(held(engine, &client, "handsand_rose_lens"), 1);
        assert_eq!(held(engine, &client, "bullseye_lantern_lens"), 0);
        assert_eq!(held(engine, &client, "handsand_pink_dye"), 0);

        // Each berry as the obj used on, and redberry pie making still works.
        for (slot, name) in [(10, "handsand_bottle_water"), (11, "redberries"), (12, "white_berries"), (13, "pie_shell"), (14, "redberries")] {
            give(engine, &client, slot, name, 1);
        }
        let m = use_on(engine, &mut client, (10, "handsand_bottle_water"), (12, "white_berries"));
        assert!(m.iter().any(|l| l == "You'll need to use red berries first."), "{m:?}");
        let m = use_on(engine, &mut client, (10, "handsand_bottle_water"), (11, "redberries"));
        assert!(m.iter().any(|l| l == "Now you just need to add white berries to make the pink dye."), "{m:?}");
        assert_eq!(held(engine, &client, "handsand_redberry_juice"), 1);
        give(engine, &client, 15, "handsand_redberry_juice", 1);
        use_on(engine, &mut client, (15, "handsand_redberry_juice"), (12, "white_berries"));
        assert_eq!(held(engine, &client, "handsand_pink_dye"), 1);
        let (shell, berries) = (id(engine, "obj", "pie_shell"), id(engine, "obj", "redberries"));
        client.if_button_t(BACKPACK, 13, shell, BACKPACK, 14, berries);
        let t = converse(engine, &mut client, &[], 400);
        says(&t, &["Cooking level of 10"]);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn the_rose_lens_on_the_counter_from_the_doorway_gives_the_serum() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_serum", 60, BETTY);
        set_bits(engine, &client, 13, 7, 1);
        give(engine, &client, 0, "handsand_rose_lens", 1);
        let t = talk(engine, &mut client, BETTY, &[BETTY_OPTION]);
        says(&t, &["Wonderful deary. When you're ready, just stand in the open doorway and focus the light on the empty vial on my desk and I'll pour the serum into it."]);
        let lens = id(engine, "obj", "handsand_rose_lens");
        let counter = engine.cache.locs.get_by_debugname("handsand_counter_multiloc").unwrap().id;
        // Not in the doorway: refused.
        client.op_loc_t(COUNTER.0, COUNTER.1, counter, BACKPACK, 0, lens);
        let mut refused = Vec::new();
        for _ in 0..10 {
            engine.tick();
            refused.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(refused.iter().any(|l| l == "You need to be standing in the doorway."), "{refused:?}");
        assert!(engine.harness_player(client.pid).is_some(), "gone after the first use");
        assert_eq!(held(engine, &client, "handsand_truthserum"), 0);
        assert_eq!(held(engine, &client, "handsand_rose_lens"), 1);
        // Open the shop door from outside: its own tile is refused.
        engine.harness_telejump(client.pid, DOOR.0 + 1, 0, DOOR.1);
        settle(engine, &mut client, 3);
        let door = engine.cache.locs.get_by_debugname("fai_portsarim_door_closed").unwrap().id;
        client.op_loc(1, DOOR.0, DOOR.1, door);
        settle(engine, &mut client, 6);
        engine.harness_telejump(client.pid, DOOR.0, 0, DOOR.1);
        settle(engine, &mut client, 3);
        client.op_loc_t(COUNTER.0, COUNTER.1, counter, BACKPACK, 0, lens);
        settle(engine, &mut client, 10);
        assert_eq!(held(engine, &client, "handsand_truthserum"), 0);
        assert_eq!(held(engine, &client, "handsand_rose_lens"), 1);
        engine.harness_telejump(client.pid, DOORWAY.0, 0, DOORWAY.1);
        settle(engine, &mut client, 3);
        assert!(engine.harness_player(client.pid).is_some(), "gone after the telejump");
        assert_eq!(at(engine, &client), DOORWAY);
        client.op_loc_t(COUNTER.0, COUNTER.1, counter, BACKPACK, 0, lens);
        let mut said = Vec::new();
        for _ in 0..20 {
            engine.tick();
            said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(engine.harness_player(client.pid).is_some(), "gone after the doorway use");
        let now = at(engine, &client);
        assert_eq!(held(engine, &client, "handsand_truthserum"), 1, "at {now:?}, said {said:?}");
        assert_eq!(held(engine, &client, "handsand_rose_lens"), 0);
        assert_eq!(bits(engine, &client, 13, 7), 2);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn betty_adds_sandys_sand_and_reissues_a_lost_serum() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_sand", 60, BETTY);
        set_bits(engine, &client, 13, 7, 2);
        let t = talk(engine, &mut client, BETTY, &[BETTY_OPTION]);
        says(&t, &["I've lost it!", "That's not a problem, I kept some of it here just in case, here you are!"]);
        assert_eq!(held(engine, &client, "handsand_truthserum"), 1);
        let t = talk(engine, &mut client, BETTY, &[BETTY_OPTION]);
        says(
            &t,
            &[
                "Ok, now the last ingredient, something personal from the person you need to tell the truth, else it won't work!",
                "Ok, I'll see if I can find something.",
            ],
        );
        give(engine, &client, 1, "handsand_sand", 1);
        let m = use_on(engine, &mut client, (1, "handsand_sand"), (0, "handsand_truthserum"));
        assert!(m.iter().all(|l| !l.is_empty()), "{m:?}");
        assert_eq!(held(engine, &client, "handsand_sand"), 1);
        let t = talk(engine, &mut client, BETTY, &[BETTY_OPTION]);
        says(
            &t,
            &[
                "What about this sand straight from his pocket?",
                "That's excellent deary!",
                "Don't forget to dilute it in something like tea or coffee.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_sand"), 0);
        assert_eq!(bits(engine, &client, 13, 7), 3);
        let t = talk(engine, &mut client, BETTY, &[BETTY_OPTION]);
        says(&t, &["Hello deary! How did the serum work?", "Well.... bits might drop off."]);
    });
}

// Part 4: Sandy's distraction, the serum on his coffee, the orb's recording and his confession.

/// `handsand_coffee_multiloc` (10806) at (2789, 3176, 0): maps/l43_49.jm2.
const MUG: (i32, u16, u16) = (10806, 2789, 3176);

/// The `handsand_transmit` varp's field `(varp >> shift) & mask`.
fn transmit(engine: &Engine, client: &HarnessClient, shift: u32, mask: i32) -> i32 {
    (varp(engine, client, "handsand_transmit") >> shift) & mask
}

/// Uses the backpack item in `slot` on the mug and returns the game messages.
fn serum_on_mug(engine: &mut Engine, client: &mut HarnessClient, slot: u16, obj: &str) -> Vec<String> {
    let (bx, bz) = beside(MUG.1, 0, MUG.2);
    engine.harness_telejump(client.pid, bx, 0, bz);
    settle(engine, client, 3);
    let obj = id(engine, "obj", obj);
    client.op_loc_t(MUG.1, MUG.2, TypeId::from_int(MUG.0), BACKPACK, slot, obj);
    let mut out = Vec::new();
    for _ in 0..12 {
        engine.tick();
        out.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
    }
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{errors:?}");
    out
}

#[test]
fn the_serum_the_orb_and_sandys_confession() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_confess", 60, SANDY);
        set_bits(engine, &client, 13, 7, 3);
        give(engine, &client, 0, "handsand_truthserum", 1);
        give(engine, &client, 1, "handsand_orb_storage", 1);
        // The orb does nothing before the serum is in the coffee.
        let orb = id(engine, "obj", "handsand_orb_storage");
        client.if_button(1, BACKPACK, 1, orb);
        let mut said = Vec::new();
        for _ in 0..4 {
            engine.tick();
            said.extend(HarnessClient::game_messages(&client.packets()).into_iter().map(|(_, t)| t));
        }
        assert!(said.iter().any(|l| l == "Nothing interesting happens!"), "{said:?}");
        assert_eq!(held(engine, &client, "handsand_orb_storage"), 1);
        // Sandy has not been distracted.
        let m = serum_on_mug(engine, &mut client, 0, "handsand_truthserum");
        assert!(m.iter().any(|l| l == "You'll need to distract Sandy before doing that."), "{m:?}");
        assert_eq!(held(engine, &client, "handsand_truthserum"), 1);
        // The distraction works one time in two: bounded retries.
        let options = [
            "There's a herd of huge mutant herring about to drop from the sky!",
            "But the pygmy shrews have eaten all the sand!",
            "A small parrot with a pink banana is sitting outside your window!",
        ];
        for try_ in 0..40 {
            if transmit(engine, &client, 0, 3) == 1 {
                break;
            }
            let t = talk(engine, &mut client, SANDY, &[options[try_ % 3]]);
            says(&t, &["I don't have time to talk to you. Go away!"]);
            assert!(t.said("Wow! I must see this!") || t.said("I'm not falling for that one!"), "{:?}", t.texts);
        }
        assert_eq!(transmit(engine, &client, 0, 3), 1, "Sandy never turned to the window");
        // The serum goes in the mug.
        let (bx, bz) = beside(MUG.1, 0, MUG.2);
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        let serum = id(engine, "obj", "handsand_truthserum");
        client.op_loc_t(MUG.1, MUG.2, TypeId::from_int(MUG.0), BACKPACK, 0, serum);
        let t = converse(engine, &mut client, &[], 400);
        says(&t, &["You pour the serum into Sandy's coffee, then a little while later watch him drink it."]);
        // The mug stays on the table.
        assert_eq!(transmit(engine, &client, 2, 1), 0);
        assert_eq!(held(engine, &client, "handsand_truthserum"), 0);
        assert_eq!(stage(engine, &client), 70);
        // Sandy wants the orb rubbed first.
        let t = talk(engine, &mut client, SANDY, &[]);
        says(&t, &["You need to activate the magical scrying orb, obtained from the wizard in Yanille, to capture the conversation with Sandy!"]);
        // Zavistic asks after the serum.
        let (_, zx, zl, zz) = spawn(engine, ZAVISTIC);
        let (bx, bz) = beside(zx, zl, zz);
        engine.harness_telejump(client.pid, bx, zl, bz);
        settle(engine, &mut client, 3);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(&t, &["Have you made the serum and talked to Sandy yet?"]);
        let (_, sx, sl, sz) = spawn(engine, SANDY);
        let (bx, bz) = beside(sx, sl, sz);
        engine.harness_telejump(client.pid, bx, sl, bz);
        settle(engine, &mut client, 3);
        // The orb records.
        client.if_button(1, BACKPACK, 1, orb);
        converse(engine, &mut client, &[], 400);
        assert_eq!(held(engine, &client, "handsand_orb_storage"), 0);
        assert_eq!(held(engine, &client, "handsand_orb_recording"), 1);
        assert_eq!(stage(engine, &client), 80);
        // The confession: leaving early is refused, then all three questions.
        let t = talk(
            engine,
            &mut client,
            SANDY,
            &[
                "Ok, I'm done with you.",
                "Why is Bert's rota different from the original?",
                "Why doesn't Bert remember the change in his hours?",
                "What happened to the wizard?",
            ],
        );
        says(
            &t,
            &[
                "Now, I'm going to ask you some questions and I want you to answer me truthfully...",
                "You need to ask Sandy all the questions.",
                "Because... I changed it.",
                "So that I could make him work longer without paying him more!",
                "I...I... I KILLED HIM! So I wouldn't have to pay him and no one would know. I put his body in the next load of sand.",
                "I think I have enough evidence now, you can go for now, but I think you're up to your neck in it!",
                "Sandy has told you all he knows. The magical orb is full and needs to be returned to the Wizard in Yanille.",
            ],
        );
        assert_eq!(stage(engine, &client), 90);
        assert_eq!(held(engine, &client, "handsand_orb_recording"), 1);
        let t = talk(engine, &mut client, SANDY, &[]);
        says(&t, &["I don't have time to talk to you. Go away!"]);
    });
}

const MAZION: &str = "handsand_naziom";
const THIEVING: usize = 17;
const CRAFTING: usize = 12;

fn xp(engine: &Engine, client: &HarnessClient, stat: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[stat]
}

fn banked(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("bank").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(o) as i32)
}

fn go_to(engine: &mut Engine, client: &mut HarnessClient, npc: &str) {
    let (_, x, level, z) = spawn(engine, npc);
    let (bx, bz) = beside(x, level, z);
    engine.harness_telejump(client.pid, bx, level, bz);
    settle(engine, client, 3);
}

#[test]
fn zavistic_plays_back_the_orb_and_asks_for_sand_and_runes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_playback", 90, ZAVISTIC);
        give(engine, &client, 0, "handsand_orb_recording", 1);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(
            &t,
            &[
                "You hand the magical scrying orb to the Wizard and watch as the recording is played back.",
                "Well, well...I think this Sandy needs a lesson, please bring me 5 earth runes and a bucket of sand.",
                "Erm, why?",
                "Don't question me or you'll end up as braindead as that legless Guard Captain!",
                "Umm.. ok, I'll get you the 5 earth runes and bucket of sand.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_orb_recording"), 0);
        assert_eq!(stage(engine, &client), 95);
        // Without the sand and runes.
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(&t, &["You really mean you forgot? Bring me 5 earth runes and 1 bucket of sand to help stop that moneygrabbing Sandy!"]);
        assert_eq!(stage(engine, &client), 95);
        // With them: the sand pit is enchanted.
        give(engine, &client, 0, "bucket_sand", 1);
        give(engine, &client, 1, "earthrune", 5);
        // The cutscene's own delays outlast the helper's idle limit, so it is run in parts.
        // Each part waits for the next box without dropping the text that opens it.
        let (nid, ..) = spawn(engine, ZAVISTIC);
        talk_to(&mut client, nid);
        let mut t = converse(engine, &mut client, &[], 400);
        for _ in 0..3 {
            let more = converse(engine, &mut client, &[], 40);
            t.texts.extend(more.texts);
        }
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
        says(
            &t,
            &[
                "Ahh excellent, let's have those! Watch and learn...",
                "Bert found the hand.",
                "Something very strange happens to the Sandpit, it looks like it has filled itself up!",
                "There, the sand pit will now magically refill. No more work for Bert!",
                "We must find the rest of Clarence, I've sent some wizards out to some of the sandpits, would you please check the Entrana sandpit?",
            ],
        );
        assert_eq!(held(engine, &client, "bucket_sand"), 0);
        assert_eq!(held(engine, &client, "earthrune"), 0);
        assert_eq!(stage(engine, &client), 100);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(
            &t,
            &[
                "Did you visit the Entrana sandpit yet? Ask the worker there if he's found an arm or a leg.",
                "Not yet no. I've been running around like a headless chicken, but I'll get to it!",
            ],
        );
    });
}

#[test]
fn a_lost_orb_is_still_played_back() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_lostorb", 90, ZAVISTIC);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(
            &t,
            &[
                "I got the whole story from Sandy... but I lost the orb.",
                "It's ok, I saw the whole thing as the orb is connected via magic to me as I enchanted it.",
                "I think this Sandy needs a lesson, please bring me 5 earth runes and a bucket of sand.",
            ],
        );
        assert_eq!(stage(engine, &client), 95);
    });
}

#[test]
fn mazion_gives_the_wizards_head_and_reissues_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_mazion", 100, MAZION);
        let t = talk(engine, &mut client, MAZION, &[]);
        says(
            &t,
            &[
                "Uh...greetings Hs Mazion!",
                "How did you know! I found the most awful thing in my sandpit - a head!",
                "You're very strange, but if it means I get rid of the horrid thing...",
                "Mazion hands you the head.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_wizhead"), 1);
        assert_eq!(stage(engine, &client), 110);
        let t = talk(engine, &mut client, MAZION, &[]);
        says(&t, &["I see you still have that head! Take it back to the Wizards in Yanille!"]);
        // Lost: the head's slot is overwritten.
        give(engine, &client, 0, "bread", 1);
        assert_eq!(held(engine, &client, "handsand_wizhead"), 0);
        let t = talk(engine, &mut client, MAZION, &["I've lost my head!"]);
        says(
            &t,
            &[
                "Hello again Hs Mazion!",
                "Keep your hair on! You dropped it! Make sure you take it straight back to the wizards else you won't have a leg to stand on.",
            ],
        );
        assert_eq!(held(engine, &client, "handsand_wizhead"), 1);
    });
}

#[test]
fn zavistic_takes_the_head_and_completes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_finish", 110, ZAVISTIC);
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(&t, &["Perhaps you should have the wizard's head with you before speaking to Zavistic."]);
        assert_eq!(stage(engine, &client), 110);
        give(engine, &client, 0, "handsand_wizhead", 1);
        let (qp, th, cr) = (varp(engine, &client, "qp"), xp(engine, &client, THIEVING), xp(engine, &client, CRAFTING));
        let t = talk(engine, &mut client, ZAVISTIC, &[]);
        says(
            &t,
            &[
                "You give the wizard the head.",
                "Alas poor Clarence, I knew him well.",
                "Thank you Hs Finish, we shall bury him today. I have sent word for the guards to arrest Sandy, so no one will ever see him again!",
            ],
        );
        let mut t = t;
        t.texts.extend(converse(engine, &mut client, &[], 20).texts);
        says(
            &t,
            &[
                "You have completed the Hand in the Sand!",
                "1000 Thieving XP",
                "9000 Crafting XP",
                "Secret Reward from Bert",
            ],
        );
        settle(engine, &mut client, 10);
        assert_eq!(held(engine, &client, "handsand_wizhead"), 0);
        assert_eq!(stage(engine, &client), 160);
        assert_eq!(varp(engine, &client, "qp"), qp + 1);
        assert_eq!(xp(engine, &client, THIEVING) - th, 10000);
        assert_eq!(xp(engine, &client, CRAFTING) - cr, 90000);
    });
}

#[test]
fn bert_banks_84_buckets_of_sand_once_a_day() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_daily", 160, BERT);
        let t = talk(engine, &mut client, BERT, &[]);
        says(
            &t,
            &[
                "Bert! Good news!",
                "ME JOB! I'VE LOSTED ME JOB! 'ow c'n yer say tha' be good news?? Me wife'll tear me limb fr'm limb!",
                "Once per day, you may ask Bert to help you by carrying 84 buckets of sand to your bank. Just talk to him.",
            ],
        );
        assert_eq!(banked(engine, &client, "bucket_sand"), 84);
        let (nid, ..) = spawn(engine, BERT);
        talk_to(&mut client, nid);
        let _ = converse(engine, &mut client, &[], 12);
        assert_eq!(banked(engine, &client, "bucket_sand"), 84, "a second delivery the same day");
    });
}

/// The 2011 wiki's lines for players not doing the quest (revisions of May 2011).
#[test]
fn outside_the_quest_the_captain_sandy_and_mazion_have_their_own_lines() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        for (name, stage_) in [("hs_outside_a", 0), ("hs_outside_b", 160)] {
            let mut client = login(engine, name, stage_, CAPTAIN);
            let t = talk(engine, &mut client, CAPTAIN, &[]);
            says(&t, &["Talk to tha' hand coz thish face ain't lishtnin."]);
            go_to(engine, &mut client, SANDY);
            let t = talk(engine, &mut client, SANDY, &[]);
            says(&t, &["Sand is yellow, sand is grand, sand puts money, in my hand."]);
            go_to(engine, &mut client, MAZION);
            let t = talk(engine, &mut client, MAZION, &[]);
            assert!(
                t.said("A parrot stole my banana.")
                    || t.said("fine day today!")
                    || t.said("Nice weather we're having today!"),
                "{:?}",
                t.texts
            );
            assert_eq!(stage(engine, &client), stage_);
        }
    });
}

#[test]
fn sandys_pocket_holds_nothing_of_interest_before_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_nopick", 0, SANDY);
        let (nid, ..) = spawn(engine, SANDY);
        client.op_npc(3, nid);
        let t = converse(engine, &mut client, &[], 40);
        assert!(!t.said("slipped through your fingers"), "{:?}", t.texts);
        assert!(t.messages.iter().any(|l| l == "Nothing interesting happens."), "{:?}", t.messages);
        assert_eq!(held(engine, &client, "handsand_sand"), 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// View on the quest list's row 57: each component sent to the journal scroll, by name.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> impl Fn(&str) -> String + use<> {
    client.packets();
    client.if_button(1, rs_test::names::com("questlist_v4:quests"), 57, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(rs_test::server::settexts(&client.packets()));
    }
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{errors:?}");
    move |part: &str| {
        let com = rs_test::names::com(&format!("questjournal_scroll:{part}")) as u32;
        texts
            .iter()
            .find(|(c, _)| *c as u32 == com)
            .map(|(_, t)| t.clone())
            .unwrap_or_default()
    }
}

#[test]
fn journal_shows_only_recorded_pages() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "hs_journal_a", 10, BERT);
        let page = journal(engine, &mut client);
        assert!(page("death_ifquestname").contains("The Hand in the Sand"));
        assert!(page("qj1").contains("the sandpit worker in Yanille"), "{:?}", page("qj1"));

        let mut client = login(engine, "hs_journal_b", 20, BERT);
        let page = journal(engine, &mut client);
        assert!(page("death_ifquestname").contains("The Hand in the Sand"));
        assert_eq!(page("qj1"), "");
    });
}

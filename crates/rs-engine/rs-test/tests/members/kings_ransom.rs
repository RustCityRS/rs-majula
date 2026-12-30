//! King's Ransom at 647 (`quests/quest_kingsransom`): the gossip and the guard, the window,
//! the three clues in Sinclair Mansion and the hand-in (stage 0 to 15). The spec is
//! rs-majula-spec 647/quests/kings_ransom.toml; lines are the RSWiki transcript's.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const DEFENCE: usize = 1;
const MAGIC: usize = 6;

/// `kr_varp1`'s varbits.
const WINDOW: i32 = 9;
const FORM: i32 = 11;
const NOTE: i32 = 12;
const ARMOUR: i32 = 13;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "kr_varp1") & 0xff
}

fn bit(engine: &Engine, client: &HarnessClient, bit: i32) -> i32 {
    (var(engine, client, "kr_varp1") >> bit) & 1
}

/// The trial answers already heard.
fn seen(engine: &Engine, client: &HarnessClient) -> i32 {
    (var(engine, client, "kr_varp3") >> 23) & 0x7f
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |bag| bag.total(o) as i32)
}

fn drop_all(engine: &mut Engine, client: &HarnessClient) {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    if let Some(bag) = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
    {
        bag.clear();
    }
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

/// A player with the murder solved and every requirement but `magic` levels met.
fn login(engine: &mut Engine, name: &str, magic: u8) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "spy", 4);
    set_var(engine, &client, "grail", 10);
    set_var(engine, &client, "murderquest", 2);
    set_var(engine, &client, "varplayer_416", 285);
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (skill, level) in [(DEFENCE, 65), (MAGIC, magic)] {
        player.stats.levels[skill] = u16::from(level);
        player.stats.base_levels[skill] = u16::from(level);
        player.stats.xp[skill] = 4_600_000;
    }
    client
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, level: u8, (x, z): (u16, u16)) {
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// A tile next to (x, z) with nothing on it.
fn free_beside(level: u8, x: u16, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a free tile beside {x}, {z}"))
}

/// Talks to the npc from whichever side of it gets a chat box: walls and counters
/// stand beside some of them.
fn approach(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
    (level, x, z): (u8, u16, u16),
    size: u8,
    choices: &[&str],
) -> Conversation {
    let size = u16::from(size);
    for side in [(x + size, z), (x - 1, z), (x, z + size), (x, z - 1)] {
        if rsmod::is_flagged(side.0, side.1, level, 0x100 | 0x200000) {
            continue;
        }
        tele(engine, client, level, side);
        talk_to(client, nid);
        let talk = converse(engine, client, choices, 600);
        if !talk.texts.is_empty() {
            return talk;
        }
    }
    // Closed in on every side: from two tiles off, across what stands there.
    for side in [(x + size + 1, z), (x - 2, z), (x, z + size + 1), (x, z - 2)] {
        if rsmod::is_flagged(side.0, side.1, level, 0x100 | 0x200000) {
            continue;
        }
        tele(engine, client, level, side);
        talk_to(client, nid);
        let talk = converse(engine, client, choices, 600);
        if !talk.texts.is_empty() {
            return talk;
        }
    }
    panic!("no side of the npc at {x}, {z} reaches it");
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", npc);
    let (nid, level, x, z, size) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.y(), c.x(), c.z(), n.npc.pathing.size)
        })
        .min_by_key(|&(_, _, x, z, _)| x.abs_diff(2741) as u32 + z.abs_diff(3560) as u32)
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let talk = approach(engine, client, nid, (level, x, z), size, choices);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

/// Asks a servant `questions`; their menu comes back after each answer.
fn ask(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    questions: &[&str],
) -> Conversation {
    let want = id(engine, "npc", npc);
    let (nid, level, x, z, size) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.y(), c.x(), c.z(), n.npc.pathing.size)
        })
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let talk = approach(engine, client, nid, (level, x, z), size, questions);
    let menu = talk.unanswered.as_ref().map(Vec::len);
    assert_eq!(menu, Some(5), "{npc}: {:?}", talk.texts);
    talk
}

fn use_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    level: u8,
    (x, z): (u16, u16),
    loc: &str,
) -> Conversation {
    let _ = level;
    let loc = id(engine, "loc", loc);
    client.op_loc(op, x, z, loc);
    converse(engine, client, &[], 20)
}

/// Takes the ground obj at (x, z).
fn take(
    engine: &mut Engine,
    client: &mut HarnessClient,
    level: u8,
    (x, z): (u16, u16),
    obj: &str,
) -> Conversation {
    tele(engine, client, level, free_beside(level, x, z));
    let mut p = ClientPacket::new();
    p.p2_alt1(id(engine, "obj", obj).int())
        .p2_alt2(z as i32)
        .p1(0)
        .p2(x as i32);
    client.send(ClientProt::OpObj3, &p.finish());
    converse(engine, client, &[], 20)
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "the transcript has {line:?}; {:?}", t.texts);
    }
}

fn tells(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "{line:?}; chat {:?} (texts {:?})",
        t.messages,
        t.texts
    );
}

const WINDOW_AT: (u16, u16) = (2748, 3577);
const OUTSIDE: (u16, u16) = (2748, 3577);
const INSIDE: (u16, u16) = (2747, 3577);
const BOOKCASE: (u16, u16) = (2742, 3580);
/// West of the bookcase: the wall runs along its east side.
const BOOKCASE_FRONT: (u16, u16) = (2741, 3580);
const DOOR: (u16, u16) = (2740, 3572);
const SCRAP: (u16, u16) = (2740, 3579);
const ADDRESS: (u16, u16) = (2739, 3581);

#[test]
fn kings_ransom_is_not_offered_below_its_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "kr_low", 44);
        let t = talk(engine, &mut client, "gossipy_man", &["Accept Quest"]);
        assert!(!t.said("vamoosed"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 0);
        no_errors(engine);
    });
}

#[test]
fn kings_ransom_start_break_in_and_hand_in_the_clues() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "kr_start", 45);

        let t = talk(engine, &mut client, "gossipy_man", &["Not Right Now"]);
        says(&t, &["I'll have to get news from my other sources."]);
        assert_eq!(stage(engine, &client), 0);
        let t = talk(engine, &mut client, "gossipy_man", &["Accept Quest"]);
        says(&t, &["that guard in the garden is also investigating it"]);
        assert_eq!(stage(engine, &client), 5);
        let t = talk(engine, &mut client, "gossipy_man", &[]);
        says(&t, &["Have you spoken to the guard by the mansion?"]);

        // The front door is locked.
        tele(engine, &mut client, 0, free_beside(0, DOOR.0, DOOR.1));
        let t = use_loc(engine, &mut client, 1, 0, DOOR, "kr_mansion_double_door_l");
        says(&t, &["You can't open the door, it's locked tight."]);

        let t = talk(engine, &mut client, "murderguard", &[]);
        says(
            &t,
            &["I'm sure you'll manage to find a way into the house."],
        );
        assert_eq!(stage(engine, &client), 10);
        let t = talk(engine, &mut client, "gossipy_man", &["Tell him."]);
        says(&t, &["search for clues about where they had gone"]);
        assert_eq!(bit(engine, &client, 14), 1);

        tele(engine, &mut client, 0, OUTSIDE);
        let t = use_loc(engine, &mut client, 2, 0, WINDOW_AT, "murderwindow");
        tells(&t, "A slightly broken window. Could be easily shattered.");
        use_loc(engine, &mut client, 3, 0, WINDOW_AT, "murderwindow");
        assert_eq!(
            coord(engine, &client),
            (INSIDE.0, 0, INSIDE.1),
            "climbed in"
        );
        assert_eq!((var(engine, &client, "kr_varp1") >> WINDOW) & 3, 1);
        use_loc(engine, &mut client, 3, 0, WINDOW_AT, "murderwindow");
        assert_eq!(
            coord(engine, &client),
            (OUTSIDE.0, 0, OUTSIDE.1),
            "climbed out"
        );

        take(engine, &mut client, 0, SCRAP, "kr_clue_note");
        assert_eq!(held(engine, &client, "kr_clue_note"), 1);
        let t = take(engine, &mut client, 0, SCRAP, "kr_clue_note");
        tells(&t, "You already have that note.");
        take(engine, &mut client, 1, ADDRESS, "kr_clue_form");
        assert_eq!(held(engine, &client, "kr_clue_form"), 1);
        tele(engine, &mut client, 1, BOOKCASE_FRONT);
        let t = use_loc(engine, &mut client, 1, 1, BOOKCASE, "kr_sin_bookcase2c");
        says(&t, &["You find a piece of Black Knight armour"]);
        assert_eq!(held(engine, &client, "kr_clue_armour"), 1);

        // A lost clue can be found again.
        drop_all(engine, &client);
        let t = talk(
            engine,
            &mut client,
            "murderguard",
            &["I have proof that the Sinclairs have left."],
        );
        says(&t, &["Errr, I seem to have left it somewhere."]);
        assert_eq!(bit(engine, &client, FORM), 0);
        take(engine, &mut client, 0, SCRAP, "kr_clue_note");
        take(engine, &mut client, 1, ADDRESS, "kr_clue_form");
        tele(engine, &mut client, 1, BOOKCASE_FRONT);
        use_loc(engine, &mut client, 1, 1, BOOKCASE, "kr_sin_bookcase2c");

        let t = talk(
            engine,
            &mut client,
            "murderguard",
            &["I have proof that links the Sinclairs to Camelot."],
        );
        says(&t, &["For all we know they were going to a party."]);
        assert_eq!(bit(engine, &client, NOTE), 1);
        assert_eq!(held(engine, &client, "kr_clue_note"), 0);
        let t = talk(
            engine,
            &mut client,
            "murderguard",
            &["I have proof of foul play."],
        );
        says(
            &t,
            &["we know they had intentions to do harm to King Arthur"],
        );
        assert_eq!(bit(engine, &client, ARMOUR), 1);
        assert_eq!(stage(engine, &client), 10);
        let t = talk(
            engine,
            &mut client,
            "murderguard",
            &["I have proof that the Sinclairs have left."],
        );
        says(
            &t,
            &[
                "because of the note about the camel",
                "Good luck, brave adventurer!",
            ],
        );
        assert_eq!(bit(engine, &client, FORM), 1);
        assert_eq!(held(engine, &client, "kr_clue_form"), 0);
        assert_eq!(stage(engine, &client), 15);

        let t = talk(engine, &mut client, "murderguard", &[]);
        says(
            &t,
            &["Find out all you can about the Sinclair family history."],
        );
        no_errors(engine);
    });
}

const NIGHT: &str = "Tell me about the night";
const LAST_SAW: &str = "When did you last see Anna Sinclair";
const DAGGER: &str = "Tell me about the dagger.";
const THREAD: &str = "Tell me about the thread.";
const POISON: &str = "Tell me about the poison.";
const ALL: [&str; 5] = [NIGHT, LAST_SAW, DAGGER, THREAD, POISON];

/// The servants, their `kr_varp2` proof bit and a line only they say.
const SERVANTS: [(&str, i32, &str); 6] = [
    ("stanford_the_gardener", 11, "I worked out here 'til late."),
    (
        "pierre_the_family_dog_handler",
        7,
        "I fed the dog and went to the inn in town.",
    ),
    (
        "hobbes_the_butler",
        8,
        "I was tidying the bedrooms most of the afternoon",
    ),
    (
        "louisa_the_cook",
        9,
        "I told Carol to buy some for the drains.",
    ),
    ("mary_the_maid", 10, "I was cleaning the library."),
    (
        "donovan_the_family_handyman",
        6,
        "I'm a very heavy sleeper.",
    ),
];

#[test]
fn kings_ransom_anna_s_deal_and_the_servants_testimony() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "kr_anna", 45);
        // The clues handed in, the gossip told what the guard asked.
        set_var(engine, &client, "kr_varp1", 15 | 7 << FORM | 1 << 14);
        set_var(engine, &client, "murdersus", 1);

        let t = talk(
            engine,
            &mut client,
            "gossipy_man",
            &[
                "Tell me about the family.",
                "Tell me about Anna Sinclair.",
                "Never mind.",
            ],
        );
        says(
            &t,
            &[
                "Their history? Oh what a lurid tale that is!",
                "great friends with King Ulthas",
                "no lawyer in Gielinor will represent her",
            ],
        );
        assert_eq!(stage(engine, &client), 20);
        let t = talk(
            engine,
            &mut client,
            "gossipy_man",
            &["Tell me where", "Never mind."],
        );
        says(
            &t,
            &[
                "Could I ask you about the Sinclair family again?",
                "At the Seers' Village courthouse.",
            ],
        );
        let t = talk(engine, &mut client, "murderguard", &[]);
        says(&t, &["At the Seers' Village courthouse."]);
        let t = talk(engine, &mut client, "csi_court_clerk", &[]);
        says(&t, &["It means she won't be demanding things from me."]);

        let t = talk(
            engine,
            &mut client,
            "kr_multi_murderer",
            &["No, thank you."],
        );
        says(&t, &["I need a defence lawyer."]);
        assert_eq!(stage(engine, &client), 20);
        let t = talk(engine, &mut client, "kr_multi_murderer", &["Okay, I guess"]);
        says(
            &t,
            &["She hands you a thread.", "You can use it as evidence."],
        );
        assert_eq!(stage(engine, &client), 25);
        assert_eq!(held(engine, &client, "murderthreadg"), 1);
        assert_eq!(bit(engine, &client, 31), 1);
        let t = talk(engine, &mut client, "kr_multi_murderer", &[]);
        says(&t, &["I'm working on it."]);

        let t = talk(engine, &mut client, "gossipy_man", &[]);
        says(&t, &["I hear you're the defence lawyer for Anna, now."]);
        let t = talk(engine, &mut client, "murderguard", &[]);
        says(&t, &["You'll be aiding a murderer."]);

        // Without the thread that question does not count.
        drop_all(engine, &client);
        let t = ask(engine, &mut client, "stanford_the_gardener", &ALL);
        says(&t, &["I seem to have forgotten the thread"]);
        assert_eq!((var(engine, &client, "kr_varp2") >> 11) & 1, 0);
        let t = talk(engine, &mut client, "kr_multi_murderer", &[]);
        says(&t, &["I need a piece of thread from the clothes you wore"]);
        assert_eq!(held(engine, &client, "murderthreadg"), 1);

        for (npc, proof, line) in &SERVANTS[..5] {
            let t = ask(engine, &mut client, npc, &ALL);
            says(&t, &[line, "could be Anna's or David's."]);
            assert_eq!((var(engine, &client, "kr_varp2") >> proof) & 1, 1, "{npc}");
        }
        // One question short of the last servant.
        let (npc, proof, line) = SERVANTS[5];
        ask(engine, &mut client, npc, &ALL[..4]);
        assert_eq!((var(engine, &client, "kr_varp2") >> proof) & 1, 0);
        assert_eq!(stage(engine, &client), 25);
        let t = ask(engine, &mut client, npc, &ALL);
        says(&t, &[line]);
        assert_eq!(stage(engine, &client), 30);
        no_errors(engine);
    });
}

const STAIRS: (u16, u16) = (2737, 3469);
const COURT_EXIT: (u16, u8, u16) = (2736, 0, 3469);
const COURT_ARRIVAL: (u16, u8, u16) = (1819, 0, 4269);
const JUDGE: (u16, u16) = (1819, 4275);
const GATE: (u16, u16) = (1819, 4268);
const READY: &str = "Yes, I'm ready.";
const ASK_DAGGER: &str = "Ask about the dagger";
const ASK_THREAD: &str = "Ask about the thread";
const ASK_POISON: &str = "Ask about the poison";
const ASK_NIGHT: &str = "Ask about the night";

/// Clicks a courthouse loc and answers its menus.
fn court(
    engine: &mut Engine,
    client: &mut HarnessClient,
    (x, z): (u16, u16),
    loc: &str,
    choices: &[&str],
) -> Conversation {
    let loc = id(engine, "loc", loc);
    client.op_loc(1, x, z, loc);
    let talk = converse(engine, client, choices, 600);
    assert!(talk.unanswered.is_none(), "{loc:?}: {:?}", talk.unanswered);
    talk
}

/// Out through the courtroom's gate. It opens no box, so this only ticks: a
/// conversation would wait long enough to log the silent client out.
fn leave(engine: &mut Engine, client: &mut HarnessClient) {
    let gate = id(engine, "loc", "kr_court_fence_door");
    client.op_loc(1, GATE.0, GATE.1, gate);
    settle(engine, client, 5);
}

fn stairs(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    tele(engine, client, 0, free_beside(0, STAIRS.0, STAIRS.1));
    court(engine, client, STAIRS, "kr_courthouse_stairs_top", choices)
}

fn judge(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    court(engine, client, JUDGE, "kr_judge", choices)
}

/// Questions the witness in the box. Their menu comes back after each answer
/// until the jury has heard enough (`ends`).
fn question(
    engine: &mut Engine,
    client: &mut HarnessClient,
    questions: &[&str],
    ends: bool,
) -> Conversation {
    let want = id(engine, "npc", "kr_court_witness");
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .expect("the witness box is spawned");
    talk_to(client, nid);
    let t = converse(engine, client, questions, 600);
    let menu = t.unanswered.as_ref().map(Vec::len);
    assert_eq!(menu, (!ends).then_some(4), "{:?}", t.texts);
    t
}

/// A player who has taken Anna's case and carries her thread.
fn defender(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = login(engine, name, 45);
    set_var(engine, &client, "kr_varp1", 25 | 7 << FORM | 1 << 14);
    set_var(engine, &client, "murdersus", 1);
    drop_all(engine, &client);
    let thread = id(engine, "obj", "murderthreadg");
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .add(thread, 1, true);
    settle(engine, &mut client, 1);
    client
}

#[test]
fn kings_ransom_trial_can_be_lost_left_and_retried() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = defender(engine, "kr_lose");

        set_var(engine, &client, "kr_varp1", 20);
        let t = stairs(engine, &mut client, &[]);
        says(&t, &["Court is not in session today."]);
        set_var(engine, &client, "kr_varp1", 25 | 7 << FORM | 1 << 14);

        let t = stairs(engine, &mut client, &["No, I should gather"]);
        says(&t, &["I think I'll gather more evidence, first."]);

        let t = stairs(engine, &mut client, &[READY, "Handyman"]);
        assert_eq!(
            coord(engine, &client),
            (COURT_ARRIVAL.0, 0, COURT_ARRIVAL.2)
        );
        says(
            &t,
            &[
                "This court is now in session.",
                "decisively proves Anna Sinclair is a murderer",
                "Who would you like to call as a witness?",
                "The defence calls the Sinclairs' handyman.",
            ],
        );

        let t = question(engine, &mut client, &[ASK_DAGGER, ASK_DAGGER], false);
        says(&t, &["I'm the handyman.", "Order! ORDER!"]);
        assert_eq!(
            t.texts.iter().filter(|s| s.contains("ORDER")).count(),
            1,
            "the jury reacts to an answer once"
        );
        let t = talk(engine, &mut client, "kr_anna_sinclair", &[]);
        says(&t, &["And do some proper investigation!"]);

        // Leaving through the gate starts the trial over.
        tele(engine, &mut client, 0, (COURT_ARRIVAL.0, COURT_ARRIVAL.2));
        leave(engine, &mut client);
        assert_eq!(coord(engine, &client), (COURT_EXIT.0, 0, COURT_EXIT.2));
        assert_eq!(seen(engine, &client), 0);

        stairs(engine, &mut client, &[READY, "Handyman"]);
        question(engine, &mut client, &[ASK_DAGGER], false);
        judge(engine, &mut client, &["Next page", "Cook"]);
        question(engine, &mut client, &[ASK_NIGHT], false);
        judge(engine, &mut client, &["Next page", "Gardener"]);
        let t = question(engine, &mut client, &[ASK_POISON], true);
        says(
            &t,
            &[
                "I believe we've heard enough.",
                "GUILTY",
                "I guess I'll have to make an appeal and try again.",
            ],
        );
        assert!(!t.said("NOT GUILTY"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 25);
        assert_eq!(coord(engine, &client), (COURT_EXIT.0, 0, COURT_EXIT.2));
        assert_eq!(seen(engine, &client), 0);

        // And a logout in the courtroom puts the player back downstairs.
        stairs(engine, &mut client, &[READY, "Handyman"]);
        let mut client = engine
            .harness_relog(client.pid, "kr_lose")
            .expect("logs back in");
        settle(engine, &mut client, 5);
        assert_eq!(coord(engine, &client), (COURT_EXIT.0, 0, COURT_EXIT.2));
        assert_eq!(seen(engine, &client), 0);
        no_errors(engine);
    });
}

#[test]
fn kings_ransom_trial_won_on_four_good_answers() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = defender(engine, "kr_win");

        stairs(engine, &mut client, &[READY, "Dog handler"]);
        let t = question(engine, &mut client, &[ASK_POISON], false);
        says(&t, &["enough to kill a cow", "Order! ORDER!"]);
        judge(engine, &mut client, &["Butler"]);
        let t = question(engine, &mut client, &[ASK_DAGGER, ASK_THREAD], false);
        says(
            &t,
            &[
                "I believe I saw Frank handle it once",
                "You show them the thread.",
            ],
        );
        let t = talk(engine, &mut client, "kr_anna_sinclair", &[]);
        says(&t, &["Maybe you aren't as dumb as you look."]);
        let t = talk(engine, &mut client, "kr_court_prosecutor", &[]);
        says(
            &t,
            &["Could you please repeat your case?", "this woman is guilty"],
        );
        assert_eq!(stage(engine, &client), 25);

        tele(engine, &mut client, 0, (COURT_ARRIVAL.0, COURT_ARRIVAL.2));
        judge(
            engine,
            &mut client,
            &["Next page", "Previous page", "Next page", "Maid"],
        );
        let t = question(engine, &mut client, &[ASK_NIGHT], true);
        says(
            &t,
            &[
                "I think I passed one of the other young Sinclairs",
                "NOT GUILTY",
                "You are free to go.",
            ],
        );
        assert_eq!(stage(engine, &client), 35);

        let t = talk(engine, &mut client, "kr_anna_sinclair", &[]);
        says(&t, &["I can't believe you did it. I'm free!"]);
        let t = talk(engine, &mut client, "kr_court_prosecutor", &[]);
        says(&t, &["You've let a cold-blooded murderer go free."]);
        tele(engine, &mut client, 0, (COURT_ARRIVAL.0, COURT_ARRIVAL.2));
        let t = judge(engine, &mut client, &[]);
        says(&t, &["the courthouse was built over the old Party Room"]);
        leave(engine, &mut client);
        let t = stairs(engine, &mut client, &[]);
        says(&t, &["Court is not in session today."]);
        no_errors(engine);
    });
}

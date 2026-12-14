//! Eagles' Peak at 2011: quest config 149 (`eaglepeak_quest`, bits 0-5 of varp `eaglepeak`,
//! started at 5, done at 40) and Charlie's talks (the transcript, revision 12242469 of
//! "Transcript:Eagles' Peak"). The stages between are content's own (`quests/quest_eagles_peak`).

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// Charlie (npc 5138): cache 786's map n40_51, 47,0 = (2607,3264).
const CHARLIE: (u16, u16) = (2607, 3264);

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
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

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.cycle();
    }
    client.packets();
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// The npc of that type nearest the player: (nid, x, level, z).
fn npc(engine: &Engine, client: &HarnessClient, name: &str) -> Option<(u16, u16, u8, u16)> {
    let want = id(engine, "npc", name);
    let (px, _, pz) = at(engine, client);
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
        .min_by_key(|&(_, x, _, z)| x.abs_diff(px) as u32 + z.abs_diff(pz) as u32)
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}


fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "eaglepeak") & 0x3F
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = id(engine, "varp", "eaglepeak");
    let old = varp(engine, client, "eaglepeak");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int((old & !0x3F) | stage));
}

const HUNTER: usize = 21;

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    login_hunter(engine, name, stage, 27)
}

fn login_hunter(engine: &mut Engine, name: &str, stage: i32, hunter: u16) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[HUNTER] = hunter;
    player.stats.base_levels[HUNTER] = hunter;
    set_stage(engine, &client, stage);
    let (x, z) = beside(CHARLIE.0, 0, CHARLIE.1);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, &mut client, 3);
    client
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let (nid, ..) = npc(engine, client, "eaglepeak_zookeeper_charlie").expect("Charlie is spawned");
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

#[test]
fn charlie_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_starter", 0);
        let t = talk(engine, &mut client, &["Ah, you sound like someone who needs a quest doing!"]);
        says(
            &t,
            &[
                "Hi!",
                "Yes, er, welcome to the zoo! I'm afraid I'm kind of busy right now; what was it you wanted?",
                "Sure. Any idea where I should start looking?",
                "Well the northern ferret is mostly found around the mountains just west of the Gnome Stronghold, so that would probably be a good place as any to start looking.",
                "Okay, thanks.",
            ],
        );
        assert_eq!(stage(engine, &client), 5);
        no_script_errors(engine, "start");
    });
}

#[test]
fn the_ferret_completes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_finisher", 35);
        give(engine, &client, 0, "hunting_ferret", 1);
        give(engine, &client, 1, "hunting_box_trap", 1);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Ah, hello again. Have you had any luck finding a clue as to Nickloaus' whereabouts yet?",
                "Even better, I have a ferret right here for you.",
                "You do? Ah, yes, wonderful, I never doubted you for a second. That'll make an excellent addition to the zoo.",
            ],
        );
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 40);
        assert_eq!(held(engine, &client, "hunting_ferret"), 0);
        assert_eq!(held(engine, &client, "hunting_box_trap"), 1);
        no_script_errors(engine, "finish");
    });
}

#[test]
fn without_a_ferret_charlie_only_asks() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_noferret", 5);
        let t = talk(engine, &mut client, &[]);
        says(&t, &["Ah, hello again. Have you had any luck finding a clue as to Nickloaus' whereabouts yet?"]);
        assert_eq!(stage(engine, &client), 5);
    });
}

#[test]
fn charlie_will_not_start_below_hunter_27() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login_hunter(engine, "ep_lowhunter", 0, 26);
        let t = talk(engine, &mut client, &["Ah, you sound like someone who needs a quest doing!"]);
        assert!(!t.said("Okay, thanks."), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 0);
        no_script_errors(engine, "low hunter");
    });
}

#[test]
fn charlie_after_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_done", 40);
        let t = talk(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Hi, how are you getting on with that ferret?",
                "Well he seems to be just as vicious as the one we lost, but we're still very grateful for your help in acquiring him.",
            ],
        );
    });
}

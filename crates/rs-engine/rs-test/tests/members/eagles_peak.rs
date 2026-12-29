//! Eagles' Peak at 2011: quest config 149 (`eaglepeak_quest`, bits 0-5 of varp `eaglepeak`,
//! started at 5, done at 40) and Charlie's talks (the transcript, revision 12242469 of
//! "Transcript:Eagles' Peak"). The stages between are content's own (`quests/quest_eagles_peak`).

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_protocol::network::game::client_prot::ClientProt;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::Nid;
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
        .unwrap_or_else(|| {
            let trace = std::backtrace::Backtrace::force_capture().to_string();
            let from: Vec<&str> = trace
                .lines()
                .filter(|l| l.contains("eagles_peak"))
                .collect();
            panic!(
                "no player for {name} at tick {}: {}",
                engine.clock,
                from.join(" | ")
            )
        })
        .vars
        .get(v.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = engine
        .cache
        .invs
        .get_by_debugname("inv")
        .expect("eagles_peak.rs:49")
        .id;
    engine
        .harness_player_mut(client.pid)
        .expect("eagles_peak.rs:52")
        .invs
        .get_mut(&inv)
        .expect("eagles_peak.rs:55")
        .set(slot, o, count);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine
        .cache
        .invs
        .get_by_debugname("inv")
        .expect("eagles_peak.rs:61")
        .id;
    engine
        .harness_player(client.pid)
        .expect("eagles_peak.rs:64")
        .invs
        .get(&inv)
        .expect("eagles_peak.rs:67")
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
        if engine.harness_player(client.pid).is_none() {
            let trace = std::backtrace::Backtrace::force_capture().to_string();
            let from: Vec<&str> = trace
                .lines()
                .filter(|l| l.contains("eagles_peak.rs"))
                .collect();
            panic!("the player was dropped, from {}", from.join(" | "));
        }
    }
    // A real client is never silent for long; the server drops one that is.
    client.send(ClientProt::NoTimeout, &[]);
    client.packets();
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine
        .harness_player(client.pid)
        .expect("eagles_peak.rs:81")
        .pathing
        .coord;
    (c.x(), c.y(), c.z())
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    let mut ring: Vec<(i16, i16)> = (-3i16..=3)
        .flat_map(|dx| (-3i16..=3).map(move |dz| (dx, dz)))
        .filter(|&(dx, dz)| dx != 0 || dz != 0)
        .collect();
    ring.sort_by_key(|&(dx, dz)| dx.abs() + dz.abs());
    ring.into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// The npc of that type nearest the player: (nid, x, level, z).
fn npc(engine: &Engine, client: &HarnessClient, name: &str) -> Option<(Nid, u16, u8, u16)> {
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
        .expect("eagles_peak.rs:140")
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
    let player = engine
        .harness_player_mut(client.pid)
        .expect("eagles_peak.rs:156");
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
        let t = talk(
            engine,
            &mut client,
            &["Ah, you sound like someone who needs a quest doing!"],
        );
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
        let mut packets = t.packets.clone();
        for _ in 0..5 {
            engine.tick();
            packets.extend(client.packets());
        }
        assert_eq!(stage(engine, &client), 40);
        // The 2006 scroll (and 2012's): the ferret's model and these lines.
        let scroll = rs_test::server::settexts(&packets)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(" ");
        for line in [
            "2 Quest points",
            "2500 Hunter XP",
            "Ability to capture ferrets.",
            "Access to fly the eagles from",
        ] {
            assert!(scroll.contains(line), "{line:?} not in {scroll:?}");
        }
        let ferret = id(engine, "obj", "hunting_ferret").g2() as i32;
        let models = rs_test::server::objects(&packets);
        assert!(models.iter().any(|&(_, o)| o == ferret), "{models:?}");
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
        says(
            &t,
            &[
                "Ah, hello again. Have you had any luck finding a clue as to Nickloaus' whereabouts yet?",
            ],
        );
        assert_eq!(stage(engine, &client), 5);
    });
}

#[test]
fn charlie_will_not_start_below_hunter_27() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login_hunter(engine, "ep_lowhunter", 0, 26);
        let t = talk(
            engine,
            &mut client,
            &["Ah, you sound like someone who needs a quest doing!"],
        );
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

const BACKPACK: i32 = 149 << 16;
/// The camp's books (l36_54 15,50), the Rocky outcrop (24,38).
const BOOKS: (u16, u16) = (2319, 3506);
const OUTCROP: (u16, u16) = (2328, 3494);
/// A giant feather pile of the nest (l31_77 19,41, level 3) and Nickolaus (22,31).
const PILE: (u16, u16) = (2003, 4969);
const NICKOLAUS: (u16, u16) = (2006, 4959);

fn stand_by(engine: &mut Engine, client: &mut HarnessClient, level: u8, (x, z): (u16, u16)) {
    let (bx, bz) = beside(x, level, z);
    engine.harness_telejump(client.pid, bx, level, bz);
    settle(engine, client, 3);
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine
        .cache
        .invs
        .get_by_debugname("inv")
        .expect("eagles_peak.rs:308")
        .id;
    let player = engine
        .harness_player(client.pid)
        .expect("eagles_peak.rs:309");
    let inv = player.invs.get(&inv).expect("eagles_peak.rs:310");
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

/// OPLOC1 on a loc.
fn op_loc1(engine: &mut Engine, client: &mut HarnessClient, loc: &str, (x, z): (u16, u16)) {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    p.p2_alt1(z as i32)
        .p2_alt1(loc.int())
        .p1(0)
        .p2_alt2(x as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    settle(engine, client, 8);
}

/// OPLOC2 on a loc, then what it shows.
fn inspect(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    p.p2_alt1(loc.int())
        .p1_alt2(0)
        .p2_alt2(z as i32)
        .p2_alt3(x as i32);
    client.send(ClientProt::OpLoc2, &p.finish());
    converse(engine, client, &[], 100)
}

/// OPLOCT: the backpack's `obj` used on a loc.
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, z): (u16, u16),
) {
    let slot = slot_of(engine, client, obj);
    let (obj, loc) = (id(engine, "obj", obj), id(engine, "loc", loc));
    let mut p = ClientPacket::new();
    p.p2_alt2(obj.int())
        .p2_alt2(slot)
        .p2(z as i32)
        .p4_alt2(BACKPACK)
        .p2_alt2(x as i32)
        .p1_alt1(0)
        .p2_alt1(loc.int());
    client.send(ClientProt::OpLocT, &p.finish());
    settle(engine, client, 8);
}

/// IF_BUTTON1 on a backpack item (its first option).
fn op_held(engine: &mut Engine, client: &mut HarnessClient, obj: &str) {
    let slot = slot_of(engine, client, obj);
    let o = id(engine, "obj", obj);
    let mut p = ClientPacket::new();
    p.p4(BACKPACK).p2_alt3(o.int()).p2_alt1(slot);
    client.send(ClientProt::IfButton1, &p.finish());
    settle(engine, client, 4);
}

fn talk_nickolaus(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
) -> Conversation {
    let (nid, ..) = npc(engine, client, "eaglepeak_nickolaus").expect("Nickolaus is spawned");
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    assert!(
        !talk.texts.is_empty(),
        "Nickolaus said nothing to {:?}",
        at(engine, client)
    );
    talk
}

#[test]
fn the_rocky_outcrop_can_be_inspected() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_outcrop", 10);
        stand_by(engine, &mut client, 0, OUTCROP);
        let t = inspect(
            engine,
            &mut client,
            "eaglepeak_entrance_cave_multi",
            OUTCROP,
        );
        says(
            &t,
            &[
                "This area of rock doesn't quite seem to match the rest of the cliff face. There appears to be a thin vertical slot in the middle of the rock, with what appears to be a carving of a feather above it.",
            ],
        );
        no_script_errors(engine, "outcrop");
    });
}

#[test]
fn the_camp_books_give_the_metal_feather() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_books", 5);
        stand_by(engine, &mut client, 0, BOOKS);
        op_loc1(engine, &mut client, "eaglepeak_books_multi", BOOKS);
        assert_eq!(held(engine, &client, "hunting_book_of_birds"), 1);
        op_held(engine, &mut client, "hunting_book_of_birds");
        assert_eq!(held(engine, &client, "eaglepeak_metal_feather"), 1);
        assert_eq!(stage(engine, &client), 10);
        no_script_errors(engine, "books");
    });
}

#[test]
fn the_metal_feather_opens_the_cave() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_cave", 10);
        give(engine, &client, 0, "eaglepeak_metal_feather", 1);
        stand_by(engine, &mut client, 0, OUTCROP);
        use_on(
            engine,
            &mut client,
            "eaglepeak_metal_feather",
            "eaglepeak_entrance_cave_multi",
            OUTCROP,
        );
        assert_eq!(stage(engine, &client), 15);
        op_loc1(
            engine,
            &mut client,
            "eaglepeak_entrance_cave_multi",
            OUTCROP,
        );
        settle(engine, &mut client, 4);
        let (_, level, _) = at(engine, &client);
        assert_eq!(level, 3, "the cave is the nest's level");
        no_script_errors(engine, "cave");
    });
}

#[test]
fn the_giant_feathers_are_taken() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_pile", 20);
        stand_by(engine, &mut client, 3, PILE);
        op_loc1(engine, &mut client, "eaglepeak_feather_pile", PILE);
        op_loc1(engine, &mut client, "eaglepeak_feather_pile", PILE);
        assert_eq!(held(engine, &client, "hunting_eagle_feather"), 2);
        no_script_errors(engine, "feathers");
    });
}

#[test]
fn nickolaus_answers_the_shout_rescue_route() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_shout", 15);
        stand_by(engine, &mut client, 3, NICKOLAUS);
        let t = talk_nickolaus(engine, &mut client, &["Oh, but I'd come to rescue you."]);
        says(
            &t,
            &[
                "Hello? Er..excuse me?",
                "Hello, are you Nickolaus?",
                "How very kind of you. But Nickolaus Farrick never needs rescuing. I may apparently be trapped in a giant eagle's nest, but it is all a cunning ruse to put the beast at ease.",
                "I think you're trapped.",
                "Could I help at all?",
                "That's a good idea. There are plenty of feathers around here. I'll see what I can do.",
            ],
        );
        assert_eq!(stage(engine, &client), 20);
        no_script_errors(engine, "shout");
    });
}

#[test]
fn nickolaus_answers_the_shout_zookeeper_route() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_shout2", 15);
        stand_by(engine, &mut client, 3, NICKOLAUS);
        let t = talk_nickolaus(
            engine,
            &mut client,
            &["The Ardougne zookeeper sent me to find you.", "Trapped?"],
        );
        says(
            &t,
            &[
                "Well if you gave me a ferret I could take it back for you.",
                "Well I think trapped is quite a negative way of looking at it. I will admit however that getting out of here may be a little tricky. I did have a plan, but unfortunately it didn't involve being stuck in this nest.",
            ],
        );
        assert_eq!(stage(engine, &client), 20);
        no_script_errors(engine, "shout 2");
    });
}

/// The Fancy-dress shop owner (npc tailorp, Varrock): cache 786's map n51_53, 17,6 (level 0).
const FANCY_DRESS: (u16, u16) = (3281, 3398);

fn wear(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let worn = engine
        .cache
        .invs
        .get_by_debugname("worn")
        .expect("eagles_peak.rs:518")
        .id;
    engine
        .harness_player_mut(client.pid)
        .expect("eagles_peak.rs:521")
        .invs
        .get_mut(&worn)
        .expect("eagles_peak.rs:524")
        .set(slot, o, 1);
}

fn talk_fancy(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let (bx, bz) = beside(FANCY_DRESS.0, 0, FANCY_DRESS.1);
    engine.harness_telejump(client.pid, bx, 0, bz);
    settle(engine, client, 3);
    let (nid, ..) = npc(engine, client, "tailorp").expect("the shop owner is spawned");
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

const BIRD_COSTUMES: &str = "Well, specifically I'm after a couple of bird costumes.";

#[test]
fn the_fancy_dress_shop_makes_two_costumes() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_shop", 20);
        give(engine, &client, 0, "hunting_eagle_feather", 10);
        give(engine, &client, 1, "swamp_tar", 1);
        give(engine, &client, 2, "yellowdye", 1);
        give(engine, &client, 3, "coins", 50);
        let t = talk_fancy(engine, &mut client, &[BIRD_COSTUMES, "A giant eagle."]);
        says(
            &t,
            &[
                "Certainly. It'll also cost you 50 gold pieces.",
                "There we go; two eagle costumes. You should be the envy of the entire party with those.",
            ],
        );
        assert_eq!(held(engine, &client, "hunting_eagle_cape"), 2);
        assert_eq!(held(engine, &client, "hunting_fake_beak"), 2);
        assert_eq!(held(engine, &client, "hunting_eagle_feather"), 0);
        assert_eq!(held(engine, &client, "swamp_tar"), 0);
        assert_eq!(held(engine, &client, "yellowdye"), 0);
        assert_eq!(held(engine, &client, "coins"), 0);
        no_script_errors(engine, "shop");
    });
}

#[test]
fn the_fancy_dress_shop_lists_the_materials() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_shop2", 20);
        give(engine, &client, 0, "hunting_eagle_feather", 9);
        give(engine, &client, 3, "coins", 50);
        let t = talk_fancy(engine, &mut client, &[BIRD_COSTUMES, "A giant eagle."]);
        says(
            &t,
            &[
                "Very interesting. Unfortunately I don't have any giant eagle costumes in stock at the moment. Of course if I had the materials I could make them for you.",
            ],
        );
        assert_eq!(held(engine, &client, "hunting_eagle_cape"), 0);
        assert_eq!(held(engine, &client, "coins"), 50);
        no_script_errors(engine, "shop 2");
    });
}

#[test]
fn nickolaus_takes_the_disguise_from_a_wearer() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_disguise", 20);
        give(engine, &client, 0, "hunting_eagle_cape", 1);
        give(engine, &client, 1, "hunting_fake_beak", 1);
        wear(engine, &client, 0, "hunting_fake_beak");
        wear(engine, &client, 1, "hunting_eagle_cape");
        stand_by(engine, &mut client, 3, NICKOLAUS);
        let t = talk_nickolaus(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Hello Nickolaus, how are you getting on with your discoveries?",
                "What's this, a young hatchling? Oh no, I hope it doesn't think I'm its dinner!",
                "Wow, that really is a very convincing disguise. Have you got one for me too?",
                "Excellent, now there is no way the eagle will be able to tell me from one of its own. Now you run off, and I'll meet you back down at the camp site.",
            ],
        );
        assert_eq!(stage(engine, &client), 25);
        assert_eq!(held(engine, &client, "hunting_eagle_cape"), 0);
        assert_eq!(held(engine, &client, "hunting_fake_beak"), 0);
        no_script_errors(engine, "disguise");
    });
}

#[test]
fn nickolaus_takes_the_disguise_unworn() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_disguise2", 20);
        give(engine, &client, 0, "hunting_eagle_cape", 1);
        give(engine, &client, 1, "hunting_fake_beak", 1);
        stand_by(engine, &mut client, 3, NICKOLAUS);
        let t = talk_nickolaus(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Wonderfully thank you, although I am still having just a little trouble convincing them to let me leave. I don't suppose you've managed to get that disguise I asked for yet?",
                "Yes, I have one right here.",
            ],
        );
        assert_eq!(stage(engine, &client), 25);
        no_script_errors(engine, "disguise 2");
    });
}

#[test]
fn nickolaus_waits_for_the_disguise() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_disguise3", 20);
        stand_by(engine, &mut client, 3, NICKOLAUS);
        let t = talk_nickolaus(engine, &mut client, &[]);
        says(
            &t,
            &[
                "Wonderfully thank you, although I am still having just a little trouble convincing them to let me leave. I don't suppose you've managed to get that disguise I asked for yet?",
            ],
        );
        assert_eq!(stage(engine, &client), 20);
        no_script_errors(engine, "disguise 3");
    });
}

#[test]
fn nickolaus_after_the_disguise() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_disguise4", 25);
        stand_by(engine, &mut client, 3, NICKOLAUS);
        let t = talk_nickolaus(engine, &mut client, &[]);
        says(
            &t,
            &[
                "I've given you the disguise you needed, can we go now?",
                "Calm down. You must realize I can't leave just like that, this is far too amazing an opportunity. Just go down to the camp site and I'll meet you there.",
            ],
        );
        assert_eq!(stage(engine, &client), 25);
        no_script_errors(engine, "disguise 4");
    });
}

/// The path to the disguise as one chain: Charlie, books, metal feather, cave, shout, feathers,
/// the shop's costumes, the hand-over.
#[test]
fn the_player_path_reaches_the_disguise() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_chain", 0);
        talk(
            engine,
            &mut client,
            &["Ah, you sound like someone who needs a quest doing!"],
        );
        assert_eq!(stage(engine, &client), 5);

        stand_by(engine, &mut client, 0, BOOKS);
        op_loc1(engine, &mut client, "eaglepeak_books_multi", BOOKS);
        op_held(engine, &mut client, "hunting_book_of_birds");
        assert_eq!(stage(engine, &client), 10);

        stand_by(engine, &mut client, 0, OUTCROP);
        use_on(
            engine,
            &mut client,
            "eaglepeak_metal_feather",
            "eaglepeak_entrance_cave_multi",
            OUTCROP,
        );
        assert_eq!(stage(engine, &client), 15);
        op_loc1(
            engine,
            &mut client,
            "eaglepeak_entrance_cave_multi",
            OUTCROP,
        );
        settle(engine, &mut client, 4);
        assert_eq!(at(engine, &client).1, 3, "the cave is the nest's level");

        stand_by(engine, &mut client, 3, NICKOLAUS);
        talk_nickolaus(engine, &mut client, &["Oh, but I'd come to rescue you."]);
        assert_eq!(stage(engine, &client), 20);

        stand_by(engine, &mut client, 3, PILE);
        for _ in 0..10 {
            op_loc1(engine, &mut client, "eaglepeak_feather_pile", PILE);
        }
        assert_eq!(held(engine, &client, "hunting_eagle_feather"), 10);

        give(engine, &client, 20, "swamp_tar", 1);
        give(engine, &client, 21, "yellowdye", 1);
        give(engine, &client, 22, "coins", 50);
        talk_fancy(engine, &mut client, &[BIRD_COSTUMES, "A giant eagle."]);
        assert_eq!(held(engine, &client, "hunting_eagle_cape"), 2);
        assert_eq!(held(engine, &client, "hunting_fake_beak"), 2);

        stand_by(engine, &mut client, 3, NICKOLAUS);
        talk_nickolaus(engine, &mut client, &[]);
        assert_eq!(stage(engine, &client), 25);
        no_script_errors(engine, "chain");
    });
}

/// The bronze feather's room (l30_76, level 2): the script-spawned pedestal's tile (our pick) and the
/// four winches (cache 786's map).
const TRAP: (u16, u16) = (1973, 4913);
const WINCHES: [(&str, (u16, u16)); 4] = [
    ("eaglepeak_winch1", (1970, 4919)),
    ("eaglepeak_winch2", (1978, 4919)),
    ("eaglepeak_winch3", (1970, 4910)),
    ("eaglepeak_winch4", (1978, 4910)),
];
/// The Eagle door (l31_77 level 3, 19,19).
const DOOR: (u16, u16) = (2003, 4947);

#[test]
fn the_bronze_feather_and_the_eagle_door() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_bronze", 25);
        // The pedestal: the net trap lifts it; winches before that do nothing.
        stand_by(engine, &mut client, 2, TRAP);
        settle(engine, &mut client, 3);
        op_loc1(engine, &mut client, WINCHES[0].0, WINCHES[0].1);
        assert_eq!(
            varp(engine, &client, "eaglepeak") >> 26 & 15,
            0,
            "no winch before the trap"
        );
        op_loc1(engine, &mut client, "eaglepeak_net_trap_inactive", TRAP);
        settle(engine, &mut client, 8);
        assert_eq!(held(engine, &client, "eaglepeak_crystal_feather3"), 0);
        assert_eq!(
            varp(engine, &client, "eaglepeak") >> 6 & 1,
            1,
            "the net trap is up"
        );
        for (i, (loc, at)) in WINCHES.iter().enumerate() {
            stand_by(engine, &mut client, 2, *at);
            op_loc1(engine, &mut client, loc, *at);
            settle(engine, &mut client, 8);
            assert_eq!(
                varp(engine, &client, "eaglepeak") >> 26 & 15,
                (1 << (i + 1)) - 1
            );
        }
        // The pedestal has fallen: the bronze feather can be taken.
        stand_by(engine, &mut client, 2, TRAP);
        op_loc1(
            engine,
            &mut client,
            "eaglepeak_dungeon_pedestal_puzzle3",
            TRAP,
        );
        assert_eq!(
            held(engine, &client, "eaglepeak_crystal_feather3"),
            1,
            "the bronze feather"
        );
        no_script_errors(engine, "bronze");

        // The door: shut until all three feathers are in it.
        give(engine, &client, 1, "eaglepeak_crystal_feather1", 1);
        give(engine, &client, 2, "eaglepeak_crystal_feather2", 1);
        let (bx, bz) = beside(DOOR.0 + 2, 3, DOOR.1);
        engine.harness_telejump(client.pid, bx, 3, bz);
        settle(engine, &mut client, 3);
        let loc = id(engine, "loc", "eaglepeak_gate");
        let mut p = ClientPacket::new();
        p.p2_alt1(DOOR.1 as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(DOOR.0 as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        let t = converse(engine, &mut client, &[], 100);
        says(
            &t,
            &[
                "The door seems to be locked in place. There is an engraving of an eagle on the door. Three of the feathers illustrated in the engraving seem to be cut deeper than the others. It looks like they may once have contained some sort of decoration.",
            ],
        );
        assert!(at(engine, &client).0 >= DOOR.0, "the door stays shut");
        for f in [
            "eaglepeak_crystal_feather1",
            "eaglepeak_crystal_feather2",
            "eaglepeak_crystal_feather3",
        ] {
            use_on(engine, &mut client, f, "eaglepeak_gate", DOOR);
            assert_eq!(held(engine, &client, f), 0);
        }
        assert_eq!(varp(engine, &client, "eaglepeak2") >> 15 & 7, 7);
        op_loc1(engine, &mut client, "eaglepeak_gate", DOOR);
        assert!(
            at(engine, &client).0 < DOOR.0,
            "the open door lets the player through"
        );
        no_script_errors(engine, "door");
    });
}

/// The silver feather's room (l30_76, level 2; cache 786's map): the empty pedestal 27,9, the two
/// heaps that are not decoys (hunting_trail_spawn1 41,11 and spawn2 47,15), a decoy at 9,14 and the
/// opening 50,22.
const PEDESTAL2: (u16, u16) = (1947, 4873);
const HEAP1: (u16, u16) = (1961, 4875);
const HEAP2: (u16, u16) = (1967, 4879);
const DECOY: (u16, u16) = (1929, 4878);
const OPENING: (u16, u16) = (1970, 4886);

fn tracking(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "eaglepeak") >> 23 & 7
}

fn beat_kebbit(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) {
    use rs_pack::types::NpcStat;
    // Killed (one life point, defence 1: the test is the drop, not the dice); the player's life
    // stays full.
    {
        let stats = &mut engine
            .get_npc_mut(nid)
            .expect("eagles_peak.rs:849")
            .npc
            .stats
            .levels;
        stats[NpcStat::Hitpoints as usize] = 1;
        stats[NpcStat::Defence as usize] = 1;
    }
    for tick in 0..300 {
        if tick % 20 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        let p = engine
            .harness_player_mut(client.pid)
            .expect("eagles_peak.rs:857");
        rs_test::life::set(p, 99 * rs_test::life::SCALE);
        if tick % 6 == 0 && engine.get_npc(nid).is_some() {
            client.op_npc(2, nid);
        }
        engine.tick();
        client.packets();
        if npc(engine, client, "eaglepeak_uber_kebbit").is_none() {
            break;
        }
    }
    assert!(
        npc(engine, client, "eaglepeak_uber_kebbit").is_none(),
        "the kebbit is beaten"
    );
}

#[test]
fn the_silver_feather_trail_and_the_kebbit() {
    use rs_pack::types::NpcStat;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // Under Hunter 27 the trail is not seen: the pedestal starts nothing.
        let mut client = login_hunter(engine, "ep_silver_low", 25, 26);
        stand_by(engine, &mut client, 2, PEDESTAL2);
        op_loc1(
            engine,
            &mut client,
            "eaglepeak_dungeon_pedestal_puzzle2",
            PEDESTAL2,
        );
        assert_eq!(tracking(engine, &client), 0, "Hunter 26 sees no trail");

        let mut client = login(engine, "ep_silver", 25);
        stand_by(engine, &mut client, 2, HEAP1);
        op_loc1(engine, &mut client, "eaglepeak_hunting_trail_spawn1", HEAP1);
        assert_eq!(
            tracking(engine, &client),
            0,
            "a heap does nothing before the trail starts"
        );
        stand_by(engine, &mut client, 2, PEDESTAL2);
        op_loc1(
            engine,
            &mut client,
            "eaglepeak_dungeon_pedestal_puzzle2",
            PEDESTAL2,
        );
        assert_eq!(
            tracking(engine, &client),
            1,
            "the pedestal starts the trail"
        );
        // The footprints: each leg's pieces are placed in the room.
        for (segment, (x, z)) in [(1, (1951, 4873)), (2, (1963, 4876)), (3, (1968, 4881))] {
            let loc = id(engine, "loc", &format!("eaglpeak_trail_segment{segment}"));
            assert!(
                engine
                    .zones
                    .zone(x, 2, z)
                    .is_some_and(|zone| zone.get_loc(x, z, loc).is_some()),
                "segment {segment} at {x},{z}"
            );
        }
        // A decoy and the heap further along leave the trail where it is.
        stand_by(engine, &mut client, 2, DECOY);
        op_loc1(
            engine,
            &mut client,
            "eaglepeak_hunting_trail_spawn_dummy",
            DECOY,
        );
        stand_by(engine, &mut client, 2, HEAP2);
        op_loc1(engine, &mut client, "eaglepeak_hunting_trail_spawn2", HEAP2);
        assert_eq!(tracking(engine, &client), 1);
        stand_by(engine, &mut client, 2, HEAP1);
        op_loc1(engine, &mut client, "eaglepeak_hunting_trail_spawn1", HEAP1);
        assert_eq!(tracking(engine, &client), 2);
        stand_by(engine, &mut client, 2, HEAP2);
        op_loc1(engine, &mut client, "eaglepeak_hunting_trail_spawn2", HEAP2);
        assert_eq!(
            tracking(engine, &client),
            3,
            "the trail leads to the opening"
        );

        // The opening: a level 13 kebbit attacks.
        stand_by(engine, &mut client, 2, OPENING);
        // Looked for tick by tick: the player fights back and can beat it within a few ticks.
        let loc = id(engine, "loc", "eaglepeak_kebbit_cavemid");
        let mut p = ClientPacket::new();
        p.p2_alt1(OPENING.1 as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(OPENING.0 as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
        for _ in 0..8 {
            settle(engine, &mut client, 1);
            if npc(engine, &client, "eaglepeak_uber_kebbit").is_some() {
                break;
            }
        }
        let errors = engine.script_errors.take();
        let (nid, ..) = npc(engine, &client, "eaglepeak_uber_kebbit").unwrap_or_else(|| {
            panic!(
                "the kebbit comes out (player at {:?}, errors {errors:?})",
                at(engine, &client)
            )
        });
        assert_eq!(held(engine, &client, "eaglepeak_crystal_feather2"), 0);
        // 2011's kebbit: 400 life points, a strength for a max hit of 20.
        {
            let stats = &engine
                .get_npc(nid)
                .expect("eagles_peak.rs:969")
                .npc
                .stats
                .levels;
            assert_eq!(stats[NpcStat::Hitpoints as usize], 400);
            assert_eq!(stats[NpcStat::Strength as usize], 6);
        }
        beat_kebbit(engine, &mut client, nid);
        settle(engine, &mut client, 6);
        // Its silver feather lies where it fell, the killer's own drop.
        let mine = Some(rs_util::base37::to_userhash("ep_silver"));
        let feather = id(engine, "obj", "eaglepeak_crystal_feather2");
        let (px, plevel, pz) = at(engine, &client);
        let mut spot = None;
        for x in px.saturating_sub(8)..px + 8 {
            for z in pz.saturating_sub(8)..pz + 8 {
                if engine
                    .zones
                    .zone(x, plevel, z)
                    .is_some_and(|zone| zone.get_obj(x, z, feather, mine).is_some())
                {
                    spot = Some((x, z));
                }
            }
        }
        let (fx, fz) = spot.expect("the silver feather lies where the kebbit fell");
        let bones = id(engine, "obj", "bones");
        assert!(
            engine
                .zones
                .zone(fx, plevel, fz)
                .is_some_and(|zone| zone.get_obj(fx, fz, bones, mine).is_some()),
            "its bones"
        );
        // Fought once only: the opening brings no second kebbit, and gives the silver feather to
        // one who does not have it, once.
        for _ in 0..2 {
            stand_by(engine, &mut client, 2, OPENING);
            op_loc1(engine, &mut client, "eaglepeak_kebbit_cavemid", OPENING);
            assert!(
                npc(engine, &client, "eaglepeak_uber_kebbit").is_none(),
                "fought once"
            );
            assert_eq!(held(engine, &client, "eaglepeak_crystal_feather2"), 1);
        }
        no_script_errors(engine, "silver");
    });
}

/// The gold feather's room (l30_76, level 2; cache 786's map) and the reset lever (l31_77, level 3).
const DISPENSER: (u16, u16) = (1958, 4906);
const RESET_LEVER: (u16, u16) = (2022, 4981);
/// W's lever L1-L4 are levers 1, 3, 4, 2: lever 1 15,38; lever 3 23,47; lever 4 58,27; lever 2 5,51.
const LEVERS: [(&str, (u16, u16)); 4] = [
    ("eaglepeak_puzzle1_lever1", (1935, 4902)),
    ("eaglepeak_puzzle1_lever3", (1943, 4911)),
    ("eaglepeak_puzzle1_lever4", (1978, 4891)),
    ("eaglepeak_puzzle1_lever2", (1925, 4915)),
];
/// The room's gate bits 14-17 and mechanical bird bits 18-22.
fn gold_state(engine: &Engine, client: &HarnessClient) -> (i32, i32) {
    let v = varp(engine, client, "eaglepeak");
    (v >> 14 & 15, v >> 18 & 31)
}

fn pull(engine: &mut Engine, client: &mut HarnessClient, l: usize) {
    stand_by(engine, client, 2, LEVERS[l].1);
    op_loc1(engine, client, LEVERS[l].0, LEVERS[l].1);
}

#[test]
fn the_gold_room_seed_levers_and_reset() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_gold", 25);
        // Seven handfuls from the dispenser (W: at least six).
        stand_by(engine, &mut client, 2, DISPENSER);
        for _ in 0..7 {
            op_loc1(
                engine,
                &mut client,
                "eaglepeak_birdseed_dispenser",
                DISPENSER,
            );
        }
        assert_eq!(held(engine, &client, "eaglepeak_bird_seed"), 7);

        // Each lever N pulls down its own gate bit (the lever's multivar).
        for l in 0..4 {
            pull(engine, &mut client, l);
        }
        assert_eq!(gold_state(engine, &client), (0b1111, 0));
        // Push-up (op 2) puts lever 3's bit back.
        stand_by(engine, &mut client, 2, LEVERS[1].1);
        let lever = id(engine, "loc", LEVERS[1].0);
        client.op_loc(2, LEVERS[1].1.0, LEVERS[1].1.1, lever);
        settle(engine, &mut client, 8);
        assert_eq!(gold_state(engine, &client), (0b1011, 0));

        // The reset lever puts every gate and bird back.
        let (bx, bz) = beside(RESET_LEVER.0, 3, RESET_LEVER.1);
        engine.harness_telejump(client.pid, bx, 3, bz);
        settle(engine, &mut client, 3);
        op_loc1(engine, &mut client, "eaglepeak_reset_lever", RESET_LEVER);
        assert_eq!(gold_state(engine, &client), (0, 0));
        no_script_errors(engine, "gold");
    });
}

/// The guard eagle (npc 5133, size 3; l31_77 level 3, 23,26): south and north of it.
const EAGLE_SOUTH: (u16, u16) = (2008, 4953);
const EAGLE_NORTH: (u16, u16) = (2007, 4957);
/// The cave's ledge west of the nest (l31_77 level 3, 12,31), across the gap from Nickolaus.
const LEDGE: (u16, u16) = (1996, 4959);
/// Nickolaus at the camp (l36_54 14,47).
const CAMP: (u16, u16) = (2318, 3503);
/// The transport eagles: the hub's desert one (l31_77 level 3, 35,29) and Uzer's (l53_149 30,32).
const HUB_DESERT: (u16, u16) = (2019, 4957);
const UZER_DESERT: (u16, u16) = (3422, 9568);

fn jump(engine: &mut Engine, client: &mut HarnessClient, level: u8, (x, z): (u16, u16)) {
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

fn walk_past(engine: &mut Engine, client: &mut HarnessClient) {
    let (nid, ..) =
        npc(engine, client, "eaglepeak_eagle_guard").expect("the guard eagle is spawned");
    client.op_npc(1, nid);
    settle(engine, client, 10);
}

fn rope_on(engine: &mut Engine, client: &mut HarnessClient, eagle: &str) {
    let slot = slot_of(engine, client, "rope") as u16;
    let rope = id(engine, "obj", "rope") as TypeId;
    let (nid, ..) = npc(engine, client, eagle).expect("the eagle is spawned");
    client.op_npc_t(nid, BACKPACK, slot, rope);
    settle(engine, client, 10);
}

#[test]
fn the_guard_eagle_stops_a_bare_player() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_bare", 25);
        jump(engine, &mut client, 3, EAGLE_SOUTH);
        walk_past(engine, &mut client);
        assert!(
            at(engine, &client).2 < EAGLE_NORTH.1,
            "no way past without the costume"
        );
        no_script_errors(engine, "bare");
    });
}

#[test]
fn nickolaus_is_spoken_to_from_the_ledge() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_ledge", 15);
        jump(engine, &mut client, 3, LEDGE);
        talk_nickolaus(engine, &mut client, &["Oh, but I'd come to rescue you."]);
        assert_eq!(stage(engine, &client), 20, "shouted to across the gap");
        give(engine, &client, 0, "hunting_eagle_cape", 1);
        give(engine, &client, 1, "hunting_fake_beak", 1);
        jump(engine, &mut client, 3, LEDGE);
        let t = talk_nickolaus(engine, &mut client, &[]);
        says(
            &t,
            &["Well bring it over here then. It's not much use to me over there."],
        );
        assert_eq!(stage(engine, &client), 20);
        assert_eq!(held(engine, &client, "hunting_fake_beak"), 1);
        no_script_errors(engine, "ledge");
    });
}

#[test]
fn the_player_path_from_the_disguise_to_the_eagle_ride() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_finish", 25);
        give(engine, &client, 0, "hunting_eagle_cape", 1);
        give(engine, &client, 1, "hunting_fake_beak", 1);
        give(engine, &client, 2, "rope", 1);
        wear(engine, &client, 0, "hunting_fake_beak");
        wear(engine, &client, 1, "hunting_eagle_cape");

        jump(engine, &mut client, 3, EAGLE_SOUTH);
        // No ride before the quest is done.
        rope_on(engine, &mut client, "eaglepeak_eagle_todesert");
        assert_eq!(at(engine, &client).1, 3);
        assert!(at(engine, &client).0 < 3000);
        jump(engine, &mut client, 3, EAGLE_SOUTH);
        walk_past(engine, &mut client);
        assert_eq!(at(engine, &client), (EAGLE_NORTH.0, 3, EAGLE_NORTH.1));
        walk_past(engine, &mut client);
        assert_eq!(at(engine, &client), (EAGLE_SOUTH.0, 3, EAGLE_SOUTH.1));

        stand_by(engine, &mut client, 0, CAMP);
        let (nid, ..) =
            npc(engine, &client, "eaglepeak_nickolaus_campsite").expect("Nickolaus at the camp");
        talk_to(&mut client, nid);
        let t = converse(
            engine,
            &mut client,
            &[
                "Well I was originally sent to find you because of a ferret. Can you get me one at all?",
            ],
            400,
        );
        says(
            &t,
            &[
                "Hello again Nickolaus.",
                "I'll do better than that. I'll teach you how to capture one yourself.",
                "Ha ha, there you go! One gift-wrapped ferret ready for delivery.",
                "See, it's all just a matter of patience.",
            ],
        );
        assert_eq!(stage(engine, &client), 35);
        assert_eq!(held(engine, &client, "hunting_ferret"), 1);
        assert_eq!(held(engine, &client, "hunting_box_trap"), 1);

        let qp = varp(engine, &client, "qp");
        let xp = engine
            .harness_player(client.pid)
            .expect("eagles_peak.rs:1191")
            .stats
            .xp[HUNTER];
        stand_by(engine, &mut client, 0, CHARLIE);
        talk(engine, &mut client, &[]);
        settle(engine, &mut client, 5);
        assert_eq!(stage(engine, &client), 40);
        assert_eq!(varp(engine, &client, "qp") - qp, 2, "2 quest points");
        assert_eq!(
            engine
                .harness_player(client.pid)
                .expect("eagles_peak.rs:1198")
                .stats
                .xp[HUNTER]
                - xp,
            25000
        );
        assert_eq!(held(engine, &client, "hunting_box_trap"), 1);

        // Each hub eagle to its eyrie and the same eagle back.
        for (out, home, from, to) in [
            (
                "eaglepeak_eagle_todesert",
                "eaglepeak_eagle_desert",
                HUB_DESERT,
                UZER_DESERT,
            ),
            (
                "eaglepeak_eagle_tojungle",
                "eaglepeak_eagle_jungle",
                (2023, 4961),
                (2516, 9322),
            ),
            (
                "eaglepeak_eagle_topolar",
                "eaglepeak_eagle_polar",
                (2026, 4963),
                (2727, 10217),
            ),
        ] {
            stand_by(engine, &mut client, 3, from);
            for (eagle, level, end) in [(out, 0, to), (home, 3, from)] {
                rope_on(engine, &mut client, eagle);
                let (x, l, z) = at(engine, &client);
                assert!(
                    l == level && x.abs_diff(end.0) < 8 && z.abs_diff(end.1) < 8,
                    "{eagle}: {x},{l},{z}"
                );
                assert!(
                    !rsmod::is_flagged(x, z, l, 0x100 | 0x200000),
                    "{eagle} lands on a blocked tile"
                );
            }
        }
        assert_eq!(held(engine, &client, "rope"), 1);
        no_script_errors(engine, "finish path");
    });
}

/// Ticks until the player has stopped walking.
fn arrive(engine: &mut Engine, client: &mut HarnessClient) {
    for _ in 0..100 {
        let before = at(engine, client);
        settle(engine, client, 3);
        if at(engine, client) == before {
            return;
        }
    }
    panic!("still walking at {:?}", at(engine, client));
}

/// OPLOC1 from wherever the player stands: the player walks there.
fn walk_op(engine: &mut Engine, client: &mut HarnessClient, loc: &str, to: (u16, u16)) {
    op_loc1(engine, client, loc, to);
    arrive(engine, client);
}

fn walk_use(engine: &mut Engine, client: &mut HarnessClient, obj: &str, loc: &str, to: (u16, u16)) {
    use_on(engine, client, obj, loc, to);
    arrive(engine, client);
}

/// The dungeon map's four "Entrance" lights (l31_77 level 3): the surface's, and the gold, silver
/// and bronze rooms' tunnels.
const LIGHT_OUT: (u16, u16) = (1992, 4982);
const LIGHT_GOLD: (u16, u16) = (2023, 4981);
const LIGHT_SILVER: (u16, u16) = (1985, 4971);
const LIGHT_BRONZE: (u16, u16) = (1985, 4948);
/// Each room's Exit (l30_76 level 2).
const EXIT_GOLD: (u16, u16) = (1956, 4909);
const EXIT_SILVER: (u16, u16) = (1946, 4866);
const EXIT_BRONZE: (u16, u16) = (1973, 4906);

fn tunnel(engine: &mut Engine, client: &mut HarnessClient, loc: &str, to: (u16, u16), level: u8) {
    walk_op(engine, client, loc, to);
    assert_eq!(
        at(engine, client).1,
        level,
        "{loc} at {to:?}: {:?}",
        at(engine, client)
    );
}

const PEDESTAL1: (u16, u16) = (1928, 4907);

/// The gold room from its entrance to its exit, on foot: seed, then the levers and feeders in the
/// 2011 order until the golden feather can be taken.
fn gold_room(engine: &mut Engine, client: &mut HarnessClient) {
    for _ in 0..8 {
        walk_op(engine, client, "eaglepeak_birdseed_dispenser", DISPENSER);
    }
    assert_eq!(
        held(engine, client, "eaglepeak_bird_seed"),
        8,
        "seed at {:?}",
        at(engine, client)
    );
    walk_op(
        engine,
        client,
        "eaglepeak_dungeon_pedestal_puzzle1",
        PEDESTAL1,
    );
    assert_eq!(
        held(engine, client, "eaglepeak_crystal_feather1"),
        0,
        "out of reach at the start"
    );

    enum Step {
        Feed(&'static str, (u16, u16)),
        Lever(usize, u8),
    }
    use Step::{Feed, Lever};
    // (step, gate bits, bird bits after it)
    let steps = [
        (
            Feed("eaglepeak_bird_feeder2", (1947, 4898)),
            0b0000,
            0b00100,
        ),
        (Lever(0, 1), 0b0001, 0b00100),
        (Lever(1, 1), 0b0101, 0b00100),
        (
            Feed("eaglepeak_bird_feeder4", (1966, 4890)),
            0b0101,
            0b10100,
        ),
        (
            Feed("eaglepeak_bird_feeder3", (1962, 4894)),
            0b0101,
            0b11100,
        ),
        (Lever(2, 1), 0b1101, 0b11100),
        (Lever(1, 2), 0b1001, 0b11100),
        (
            Feed("eaglepeak_bird_feeder1", (1945, 4915)),
            0b1001,
            0b11101,
        ),
        (Lever(3, 1), 0b1011, 0b11101),
        (
            Feed("eaglepeak_bird_feeder2a", (1935, 4897)),
            0b1011,
            0b11001,
        ),
        (
            Feed("eaglepeak_bird_feeder2", (1947, 4898)),
            0b1011,
            0b11011,
        ),
    ];
    for (i, (step, gates, birds)) in steps.into_iter().enumerate() {
        match step {
            Feed(feeder, to) => walk_use(engine, client, "eaglepeak_bird_seed", feeder, to),
            Lever(l, op) => {
                let lever = id(engine, "loc", LEVERS[l].0);
                client.op_loc(op, LEVERS[l].1.0, LEVERS[l].1.1, lever);
                settle(engine, client, 8);
                arrive(engine, client);
            }
        }
        assert_eq!(
            gold_state(engine, client),
            (gates, birds),
            "step {i} at {:?}",
            at(engine, client)
        );
    }
    walk_op(
        engine,
        client,
        "eaglepeak_dungeon_pedestal_puzzle1",
        PEDESTAL1,
    );
    assert_eq!(
        held(engine, client, "eaglepeak_crystal_feather1"),
        1,
        "the golden feather, {:?}",
        at(engine, client)
    );
}

#[test]
fn the_gold_room_is_solved_on_foot() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_goldwalk", 25);
        jump(engine, &mut client, 3, (2022, 4982));
        tunnel(
            engine,
            &mut client,
            "di2_eagles_peak_entrance_light",
            LIGHT_GOLD,
            2,
        );
        gold_room(engine, &mut client);
        tunnel(
            engine,
            &mut client,
            "eaglepeak_puzzle1_exitmid",
            EXIT_GOLD,
            3,
        );
        no_script_errors(engine, "gold walk");
    });
}

/// OPHELD2 on a backpack item (Wear).
fn wear_held(engine: &mut Engine, client: &mut HarnessClient, obj: &str) {
    let slot = slot_of(engine, client, obj);
    let o = id(engine, "obj", obj);
    client.if_button(2, BACKPACK, slot as u16, o);
    settle(engine, client, 4);
}

/// Start to reward through real triggers, no stage set. Only the journeys over the world's surface
/// (zoo, camp, Varrock) are jumps; inside the peak the player walks.
#[test]
fn the_whole_quest_from_charlie_to_the_reward() {
    use rs_pack::types::NpcStat;
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ep_whole", 0);
        talk(
            engine,
            &mut client,
            &["Ah, you sound like someone who needs a quest doing!"],
        );
        eprintln!("whole quest: check 1, tick {}", engine.clock);
        assert_eq!(stage(engine, &client), 5);

        stand_by(engine, &mut client, 0, BOOKS);
        op_loc1(engine, &mut client, "eaglepeak_books_multi", BOOKS);
        op_held(engine, &mut client, "hunting_book_of_birds");
        eprintln!("whole quest: check 2, tick {}", engine.clock);
        assert_eq!(stage(engine, &client), 10);

        stand_by(engine, &mut client, 0, OUTCROP);
        walk_use(
            engine,
            &mut client,
            "eaglepeak_metal_feather",
            "eaglepeak_entrance_cave_multi",
            OUTCROP,
        );
        eprintln!("whole quest: check 3, tick {}", engine.clock);
        assert_eq!(stage(engine, &client), 15);
        walk_op(
            engine,
            &mut client,
            "eaglepeak_entrance_cave_multi",
            OUTCROP,
        );
        assert_eq!(at(engine, &client).1, 3, "into the cave");

        // He is out of sight from the cave's mouth: walk down to the ledge.
        client.move_gameclick(LEDGE.0, LEDGE.1);
        arrive(engine, &mut client);
        assert_eq!(at(engine, &client), (LEDGE.0, 3, LEDGE.1), "to the ledge");

        talk_nickolaus(engine, &mut client, &["Oh, but I'd come to rescue you."]);
        eprintln!("whole quest: check 4, tick {}", engine.clock);
        assert_eq!(
            stage(engine, &client),
            20,
            "shouted to from {:?}",
            at(engine, &client)
        );
        for _ in 0..10 {
            walk_op(engine, &mut client, "eaglepeak_feather_pile", PILE);
        }
        eprintln!("whole quest: check 5, tick {}", engine.clock);
        assert_eq!(
            held(engine, &client, "hunting_eagle_feather"),
            10,
            "feathers, {:?}",
            at(engine, &client)
        );
        tunnel(
            engine,
            &mut client,
            "di2_eagles_peak_entrance_light",
            LIGHT_OUT,
            0,
        );

        eprintln!("whole quest: costumes");
        give(engine, &client, 20, "swamp_tar", 1);
        give(engine, &client, 21, "yellowdye", 1);
        give(engine, &client, 22, "coins", 50);
        give(engine, &client, 23, "rope", 1);
        talk_fancy(engine, &mut client, &[BIRD_COSTUMES, "A giant eagle."]);
        assert_eq!(held(engine, &client, "hunting_eagle_cape"), 2);

        stand_by(engine, &mut client, 0, OUTCROP);
        walk_op(
            engine,
            &mut client,
            "eaglepeak_entrance_cave_multi",
            OUTCROP,
        );
        assert_eq!(at(engine, &client).1, 3, "into the cave again");

        eprintln!("whole quest: bronze");
        // Bronze: the net trap and the four winches.
        tunnel(
            engine,
            &mut client,
            "di2_eagles_peak_entrance_light",
            LIGHT_BRONZE,
            2,
        );
        walk_op(engine, &mut client, "eaglepeak_net_trap_inactive", TRAP);
        for (winch, to) in WINCHES {
            walk_op(engine, &mut client, winch, to);
            // The winch turns, and after the last one the pedestal falls.
            settle(engine, &mut client, 8);
        }
        walk_op(
            engine,
            &mut client,
            "eaglepeak_dungeon_pedestal_puzzle3",
            TRAP,
        );
        eprintln!("whole quest: check 6, tick {}", engine.clock);
        assert_eq!(
            held(engine, &client, "eaglepeak_crystal_feather3"),
            1,
            "bronze, {:?}",
            at(engine, &client)
        );
        tunnel(
            engine,
            &mut client,
            "eaglepeak_puzzle3_exitmid",
            EXIT_BRONZE,
            3,
        );

        eprintln!("whole quest: silver");
        // Silver: the trail and the kebbit.
        tunnel(
            engine,
            &mut client,
            "di2_eagles_peak_entrance_light",
            LIGHT_SILVER,
            2,
        );
        walk_op(
            engine,
            &mut client,
            "eaglepeak_dungeon_pedestal_puzzle2",
            PEDESTAL2,
        );
        walk_op(engine, &mut client, "eaglepeak_hunting_trail_spawn1", HEAP1);
        walk_op(engine, &mut client, "eaglepeak_hunting_trail_spawn2", HEAP2);
        eprintln!("whole quest: check 7, tick {}", engine.clock);
        assert_eq!(
            tracking(engine, &client),
            3,
            "the trail, {:?}",
            at(engine, &client)
        );
        let loc = id(engine, "loc", "eaglepeak_kebbit_cavemid");
        client.op_loc(1, OPENING.0, OPENING.1, loc);
        for _ in 0..80 {
            settle(engine, &mut client, 1);
            if npc(engine, &client, "eaglepeak_uber_kebbit").is_some() {
                break;
            }
        }
        let (nid, ..) =
            npc(engine, &client, "eaglepeak_uber_kebbit").expect("the kebbit comes out");
        eprintln!("whole quest: check 8, tick {}", engine.clock);
        assert_eq!(
            engine
                .get_npc(nid)
                .expect("eagles_peak.rs:1562")
                .npc
                .stats
                .levels[NpcStat::Hitpoints as usize],
            400
        );
        beat_kebbit(engine, &mut client, nid);
        settle(engine, &mut client, 6);
        walk_op(engine, &mut client, "eaglepeak_kebbit_cavemid", OPENING);
        eprintln!("whole quest: check 9, tick {}", engine.clock);
        assert_eq!(
            held(engine, &client, "eaglepeak_crystal_feather2"),
            1,
            "silver, {:?}",
            at(engine, &client)
        );
        tunnel(
            engine,
            &mut client,
            "eaglepeak_puzzle2_exitmid",
            EXIT_SILVER,
            3,
        );

        eprintln!("whole quest: gold");
        // Gold.
        tunnel(
            engine,
            &mut client,
            "di2_eagles_peak_entrance_light",
            LIGHT_GOLD,
            2,
        );
        gold_room(engine, &mut client);
        tunnel(
            engine,
            &mut client,
            "eaglepeak_puzzle1_exitmid",
            EXIT_GOLD,
            3,
        );

        eprintln!("whole quest: door");
        // The three feathers open the Eagle door.
        for f in [
            "eaglepeak_crystal_feather1",
            "eaglepeak_crystal_feather2",
            "eaglepeak_crystal_feather3",
        ] {
            walk_use(engine, &mut client, f, "eaglepeak_gate", DOOR);
            assert_eq!(
                held(engine, &client, f),
                0,
                "{f} into the door from {:?}",
                at(engine, &client)
            );
        }
        // The main cave is west of the door, the eagle's side east of it.
        assert!(
            at(engine, &client).0 < DOOR.0,
            "before the door, {:?}",
            at(engine, &client)
        );
        walk_op(engine, &mut client, "eaglepeak_gate", DOOR);
        assert_eq!(at(engine, &client), (DOOR.0, 3, DOOR.1), "through the door");

        eprintln!("whole quest: eagle");
        // Past the guard eagle in the costume, and Nickolaus gets his.
        wear_held(engine, &mut client, "hunting_fake_beak");
        wear_held(engine, &mut client, "hunting_eagle_cape");
        walk_past(engine, &mut client);
        arrive(engine, &mut client);
        eprintln!("whole quest: check 10, tick {}", engine.clock);
        assert_eq!(
            at(engine, &client),
            (EAGLE_NORTH.0, 3, EAGLE_NORTH.1),
            "past the eagle"
        );
        talk_nickolaus(engine, &mut client, &[]);
        eprintln!("whole quest: check 11, tick {}", engine.clock);
        assert_eq!(stage(engine, &client), 25);
        walk_past(engine, &mut client);
        arrive(engine, &mut client);

        stand_by(engine, &mut client, 0, CAMP);
        let (nid, ..) =
            npc(engine, &client, "eaglepeak_nickolaus_campsite").expect("Nickolaus at the camp");
        talk_to(&mut client, nid);
        converse(
            engine,
            &mut client,
            &[
                "Well I was originally sent to find you because of a ferret. Can you get me one at all?",
            ],
            400,
        );
        eprintln!("whole quest: check 12, tick {}", engine.clock);
        assert_eq!(stage(engine, &client), 35);
        assert_eq!(held(engine, &client, "hunting_ferret"), 1);

        let qp = varp(engine, &client, "qp");
        let xp = engine
            .harness_player(client.pid)
            .expect("eagles_peak.rs:1651")
            .stats
            .xp[HUNTER];
        stand_by(engine, &mut client, 0, CHARLIE);
        talk(engine, &mut client, &[]);
        settle(engine, &mut client, 5);
        eprintln!("whole quest: check 13, tick {}", engine.clock);
        assert_eq!(stage(engine, &client), 40);
        assert_eq!(varp(engine, &client, "qp") - qp, 2, "2 quest points");
        eprintln!("whole quest: check 14, tick {}", engine.clock);
        assert_eq!(
            engine
                .harness_player(client.pid)
                .expect("eagles_peak.rs:1658")
                .stats
                .xp[HUNTER]
                - xp,
            25000
        );
        no_script_errors(engine, "whole quest");
    });
}

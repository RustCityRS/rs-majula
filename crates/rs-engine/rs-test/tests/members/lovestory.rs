//! Love Story (`quests/quest_lovestory`): Mabel, the hay bale maze, the twig and
//! Zenevivia's challenge. Dialogue: 2011-02-13 recording (YouTube DngGXNyIAvs) and the
//! RuneScape wiki transcript (2020); journal: the wiki's quest journal page (2025).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_test::world;
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// The barn's map square, 49_51.
const BASE: (u16, u16) = (3136, 3264);
const ROW: u16 = 168;
const STATS: [usize; 4] = [6, 12, 13, 22]; // magic, crafting, smithing, construction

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
    var(engine, client, "lovestory") & 0xff
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, qualified: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    if qualified {
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in STATS {
            player.stats.levels[stat] = 99;
            player.stats.base_levels[stat] = 99;
        }
        // Swan Song (varbit swansong, bits 0..8) and Sir Amik Varze's part of Recipe for
        // Disaster (varbit chickenquest, bits 19..25) done, as the cache quest asks.
        set_var(engine, &client, "swansong_quest", 200);
        set_var(engine, &client, "varplayer_684", 20 << 19);
    }
    client
}

fn no_errors(engine: &mut Engine, when: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors ({when}): {errors:?}");
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let bag = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    (0..28)
        .find(|&slot| bag.has_at(slot, o))
        .unwrap_or_else(|| panic!("{name} is held"))
}

fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u8, u16)> {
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
        .collect()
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

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, ..) = npcs(engine, npc)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    world::meet(engine, client.pid, nid);
    settle(engine, client, 2);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

/// Talks Mabel to the quest window and presses Yes.
fn accept(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let t = talk(
        engine,
        client,
        "love_mabel_multi",
        &["Can you tell me what's wrong?"],
    );
    says(
        &t,
        &[
            "Oh dear, oh dear, oh dear. It's lost! I'll never see it again!",
            "Can you tell me what's wrong? Maybe I could help you.",
            "Oh, could you? Thank you!",
        ],
    );
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(178),
        "the quest-start window; {:?}",
        t.texts
    );
    assert_eq!(stage(engine, client), 0, "not started before Yes");
    client.if_button(1, com("quest_intro:startyes_layer"), 0xFFFF, TypeId::NULL);
    let t = converse(engine, client, choices, 100);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    t
}

/// The quest list row's journal, colour tags taken off, joined by spaces.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.if_button(1, com("questlist_v4:quests"), ROW, TypeId::NULL);
    let mut plain = String::new();
    let mut tag = false;
    for _ in 0..3 {
        engine.tick();
        for (_, text) in settexts(&client.packets()) {
            for ch in text.chars() {
                match ch {
                    '<' => tag = true,
                    '>' => tag = false,
                    _ if !tag => plain.push(ch),
                    _ => {}
                }
            }
            plain.push(' ');
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has(journal: &str, line: &str) {
    assert!(journal.contains(line), "journal has {line:?}: {journal:?}");
}

/// The tile of square 49_51's local tile (lx, lz) for a player in the loft's copy, who
/// arrived at local (5, 41).
struct Loft {
    x: u16,
    z: u16,
}

impl Loft {
    fn at(&self, lx: u16, lz: u16) -> (u16, u16) {
        (self.x + lx - 5, self.z + lz - 41)
    }

    fn bale(&self, engine: &Engine, lx: u16, lz: u16) -> Option<Nid> {
        let (x, z) = self.at(lx, lz);
        npcs(engine, "hay_bale")
            .into_iter()
            .find(|&(_, nx, ny, nz)| (nx, ny, nz) == (x, 1, z))
            .map(|(nid, ..)| nid)
    }

    /// Stands at `from` and pushes the bale on the `to` side of it.
    fn push(
        &self,
        engine: &mut Engine,
        client: &mut HarnessClient,
        from: (u16, u16),
        to: (u16, u16),
    ) -> Conversation {
        let (x, z) = self.at(from.0, from.1);
        engine.harness_telejump(client.pid, x, 1, z);
        settle(engine, client, 2);
        let nid = self
            .bale(engine, to.0, to.1)
            .unwrap_or_else(|| panic!("a hay bale at {to:?}"));
        client.op_npc(1, nid);
        converse(engine, client, &[], 8)
    }
}

fn take_ring(engine: &mut Engine, client: &mut HarnessClient, loft: &Loft) -> Conversation {
    let (x, z) = loft.at(2, 35);
    let ring = id(engine, "obj", "love_ring");
    client.op_obj(3, x, z, ring);
    converse(engine, client, &[], 20)
}

const FIRST_PUSH: &str =
    "Mmph! I reckon I can push two of these, if I try, but I won't be able to shove three at once.";
const THREE: &str = "You can't slide more than two hay bales at once.";

#[test]
fn lovestory_needs_its_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "love_unready", false);
        accept(engine, &mut client, &[]);
        assert_eq!(stage(engine, &client), 0, "not without the requirements");
        no_errors(engine, "unready");
    });
}

#[test]
fn lovestory_from_mabel_to_the_challenge() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "love_maze", true);

        let t = accept(
            engine,
            &mut client,
            &[
                "Can't you get it yourself?",
                "What's in it for me?",
                "Okay, off I go.",
            ],
        );
        says(
            &t,
            &[
                "It's my ring, my precious ring.",
                "G-g-get it myself?",
                "No, I'm too distraught. Please help me!",
                "Oh, I promise you'll be rewarded.",
            ],
        );
        assert_eq!(stage(engine, &client), 5);
        let j = journal(engine, &mut client);
        has(
            &j,
            "At a barn north-east of Draynor Village, I met a young woman called Mabel.",
        );
        has(&j, "I must search the barn to find Mabel's ring.");
        no_errors(engine, "start");

        // Up the ladder into the player's own copy of the loft.
        engine.harness_telejump(client.pid, BASE.0 + 5, 0, BASE.1 + 41);
        settle(engine, &mut client, 3);
        let ladder = id(engine, "loc", "ladder_52833");
        client.op_loc(1, BASE.0 + 4, BASE.1 + 41, ladder);
        settle(engine, &mut client, 8);
        let (x, level, z) = at(engine, &client);
        assert_eq!(level, 1);
        assert_ne!((x, z), (BASE.0 + 5, BASE.1 + 41), "in the loft's copy");
        let loft = Loft { x, z };
        assert!(loft.bale(engine, 5, 40).is_some(), "the bales are laid out");

        // Three in a row do not move.
        let t = loft.push(engine, &mut client, (5, 41), (5, 40));
        assert!(t.messages.iter().any(|m| m == THREE), "{:?}", t.messages);
        assert!(loft.bale(engine, 5, 40).is_some());

        // The wiki walkthrough of 2011-05-30: (stand, bale, where the far bale lands).
        let pushes = [
            ((5, 42), (4, 42), (3, 42)),
            ((4, 42), (3, 42), (2, 42)),
            ((3, 42), (3, 41), (3, 39)),
            ((3, 41), (3, 40), (3, 38)),
            ((4, 40), (4, 39), (4, 37)),
            ((4, 39), (3, 39), (2, 39)),
            ((3, 39), (3, 38), (3, 36)),
        ];
        for (i, &(from, bale, lands)) in pushes.iter().enumerate() {
            if i == 6 {
                take_ring(engine, &mut client, &loft);
                assert_eq!(
                    held(engine, &client, "love_ring"),
                    0,
                    "the bales block the way"
                );
                assert_eq!(stage(engine, &client), 5);
            }
            let t = loft.push(engine, &mut client, from, bale);
            assert!(
                loft.bale(engine, lands.0, lands.1).is_some(),
                "push {i} lands"
            );
            assert!(
                loft.bale(engine, bale.0, bale.1).is_none(),
                "push {i} moves"
            );
            let (px, pz) = loft.at(bale.0, bale.1);
            assert_eq!(at(engine, &client), (px, 1, pz), "push {i} steps after it");
            assert_eq!(t.said(FIRST_PUSH), i == 0, "push {i}: {:?}", t.texts);
        }
        no_errors(engine, "maze");

        let t = take_ring(engine, &mut client, &loft);
        assert_eq!(held(engine, &client, "love_ring"), 1, "{:?}", t.messages);
        says(
            &t,
            &["As you take the ring, you hear some explosions from outside the barn."],
        );
        assert_eq!(stage(engine, &client), 10);
        let j = journal(engine, &mut client);
        has(
            &j,
            "I found Mabel's ring in the hayloft, behind a load of hay.",
        );

        // Back down.
        let (x, z) = loft.at(5, 41);
        engine.harness_telejump(client.pid, x, 1, z);
        settle(engine, &mut client, 2);
        let (x, z) = loft.at(4, 41);
        let down = id(engine, "loc", "ladder_52834");
        client.op_loc(1, x, z, down);
        settle(engine, &mut client, 8);
        let (x, level, z) = at(engine, &client);
        assert_eq!(level, 0);
        assert!(
            x.abs_diff(BASE.0 + 5) <= 2 && z.abs_diff(BASE.1 + 41) <= 2,
            "in the barn: {x} {z}"
        );

        // Zenevivia takes the ring and asks for a twig.
        let t = talk(
            engine,
            &mut client,
            "love_zenevivia_barn_multi",
            &[
                "What's happened to Mabel?",
                "Are you going to give",
                "What do you want me to do?",
                "Why do you want a twig?",
                "Okay, off I go.",
            ],
        );
        says(
            &t,
            &[
                "returns with the lost ring of Mabel",
                "Uh..you just took Mabel's ring off me.",
                "I'm Zenevivia.",
                "she's now hiding in that sack",
                "You really care about that silly girl's ring, don't you?",
                "Inside one of these hay bales is a twig.",
                "That sounds exciting.",
            ],
        );
        assert_eq!(held(engine, &client, "love_ring"), 0);
        assert_eq!(stage(engine, &client), 15);
        let j = journal(engine, &mut client);
        has(
            &j,
            "However, a strange woman called Zenevivia has taken it.",
        );
        has(
            &j,
            "She wants me to fetch her a twig from a haystack, so I must search the hay.",
        );

        let sack = id(engine, "loc", "love_sack");
        engine.harness_telejump(client.pid, BASE.0 + 8, 0, BASE.1 + 38);
        settle(engine, &mut client, 2);
        client.op_loc(1, BASE.0 + 8, BASE.1 + 39, sack);
        let t = converse(engine, &mut client, &[], 40);
        says(
            &t,
            &[
                "P-p-please leave me alone.",
                "until you've sorted out that scary old woman.",
            ],
        );

        let t = talk(engine, &mut client, "love_zenevivia_barn_multi", &[]);
        says(
            &t,
            &[
                "Have you managed to get me a twig from the hay yet?",
                "Go search the hay.",
            ],
        );

        engine.harness_telejump(client.pid, BASE.0 + 3, 0, BASE.1 + 40);
        settle(engine, &mut client, 2);
        let hay = id(engine, "loc", "hay_bale_36892");
        client.op_loc(1, BASE.0 + 3, BASE.1 + 41, hay);
        let t = converse(engine, &mut client, &[], 20);
        says(
            &t,
            &["You find a twig without much difficulty and take it."],
        );
        assert_eq!(held(engine, &client, "love_stick"), 1, "{:?}", t.messages);
        has(
            &journal(engine, &mut client),
            "I found a twig that I can give to Zenevivia.",
        );

        let t = talk(engine, &mut client, "love_zenevivia_barn_multi", &[]);
        says(&t, &["Yes, I have it here."]);
        assert_eq!(held(engine, &client, "love_stick"), 0);
        assert_eq!(stage(engine, &client), 20);
        has(
            &journal(engine, &mut client),
            "Zenevivia accepted the twig but did not return Mabel's ring to me.",
        );
        no_errors(engine, "twig");

        // Asking for a reward sets her off, and she challenges the player.
        let t = talk(
            engine,
            &mut client,
            "love_zenevivia_barn_multi",
            &[
                "Are you going to reward me?",
                "You're wrong about me.",
                "Where will we find you?",
                "Alright, I accept.",
            ],
        );
        says(
            &t,
            &[
                "I got the twig you wanted.",
                "Bah, you adventurers make me sick!",
                "The Wise Old Man of Draynor Village?",
                "Challenge us?",
                "He won't have forgotten that.",
                "I'll be ready for you!",
            ],
        );
        assert!(
            t.messages.iter().any(|m| m == "Zenevivia teleports away."),
            "{:?}",
            t.messages
        );
        assert_eq!(stage(engine, &client), 40);
        let j = journal(engine, &mut client);
        has(
            &j,
            "Zenevivia has revealed that she despises adventurers, such as me.",
        );
        has(
            &j,
            "She wants to fight me and the Wise Old Man together, and she expects to kill us both.",
        );
        no_errors(engine, "challenge");
    });
}

/// Telejumps in short hops, so the Wise Old Man following is not left behind.
fn hop(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) {
    let step = |from: u16, to: u16| {
        if to > from {
            from + (to - from).min(10)
        } else {
            from - (from - to).min(10)
        }
    };
    loop {
        let (x, _, z) = at(engine, client);
        if (x, z) == to {
            return;
        }
        engine.harness_telejump(client.pid, step(x, to.0), 0, step(z, to.1));
        settle(engine, client, 2);
    }
}

fn drag_tile(engine: &mut Engine, client: &mut HarnessClient, half: u8, value: u8, cell: u16) {
    let side = ["l", "r", "b"][usize::from(value) - 1];
    client.if_button_d(
        com(&format!("love_puzzle:source_{half}_{side}")),
        0xFFFF,
        TypeId::NULL,
        com(&format!("love_puzzle:grid{half}")),
        cell,
        TypeId::NULL,
    );
    settle(engine, client, 2);
}

#[test]
fn lovestory_from_the_wise_old_man_to_the_modified_tablet() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = login(engine, "lovestorywom", true);
        set_var(engine, &client, "lovestory", 40);

        let t = talk(engine, &mut client, "wom_multi", &[]);
        says(
            &t,
            &[
                "A woman called Zenevivia wishes to challenge us.",
                "Ah, but she was the love of my life.",
                "Meet me outside when you're ready to walk to Rimmington.",
            ],
        );
        assert_eq!(stage(engine, &client), 45);
        let j = journal(engine, &mut client);
        has(
            &j,
            "I've got to join forces with the Wise Old Man of Draynor Village.",
        );
        has(
            &j,
            "I must collect him frou outside his house in Draynor Village",
        );
        no_errors(engine, "Wise Old Man");

        // He walks with the player; a long teleport leaves him to wait outside again.
        let t = talk(
            engine,
            &mut client,
            "love_wom_outsidehouse",
            &["No, not at the moment."],
        );
        says(&t, &["Are you ready to go to Rimmington?", "As you wish"]);
        assert!(npcs(engine, "love_wom_walktorimmington").is_empty());
        talk(
            engine,
            &mut client,
            "love_wom_outsidehouse",
            &["Yes, let's go."],
        );
        assert_eq!(npcs(engine, "love_wom_walktorimmington").len(), 1);
        let t = talk(
            engine,
            &mut client,
            "love_wom_walktorimmington",
            &["Where are we going?"],
        );
        says(
            &t,
            &[
                "Ah, it's good to get out in the fresh air.",
                "To Rimmington!",
            ],
        );
        engine.harness_telejump(client.pid, 3222, 0, 3218);
        settle(engine, &mut client, 3);
        assert!(npcs(engine, "love_wom_walktorimmington").is_empty());
        talk(
            engine,
            &mut client,
            "love_wom_outsidehouse",
            &["Yes, let's go."],
        );
        assert_eq!(npcs(engine, "love_wom_walktorimmington").len(), 1);

        // At the portal he finds the way shut.
        hop(engine, &mut client, (2954, 3222));
        let t = converse(engine, &mut client, &[], 200);
        says(
            &t,
            &[
                "She hasn't reconnected the house to the teleportation matrix.",
                "Fetch a chisel.",
            ],
        );
        assert!(npcs(engine, "love_wom_walktorimmington").is_empty());
        assert_eq!(stage(engine, &client), 60);
        has(
            &journal(engine, &mut client),
            "trying to find a way into his old house via the Rimmington portal.",
        );
        no_errors(engine, "portal");

        // A hundred tablets in Hengel and Anja's house; no chisel yet.
        let t = talk(engine, &mut client, "love_wom_rimmingtonhouse", &[]);
        says(
            &t,
            &[
                "Now, I'll give you some teleport tablets.",
                "The Wise Old Man hands you 100 teleportation tablets.",
                "This is the house of my friends Hengel and Anja.",
                "Now, listen carefully.",
            ],
        );
        assert_eq!(held(engine, &client, "poh_tablet_teleporttohouse"), 100);
        assert_eq!(held(engine, &client, "love_tablet_chipped"), 0);
        assert_eq!(stage(engine, &client), 62);
        has(
            &journal(engine, &mut client),
            "He gave me 100 teleportation tablets.",
        );

        give(engine, &client, 27, "chisel");
        let t = talk(engine, &mut client, "love_wom_rimmingtonhouse", &[]);
        says(
            &t,
            &[
                "You chip the tablet and reach the spell inside.",
                "Open it up now",
            ],
        );
        assert_eq!(held(engine, &client, "poh_tablet_teleporttohouse"), 99);
        assert_eq!(held(engine, &client, "love_tablet_chipped"), 1);
        assert_eq!(stage(engine, &client), 63);
        no_errors(engine, "chipping");

        // Once taught, the chisel chips more.
        let chisel = id(engine, "obj", "chisel");
        let tablet = id(engine, "obj", "poh_tablet_teleporttohouse");
        client.if_button_t(
            com("inventory:inv"),
            slot_of(engine, &client, "chisel"),
            chisel,
            com("inventory:inv"),
            slot_of(engine, &client, "poh_tablet_teleporttohouse"),
            tablet,
        );
        settle(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "love_tablet_chipped"), 2);
        assert_eq!(held(engine, &client, "poh_tablet_teleporttohouse"), 98);

        // Open the tablet and lay a solution: half, tile (1 left, 2 right, 3 both), cell.
        let chipped = id(engine, "obj", "love_tablet_chipped");
        let slot = slot_of(engine, &client, "love_tablet_chipped");
        client.if_button(1, com("inventory:inv"), slot, chipped);
        settle(engine, &mut client, 3);
        let solution: [(u8, u8, u16); 15] = [
            (1, 1, 0),
            (1, 2, 1),
            (1, 2, 4),
            (1, 3, 8),
            (1, 1, 13),
            (1, 1, 18),
            (1, 3, 24),
            (2, 2, 4),
            (2, 2, 11),
            (2, 2, 17),
            (2, 1, 21),
            (2, 1, 23),
            (2, 3, 24),
            (2, 3, 25),
            (2, 2, 27),
        ];
        for &(half, value, cell) in &solution[..14] {
            drag_tile(engine, &mut client, half, value, cell);
        }
        // A tile taken off and put back.
        client.if_button(1, com("love_puzzle:grid1"), 0, TypeId::NULL);
        settle(engine, &mut client, 2);
        drag_tile(engine, &mut client, 1, 1, 0);
        assert_eq!(stage(engine, &client), 63, "not solved with a tile missing");
        let (half, value, cell) = solution[14];
        drag_tile(engine, &mut client, half, value, cell);
        let t = converse(engine, &mut client, &[], 40);
        says(
            &t,
            &[
                "There, that wasn't too hard.",
                "If you stand next to me and break the tablet",
            ],
        );
        assert_eq!(held(engine, &client, "love_tablet_complete"), 1);
        assert_eq!(held(engine, &client, "love_tablet_chipped"), 1);
        assert_eq!(stage(engine, &client), 64);
        has(
            &journal(engine, &mut client),
            "I've managed to modify the spell",
        );
        no_errors(engine, "puzzle");
    });
}

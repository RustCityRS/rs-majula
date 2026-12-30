//! Shilo Village at 647 (`quests/quest_zombiequeen`; Mosol Rei in `areas/area_shilo`): 289's quest.
//! Mosol Rei's talk and the Wampum belt follow rs-majula-spec 647/quests/shilo_village.toml
//! (wiki revid 553209): the six statements in order end with the belt handed over.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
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

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .expect("logged in")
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
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in with the quest at `stage`.
fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    let v = id(engine, "varp", "zombiequeen");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(stage));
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
    // The Shilo undead around Mosol Rei are aggressive and a hit ends the dialogue script: stop
    // them hunting before the player arrives (hunt_range 0 means the hunt pass skips them).
    world::calm(engine, x, z, 12);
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
        assert!(
            t.said(line),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

#[test]
fn mosol_rei_hands_over_the_wampum_belt() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "shilo_helper", 0);
        set_var(engine, &client, "junglepotion", 12);
        assert_eq!(held(engine, &client, "mosol_wampum_belt"), 0);
        let t = talk(
            engine,
            &mut client,
            "mosol_rei",
            &[
                "Why do I need to run?",
                "Rashiliyia? Who is she?",
                "What can we do?",
                "I'll go to see the Shaman.",
                "Yes, I'm sure and I'll take the Wampum belt to Trufitus.",
            ],
        );
        says(
            &t,
            &[
                "Run! Run for your life! Save yourself! I'll keep them back as long as I can...",
                "Your very life is in danger. Rashiliyia has returned and we are all doomed.",
                "I would be very grateful if you did. Here take this...",
            ],
        );
        assert_eq!(held(engine, &client, "mosol_wampum_belt"), 1);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

const BACKPACK: i32 = 149 << 16;

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    let player = engine.harness_player(client.pid).expect("logged in");
    player.vars.get(v.g2()).as_int()
}

fn varbit(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let bit = engine.cache.varpbits.get_by_debugname(name).expect(name);
    let player = engine.harness_player(client.pid).expect("logged in");
    let v = player.vars.get(bit.basevar).as_int();
    let mask = (1i64 << (bit.end_bit - bit.start_bit + 1)) - 1;
    ((v >> bit.start_bit) as i64 & mask) as i32
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine
        .harness_player(client.pid)
        .expect("logged in")
        .pathing
        .coord;
    (c.x(), c.z())
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let o = id(engine, "obj", name);
    let player = engine.harness_player(client.pid).expect("logged in");
    let backpack = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| backpack.get(s).is_some_and(|i| i.obj == o))
        .unwrap_or_else(|| panic!("{name} is carried"))
}

/// An item whose own source is outside the quest, put in the first free slot.
fn give(engine: &mut Engine, client: &HarnessClient, name: &str) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let o = id(engine, "obj", name);
    let backpack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    let free = (0..28)
        .find(|&s| backpack.get(s).is_none())
        .expect("a free slot");
    backpack.set(free, o, 1);
}

/// The chat boxes and menus a player answers.
const BOXES: &[u16] = &[
    64, 65, 66, 67, 131, 210, 211, 212, 213, 214, 228, 230, 232, 234, 241, 242, 243, 244, 519,
];

/// A client's keepalive: the engine logs out a player it has not heard from for 100 ticks.
fn keepalive(client: &mut HarnessClient) {
    client.send(ClientProt::NoTimeout, &[]);
}

/// Ticks, answering every box and menu, until `done`.
fn until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    what: &str,
    choices: &[&str],
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) -> Conversation {
    // Wait for a box. Some actions open none: they are over once `done` holds and the player has
    // stood still a while, long before a door or loc they changed goes back.
    keepalive(client);
    let mut talk = Conversation::default();
    let (mut last, mut still) = (at(engine, client), 0);
    for tick in 0..150 {
        let player = engine.harness_player(client.pid).expect("logged in");
        if BOXES.iter().any(|&i| player.is_interface_open(i)) {
            keepalive(client);
            talk = converse(engine, client, choices, 90);
            break;
        }
        if still >= 10 && done(engine, client) {
            break;
        }
        if tick % 50 == 49 {
            keepalive(client);
        }
        engine.tick();
        let now = at(engine, client);
        still = if now == last { still + 1 } else { 0 };
        last = now;
    }
    keepalive(client);
    assert!(talk.unanswered.is_none(), "{what}: {:?}", talk.unanswered);
    for _ in 0..40 {
        if done(engine, client) {
            return talk;
        }
        engine.tick();
    }
    client.packets();
    assert!(
        done(engine, client),
        "{what}: at {:?}, stage {}, {:?} (chat {:?})",
        at(engine, client),
        varp(engine, client, "zombiequeen"),
        talk.texts,
        talk.messages
    );
    talk
}

/// Stands beside (x, z), a long journey the quest does not need.
fn go(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) {
    world::calm(engine, x, z, 6);
    let (sx, sz) = beside(x, 0, z);
    engine.harness_telejump(client.pid, sx, 0, sz);
    settle(engine, client, 3);
}

/// Walks to (x, z) with the client's own clicks.
fn walk(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) {
    client.move_gameclick(x, z);
    for tick in 0..300 {
        engine.tick();
        if at(engine, client) == (x, z) {
            client.packets();
            return;
        }
        if tick % 20 == 19 {
            client.move_gameclick(x, z);
        }
    }
    panic!("walk to {x}, {z}: stopped at {:?}", at(engine, client));
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    let found = engine.cache.locs.get_by_debugname(name);
    found.unwrap_or_else(|| panic!("no loc {name}")).id
}

fn click_loc(engine: &Engine, client: &mut HarnessClient, op: u8, x: u16, z: u16, name: &str) {
    client.packets();
    client.op_loc(op, x, z, loc(engine, name));
}

fn use_on_loc(engine: &Engine, client: &mut HarnessClient, item: &str, x: u16, z: u16, name: &str) {
    let (slot, o) = (slot_of(engine, client, item), id(engine, "obj", item));
    client.packets();
    client.op_loc_t(x, z, loc(engine, name), BACKPACK, slot, o);
}

fn use_on_item(engine: &Engine, client: &mut HarnessClient, item: &str, on: &str) {
    let (slot, o) = (slot_of(engine, client, item), id(engine, "obj", item));
    let (on_slot, on_o) = (slot_of(engine, client, on), id(engine, "obj", on));
    client.packets();
    client.if_button_t(BACKPACK, slot, o, BACKPACK, on_slot, on_o);
}

/// The item's `op`th option in the backpack.
fn held_op(engine: &Engine, client: &mut HarnessClient, op: u8, item: &str) {
    let (slot, o) = (slot_of(engine, client, item), id(engine, "obj", item));
    client.packets();
    client.if_button(op, BACKPACK, slot, o);
}

/// 99 in every skill; the lifepoints varp (1240) keeps its low bit.
fn season(engine: &mut Engine, client: &HarnessClient) {
    const LIFE: u16 = 1240;
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

fn crafting_xp(engine: &Engine, client: &HarnessClient) -> i32 {
    let player = engine.harness_player(client.pid).expect("logged in");
    player.stats.xp[rs_pack::types::PlayerStat::Crafting as usize]
}

/// Attacks the Nazastarool that is standing until it dies, its hitpoints cut to one.
fn slay(engine: &mut Engine, client: &mut HarnessClient, name: &str, bit: i32) {
    let want = id(engine, "npc", name);
    let mut found = None;
    for _ in 0..30 {
        engine.tick();
        found = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid());
        if found.is_some() {
            break;
        }
    }
    let nid = found.unwrap_or_else(|| panic!("{name} rises; at {:?}", at(engine, client)));
    for tick in 0..300 {
        if let Some(npc) = engine.get_npc_mut(nid) {
            use rs_pack::types::NpcStat;
            if npc.npc.uid.id() == want {
                npc.npc.stats.levels[NpcStat::Hitpoints as usize] =
                    npc.npc.stats.levels[NpcStat::Hitpoints as usize].min(1);
                npc.npc.stats.levels[NpcStat::Defence as usize] = 0;
            }
        }
        if tick % 6 == 0 {
            client.op_npc(2, nid);
        }
        engine.tick();
        if varp(engine, client, "zq_map_mechanisms") & (1 << bit) != 0 {
            client.packets();
            return;
        }
    }
    panic!("{name} is killed; at {:?}", at(engine, client));
}

#[test]
fn shilo_village_plays_from_mosol_rei_to_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "shilo_hero", 0);
        season(engine, &client);
        // Jungle Potion, the requirement, at its end state.
        set_var(engine, &client, "junglepotion", 12);
        talk(
            engine,
            &mut client,
            "mosol_rei",
            &[
                "Why do I need to run?",
                "Rashiliyia? Who is she?",
                "What can we do?",
                "I'll go to see the Shaman.",
                "Yes, I'm sure and I'll take the Wampum belt to Trufitus.",
            ],
        );

        // Trufitus takes the belt.
        let trufitus = id(engine, "npc", "trufitus");
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == trufitus)
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                )
            })
            .expect("Trufitus is spawned");
        go(engine, &mut client, x, z);
        let belt = id(engine, "obj", "mosol_wampum_belt");
        let slot = slot_of(engine, &client, "mosol_wampum_belt");
        client.op_npc_t(nid, BACKPACK, slot, belt);
        until(
            engine,
            &mut client,
            "the belt starts the quest",
            &[
                "Mosol Rei said something about a legend?",
                "Why was it called Ah Za Rhoon?",
                "I am going to search for Ah Za Rhoon!",
                "Yes, I will seriously look for Ah Za Rhoon",
            ],
            |e, c| varp(e, c, "zombiequeen") == 1,
        );
        assert_eq!(held(engine, &client, "mosol_wampum_belt"), 0);
        talk(
            engine,
            &mut client,
            "trufitus",
            &[
                "Erm, I don't know where to look?",
                "Ok thanks for your help.",
            ],
        );

        // The mound: spade, candle, rope, then down the fissure.
        for item in ["spade", "lit_candle", "rope"] {
            give(engine, &client, item);
        }
        go(engine, &mut client, 2921, 2999);
        use_on_loc(
            engine,
            &mut client,
            "spade",
            2921,
            2999,
            "ahzarhoon_entrance",
        );
        until(engine, &mut client, "dig", &[], |e, c| {
            varp(e, c, "zombiequeen") == 4
        });
        settle(engine, &mut client, 8);
        use_on_loc(
            engine,
            &mut client,
            "lit_candle",
            2921,
            2999,
            "ahzarhoon_entrance_fissure",
        );
        until(engine, &mut client, "light", &[], |e, c| {
            varp(e, c, "zombiequeen") == 5
        });
        use_on_loc(
            engine,
            &mut client,
            "rope",
            2921,
            2999,
            "ahzarhoon_entrance_fissure",
        );
        until(engine, &mut client, "rope", &[], |e, c| {
            varp(e, c, "zombiequeen") == 6
        });
        click_loc(
            engine,
            &mut client,
            2,
            2921,
            2999,
            "ahzarhoon_entrance_fissure_withrope",
        );
        until(
            engine,
            &mut client,
            "fissure",
            &["Yes, I'll give it a go!"],
            |e, c| at(e, c) == (2898, 9401),
        );
        assert_eq!(varp(engine, &client, "zombiequeen"), 7);

        // Ah Za Rhoon: through the rubble for the bookcase, sacks and gallows.
        click_loc(engine, &mut client, 2, 2886, 9371, "secretrubble");
        until(
            engine,
            &mut client,
            "wriggle",
            &["Yes, I'll wriggle through."],
            |e, c| at(e, c).1 < 9344,
        );
        settle(engine, &mut client, 3);
        for attempt in 0.. {
            assert!(attempt < 30, "the bookcase never gives its scroll");
            click_loc(engine, &mut client, 2, 2885, 9317, "secretrubblebook");
            until(
                engine,
                &mut client,
                "bookcase",
                &["Yes, I'm quite sure."],
                |_, _| true,
            );
            settle(engine, &mut client, 5);
            if held(engine, &client, "zqberviriusscroll") == 1 {
                break;
            }
            season(engine, &client);
        }
        click_loc(engine, &mut client, 2, 2939, 9285, "zqsacks");
        until(engine, &mut client, "sacks", &[], |e, c| {
            held(e, c, "zqrashiliyiascroll") == 1
        });
        click_loc(engine, &mut client, 2, 2934, 9325, "zqgallows");
        until(
            engine,
            &mut client,
            "gallows",
            &["Yes, I may find something else on the corpse."],
            |e, c| held(e, c, "zqzadimusbones") == 1,
        );
        held_op(engine, &mut client, 1, "zqberviriusscroll");
        until(
            engine,
            &mut client,
            "tattered scroll",
            &["Yes please."],
            |e, c| varp(e, c, "zq_map_mechanisms") & (1 << 5) != 0,
        );
        settle(engine, &mut client, 3);
        held_op(engine, &mut client, 1, "zqrashiliyiascroll");
        until(
            engine,
            &mut client,
            "crumpled scroll",
            &["Yes please."],
            |e, c| varp(e, c, "zq_map_mechanisms") & (1 << 6) != 0,
        );
        settle(engine, &mut client, 3);

        // Out past the waterfall.
        click_loc(engine, &mut client, 2, 2885, 9281, "secretrubble");
        until(
            engine,
            &mut client,
            "wriggle back",
            &["Yes, I'll wriggle through."],
            |e, c| at(e, c).1 > 9344,
        );
        settle(engine, &mut client, 3);
        for attempt in 0.. {
            assert!(attempt < 30, "the waterfall is never passed");
            season(engine, &client);
            click_loc(engine, &mut client, 2, 2940, 9349, "zqwaterfallrocks");
            until(
                engine,
                &mut client,
                "waterfall",
                &["Yes, I'll follow the path."],
                |_, _| true,
            );
            settle(engine, &mut client, 20);
            if at(engine, &client).1 < 6400 {
                break;
            }
        }
        until(engine, &mut client, "left Ah Za Rhoon", &[], |e, c| {
            varp(e, c, "zombiequeen") == 8
        });

        // Zadimus is laid to rest by the Shaman's village.
        go(engine, &mut client, 2795, 3088);
        engine.harness_telejump(client.pid, 2795, 0, 3088);
        settle(engine, &mut client, 3);
        held_op(engine, &mut client, 1, "zqzadimusbones");
        until(engine, &mut client, "bury Zadimus", &[], |e, c| {
            held(e, c, "zqboneshard") == 1
        });
        settle(engine, &mut client, 3);

        // Bervirius' tomb on Cairn Isle.
        go(engine, &mut client, 2762, 2990);
        for attempt in 0.. {
            assert!(attempt < 30, "the crawl-way is never passed");
            season(engine, &client);
            click_loc(engine, &mut client, 2, 2762, 2990, "zqrocks");
            until(
                engine,
                &mut client,
                "crawl",
                &["Yes Please, I can think of nothing nicer!"],
                |_, _| true,
            );
            settle(engine, &mut client, 10);
            if at(engine, &client).1 > 6400 {
                break;
            }
        }
        assert_eq!(varp(engine, &client, "zombiequeen"), 9);
        click_loc(engine, &mut client, 2, 2766, 9364, "zqdolmen");
        until(engine, &mut client, "Bervirius' dolmen", &[], |e, c| {
            held(e, c, "zqbevsword") == 1
                && held(e, c, "zqcrystal") == 1
                && held(e, c, "zqberviriusscroll2") == 1
        });
        settle(engine, &mut client, 3);
        for attempt in 0.. {
            assert!(attempt < 30, "the handholds are never climbed");
            season(engine, &client);
            click_loc(engine, &mut client, 1, 2765, 9376, "zqhandholds");
            settle(engine, &mut client, 25);
            if at(engine, &client).1 < 6400 {
                break;
            }
        }

        // The beads of the dead.
        for item in ["chisel", "bronzecraftwire", "bones", "bones", "bones"] {
            give(engine, &client, item);
        }
        use_on_item(engine, &mut client, "chisel", "zqbevsword");
        until(engine, &mut client, "ivory beads", &[], |e, c| {
            held(e, c, "zqbonebeads") == 1
        });
        settle(engine, &mut client, 3);
        use_on_item(engine, &mut client, "bronzecraftwire", "zqbonebeads");
        until(engine, &mut client, "necklace", &[], |e, c| {
            held(e, c, "zqdeadbeads") == 1
        });
        settle(engine, &mut client, 3);
        held_op(engine, &mut client, 2, "zqdeadbeads");
        until(engine, &mut client, "wear the beads", &[], |e, c| {
            held(e, c, "zqdeadbeads") == 0
        });

        // The door behind the palms.
        go(engine, &mut client, 2916, 3091);
        engine.harness_telejump(client.pid, 2916, 0, 3089);
        settle(engine, &mut client, 3);
        click_loc(
            engine,
            &mut client,
            1,
            2916,
            3091,
            "zq_rash_door_bottom_right_multi",
        );
        until(engine, &mut client, "palms", &[], |e, c| {
            varbit(e, c, "rash_tomb_door_vis") == 1
        });
        click_loc(
            engine,
            &mut client,
            3,
            2916,
            3091,
            "zq_rash_door_bottom_right_multi",
        );
        until(engine, &mut client, "the bone lock", &[], |e, c| {
            varp(e, c, "zq_map_mechanisms") & (1 << 4) != 0
        });
        use_on_item(engine, &mut client, "chisel", "zqboneshard");
        until(engine, &mut client, "bone key", &[], |e, c| {
            held(e, c, "zqbonekey") == 1
        });
        settle(engine, &mut client, 3);
        use_on_loc(
            engine,
            &mut client,
            "zqbonekey",
            2916,
            3091,
            "zq_rash_door_bottom_right_multi",
        );
        until(engine, &mut client, "unlock", &[], |e, c| {
            varp(e, c, "zombiequeen") == 10 && varbit(e, c, "rash_tomb_door_vis") == 2
        });
        settle(engine, &mut client, 8);
        click_loc(
            engine,
            &mut client,
            3,
            2916,
            3091,
            "zq_rash_door_bottom_right_multi",
        );
        until(engine, &mut client, "into the tomb", &[], |e, c| {
            at(e, c) == (2929, 9525)
        });

        // The ancient gate and the rocks.
        click_loc(engine, &mut client, 1, 2929, 9516, "zombiequeengateclosedr");
        until(engine, &mut client, "the gate", &[], |e, c| {
            at(e, c) == (2929, 9515)
        });
        assert_eq!(varp(engine, &client, "zombiequeen"), 11);
        settle(engine, &mut client, 4);
        click_loc(engine, &mut client, 1, 2929, 9514, "zq_rashrocks");
        until(engine, &mut client, "climb down", &[], |e, c| {
            at(e, c) == (2928, 9511)
        });
        settle(engine, &mut client, 4);

        // Three bones open the skeletal doors.
        walk(engine, &mut client, 2892, 9478);
        let doors = ["thzq_tombrooml1", "thzq_tombrooml2", "thzq_tombrooml3"];
        for (bones, door) in doors.iter().enumerate() {
            // The door shows its progress for 50 ticks and is then the first type again.
            world::calm(engine, 2892, 9480, 6);
            use_on_loc(engine, &mut client, "bones", 2892, 9480, door);
            until(engine, &mut client, "a bone", &[], |e, c| {
                held(e, c, "bones") == 2 - bones as i32
            });
        }
        until(engine, &mut client, "through the doors", &[], |e, c| {
            at(e, c).1 > 9480
        });
        assert_eq!(varp(engine, &client, "zombiequeen"), 12);
        settle(engine, &mut client, 8);

        // Rashiliyia's dolmen and Nazastarool's three forms.
        click_loc(engine, &mut client, 1, 2892, 9487, "zqrashdolmen");
        until(engine, &mut client, "the dolmen shakes", &[], |_, _| true);
        for (bit, form) in ["zq_mainzombie1", "zq_mainzombie2", "zq_mainzombie3"]
            .iter()
            .enumerate()
        {
            season(engine, &client);
            slay(engine, &mut client, form, 9 + bit as i32);
            until(engine, &mut client, "the next form", &[], |_, _| true);
        }
        settle(engine, &mut client, 6);
        click_loc(engine, &mut client, 1, 2892, 9487, "zqrashdolmen");
        until(engine, &mut client, "the remains", &[], |e, c| {
            held(e, c, "zqcorpse") == 1
        });
        assert_eq!(varp(engine, &client, "zombiequeen"), 14);
        settle(engine, &mut client, 3);

        // Back out: the doors, up to the hillside, the key.
        click_loc(engine, &mut client, 1, 2892, 9480, "thzq_tombrooml1");
        until(
            engine,
            &mut client,
            "back through the doors",
            &[],
            |e, c| at(e, c).1 <= 9480,
        );
        settle(engine, &mut client, 8);
        walk(engine, &mut client, 2928, 9511);
        click_loc(engine, &mut client, 1, 2928, 9513, "zq_rashrocks");
        until(engine, &mut client, "climb up", &[], |e, c| {
            at(e, c) == (2929, 9515)
        });
        settle(engine, &mut client, 4);
        click_loc(engine, &mut client, 1, 2929, 9516, "zombiequeengateclosedr");
        until(engine, &mut client, "the gate again", &[], |e, c| {
            at(e, c).1 > 9516
        });
        settle(engine, &mut client, 6);
        walk(engine, &mut client, 2928, 9525);
        use_on_loc(
            engine,
            &mut client,
            "zqbonekey",
            2928,
            9526,
            "hillsideexitclosedr",
        );
        until(engine, &mut client, "daylight", &[], |e, c| {
            at(e, c).1 < 6400
        });
        settle(engine, &mut client, 3);

        // Bervirius' dolmen takes the remains.
        go(engine, &mut client, 2762, 2990);
        for attempt in 0.. {
            assert!(attempt < 30, "the crawl-way is never passed again");
            season(engine, &client);
            click_loc(engine, &mut client, 2, 2762, 2990, "zqrocks");
            until(
                engine,
                &mut client,
                "crawl again",
                &["Yes Please, I can think of nothing nicer!"],
                |_, _| true,
            );
            settle(engine, &mut client, 10);
            if at(engine, &client).1 > 6400 {
                break;
            }
        }
        let (xp, qp) = (crafting_xp(engine, &client), varp(engine, &client, "qp"));
        use_on_loc(engine, &mut client, "zqcorpse", 2766, 9364, "zqdolmen");
        until(engine, &mut client, "the reward", &[], |e, c| {
            varp(e, c, "zombiequeen") == 15
        });
        settle(engine, &mut client, 10);
        assert_eq!(crafting_xp(engine, &client) - xp, 38750, "3875 crafting xp");
        assert_eq!(varp(engine, &client, "qp") - qp, 2, "2 quest points");
        assert_eq!(held(engine, &client, "zqcorpse"), 0);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

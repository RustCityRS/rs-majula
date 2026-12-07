//! The Knight's Sword at 647, as May 2011 had it (2011-05-04 recording, YouTube lM6IxO8W1kg): 289's
//! quest with 2011's wording (Thurgo's titled menu and "some redberry pie", his blurite "except
//! crossbows", the squire's "try and get"), the player speaking first at the hand-over, and the
//! scroll's "12,725 Smithing XP". %squire is the cache's varp 122, which quest 152 counts to 7.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const SMITHING: usize = 13;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// Moves the player beside npc `name`: its nid.
fn to(engine: &mut Engine, client: &HarnessClient, name: &str) -> u16 {
    let npc = id(engine, "npc", name);
    let (nid, nx, y, nz) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == npc)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.y(), c.z())
        })
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(y, nx, nz, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    nx.wrapping_add_signed(dx as i16),
                    nz.wrapping_add_signed(dz as i16),
                    y,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                nx.wrapping_add_signed(dx as i16),
                nz.wrapping_add_signed(dz as i16),
            )
        })
        .unwrap_or_else(|| panic!("a tile beside {name}"));
    engine.harness_telejump(client.pid, sx, y, sz);
    for _ in 0..3 {
        engine.cycle();
    }
    nid
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = id(engine, "varp", "squire");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

fn give(engine: &mut Engine, client: &HarnessClient, items: &[(&str, u32)]) {
    let inv = id(engine, "inv", "inv");
    let ids: Vec<(TypeId, u32)> = items
        .iter()
        .map(|&(n, c)| (id(engine, "obj", n), c))
        .collect();
    let pack = engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap();
    for (slot, (o, c)) in ids.into_iter().enumerate() {
        pack.set(slot as u16, o, c);
    }
}

/// Talks to `npc`, answering `answers`, and plays out the rest (the scroll's texts included).
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    answers: &[&str],
) -> Conversation {
    let nid = to(engine, client, npc);
    client.packets();
    talk_to(client, nid);
    let mut talk = converse(engine, client, answers, 400);
    for _ in 0..3 {
        engine.cycle();
        talk.texts
            .extend(settexts(&client.packets()).into_iter().map(|(_, t)| t));
    }
    talk
}

fn shows(talk: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(talk.said(line), "2011 shows {line:?}; {:?}", talk.texts);
    }
}

#[test]
fn the_knights_sword_as_2011_had_it() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client: HarnessClient = engine
            .harness_login_returning("squire_2011")
            .expect("login");
        for _ in 0..10 {
            engine.cycle();
        }

        // The squire: the quest starts.
        let t = talk(
            engine,
            &mut client,
            "squire",
            &[
                "And how is life as a squire?",
                "I can make a new sword if you like...",
                "So would these dwarves make another one?",
                "Ok, I'll give it a go.",
            ],
        );
        assert_eq!(t.unanswered, None, "{:?}", t.texts);
        shows(
            &t,
            &[
                "Hello. I am the squire to Sir Vyvin.",
                "Thanks for the offer. I'd be surprised if you could though.",
                "Thank you very much! As I say, the best place to start should be with Reldo...",
            ],
        );
        assert_eq!(stage(engine, &client), 1);

        // Reldo: the Imcando dwarves, wrapped without 289's hard breaks.
        let t = talk(
            engine,
            &mut client,
            "reldo_normal",
            &["What do you know about the Imcando dwarves?"],
        );
        assert_eq!(t.unanswered, None, "{:?}", t.texts);
        shows(
            &t,
            &[
                "I believe a few of them survived, but with the bulk of their population destroyed their numbers have dwindled even further.",
                "redberry pie. They REALLY like redberry pie.",
            ],
        );
        assert_eq!(stage(engine, &client), 2);

        // Thurgo: 2011's titled menu and "some redberry pie".
        give(engine, &client, &[("redberry_pie", 1)]);
        let t = talk(
            engine,
            &mut client,
            "thurgo",
            &["Would you like some redberry pie?"],
        );
        assert_eq!(t.unanswered, None, "{:?}", t.texts);
        shows(
            &t,
            &[
                "Choose an option:",
                "Would you like some redberry pie?",
                "By Guthix! THAT was good pie! Anyone who makes pie like THAT has got to be alright!",
            ],
        );
        assert_eq!(stage(engine, &client), 3);

        let t = talk(engine, &mut client, "thurgo", &[]);
        shows(
            &t,
            &[
                "All the Faladian knights used to have swords with unique designs according to their position. Could you bring me a picture or something?",
            ],
        );
        assert_eq!(stage(engine, &client), 4);

        // The squire: "try and get".
        let t = talk(engine, &mut client, "squire", &[]);
        shows(
            &t,
            &[
                "Ok, I'll try and get that then.",
                "Please don't let him catch you! He MUSTN'T know what happened!",
            ],
        );
        assert_eq!(stage(engine, &client), 5);

        // Thurgo with the portrait: blurite "except crossbows".
        give(engine, &client, &[("knights_portrait", 1)]);
        let t = talk(engine, &mut client, "thurgo", &[]);
        shows(
            &t,
            &[
                "I'll need two iron bars to make the sword to start with. I'll also need an ore called blurite. It's useless for making actual weapons for fighting with except crossbows, but I'll need some as decoration for the hilt.",
                "The only place I know where to get it is under this cliff here...",
            ],
        );
        assert!(!t.said("It is fairly rare sort of ore..."), "2011 drops it");
        assert_eq!(stage(engine, &client), 6);

        // Thurgo with the materials: the sword.
        give(
            engine,
            &client,
            &[("blurite_ore", 1), ("iron_bar", 1), ("iron_bar", 1)],
        );
        let t = talk(engine, &mut client, "thurgo", &[]);
        shows(
            &t,
            &[
                "You give the blurite ore and two iron bars to Thurgo. Thurgo starts to make the sword. Thurgo hands you a sword.",
            ],
        );

        // The squire: the player first, then the scroll.
        let xp = engine.harness_player(client.pid).unwrap().stats.xp[SMITHING];
        let t = talk(engine, &mut client, "squire", &[]);
        shows(
            &t,
            &[
                "I have retrieved your sword for you.",
                "Thank you, thank you, thank you! I was seriously worried I would have to own up to Sir Vyvin!",
                "You give the sword to the squire.",
                "You have completed the Knight's Sword Quest!",
                "12,725 Smithing XP",
            ],
        );
        assert!(
            !t.said("So how are you doing getting a sword?"),
            "2011 asks nothing first"
        );
        for _ in 0..3 {
            engine.cycle();
        }
        assert_eq!(stage(engine, &client), 7, "complete");
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[SMITHING] - xp,
            127250,
            "12,725 Smithing experience"
        );
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// The id of loc `name`, by its name in the rev's `pack/loc.pack`.
#[cfg(since_647)]
fn loc_named(name: &str) -> u16 {
    let pack = &format!(
        "{}/../../{}/pack/loc.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    std::fs::read_to_string(pack)
        .expect("loc.pack")
        .lines()
        .find_map(|l| l.split_once('=').filter(|(_, n)| *n == name))
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("no loc {name}"))
}

/// Whether loc `id` stands at `x`,`level`,`z`.
#[cfg(since_647)]
fn loc_here(engine: &Engine, id: u16, x: u16, level: u8, z: u16) -> bool {
    engine
        .zones
        .zone(x, level, z)
        .and_then(|zone| zone.get_loc(x, z, TypeId::from(id)))
        .is_some()
}

/// Falador's castle doors open and close (cache 786's `fai_falador_poor_castle_door` and its open
/// twin, on the tiles where 289 had its ordinary door pair), so the player can get into Sir
/// Vyvin's room on level 2 for the portrait. Sir Vyvin's door (he spawns at 2983,3335 on level 2),
/// a level-1 door and a ground-floor door each open and shut again; a door the map places open
/// closes and opens again.
#[cfg(since_647)]
#[test]
fn falador_castle_doors_open_and_close() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let shut = loc_named("fai_falador_poor_castle_door");
        let open = loc_named("fai_falador_poor_castle_door_open");
        let near = |engine: &Engine, id: u16, x: u16, level: u8, z: u16| {
            (x - 1..=x + 1).any(|x| (z - 1..=z + 1).any(|z| loc_here(engine, id, x, level, z)))
        };
        // Sir Vyvin's (l46_52 2 38 9), level 1 (1 39 20), ground floor (0 34 18), and
        // one placed open (0 34 2).
        let mut report = Vec::new();
        for (x, level, z, from, to) in [
            (2982, 2, 3337, shut, open),
            (2983, 1, 3348, shut, open),
            (2978, 0, 3346, shut, open),
            (2978, 0, 3330, open, shut),
        ] {
            assert!(
                loc_here(engine, from, x, level, z),
                "{x},{level},{z} placed"
            );
            engine.harness_reset();
            let mut client = engine
                .harness_login_returning("castle_visitor")
                .expect("login");
            engine.cycle();
            engine.harness_telejump(client.pid, x, level, z);
            for _ in 0..4 {
                engine.cycle();
            }
            client.packets();
            let _ = engine.script_errors.take();
            let mut heard = Vec::new();
            let mut tick = |engine: &mut Engine, client: &mut HarnessClient, n: usize| {
                for _ in 0..n {
                    engine.cycle();
                    heard.extend(
                        HarnessClient::game_messages(&client.packets())
                            .into_iter()
                            .map(|(_, t)| t),
                    );
                }
            };

            client.op_loc(1, x, z, TypeId::new(from));
            tick(engine, &mut client, 10);
            let swung = !loc_here(engine, from, x, level, z) && near(engine, to, x, level, z);
            // And back.
            let mut back = false;
            if let Some((tx, tz)) = (x - 1..=x + 1)
                .flat_map(|tx| (z - 1..=z + 1).map(move |tz| (tx, tz)))
                .find(|&(tx, tz)| loc_here(engine, to, tx, level, tz))
            {
                client.op_loc(1, tx, tz, TypeId::new(to));
                tick(engine, &mut client, 10);
                back = loc_here(engine, from, x, level, z);
            }
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            let errors = engine.script_errors.take();
            if !swung || !back || !errors.is_empty() {
                report.push(format!(
                    "{x},{level},{z}: swung {swung}, back {back}, player at {},{},{}, heard {heard:?}, errors {errors:?}",
                    c.x(),
                    c.y(),
                    c.z()
                ));
            }
        }
        assert!(report.is_empty(), "{report:#?}");
    });
}

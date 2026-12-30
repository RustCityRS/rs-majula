//! Enakhra's Lament at 647 (`quests/quest_enakhras_lament`). Stages are the cache's own
//! `enakh_quest` (bits 0-6 of `enakh_quest_expositbits`): 0 not started, 10 started, 70 complete
//! (`all.quest` masterquestvarpbit 10..70); the npc multinpcs switch at 40/50/60/65.
//! Lines are the runescape.wiki "Transcript:Enakhra's Lament" (no 2011 transcript exists).

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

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

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}


/// Every spawned npc of that name: its nid, tile and level.
fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16, u8)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .collect()
}

/// Talks to an npc that wanders or stands in a cell: from each walkable tile near it in turn,
/// until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let mut last = Conversation::default();
    for attempt in 0..12usize {
        let (nid, x, z, level) = npcs(engine, npc)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| {
                [
                    (r, 0),
                    (-r, 0),
                    (0, r),
                    (0, -r),
                    (r, r),
                    (-r, -r),
                    (r, -r),
                    (-r, r),
                ]
            })
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        assert!(!tiles.is_empty(), "a tile near {npc}");
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        talk_to(client, nid);
        // A short look first: a talk that never starts must not idle the client out. The
        // packets stay unread, so converse sees a first box's options.
        let pid = client.pid;
        let opened = (0..10).any(|_| {
            engine.tick();
            let player = engine.harness_player(pid).unwrap();
            CHAT_IFACES.iter().any(|i| player.is_interface_open(*i))
        });
        if opened {
            let talk = converse(engine, client, choices, 300);
            assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
            return talk;
        }
        last = Conversation::default();
        last.messages = HarnessClient::game_messages(&client.packets())
            .into_iter()
            .map(|(_, m)| m)
            .collect();
    }
    panic!("{npc} was never reached: {:?}", last.messages);
}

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

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    // A client silent for 100 ticks is logged out.
    client.send(ClientProt::NoTimeout, &[]);
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}



/// The chat and choice boxes a talk opens.
const CHAT_IFACES: &[u16] = &[
    64, 65, 66, 67, 131, 210, 211, 212, 213, 214, 228, 230, 232, 234, 241, 242, 243, 244, 519,
];

const BACKPACK: i32 = 149 << 16;
const QUEST_MASK: i32 = 0x7f;
const STARTED: i32 = 10;
const LAZIM: &str = "enakh_lazim_statue_east_multinpc";

fn quest(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "enakh_quest_expositbits") & QUEST_MASK
}

/// Bits `lo..=hi` of `enakh_varbits` / `enakh_quest_expositbits`.
fn bits(engine: &Engine, client: &HarnessClient, varp: &str, lo: u32, hi: u32) -> i32 {
    (var(engine, client, varp) >> lo) & ((1 << (hi - lo + 1)) - 1)
}

fn set_quest(engine: &mut Engine, client: &HarnessClient, stage: i32) {
    let v = (var(engine, client, "enakh_quest_expositbits") & !QUEST_MASK) | stage;
    set_var(engine, client, "enakh_quest_expositbits", v);
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_quest(engine, &client, stage);
    client
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

/// Uses the backpack obj `used` on the backpack obj `target` (`IF_BUTTONT`).
fn use_on_obj(engine: &mut Engine, client: &mut HarnessClient, used: &str, target: &str) {
    let (us, ts) = (
        slot_of(engine, client, used),
        slot_of(engine, client, target),
    );
    let (uo, to) = (id(engine, "obj", used), id(engine, "obj", target));
    let mut p = ClientPacket::new();
    p.p4(BACKPACK)
        .p2_alt1(ts)
        .p2_alt1(us)
        .p2_alt2(uo.int())
        .p4_alt1(BACKPACK)
        .p2(to.int());
    client.send(ClientProt::IfButtonT, &p.finish());
    settle(engine, client, 3);
}

fn seen(t: &Conversation, line: &str) {
    assert!(t.said(line), "wiki has {line:?}; {:?}", t.texts);
}

/// The sculptor's request: Lazim asks, the player accepts, and the quest starts.
#[test]
fn lazim_asks_for_a_statue() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_start", 0);
        let t = talk_near(
            engine,
            &mut client,
            LAZIM,
            &["Accept quest", "Okay, I'll get on with it."],
        );
        seen(&t, "Ah, an adventurer. Could you spare some of your time to help me?");
        seen(&t, "Excellent.");
        assert_eq!(quest(engine, &client), STARTED);
        no_errors(engine);
    });
}

/// Handing over 10 + 10 + 10 + 2 kg of sandstone makes the 32 kg block for the base, which a
/// chisel crafts into the base, and the base goes on the flat ground.
#[test]
fn sandstone_to_thirty_two_kilos_makes_the_base() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_base", STARTED);
        for (slot, name) in [
            "enakh_sandstone_large",
            "enakh_sandstone_large",
            "enakh_sandstone_large",
            "enakh_sandstone_small",
            "chisel",
        ]
        .iter()
        .enumerate()
        {
            give(engine, &client, slot as u16, name);
        }
        let t = talk_near(
            engine,
            &mut client,
            LAZIM,
            &[
                "Yes, I have more stone.",
                "Here's a large 10 kg block.",
                "Yes, I have more stone.",
                "Here's a large 10 kg block.",
                "Yes, I have more stone.",
                "Here's a large 10 kg block.",
                "Yes, I have more stone.",
                "Here's a small 2 kg block.",
            ],
        );
        seen(&t, "That's enough for the base of the statue, certainly. Here you are, adventurer. Now, use a chisel to craft it into a base for the statue.");
        assert_eq!(held(engine, &client, "enakh_sandstone_large"), 0);
        assert_eq!(held(engine, &client, "sandstone__32kg"), 1);
        use_on_obj(engine, &mut client, "chisel", "sandstone__32kg");
        assert_eq!(held(engine, &client, "sandstone_base"), 1);
        assert_eq!(held(engine, &client, "sandstone__32kg"), 0);

        let statue = id(engine, "loc", "enakh_statue_east_multiloc");
        let slot = slot_of(engine, &client, "sandstone_base") as u16;
        let base = id(engine, "obj", "sandstone_base");
        engine.harness_telejump(client.pid, STATUE.0 - 1, 0, STATUE.1);
        settle(engine, &mut client, 2);
        client.op_loc_t(STATUE.0, STATUE.1, statue, BACKPACK, slot, base);
        settle(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "sandstone_base"), 0);
        assert_eq!(bits(engine, &client, "enakh_multivarbits", 13, 17), 1);
        assert_eq!(quest(engine, &client), BODY);
        no_errors(engine);
    });
}

const PICKAXE_SPOT: (u16, u16) = (3173, 2918);
const SANDSTONE_ROCK: (u16, u16) = (3163, 2906);
const GRANITE_ROCK: (u16, u16) = (3164, 2909);
const STATUE: (u16, u16) = (3189, 2925);
const BODY: i32 = 30;
const MINING: usize = 14;

const SANDSTONE: [&str; 4] = [
    "enakh_sandstone_tiny",
    "enakh_sandstone_small",
    "enakh_sandstone_medium",
    "enakh_sandstone_large",
];
const GRANITE: [&str; 3] = [
    "enakh_granite_tiny",
    "enakh_granite_small",
    "enakh_granite_medium",
];

/// Clicks `op` on the loc from the tile west of it, or another free neighbour.
fn click_loc(engine: &mut Engine, client: &mut HarnessClient, loc: &str, (x, z): (u16, u16)) {
    let t = id(engine, "loc", loc);
    let (ax, az) = [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)]
        .into_iter()
        .find(|&(ax, az)| walkable(ax, 0, az))
        .unwrap_or_else(|| panic!("a tile beside {loc}"));
    engine.harness_telejump(client.pid, ax, 0, az);
    settle(engine, client, 2);
    client.op_loc(1, x, z, t);
}

/// Mines the rock until one of `ores` is held; a depleted rock is waited out.
fn mine(
    engine: &mut Engine,
    client: &mut HarnessClient,
    rock: &str,
    at: (u16, u16),
    ores: &[&str],
) {
    for _ in 0..20 {
        click_loc(engine, client, rock, at);
        for _ in 0..20 {
            settle(engine, client, 1);
            if ores.iter().any(|o| held(engine, client, o) > 0) {
                return;
            }
        }
    }
    panic!("{rock} gave nothing");
}

/// The quarry: Take-axe gives a pickaxe, and the rocks give sandstone and granite.
#[test]
fn the_quarry_gives_a_pickaxe_sandstone_and_granite() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_quarry", STARTED);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .stats
            .levels[MINING] = 99;
        click_loc(engine, &mut client, "enakh_mining_stone", PICKAXE_SPOT);
        settle(engine, &mut client, 5);
        assert_eq!(held(engine, &client, "bronze_pickaxe"), 1);
        mine(engine, &mut client, "rocks_10946", SANDSTONE_ROCK, &SANDSTONE);
        mine(engine, &mut client, "rocks_10947", GRANITE_ROCK, &GRANITE);
        no_errors(engine);
    });
}

/// A chisel splits a large block of sandstone into two medium ones.
#[test]
fn a_chisel_splits_sandstone() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_split", STARTED);
        give(engine, &client, 0, "enakh_sandstone_large");
        give(engine, &client, 1, "chisel");
        use_on_obj(engine, &mut client, "chisel", "enakh_sandstone_large");
        assert_eq!(held(engine, &client, "enakh_sandstone_large"), 0);
        assert_eq!(held(engine, &client, "enakh_sandstone_medium"), 2);
        no_errors(engine);
    });
}

const HEAD_STONE: i32 = 30;
const TEMPLE: i32 = 40;

/// Uses the backpack obj on the statue (`OPLOCT`) and waits for the walk.
fn use_on_statue(engine: &mut Engine, client: &mut HarnessClient, obj: &str) {
    let statue = id(engine, "loc", "enakh_statue_east_multiloc");
    let slot = slot_of(engine, client, obj) as u16;
    let o = id(engine, "obj", obj);
    engine.harness_telejump(client.pid, STATUE.0 - 1, 0, STATUE.1);
    settle(engine, client, 2);
    client.op_loc_t(STATUE.0, STATUE.1, statue, BACKPACK, slot, o);
}

fn statue(engine: &Engine, client: &HarnessClient) -> i32 {
    bits(engine, client, "enakh_multivarbits", 13, 17)
}

fn tile(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// Clicks op 1 on a loc from a free tile beside its south-west corner and waits.
fn climb(engine: &mut Engine, client: &mut HarnessClient, loc: &str, (x, level, z): (u16, u8, u16)) {
    let t = id(engine, "loc", loc);
    let (ax, az) = [(x - 1, z), (x, z - 1), (x, z + 1), (x + 1, z)]
        .into_iter()
        .find(|&(ax, az)| walkable(ax, level, az))
        .unwrap_or_else(|| panic!("a tile beside {loc}"));
    engine.harness_telejump(client.pid, ax, level, az);
    settle(engine, client, 2);
    client.op_loc(1, x, z, t);
    settle(engine, client, 8);
}

/// From the placed base: the 20 kg body, the detail, the head, the fall into the temple, and
/// the way out and back in through the north-east entrance.
#[test]
fn the_body_and_head_drop_the_statue_into_the_temple() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_head", HEAD_STONE);
        set_var(engine, &client, "enakh_multivarbits", 1 << 13);
        give(engine, &client, 0, "chisel");

        let t = talk_near(engine, &mut client, LAZIM, &["I'll do it right away!"]);
        seen(&t, "Twenty kilograms should be enough");
        give(engine, &client, 1, "enakh_sandstone_large");
        give(engine, &client, 2, "enakh_sandstone_large");
        let t = talk_near(
            engine,
            &mut client,
            LAZIM,
            &[
                "Yes, I have more stone.",
                "Here's a large 10 kg block.",
                "Yes, I have more stone.",
                "Here's a large 10 kg block.",
            ],
        );
        seen(&t, "enough to use for the statue's body");
        assert_eq!(held(engine, &client, "enakh_sandstone_huge_body"), 1);
        let t = talk_near(engine, &mut client, LAZIM, &[]);
        seen(&t, "Get your chisel ready");
        use_on_obj(engine, &mut client, "chisel", "enakh_sandstone_huge_body");
        assert_eq!(held(engine, &client, "enakh_sandstone_crafted_body"), 1);
        let t = talk_near(engine, &mut client, LAZIM, &[]);
        seen(&t, "Not as dense as you look");
        use_on_statue(engine, &mut client, "enakh_sandstone_crafted_body");
        settle(engine, &mut client, 6);
        assert_eq!(statue(engine, &client), 2);
        let t = talk_near(engine, &mut client, LAZIM, &[]);
        seen(&t, "You utter incompetent!");
        use_on_statue(engine, &mut client, "chisel");
        settle(engine, &mut client, 8);
        assert_eq!(statue(engine, &client), 3);

        // The head: your own is refused, then a god's, then a change of mind.
        let t = talk_near(
            engine,
            &mut client,
            LAZIM,
            &[
                "I think it should have my head!",
                "I think it should have a god's head.",
                "I'll use Zamorak's head",
            ],
        );
        seen(&t, "Now choose something sensible.");
        seen(&t, "Memories like fishing nets.");
        let t = talk_near(
            engine,
            &mut client,
            LAZIM,
            &[
                "Yes, I'd like to change my choice.",
                "I think it should have a camel's head.",
            ],
        );
        seen(&t, "A human statue with a camel's head?");
        give(engine, &client, 1, "enakh_granite_medium");
        let t = talk_near(engine, &mut client, LAZIM, &[]);
        seen(&t, "Just craft it into the correct head.");
        use_on_obj(engine, &mut client, "chisel", "enakh_granite_medium");
        settle(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "enakh_statue_head_camel"), 1);

        use_on_statue(engine, &mut client, "enakh_statue_head_camel");
        let mut texts = Vec::new();
        for _ in 0..6 {
            // converse sends nothing while no box is open: stay under the 100-tick timeout.
            texts.extend(converse(engine, &mut client, &[], 60).texts);
            settle(engine, &mut client, 10);
        }
        let t = Conversation {
            texts,
            ..Default::default()
        };
        seen(&t, "You said you'd make the statue's head look like a camel.");
        seen(&t, "Argh, my duodenum!");
        seen(&t, "Lazim has some explaining to do!");
        assert_eq!(quest(engine, &client), TEMPLE);
        assert_eq!(held(engine, &client, "enakh_statue_head_camel"), 0);
        // Camel head over the broken ground, and Lazim in the temple with you.
        assert_eq!(statue(engine, &client), 31);
        assert_eq!(bits(engine, &client, "enakh_varbits", 0, 3), 1);
        assert_eq!(bits(engine, &client, "enakh_multivarbits", 25, 25), 1);
        let (x, level, z) = tile(engine, &client);
        assert_eq!((x >> 6, level, z >> 6), (48, 0, 145), "in the temple");
        assert!(walkable(x, level, z), "landed on open ground");

        // Up the ladder, out by the sand pile, and back in by the boulder.
        climb(engine, &mut client, "enakh_temple_ladderup", (3127, 0, 9329));
        assert_eq!(tile(engine, &client).1, 1, "up the ladder");
        climb(engine, &mut client, "enakh_temple_sand_pile", (3124, 1, 9329));
        let (x, level, z) = tile(engine, &client);
        assert_eq!((x >> 6, level, z >> 6), (49, 0, 45), "on the surface");
        assert!(walkable(x, level, z), "surfaced on open ground");
        climb(engine, &mut client, "enakh_secret_boulder_multiloc_e", (3194, 0, 2925));
        let (x, level, z) = tile(engine, &client);
        assert_eq!((x >> 6, level, z >> 6), (48, 1, 145), "back inside");
        assert!(walkable(x, level, z), "arrived on open ground");
        climb(engine, &mut client, "enakh_temple_ladderdown", (3127, 1, 9329));
        assert_eq!(tile(engine, &client).1, 0, "down the ladder");
        no_errors(engine);
    });
}

/// Starts an op on a loc from a free tile beside it (or `from`), then reads every box and message.
fn act(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: Option<&str>,
    loc: &str,
    (x, level, z): (u16, u8, u16),
) -> Conversation {
    let t = id(engine, "loc", loc);
    let tiles: Vec<(u16, u16)> = [(x - 1, z), (x, z - 1), (x, z + 1), (x + 1, z)]
        .into_iter()
        .filter(|&(ax, az)| walkable(ax, level, az))
        .collect();
    let (ax, az) = *tiles.first().unwrap_or_else(|| panic!("a tile beside {loc}"));
    engine.harness_telejump(client.pid, ax, level, az);
    settle(engine, client, 3);
    match obj {
        Some(obj) => {
            let slot = slot_of(engine, client, obj) as u16;
            let o = id(engine, "obj", obj);
            client.op_loc_t(x, z, t, BACKPACK, slot, o);
        }
        None => client.op_loc(1, x, z, t),
    }
    let mut out = Conversation::default();
    for _ in 0..12 {
        engine.tick();
        let packets = client.packets();
        out.texts
            .extend(settexts(&packets).into_iter().map(|(_, t)| t));
        out.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
        if !out.texts.is_empty() {
            let more = converse(engine, client, &[], 80);
            out.texts.extend(more.texts);
            out.messages.extend(more.messages);
            break;
        }
    }
    settle(engine, client, 6);
    out
}

fn said(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "message {line:?}; {:?}",
        t.messages
    );
}

fn flag(engine: &Engine, client: &HarnessClient, varp: &str, bit: u32) -> bool {
    bits(engine, client, varp, bit, bit) == 1
}

const FALLEN: (u16, u8, u16) = (3129, 0, 9325);
const PEDESTAL: (u16, u8, u16) = (3104, 1, 9312);
const FALLEN_LAZIM: &str = "enakh_lazim_fallen_statue_east_multinpc";

/// From the landing to the camel head: limbs, limb doors and flashbacks, sigils and their doors,
/// the mould, the second head, Lazim and the mask.
#[test]
fn the_limbs_sigils_and_camel_head_open_the_way() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_temple", TEMPLE);
        // The state the head's fall leaves: Lazim below, a camel's head, the north-east way out.
        set_var(engine, &client, "enakh_varbits", 1 | (3 << 16));
        set_var(engine, &client, "enakh_multivarbits", (31 << 13) | (1 << 25));
        engine.harness_telejump(client.pid, 3128, 0, 9324);
        give(engine, &client, 0, "chisel");
        give(engine, &client, 1, "softclay");
        give(engine, &client, 2, "softclay");
        give(engine, &client, 3, "enakh_granite_medium");

        let t = talk_near(engine, &mut client, FALLEN_LAZIM, &[]);
        seen(&t, "Ah, excellent, it's all gone as planned.");
        seen(&t, "rather large limbs");

        act(engine, &mut client, None, "enakh_pedestal_sigil_m", (3128, 0, 9319));
        assert_eq!(held(engine, &client, "enakh_sigil_m"), 1);
        for limb in ["enakh_arm_left", "enakh_arm_right", "enakh_leg_left", "enakh_leg_right"] {
            act(engine, &mut client, Some("chisel"), "enakh_fallen_statue_east_multiloc", FALLEN);
            assert_eq!(held(engine, &client, limb), 1, "{limb}");
        }
        assert_eq!(bits(engine, &client, "enakh_multivarbits", 16, 21), 63);

        let t = talk_near(
            engine,
            &mut client,
            FALLEN_LAZIM,
            &["Could you make these stone limbs easier to carry?"],
        );
        seen(&t, "Adversity builds character");
        let t = talk_near(
            engine,
            &mut client,
            FALLEN_LAZIM,
            &["Do you know where the statue's head is?"],
        );
        seen(&t, "I've been keeping it safe");
        assert_eq!(held(engine, &client, "enakh_statue_head_camel"), 1);

        // The limb doors: locked, then opened with the limb, and walked through.
        let locked = act(engine, &mut client, None, "enakh_door_left_leg", (3079, 0, 9334));
        said(&locked, "Nothing interesting happens.");
        for (door, at, limb, bit, line) in [
            ("enakh_door_left_leg", (3079, 0, 9334), "enakh_leg_left", 10, "F-for Avarrocka!"),
            ("enakh_door_left_arm", (3082, 0, 9287), "enakh_arm_left", 8, "Heh heh heh..."),
            ("enakh_door_right_leg", (3129, 0, 9290), "enakh_leg_right", 11, "that doesn't work!"),
            ("enakh_door_right_arm", (3126, 0, 9337), "enakh_arm_right", 9, "A temple fit for my lord."),
        ] {
            let t = act(engine, &mut client, Some(limb), door, at);
            seen(&t, line);
            assert!(flag(engine, &client, "enakh_varbits", bit), "{door} unlocked");
            assert_eq!(held(engine, &client, limb), 0);
            let before = [(at.0 - 1, at.2), (at.0, at.2 - 1), (at.0, at.2 + 1), (at.0 + 1, at.2)]
                .into_iter()
                .find(|&(x, z)| walkable(x, 0, z))
                .unwrap();
            act(engine, &mut client, None, door, at);
            let (x, _, z) = tile(engine, &client);
            assert_ne!((x, z), before, "through {door}");
        }

        for (sigil, at) in [
            ("z", (3097, 0, 9336)),
            ("r", (3111, 0, 9288)),
            ("k", (3080, 0, 9305)),
        ] {
            let pedestal = format!("enakh_pedestal_sigil_{sigil}");
            act(engine, &mut client, None, &pedestal, at);
            assert_eq!(held(engine, &client, &format!("enakh_sigil_{sigil}")), 1);
        }
        for (sigil, at, bit) in [
            ("m", (3097, 0, 9312), 13),
            ("z", (3104, 0, 9305), 12),
            ("r", (3104, 0, 9319), 14),
            ("k", (3111, 0, 9312), 15),
        ] {
            let door = format!("enakh_door_{sigil}_sigil");
            act(engine, &mut client, Some(&format!("enakh_sigil_{sigil}")), &door, at);
            assert!(flag(engine, &client, "enakh_varbits", bit), "{door} unlocked");
            act(engine, &mut client, None, &door, at);
        }

        climb(engine, &mut client, "enakh_temple_ladderup", (3104, 0, 9309));
        assert_eq!(tile(engine, &client).1, 1, "up the middle ladder");

        let t = act(engine, &mut client, Some("enakh_statue_head_camel"), "enakh_pedestal_multiloc", PEDESTAL);
        said(&t, "The head almost fits into the hollow, but there's a gap at one end.");
        let t = talk_near(
            engine,
            &mut client,
            FALLEN_LAZIM,
            &["Can you help me with this pedestal I've found?"],
        );
        seen(&t, "make a mould of the recess");
        let t = act(engine, &mut client, Some("softclay"), "enakh_pedestal_multiloc", PEDESTAL);
        said(&t, "You press the soft clay into the hollow, and make a positive mould of it.");
        assert_eq!(held(engine, &client, "enakh_camel_mould_positive"), 1);
        use_on_obj(engine, &mut client, "chisel", "enakh_granite_medium");
        assert_eq!(held(engine, &client, "enakh_stone_head_akthanakos"), 1);
        let t = act(engine, &mut client, Some("enakh_stone_head_akthanakos"), "enakh_pedestal_multiloc", PEDESTAL);
        said(&t, "You place the stone head into the hollow. It fits exactly.");
        seen(&t, "I would never desert my lord!");
        assert!(flag(engine, &client, "enakh_multivarbits", 4), "the head is in");
        assert_eq!(bits(engine, &client, "enakh_varbits", 0, 3), 2);
        let t = talk_near(engine, &mut client, "enakh_lazim_pedestal_multinpc", &[]);
        seen(&t, "Well done unlocking those doors");
        seen(&t, "The globes on the pedestal here");
        let t = act(engine, &mut client, Some("softclay"), "enakh_pedestal_multiloc", PEDESTAL);
        said(&t, "You press the soft clay onto the head, and make a camel mask from it.");
        assert_eq!(held(engine, &client, "enakh_camel_mask"), 1);
        no_errors(engine);
    });
}

/// Each of the other sand piles leads out, and opens its boulder as a way back in.
#[test]
fn the_other_sand_piles_open_their_boulders() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_piles", TEMPLE);
        for (side, pile, boulder) in [
            ("w", (3081, 1, 9306), (3146, 0, 2908)),
            ("n", (3087, 1, 9333), (3148, 0, 2937)),
            ("s", (3120, 1, 9289), (3189, 0, 2888)),
        ] {
            climb(engine, &mut client, "enakh_temple_sand_pile", pile);
            let (x, level, z) = tile(engine, &client);
            assert_eq!((x >> 6, level, z >> 6), (49, 0, 45), "{side}: on the surface");
            assert!(walkable(x, level, z), "{side}: surfaced on open ground");
            let name = format!("enakh_secret_boulder_multiloc_{side}");
            climb(engine, &mut client, &name, boulder);
            let (x, level, z) = tile(engine, &client);
            assert_eq!((x >> 6, level, z >> 6), (48, 1, 145), "{side}: back inside");
            assert!(walkable(x, level, z), "{side}: arrived on open ground");
        }
        no_errors(engine);
    });
}

const HEAD_IN: i32 = 1 << 4;
const MAGIC: usize = 6;

/// In the temple with the camel head in the pedestal.
fn login_puzzles(engine: &mut Engine, name: &str) -> HarnessClient {
    let client = login(engine, name, TEMPLE);
    set_var(engine, &client, "enakh_multivarbits", HEAD_IN);
    set_var(engine, &client, "enakh_varbits", 2);
    client
}

/// Stands `back` tiles from the npc on a free tile.
fn stand_by(engine: &mut Engine, client: &mut HarnessClient, npc: &str, back: i16) -> Nid {
    let (nid, x, z, level) = npcs(engine, npc)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    let (ax, az) = [(-back, 0), (0, -back), (0, back + 1), (back + 1, 0)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(ax, az)| walkable(ax, level, az))
        .unwrap_or_else(|| panic!("a tile near {npc}"));
    engine.harness_telejump(client.pid, ax, level, az);
    settle(engine, client, 3);
    nid
}

/// Waits out what a click started and answers its boxes.
fn hear(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut out = Conversation::default();
    for _ in 0..12 {
        engine.tick();
        let packets = client.packets();
        out.texts
            .extend(settexts(&packets).into_iter().map(|(_, t)| t));
        out.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
        if !out.texts.is_empty() {
            let more = converse(engine, client, choices, 200);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            out.texts.extend(more.texts);
            out.messages.extend(more.messages);
            break;
        }
    }
    settle(engine, client, 4);
    out
}

fn feed(engine: &mut Engine, client: &mut HarnessClient, food: &str, choices: &[&str]) -> Conversation {
    give(engine, client, 0, food);
    let nid = stand_by(engine, client, "enakh_pentyn", 1);
    let o = id(engine, "obj", food);
    client.op_npc_t(nid, BACKPACK, 0, o);
    hear(engine, client, choices)
}

/// Pentyn refuses the wrong food, takes bread, and feeding him lights the first globe.
#[test]
fn pentyn_is_fed_and_the_blood_globe_lights() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login_puzzles(engine, "enak_pentyn");
        let t = talk_near(engine, &mut client, "enakh_pentyn", &[]);
        seen(&t, "Have you come to torture me again?");
        seen(&t, "So very, very hungry.");
        let t = feed(engine, &mut client, "cabbage", &[]);
        seen(&t, "What do you take me for, a rabbit?");
        assert_eq!(held(engine, &client, "cabbage"), 1, "kept");
        assert!(!flag(engine, &client, "enakh_multivarbits", 0));
        let t = feed(engine, &mut client, "bread", &[]);
        seen(&t, "My daughter was learning to cook this when I left.");
        assert_eq!(held(engine, &client, "bread"), 0, "eaten");
        assert!(flag(engine, &client, "enakh_multivarbits", 0), "blood room");
        let t = talk_near(
            engine,
            &mut client,
            "enakh_pentyn",
            &["Tell me about the room with the furnace."],
        );
        seen(&t, "Are you feeling better now?");
        seen(&t, "A good breeze should do the trick.");
        no_errors(engine);
    });
}

fn cast(engine: &mut Engine, client: &mut HarnessClient, npc: &str, spell: &str, runes: &[&str]) {
    for (slot, rune) in runes.iter().enumerate() {
        let o = id(engine, "obj", rune);
        let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(slot as u16, o, 100);
    }
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[MAGIC] = 99;
    player.stats.levels[MAGIC] = 99;
    let nid = stand_by(engine, client, npc, 3);
    client.op_npc_t(nid, rs_test::names::com(spell), 0xFFFF, TypeId::NULL);
    settle(engine, client, 10);
}

/// Fire Bolt melts the fountain's ice and Wind Bolt clears the furnace's smoke, once Lazim and
/// Pentyn have been spoken to.
#[test]
fn bolts_melt_the_ice_and_clear_the_smoke() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login_puzzles(engine, "enak_bolts");
        cast(engine, &mut client, "enakh_dummy_fountain_multinpc", "magic:sb17", &["firerune", "airrune", "chaosrune"]);
        assert!(!flag(engine, &client, "enakh_multivarbits", 1), "not told yet");
        assert_eq!(held(engine, &client, "chaosrune"), 100, "no runes used");

        talk_near(engine, &mut client, "enakh_lazim_pedestal_multinpc", &[]);
        talk_near(engine, &mut client, "enakh_pentyn", &[]);
        cast(engine, &mut client, "enakh_dummy_fountain_multinpc", "magic:sb17", &["firerune", "airrune", "chaosrune"]);
        assert!(flag(engine, &client, "enakh_multivarbits", 1), "ice room");
        assert_eq!(held(engine, &client, "chaosrune"), 99);
        assert!(!flag(engine, &client, "enakh_multivarbits", 2));
        cast(engine, &mut client, "enakh_dummy_furnace_multinpc", "magic:sb8", &["firerune", "airrune", "chaosrune"]);
        assert!(flag(engine, &client, "enakh_multivarbits", 2), "smoke room");
        assert_eq!(held(engine, &client, "chaosrune"), 99);
        no_errors(engine);
    });
}

/// The dark room's insects bite until a brazier is lit; all six light the fourth globe.
#[test]
fn six_braziers_light_the_dark_room() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login_puzzles(engine, "enak_braziers");
        let full = bits(engine, &client, "varplayer_1240", 1, 15);
        engine.harness_telejump(client.pid, 3115, 1, 9307);
        settle(engine, &mut client, 20);
        assert!(bits(engine, &client, "varplayer_1240", 1, 15) < full, "bitten");

        give(engine, &client, 1, "tinderbox");
        for (n, fuel, at) in [
            (1, "logs", (3114, 1, 9306)),
            (2, "oak_logs", (3116, 1, 9306)),
            (3, "willow_logs", (3118, 1, 9306)),
            (4, "maple_logs", (3114, 1, 9309)),
            (5, "unlit_candle", (3116, 1, 9309)),
            (6, "coal", (3118, 1, 9309)),
        ] {
            assert!(!flag(engine, &client, "enakh_multivarbits", 3));
            give(engine, &client, 0, fuel);
            act(engine, &mut client, Some(fuel), &format!("enakh_brazier_{n}_multiloc"), at);
            assert_eq!(held(engine, &client, fuel), 0, "brazier {n} takes {fuel}");
            assert!(flag(engine, &client, "enakh_multivarbits", 4 + n), "brazier {n} lit");
        }
        assert!(flag(engine, &client, "enakh_multivarbits", 3), "shadow room");
        let now = bits(engine, &client, "varplayer_1240", 1, 15);
        settle(engine, &mut client, 20);
        assert!(bits(engine, &client, "varplayer_1240", 1, 15) >= now, "no more bites");
        no_errors(engine);
    });
}

/// The barrier holds until the four globes are lit; then Lazim warns of the skeletons and the
/// barrier lets the player through.
#[test]
fn the_barrier_opens_when_the_four_rooms_are_solved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login_puzzles(engine, "enak_barrier");
        let wall = id(engine, "loc", "enakh_magic_wall");
        engine.harness_telejump(client.pid, 3104, 1, 9318);
        settle(engine, &mut client, 3);
        client.op_loc(1, 3104, 9319, wall);
        settle(engine, &mut client, 8);
        assert!(tile(engine, &client).2 <= 9319, "held back");

        set_var(engine, &client, "enakh_multivarbits", HEAD_IN | 0xf);
        client.op_loc(1, 3104, 9319, wall);
        settle(engine, &mut client, 8);
        assert!(tile(engine, &client).2 >= 9320, "through: {:?}", tile(engine, &client));

        let t = talk_near(engine, &mut client, "enakh_lazim_pedestal_multinpc", &[]);
        seen(&t, "huge skeletons");
        no_errors(engine);
    });
}

/// From the first Boneguard to completion: Crumble Undead, the second Boneguard's talk under
/// Protect from Melee, three trimmed loads on the wall, Akthanakos and the rewards.
#[test]
fn the_wall_frees_akthanakos_and_completes_the_quest() {
    const XP: [usize; 4] = [6, 11, 12, 14];
    const AKTH: &str = "enakh_akthanakos_multinpc";
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login_puzzles(engine, "enak_finale");
        for _ in 0..20 {
            if quest(engine, &client) == 50 {
                break;
            }
            for (slot, rune) in ["earthrune", "airrune", "chaosrune"].iter().enumerate() {
                give_many(engine, &client, slot as u16, rune, 100);
            }
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.base_levels[MAGIC] = 99;
            player.stats.levels[MAGIC] = 99;
            let nid = stand_by(engine, &mut client, "npc_3128", 3);
            client.op_npc_t(nid, rs_test::names::com("magic:sb19"), 0xFFFF, TypeId::NULL);
            let t = hear(engine, &mut client, &[]);
            if quest(engine, &client) == 50 {
                seen(&t, "I no longer need these bones of mine");
            }
        }
        assert_eq!(quest(engine, &client), 50, "crumble undead freed the guard");

        let nid = stand_by(engine, &mut client, "npc_3128", 1);
        let tile = |engine: &Engine, client: &HarnessClient| {
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            (c.x(), c.z())
        };
        let from = tile(engine, &client);
        client.op_npc(1, nid);
        settle(engine, &mut client, 6);
        let to = tile(engine, &client);
        assert!(
            from.0.abs_diff(to.0).max(from.1.abs_diff(to.1)) >= 3,
            "climbed over the pile: {from:?} {to:?}"
        );

        set_var(engine, &client, "activated_prayers", 1 << 14);
        let t = talk_near(
            engine,
            &mut client,
            AKTH,
            &[
                "About this wall...",
                "Where do I get the stone?",
                "Could you tell me more about yourself?",
                "Okay, I'll start building.",
            ],
        );
        seen(&t, "I am impressed");
        seen(&t, "pile of rubble nearby");
        assert_eq!(quest(engine, &client), 60);
        set_var(engine, &client, "activated_prayers", 0);

        let t = talk_near(engine, &mut client, "enakh_enakhra_multinpc", &[]);
        seen(&t, "determined to meddle");

        give(engine, &client, 3, "chisel");
        let mut said_no = Conversation::default();
        for load in 1..=3 {
            act(engine, &mut client, None, "enakh_rubblepile_by_largewall", (3108, 1, 9295));
            assert_eq!(held(engine, &client, "enakh_sandstone_large"), 1, "load {load}");
            on_wall(engine, &mut client, "enakh_sandstone_large");
            assert_eq!(held(engine, &client, "enakh_sandstone_large"), 0, "load {load} placed");
            said_no = on_wall(engine, &mut client, "chisel");
        }
        seen(&said_no, "No! What have you done?");
        assert_eq!(quest(engine, &client), 65);

        let xp: Vec<_> = XP
            .iter()
            .map(|&s| engine.harness_player(client.pid).unwrap().stats.xp[s])
            .collect();
        let qp = var(engine, &client, "qp");
        let t = talk_near(engine, &mut client, AKTH, &[]);
        seen(&t, "please take this amulet of mine");
        seen(&t, "end your worthless existence");
        assert_eq!(quest(engine, &client), 70);
        assert_eq!(held(engine, &client, "camulet"), 1);
        for (&s, before) in XP.iter().zip(xp) {
            let now = engine.harness_player(client.pid).unwrap().stats.xp[s];
            assert_eq!(now - before, 70000, "stat {s}");
        }
        assert_eq!(var(engine, &client, "qp") - qp, 2, "two quest points");
        no_errors(engine);
    });
}

fn give_many(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

/// Uses a held item on the wall from its north side.
fn on_wall(engine: &mut Engine, client: &mut HarnessClient, obj: &str) -> Conversation {
    engine.harness_telejump(client.pid, 3102, 1, 9292);
    settle(engine, client, 3);
    let t = id(engine, "loc", "enakh_largewall_r_multiloc");
    let slot = slot_of(engine, client, obj) as u16;
    let o = id(engine, "obj", obj);
    client.op_loc_t(3100, 9291, t, BACKPACK, slot, o);
    hear(engine, client, &[])
}

const COMPLETE: i32 = 70;
/// `enakh_camulet_charge`, bits 29-31 of `enakh_quest_expositbits`: the charges used.
const CHARGE_SHIFT: u32 = 29;
const OP_CHECK: u8 = 3;
const OP_RUB: u8 = 7;

fn used_charges(engine: &Engine, client: &HarnessClient) -> i32 {
    bits(engine, client, "enakh_quest_expositbits", CHARGE_SHIFT, 31)
}

/// The harness logs in on Tutorial Island, where no teleport works: stands the player in Lumbridge.
fn leave_tutorial_island(engine: &mut Engine, client: &mut HarnessClient) {
    engine.harness_telejump(client.pid, 3222, 0, 3218);
    settle(engine, client, 3);
}

/// Clicks a backpack op of the Camulet and reads what follows.
fn camulet(engine: &mut Engine, client: &mut HarnessClient, op: u8, choices: &[&str]) -> Conversation {
    let slot = slot_of(engine, client, "camulet") as u16;
    let o = id(engine, "obj", "camulet");
    client.if_button(op, BACKPACK, slot, o);
    answer(engine, client, choices)
}

/// Reads what a Camulet click opens. Its menu comes on the first tick, so the packets must reach
/// `converse` unread: [`hear`] would take the option texts first.
fn answer(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let t = converse(engine, client, choices, 30);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    settle(engine, client, 4);
    t
}

/// Rubbing offers Enakhra's Temple, takes a charge and lands on the top floor; with none left it
/// only says so. https://youtu.be/An8-QZnFEhY (23 February 2008).
#[test]
fn the_camulet_has_four_teleports_to_the_temple() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_rub", COMPLETE);
        leave_tutorial_island(engine, &mut client);
        give(engine, &client, 0, "camulet");

        let t = camulet(engine, &mut client, OP_CHECK, &[]);
        said(&t, "Your Camulet has 4 charges left.");

        let from = tile(engine, &client);
        let t = camulet(engine, &mut client, OP_RUB, &["Nowhere."]);
        said(&t, "You rub the amulet...");
        settle(engine, &mut client, 8);
        assert_eq!(tile(engine, &client), from, "Nowhere stays");
        assert_eq!(used_charges(engine, &client), 0);

        for charge in 1..=4 {
            engine.harness_telejump(client.pid, from.0, from.1, from.2);
            settle(engine, &mut client, 3);
            camulet(engine, &mut client, OP_RUB, &["Enakhra's Temple."]);
            settle(engine, &mut client, 8);
            let at = tile(engine, &client);
            assert_eq!(at.1, 2, "the top floor: {at:?}");
            assert!(at.0.abs_diff(3108) < 6 && at.2.abs_diff(9320) < 6, "{at:?}");
            assert_eq!(used_charges(engine, &client), charge);
        }

        let t = camulet(engine, &mut client, OP_CHECK, &[]);
        said(&t, "Your Camulet has no charges left.");
        said(&t, "You can recharge it by applying camel dung.");

        engine.harness_telejump(client.pid, from.0, from.1, from.2);
        settle(engine, &mut client, 3);
        let t = camulet(engine, &mut client, OP_RUB, &[]);
        said(&t, "You rub the amulet...");
        seen(&t, "Your Camulet has run out of teleport charges. You can renew them by applying camel dung.");
        assert_eq!(tile(engine, &client), from);
        no_errors(engine);
    });
}

/// Worn, the Camulet's one op is Rub (param 528).
#[test]
fn the_worn_camulet_can_be_rubbed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_worn", COMPLETE);
        leave_tutorial_island(engine, &mut client);
        give(engine, &client, 0, "camulet");
        let o = id(engine, "obj", "camulet");
        client.if_button(2, BACKPACK, 0, o);
        settle(engine, &mut client, 4);
        assert_eq!(held(engine, &client, "camulet"), 0, "worn");

        client.if_button(2, rs_test::names::com("wornitems:front"), 0xFFFF, TypeId::NULL);
        answer(engine, &mut client, &["Enakhra's Temple."]);
        settle(engine, &mut client, 8);
        assert_eq!(tile(engine, &client).1, 2, "{:?}", tile(engine, &client));
        assert_eq!(used_charges(engine, &client), 1);
        no_errors(engine);
    });
}

/// A bucket of Ugthanki dung refills all four charges, whichever is used on the other.
#[test]
fn camel_dung_recharges_the_camulet() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_dung", COMPLETE);
        give(engine, &client, 0, "camulet");
        for (used, target) in [
            ("feud_camel_pooh_bucket", "camulet"),
            ("camulet", "feud_camel_pooh_bucket"),
        ] {
            let v = var(engine, &client, "enakh_quest_expositbits");
            set_var(engine, &client, "enakh_quest_expositbits", v | (4 << CHARGE_SHIFT));
            give(engine, &client, 1, "feud_camel_pooh_bucket");
            use_on_obj(engine, &mut client, used, target);
            assert_eq!(used_charges(engine, &client), 0, "{used} on {target}");
            assert_eq!(held(engine, &client, "feud_camel_pooh_bucket"), 0);
            assert_eq!(held(engine, &client, "bucket_empty"), 1);
            assert_eq!(quest(engine, &client), COMPLETE);
            let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
            let pid = client.pid;
            let slot = slot_of(engine, &client, "bucket_empty") as u16;
            engine
                .harness_player_mut(pid)
                .unwrap()
                .invs
                .get_mut(&inv)
                .unwrap()
                .delete_slot(slot);
        }
        // Full: the dung is kept.
        give(engine, &client, 1, "feud_camel_pooh_bucket");
        use_on_obj(engine, &mut client, "feud_camel_pooh_bucket", "camulet");
        assert_eq!(held(engine, &client, "feud_camel_pooh_bucket"), 1);
        no_errors(engine);
    });
}

/// Lazim's two post-quest talks, and the replacement Camulet.
#[test]
fn lazim_after_the_quest_replaces_a_lost_camulet() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "enak_after", COMPLETE);
        // enakh_where_is_lazim, bits 0-3: the altar floor.
        set_var(engine, &client, "enakh_varbits", 3);
        const ALTAR: &str = "enakh_lazim_altar_multinpc";

        let t = talk_near(engine, &mut client, ALTAR, &["Sure, sign me up!"]);
        seen(&t, "I want knowledge!");
        seen(&t, "What else do you expect?");
        assert_eq!(held(engine, &client, "camulet"), 0);

        let t = talk_near(engine, &mut client, ALTAR, &[]);
        seen(&t, "defective brain");
        seen(&t, "You dropped it in here when you left.");
        seen(&t, "Try not to lose it next time.");
        assert_eq!(held(engine, &client, "camulet"), 1);

        let t = talk_near(engine, &mut client, ALTAR, &[]);
        seen(&t, "At least I got a nice amulet for my trouble.");
        assert_eq!(held(engine, &client, "camulet"), 1);
        no_errors(engine);
    });
}

/// After the quest the barrier says how easily it is passed (the 2008 recording).
#[test]
fn after_the_quest_the_barrier_is_easy() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login_puzzles(engine, "enak_easy");
        set_quest(engine, &client, COMPLETE);
        set_var(engine, &client, "enakh_multivarbits", HEAD_IN | 0xf);
        let wall = id(engine, "loc", "enakh_magic_wall");
        engine.harness_telejump(client.pid, 3104, 1, 9318);
        settle(engine, &mut client, 3);
        client.op_loc(1, 3104, 9319, wall);
        let t = hear(engine, &mut client, &[]);
        said(&t, "You walk through the barrier easily.");
        assert!(tile(engine, &client).2 >= 9320, "through: {:?}", tile(engine, &client));
        no_errors(engine);
    });
}

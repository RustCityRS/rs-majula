//! Family Crest at 647 (`quests/quest_crest`): 289's quest on cache 786's npcs, locs and
//! objs. The spec is rs-majula-spec 647/quests/family_crest.toml; its dialogue is 289's
//! (no dated 647 recording of the lines is on file).

#![cfg(all(since_647, before_742))]

use rs_engine::harness::HarnessClient;
use rs_engine::Engine;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_pack::cache::VarValue;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_util::npc_id::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const BACKPACK: i32 = 149 << 16;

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


fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "crestquest", stage);
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

/// Talks to the npc of that name, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, x, z) = npcs(engine, npc)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    // A tile beside the npc with no wall between them.
    let at = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
                dx,
                dz,
            )
        })
        .find(|&(ax, az, dx, dz)| {
            walkable(ax, 0, az)
                && rsmod::can_travel(0, ax, az, -dx, -dz, 1, 0, CollisionType::Normal)
        })
        .map(|(ax, az, ..)| (ax, az))
        .expect("a tile beside the npc");
    tele(engine, client, at);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 300);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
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
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    assert!(walkable(x, 0, z), "({x}, {z}) is walkable");
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 3);
}

/// Every spawned npc of that name: its nid and tile.
fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .collect()
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "289 has {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

#[allow(dead_code)]
fn tells(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "289 has {line:?}; chat {:?} (texts {:?})",
        t.messages,
        t.texts
    );
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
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
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

/// An item used on an npc (`OPNPCT`), and what it shows.
fn use_on_npc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    nid: Nid,
) -> Conversation {
    let slot = slot_of(engine, client, obj);
    let o = id(engine, "obj", obj);
    client.op_npc_t(nid, BACKPACK, slot as u16, o);
    converse(engine, client, &[], 12)
}

/// Councillor Halgrive gives the job and the feed, and Doctor Orbon sells the suit for 100
/// coins, with 289's lines.
const DIMINTHEIS: &str = "zemo_dimintheis_original";

#[test]
fn dimintheis_sends_the_player_to_caleb_who_trades_the_crest_for_fish() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cr_start", 0);
        let t = talk(
            engine,
            &mut client,
            DIMINTHEIS,
            &[
                "Hi, I am a bold adventurer.",
                "So where is this crest?",
                "Ok, I will help you.",
            ],
        );
        says(&t, &["I thank you greatly adventurer!"]);
        assert_eq!(var(engine, &client, "crestquest"), 1);

        let t = talk(
            engine,
            &mut client,
            "caleb_fitzharmon",
            &[
                "Are you Caleb Fitzharmon?",
                "So can I have your bit?",
                "Ok, I will get those.",
            ],
        );
        says(&t, &["You will? It would help me a lot!"]);
        assert_eq!(var(engine, &client, "crestquest"), 2);

        for (slot, fish) in ["swordfish", "bass", "tuna", "salmon", "shrimp"]
            .iter()
            .enumerate()
        {
            give(engine, &client, slot as u16, fish);
        }
        let t = talk(
            engine,
            &mut client,
            "caleb_fitzharmon",
            &["Thank you very much!"],
        );
        says(&t, &["Got them all with me."]);
        assert_eq!(var(engine, &client, "crestquest"), 3);
        assert_eq!(held(engine, &client, "avan_crest"), 1);
        assert_eq!(held(engine, &client, "swordfish"), 0);
        no_errors(engine);
    });
}

#[test]
fn avan_johnathon_and_the_crest_pieces() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // Avan takes the perfect gold jewellery for his piece.
        let mut client = login(engine, "cr_avan", 7);
        give(engine, &client, 0, "perfect_ruby_ring");
        give(engine, &client, 1, "perfect_ruby_necklace");
        let t = talk(engine, &mut client, "avan", &[]);
        says(&t, &["These... these are exquisite!"]);
        assert_eq!(var(engine, &client, "crestquest"), 8);
        assert_eq!(held(engine, &client, "caleb_crest"), 1);
        assert_eq!(held(engine, &client, "perfect_ruby_ring"), 0);

        // Johnathon is cured by an antipoison used on him.
        let mut client = login(engine, "cr_john", 9);
        give(engine, &client, 0, "4doseantipoison");
        let (nid, x, z) = npcs(engine, "johnathon_fitzharmon")[0];
        let t = {
            tele_level(engine, &mut client, (x, z), 1);
            use_on_npc(engine, &mut client, "4doseantipoison", nid)
        };
        says(&t, &["That's completely cured me!"]);
        assert_eq!(var(engine, &client, "crestquest"), 10);

        // The three pieces are combined by using one on another.
        let mut client = login(engine, "cr_combine", 10);
        give(engine, &client, 0, "avan_crest");
        give(engine, &client, 1, "caleb_crest");
        give(engine, &client, 2, "johnathon_crest");
        use_item_on_item(engine, &mut client, "avan_crest", "caleb_crest");
        assert_eq!(held(engine, &client, "family_crest"), 1);
        assert_eq!(held(engine, &client, "avan_crest"), 0);
        no_errors(engine);
    });
}

#[test]
fn the_finished_crest_completes_the_quest_and_the_gauntlets_are_offered_again() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "cr_done", 10);
        give(engine, &client, 0, "family_crest");
        let t = talk(engine, &mut client, DIMINTHEIS, &[]);
        says(&t, &["I have retrieved your crest."]);
        assert_eq!(var(engine, &client, "crestquest"), 11);
        assert_eq!(held(engine, &client, "steel_gauntlets"), 1);
        assert_eq!(held(engine, &client, "family_crest"), 0);

        // Caleb makes the steel gauntlets cooking gauntlets.
        let t = talk(
            engine,
            &mut client,
            "caleb_fitzharmon",
            &["Yes, please do that for me."],
        );
        says(&t, &["I can slightly alter these gauntlets"]);
        assert_eq!(held(engine, &client, "gauntlets_of_cooking"), 1);
        assert_eq!(held(engine, &client, "steel_gauntlets"), 0);
        no_errors(engine);
    });
}

fn tele_level(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// An item used on another item (`OPHELDT`).
fn use_item_on_item(engine: &mut Engine, client: &mut HarnessClient, obj: &str, on: &str) {
    let slot = slot_of(engine, client, obj);
    let on_slot = slot_of(engine, client, on);
    let (o, w) = (id(engine, "obj", obj), id(engine, "obj", on));
    client.if_button_t(BACKPACK, slot as u16, o, BACKPACK, on_slot as u16, w);
    converse(engine, client, &[], 12);
}

/// Where an npc's script's loot lands, the player's level, and a tick that keeps the
/// session alive and the player on 99 hitpoints (the dungeons' monsters attack).
fn tick(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    if n.is_multiple_of(4) {
        client.send(ClientProt::NoTimeout, &[]);
    }
    engine.tick();
    client.packets();
    if let Some(p) = engine.harness_player_mut(client.pid) {
        p.stats.levels[HITPOINTS] = 99;
        rs_test::life::set(p, 99 * rs_test::life::SCALE);
    }
}

const ATTACK: usize = 0;
const DEFENCE: usize = 1;
const HITPOINTS: usize = 3;
const MAGIC: usize = 6;
const CRAFTING: usize = 12;
const SMITHING: usize = 13;
const MINING: usize = 14;

/// Clicks, and clicks again every 15 ticks as a player would after an interruption,
/// until `done`.
fn until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    what: &str,
    max: usize,
    mut click: impl FnMut(&mut Engine, &mut HarnessClient),
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) {
    for n in 0..max {
        if done(engine, client) {
            return;
        }
        if n % 15 == 0 {
            click(engine, client);
        }
        tick(engine, client, n);
    }
    panic!("{what}: not done; player at {:?}", coord(engine, client));
}

fn walk(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) {
    until(
        engine,
        client,
        &format!("walk to {to:?}"),
        300,
        |_, c| c.move_gameclick(to.0, to.1),
        |e, c| coord(e, c) == to,
    );
}

fn click_loc(engine: &Engine, client: &mut HarnessClient, loc: &str, (x, z): (u16, u16)) {
    client.op_loc(1, x, z, id(engine, "loc", loc));
}

/// Walks to the door's near tile, opens it, and is through to `far`.
fn through(
    engine: &mut Engine,
    client: &mut HarnessClient,
    door: &str,
    at: (u16, u16),
    near: (u16, u16),
    far: (u16, u16),
) {
    walk(engine, client, near);
    until(
        engine,
        client,
        &format!("through {door}"),
        100,
        |e, c| click_loc(e, c, door, at),
        |e, c| coord(e, c) == far,
    );
    for n in 0..4 {
        tick(engine, client, n);
    }
}

/// Pulls the lever `loc` at `at`, and reads its bit of the quest's varp.
fn pull(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
    bit: u32,
    up: bool,
) {
    until(
        engine,
        client,
        &format!("pull {loc}"),
        100,
        |e, c| click_loc(e, c, loc, at),
        |e, c| (var(e, c, "crest_spells_levers_gauntlets") >> bit & 1 == 1) == up,
    );
    for n in 0..3 {
        tick(engine, client, n);
    }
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

/// The whole quest on one player, from the first talk to the reward, with no stage set by
/// hand. Long journeys between towns are teleports; the perfect gold dungeon is entered
/// by teleport too, at the tile The Slug Menace's ruin entrance (PR #384) leads to, and its
/// levers and doors are used, and walked through, as a player does.
#[test]
fn family_crest_plays_from_the_first_talk_to_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("cr_full").expect("login");
        settle(engine, &mut client, 10);
        assert_eq!(var(engine, &client, "crestquest"), 0);
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in [
            ATTACK, DEFENCE, HITPOINTS, MAGIC, CRAFTING, SMITHING, MINING,
        ] {
            player.stats.base_levels[stat] = 99;
            player.stats.levels[stat] = 99;
        }

        // The scorpions and hellhounds on the way hit the player, and auto retaliate would
        // replace a talk or a swing: turned off on the combat tab.
        client.if_button(
            1,
            rs_test::names::com("combat_side:auto_retaliate"),
            0xFFFF,
            TypeId::NULL,
        );
        settle(engine, &mut client, 2);

        talk(
            engine,
            &mut client,
            DIMINTHEIS,
            &[
                "Hi, I am a bold adventurer.",
                "So where is this crest?",
                "Ok, I will help you.",
            ],
        );
        assert_eq!(var(engine, &client, "crestquest"), 1);
        talk(
            engine,
            &mut client,
            "caleb_fitzharmon",
            &[
                "Are you Caleb Fitzharmon?",
                "So can I have your bit?",
                "Ok, I will get those.",
            ],
        );
        assert_eq!(var(engine, &client, "crestquest"), 2);
        for (slot, fish) in ["swordfish", "bass", "tuna", "salmon", "shrimp"]
            .iter()
            .enumerate()
        {
            give(engine, &client, slot as u16, fish);
        }
        talk(
            engine,
            &mut client,
            "caleb_fitzharmon",
            &["Uh... what happened to the rest of it?"],
        );
        assert_eq!(var(engine, &client, "crestquest"), 4);
        talk(
            engine,
            &mut client,
            "gem_trader",
            &["I'm in search of a man named Avan Fitzharmon."],
        );
        assert_eq!(var(engine, &client, "crestquest"), 5);
        talk(
            engine,
            &mut client,
            "avan",
            &["I'm looking for a man named Avan Fitzharmon."],
        );
        assert_eq!(var(engine, &client, "crestquest"), 6);
        talk(
            engine,
            &mut client,
            "boot_the_dwarf",
            &["Hello. I'm in search of very high quality gold."],
        );
        assert_eq!(var(engine, &client, "crestquest"), 7);

        // The perfect gold dungeon.
        tele(engine, &mut client, (2696, 9683));
        give(engine, &client, 1, "rune_pickaxe");
        let (north, south, room) = ((2722, 9710), (2724, 9669), (2722, 9718));
        let (h2, g2, i2, hg) = ((2719, 9672), (2722, 9672), (2727, 9690), (2723, 9710));
        pull(engine, &mut client, "leverg", north, 5, true);
        through(engine, &mut client, "famcrest_doorg2h1", g2, g2, (2722, 9671));
        pull(engine, &mut client, "leverh", south, 6, true);
        through(engine, &mut client, "famcrest_doorh2", h2, (2719, 9671), h2);
        pull(engine, &mut client, "leverg2", north, 5, false);
        through(engine, &mut client, "famcrest_doorh2g1", hg, hg, (2723, 9711));
        pull(engine, &mut client, "leveri", room, 4, true);
        through(engine, &mut client, "famcrest_doorh2g1", hg, (2723, 9711), hg);
        pull(engine, &mut client, "leverg", north, 5, true);
        through(engine, &mut client, "famcrest_doorh2", h2, h2, (2719, 9671));
        pull(engine, &mut client, "leverh2", south, 6, false);
        through(engine, &mut client, "famcrest_doorg2h1", g2, (2722, 9671), g2);
        through(engine, &mut client, "famcrest_doori2h1", i2, i2, (2728, 9690));

        // The hellhounds beside the rock hit the player: the rock is clicked again often, as a
        // player mines here.
        // The same rock twice: it stays empty until it respawns, and the player waits beside it.
        // The hellhounds gather round and block the way to the other rocks.
        let mut said: Vec<String> = Vec::new();
        let mut trace: std::collections::VecDeque<String> = Default::default();
        for n in 0..900 {
            if held(engine, &client, "perfect_gold_ore") == 2 {
                break;
            }
            if n % 5 == 0 {
                click_loc(engine, &mut client, "goldrock2", (2737, 9689));
            }
            for t in 0..2 {
                if t == 1 && n % 4 == 0 {
                    client.send(ClientProt::NoTimeout, &[]);
                }
                engine.tick();
                let mut now = Vec::new();
                for (_, _, m) in rs_test::server::messages(&client.packets()) {
                    now.push(m.clone());
                    if !said.contains(&m) {
                        said.push(m);
                    }
                }
                if n % 5 == 0 || !now.is_empty() {
                    let delay = var(engine, &client, "action_delay");
                    let p = engine.harness_player(client.pid).unwrap();
                    trace.push_back(format!(
                        "n {n}.{t} clock {:?} target {} op {:?} delay {delay} {now:?}",
                        engine.clock,
                        p.interaction.target.is_some(),
                        p.interaction.target_op,
                    ));
                    if trace.len() > 14 {
                        trace.pop_front();
                    }
                }
                let p = engine.harness_player_mut(client.pid).unwrap();
                p.stats.levels[HITPOINTS] = 99;
                rs_test::life::set(p, 99 * rs_test::life::SCALE);
            }
        }
        let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
        let carried: Vec<String> = (0..28)
            .filter_map(|slot| {
                let p = engine.harness_player(client.pid)?;
                let o = p.invs.get(&inv)?.get(slot)?;
                Some(format!("{slot}:{:?}x{}", o.obj, o.num))
            })
            .collect();
        let rock: Vec<String> = engine
            .zones
            .zone(2737, 0, 9689)
            .expect("the rock's zone")
            .locs
            .iter()
            .filter(|l| l.is_at(2737, 9689))
            .map(|l| {
                format!(
                    "{:?} {:?} visible {} changed {} due {:?}",
                    l.id(),
                    l.layer(),
                    l.visible(),
                    l.is_changed(),
                    l.last_clock()
                )
            })
            .collect();
        let state = {
            let p = engine.harness_player(client.pid).unwrap();
            format!(
                "delayed {} target {} op {:?} modal {} action_delay {} macro_event {} said {said:?} trace {trace:?}",
                p.state.delayed,
                p.interaction.target.is_some(),
                p.interaction.target_op,
                p.modal_state,
                var(engine, &client, "action_delay"),
                var(engine, &client, "macro_event"),
            )
        };
        assert_eq!(
            held(engine, &client, "perfect_gold_ore"),
            2,
            "two perfect gold ore mined; {state}; carried {carried:?}; at {:?}; clock {:?}; rock {rock:?}",
            coord(engine, &client),
            engine.clock
        );

        // Al Kharid's furnace: two bars, then a ruby ring and necklace.
        tele(engine, &mut client, (3275, 3186));
        let furnace = (3272, 3185);
        let use_on_furnace = |obj: &'static str| {
            move |e: &mut Engine, c: &mut HarnessClient| {
                let slot = slot_of(e, c, obj) as u16;
                let loc = id(e, "loc", "furnace_11666");
                let o = id(e, "obj", obj);
                c.op_loc_t(furnace.0, furnace.1, loc, BACKPACK, slot, o);
            }
        };
        until(
            engine,
            &mut client,
            "smelt two perfect gold bars",
            200,
            use_on_furnace("perfect_gold_ore"),
            |e, c| held(e, c, "perfect_gold_bar") == 2,
        );
        for (slot, obj) in ["ruby", "ruby", "ring_mould", "necklace_mould"]
            .iter()
            .enumerate()
        {
            give(engine, &client, 10 + slot as u16, obj);
        }
        for (button, product) in [
            ("crafting_gold:ruby_ring", "perfect_ruby_ring"),
            ("crafting_gold:ruby_necklace", "perfect_ruby_necklace"),
        ] {
            use_on_furnace("perfect_gold_bar")(engine, &mut client);
            converse(engine, &mut client, &[], 12);
            client.if_button(1, rs_test::names::com(button), 0xFFFF, TypeId::NULL);
            converse(engine, &mut client, &[], 12);
            assert_eq!(held(engine, &client, product), 1, "{product} is made");
        }

        talk(engine, &mut client, "avan", &[]);
        assert_eq!(var(engine, &client, "crestquest"), 8);
        assert_eq!(held(engine, &client, "caleb_crest"), 1);

        // Johnathon is upstairs in the Jolly Boar Inn.
        tele(engine, &mut client, (3285, 3492));
        until(
            engine,
            &mut client,
            "climb the inn's stairs",
            60,
            |e, c| click_loc(e, c, "fai_varrock_stairs_taller", (3285, 3493)),
            |e, c| e.harness_player(c.pid).unwrap().pathing.coord.y() == 1,
        );
        let (nid, ..) = npcs(engine, "johnathon_fitzharmon")[0];
        talk_to(&mut client, nid);
        converse(engine, &mut client, &[], 100);
        assert_eq!(var(engine, &client, "crestquest"), 9);
        give(engine, &client, 20, "4doseantipoison");
        use_on_npc(engine, &mut client, "4doseantipoison", nid);
        assert_eq!(var(engine, &client, "crestquest"), 10);

        // Chronozon, hit once with each of the four blasts, drops the third piece.
        for (slot, rune) in ["airrune", "waterrune", "earthrune", "firerune", "deathrune"]
            .iter()
            .enumerate()
        {
            give_many(engine, &client, 21 + slot as u16, rune, 10_000);
        }
        tele(engine, &mut client, (3087, 9932));
        let chronozon = npcs(engine, "chronozon");
        assert_eq!(chronozon.len(), 1, "Chronozon is in his lair");
        let nid = chronozon[0].0;
        let mut at = (chronozon[0].1, chronozon[0].2);
        let spells = ["magic:sb20", "magic:sb23", "magic:sb27", "magic:sb32"];
        let mut casts = 0;
        for n in 0..6000 {
            match npcs(engine, "chronozon").first() {
                Some(&(_, x, z)) => at = (x, z),
                None => break,
            }
            if n % 8 == 0 {
                let spell = rs_test::names::com(spells[casts % 4]);
                client.op_npc_t(nid, spell, 0xFFFF, TypeId::NULL);
                casts += 1;
            }
            tick(engine, &mut client, n);
        }
        for n in 0..5 {
            tick(engine, &mut client, n);
        }
        until(
            engine,
            &mut client,
            "take Johnathon's piece",
            60,
            |e, c| c.op_obj(3, at.0, at.1, id(e, "obj", "johnathon_crest")),
            |e, c| held(e, c, "johnathon_crest") == 1,
        );

        use_item_on_item(engine, &mut client, "avan_crest", "caleb_crest");
        assert_eq!(held(engine, &client, "family_crest"), 1);
        talk(engine, &mut client, DIMINTHEIS, &[]);
        assert_eq!(var(engine, &client, "crestquest"), 11);
        assert_eq!(held(engine, &client, "steel_gauntlets"), 1);
        assert_eq!(held(engine, &client, "family_crest"), 0);
        no_errors(engine);
    });
}

//! Horror from the Deep at 647 (`quests/quest_horror`): 289's quest on cache 786. Larrissa
//! (`horror_girlfriend_prequest`, spawn 0,39,56 / 12,51 = 2508,3635) starts it when asked
//! "With what?" and the quest is accepted. Spec: rs-majula-spec 647/quests/horror_from_deep.toml.

#![cfg(all(since_647, before_742))]

use crate::client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_inv::{Inventory, StackMode};
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

static TURN: Mutex<()> = Mutex::new(());

#[test]
fn larrissa_starts_horror_from_the_deep() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("horror_hero")
            .expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        let id = engine
            .cache
            .npcs
            .get_by_debugname("horror_girlfriend_prequest")
            .unwrap()
            .id;
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == TypeId::new(id.g2()))
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                )
            })
            .expect("Larrissa is spawned");
        engine.harness_telejump(client.pid, x, 0, z.wrapping_sub(1));
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["With what?", "But how can I help?", "Okay, I'll help!"],
            60,
        );
        // The conversation ends on the follow-up menu once the quest has begun.
        assert_eq!(
            talk.unanswered.as_deref(),
            Some(
                &[
                    "Where is your cousin?".to_string(),
                    "How can I fix the bridge?".to_string(),
                    "I'll see what I can do".to_string(),
                ][..]
            ),
            "the menu after accepting"
        );
        let varp = engine
            .cache
            .varps
            .get_by_debugname("deephorror")
            .unwrap()
            .id;
        let raw = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(varp.g2())
            .as_int();
        assert_eq!(raw & 0x7ff, 1, "horrorquest started; said {:?}", talk.texts);
    });
}

const BACKPACK: i32 = 149 << 16;
/// `^barcrawl_complete`, the outpost gate's requirement.
const BARCRAWL_COMPLETE: i32 = 2;
/// The life points' varp (bit 0 is another's).
const LIFE: u16 = 1240;
const MOTHER: [&str; 6] = [
    "horror_dagganoth_air",
    "horror_dagganoth_water",
    "horror_dagganoth_melee",
    "horror_dagganoth_earth",
    "horror_dagganoth_fire",
    "horror_dagganoth_ranged",
];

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

#[track_caller]
fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

/// `%horrorquest`: the low bits of `deephorror`.
#[track_caller]
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "deephorror") & 0x7ff
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16, u8) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z(), c.y())
}

/// Level 99 in every skill and full life.
fn seasoned(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in 0..player.stats.levels.len() {
        player.stats.levels[skill] = 99;
        player.stats.base_levels[skill] = 99;
        player.stats.xp[skill] = 130_344_310;
    }
    heal(engine, client);
}

fn heal(engine: &mut Engine, client: &HarnessClient) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    let bit0 = player.vars.get(LIFE).as_int() & 1;
    player.vars.set(LIFE, VarValue::Int((990 << 1) | bit0));
}

/// The backpack, as shop, ground and skill items come to it elsewhere in the game.
fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    // The backpack as first use would make it (Engine::get_or_create_inv).
    let size = engine.cache.invs.get_by_id(inv).unwrap().size as usize;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .entry(inv)
        .or_insert_with(|| Inventory::with_stack_mode(size, StackMode::Normal))
        .set(slot, o, count);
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

/// The chat boxes with a "Click here to continue" (`rs_test::talk`'s).
const CHAT: &[u16] = &[
    64, 65, 66, 67, 131, 210, 211, 212, 213, 214, 241, 242, 243, 244, 519,
];
/// What [`fight`] saw of its target.
static FIGHT_LOG: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// The choice boxes: (interface, option count).
const MULTI: &[(u16, u16)] = &[(228, 2), (230, 3), (232, 4), (234, 5)];

/// One tick as the client spends it: never silent, and whatever box is open is
/// clicked. `rs_test::talk::converse` is not used: the mother's hits close the
/// open box (`if_close`), after which it waits, silent, until the engine drops
/// the player. Returns whether a box is open.
fn step(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &mut &[&str],
    texts: &mut HashMap<u32, String>,
    t: &mut Conversation,
) -> bool {
    // As the client does while idle; without it the engine drops the player.
    client.send(ClientProt::NoTimeout, &[]);
    // What ended the session, for the message below: the player's state before the tick, and any
    // panic the engine catches inside it (a caught panic removes the player).
    let before = engine.harness_player(client.pid).map(|p| {
        format!(
            "at {:?}, stage {}, last_response {:?}, last_active {:?}, logout {} idle {}, {:?}",
            p.pathing.coord,
            p.vars.get(id(engine, "varp", "deephorror").g2()).as_int() & 0x7ff,
            p.last_response,
            p.last_active,
            p.logout_requested,
            p.logout_idle_requested,
            npc(engine, &MOTHER).map(|(nid, _)| engine.get_npc(nid).map(|n| n.npc.pathing.coord)),
        )
    });
    let panics = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&panics);
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        seen.lock().unwrap().push(info.to_string());
    }));
    engine.tick();
    std::panic::set_hook(hook);
    let packets = client.packets();
    for (com, text) in settexts(&packets) {
        t.texts.push(text.clone());
        texts.insert(com, text);
    }
    let said = HarnessClient::game_messages(&packets);
    t.messages.extend(said.into_iter().map(|(_, m)| m));
    let Some(player) = engine.harness_player(client.pid) else {
        panic!(
            "the player was dropped on tick {:?}: {before:?}; panics {:?}; script errors {:?}; {:?}; fight {:?}",
            engine.clock,
            panics.lock().unwrap(),
            engine.script_errors.take(),
            t.messages,
            // The last changes: what the target did before the end.
            FIGHT_LOG
                .lock()
                .map(|log| log[log.len().saturating_sub(30)..].to_vec())
        );
    };
    if let Some(&(iface, n)) = MULTI.iter().find(|(i, _)| player.is_interface_open(*i)) {
        let options: Vec<(u32, String)> = (2..2 + n)
            .map(|c| {
                let com = u32::from(iface) << 16 | u32::from(c);
                (com, texts.get(&com).cloned().unwrap_or_default())
            })
            .collect();
        let wanted = choices
            .first()
            .and_then(|want| options.iter().find(|(_, o)| o.trim().starts_with(want)));
        if let Some(&(com, _)) = wanted {
            client.resume_pausebutton(com as i32, u16::MAX);
            let rest = *choices;
            *choices = &rest[1..];
            t.unanswered = None;
        } else {
            t.unanswered = Some(options.into_iter().map(|(_, o)| o).collect());
        }
        true
    } else if let Some(&iface) = CHAT.iter().find(|i| player.is_interface_open(**i)) {
        let button = (0..64)
            .map(|com| i32::from(iface) << 16 | com)
            .find(|&com| {
                let shown = engine.cache.interfaces.get_by_id(com);
                shown.is_some_and(|c| c.active_properties & 1 != 0)
            })
            .unwrap_or_else(|| panic!("interface {iface} has no pause button"));
        client.resume_pausebutton(button, u16::MAX);
        true
    } else {
        false
    }
}

/// What `ticks` show, and longer while boxes are open: the chat, and any box
/// clicked through, taking `choices`.
fn watch(
    engine: &mut Engine,
    client: &mut HarnessClient,
    ticks: usize,
    mut choices: &[&str],
) -> Conversation {
    let mut t = Conversation::default();
    let mut texts = HashMap::new();
    let mut idle = 0;
    for tick in 0..400 {
        if step(engine, client, &mut choices, &mut texts, &mut t) {
            idle = 0;
        } else {
            idle += 1;
        }
        if tick + 1 >= ticks && (idle > 4 || t.unanswered.is_some()) {
            break;
        }
    }
    assert!(
        !t.messages.iter().any(|m| m == "I can't reach that!"),
        "reached from {:?}: {:?}",
        coord(engine, client),
        t.messages
    );
    t
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    engine.harness_telejump(client.pid, x, level, z);
    watch(engine, client, 4, &[]);
}

/// An op on a loc from wherever the player stands: the server walks there.
fn op_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let loc = id(engine, "loc", loc);
    if op == 3 {
        let mut buf = rs_io::Packet::new(7);
        buf.p2_alt2(x);
        buf.p1_alt3(0);
        buf.p2_alt1(z);
        buf.p2(loc.g2());
        client.send(ClientProt::OpLoc3, &buf.data[..7]);
    } else {
        let mut p = ClientPacket::new();
        p.p2_alt1(z as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    }
    watch(engine, client, 30, choices)
}

/// Uses a backpack obj on a loc (`OPLOCT`).
fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let obj = id(engine, "obj", obj);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let held = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap();
    let slot = (0..28)
        .find(|&s| held.has_at(s, obj))
        .unwrap_or_else(|| panic!("obj {obj:?} is held")) as i32;
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    p.p2_alt2(obj.int())
        .p2_alt2(slot)
        .p2(z as i32)
        .p4_alt2(BACKPACK)
        .p2_alt2(x as i32)
        .p1_alt1(0)
        .p2_alt1(loc.int());
    client.send(ClientProt::OpLocT, &p.finish());
    watch(engine, client, 30, choices)
}

/// Takes an obj lying on the ground (`OPOBJ3`).
fn take(engine: &mut Engine, client: &mut HarnessClient, obj: &str, (x, z): (u16, u16)) {
    let obj = id(engine, "obj", obj);
    let mut p = ClientPacket::new();
    p.p2_alt1(obj.int()).p2_alt2(z as i32).p1(0).p2(x as i32);
    client.send(ClientProt::OpObj3, &p.finish());
    watch(engine, client, 20, &[]);
}

/// The first spawned npc of one of those names.
fn npc(engine: &Engine, names: &[&str]) -> Option<(Nid, TypeId)> {
    let want: Vec<TypeId> = names.iter().map(|n| id(engine, "npc", n)).collect();
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| want.contains(&n.npc.uid.id()))
        .map(|n| (n.npc.uid.nid(), n.npc.uid.id()))
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    choices: &[&str],
) -> Conversation {
    let (nid, _) = npc(engine, &[name]).unwrap_or_else(|| panic!("{name} is spawned"));
    talk_to(client, nid);
    let t = watch(engine, client, 30, choices);
    assert!(
        !t.texts.is_empty(),
        "{name} talks, from {:?}: {:?}",
        coord(engine, client),
        t.messages
    );
    t
}

/// Attacks until `until` is the stage, healing between blows.
fn fight(engine: &mut Engine, client: &mut HarnessClient, names: &[&str], until: i32) {
    let mut seen: Vec<String> = Vec::new();
    // Kept when it changes, for step()'s panic, so a failed run tells what became of the fight.
    let mut last = String::new();
    for tick in 0..8000usize {
        if stage(engine, client) == until {
            return;
        }
        let target = npc(engine, names).and_then(|(nid, _)| {
            let n = engine.get_npc(nid)?;
            let p = engine.harness_player(client.pid)?;
            Some((
                nid,
                n.npc.uid.id(),
                n.npc.stats.levels[3],
                n.npc.state.delayed,
                p.build_area.npcs.contains(nid),
                (p.state.delayed, p.modal_main, p.modal_chat, p.modal_side),
            ))
        });
        let now = format!("{target:?}");
        if now != last {
            FIGHT_LOG.lock().unwrap().push(format!(
                "tick {:?}: {now}, player at {:?}",
                engine.clock,
                coord(engine, client)
            ));
            last = now;
        }
        if tick % 4 == 0 {
            heal(engine, client);
            if let Some((nid, _)) = npc(engine, names) {
                let mut p = ClientPacket::new();
                p.p1_alt2(0).p2_alt3(nid.int());
                client.send(ClientProt::OpNpc2, &p.finish());
            }
        }
        let t = watch_fight(engine, client);
        seen.extend(t);
    }
    seen.dedup();
    let from = seen.len().saturating_sub(20);
    panic!(
        "stage {until} not reached fighting {names:?} from {:?}: {:?}",
        coord(engine, client),
        &seen[from..]
    );
}

fn watch_fight(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut t = Conversation::default();
    step(engine, client, &mut &[][..], &mut HashMap::new(), &mut t);
    t.messages
}

/// Waits for an npc that takes its shape over some ticks.
fn awaited(engine: &mut Engine, client: &mut HarnessClient, names: &[&str]) {
    for _ in 0..40 {
        if npc(engine, names).is_some() {
            return;
        }
        heal(engine, client);
        watch_fight(engine, client);
    }
    panic!("{names:?} never appeared (stage {})", stage(engine, client));
}

/// From Larrissa to the reward: the basalt, the outpost gate, Gunnjorn's key, the planks, the
/// bridge, the lighthouse and the cavern beneath it. Long journeys are moved; the barcrawl, the
/// gate's own requirement, is set complete, and shop and skill items are handed over.
#[test]
fn horror_from_the_deep_plays_from_start_to_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let _ = engine.script_errors.take();
        let mut client = engine
            .harness_login_returning("horror_path")
            .expect("login");
        watch(engine, &mut client, 10, &[]);
        seasoned(engine, &client);
        let barcrawl = id(engine, "varp", "barcrawl");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(barcrawl.g2(), VarValue::Int(BARCRAWL_COMPLETE));
        let tools = [
            ("hammer", 1),
            ("tinderbox", 1),
            ("swamp_tar", 1),
            ("molten_glass", 1),
            ("firerune", 1),
            ("waterrune", 1),
            ("earthrune", 1),
            ("airrune", 1),
            ("bronze_sword", 1),
            ("bronze_arrow", 1),
        ];
        for (slot, (name, count)) in tools.into_iter().enumerate() {
            give(engine, &client, slot as u16, name, count);
        }
        for slot in 10..18 {
            give(engine, &client, slot, "nails", 1);
        }

        // Larrissa, on her causeway.
        tele(engine, &mut client, (2508, 3633), 0);
        talk(
            engine,
            &mut client,
            "horror_girlfriend_prequest",
            &[
                "With what?",
                "But how can I help?",
                "Okay, I'll help!",
                "I'll see what I can do",
            ],
        );
        assert_eq!(stage(engine, &client), 1, "started");

        // South over the basalt.
        tele(engine, &mut client, (2514, 3621), 0);
        for (spot, at, end) in [
            ("horror_jumping_spot10", (2514, 3619), (2514, 3616)),
            ("horror_jumping_spot8", (2514, 3615), (2514, 3612)),
            ("horror_jumping_spot6", (2516, 3611), (2518, 3610)),
            ("horror_jumping_spot4", (2522, 3602), (2522, 3599)),
            ("horror_jumping_spot2", (2522, 3597), (2522, 3594)),
        ] {
            op_loc(engine, &mut client, 1, spot, at, &[]);
            assert_eq!(coord(engine, &client), (end.0, end.1, 0), "over {spot}");
        }

        // Into the outpost by its gate, to Gunnjorn.
        tele(engine, &mut client, (2546, 3569), 0);
        op_loc(engine, &mut client, 1, "barbariangater", (2545, 3569), &[]);
        assert_eq!(coord(engine, &client).0, 2545, "through the gate");
        tele(engine, &mut client, (2540, 3551), 0);
        talk(engine, &mut client, "gunnjorn", &[]);
        assert_eq!(held(engine, &client, "horror_key"), 1, "Gunnjorn's key");

        // Two planks from the ground north of the outpost.
        tele(engine, &mut client, (2552, 3575), 0);
        take(engine, &mut client, "woodplank", (2552, 3574));
        take(engine, &mut client, "woodplank", (2553, 3575));
        assert_eq!(held(engine, &client, "woodplank"), 2, "two planks");

        // Both halves of the bridge, and over it.
        tele(engine, &mut client, (2595, 3608), 0);
        use_on(
            engine,
            &mut client,
            "woodplank",
            "horror_broken_bridge_left_spot",
            (2596, 3608),
            &[],
        );
        tele(engine, &mut client, (2599, 3608), 0);
        use_on(
            engine,
            &mut client,
            "woodplank",
            "horror_broken_bridge_right_spot",
            (2598, 3608),
            &[],
        );
        assert_eq!(held(engine, &client, "woodplank"), 0, "both planks laid");
        op_loc(
            engine,
            &mut client,
            1,
            "horror_broken_bridge_right_spot",
            (2598, 3608),
            &[],
        );
        assert_eq!(coord(engine, &client).0, 2595, "over the bridge");

        // Unlock the door and go in.
        tele(engine, &mut client, (2509, 3634), 0);
        let door = (2509, 3636);
        op_loc(
            engine,
            &mut client,
            1,
            "horror_lighthouse_doorway",
            door,
            &[],
        );
        assert_eq!(held(engine, &client, "horror_key"), 0, "unlocked");
        op_loc(
            engine,
            &mut client,
            1,
            "horror_lighthouse_doorway",
            door,
            &[],
        );
        assert_eq!(stage(engine, &client), 2, "in the lighthouse");
        talk(engine, &mut client, "horror_girlfriend_postquest", &[]);

        // Up to the broken light.
        op_loc(
            engine,
            &mut client,
            1,
            "horror_lighthouse_spiralstairs_base",
            (2442, 4600),
            &[],
        );
        let half = coord(engine, &client);
        let up = op_loc(
            engine,
            &mut client,
            1,
            "horror_lighthouse_spiralstairs_middle",
            (2442, 4600),
            &["Climb Up."],
        );
        assert_eq!(
            coord(engine, &client).2,
            2,
            "at the top, from {half:?}: {:?} {:?} {:?}",
            up.texts,
            up.messages,
            up.unanswered
        );
        let cog = (2443, 4599);
        for obj in ["swamp_tar", "tinderbox", "molten_glass"] {
            use_on(
                engine,
                &mut client,
                obj,
                "horror_lighthouse_cog_broken",
                cog,
                &[],
            );
        }
        assert_eq!(stage(engine, &client), 4, "the light is repaired");

        // Down again, and into the cellar. The repair moves the player to the lit
        // lighthouse above ground, whose stairs lead back into the instance.
        op_loc(
            engine,
            &mut client,
            1,
            "horror_lighthouse_spiralstairs_top",
            (2506, 3641),
            &[],
        );
        op_loc(
            engine,
            &mut client,
            3,
            "horror_lighthouse_spiralstairs_middle",
            (2442, 4600),
            &[],
        );
        assert_eq!(coord(engine, &client).2, 0, "back on the ground floor");
        // The ladder's top is the loc to click; `horror_ladder_down` has no op.
        op_loc(
            engine,
            &mut client,
            1,
            "horror_ladder_top",
            (2445, 4604),
            &[],
        );
        assert_eq!(coord(engine, &client), (2518, 4618, 1), "down the ladder");

        // The strange wall.
        for (rune, door_x) in [
            ("firerune", 2514),
            ("waterrune", 2515),
            ("earthrune", 2514),
            ("airrune", 2515),
            ("bronze_sword", 2514),
            ("bronze_arrow", 2515),
        ] {
            let door = if door_x == 2514 {
                "horror_mid_left_door"
            } else {
                "horror_mid_right_door"
            };
            use_on(engine, &mut client, rune, door, (door_x, 4627), &["Yes"]);
            assert_eq!(held(engine, &client, rune), 0, "{rune} is in the wall");
        }
        op_loc(
            engine,
            &mut client,
            1,
            "horror_far_right_door",
            (2516, 4627),
            &[],
        );
        op_loc(
            engine,
            &mut client,
            1,
            "horror_ladder_top2",
            (2515, 4630),
            &[],
        );
        assert_eq!(coord(engine, &client).2, 0, "at the bottom");

        // A weapon, wielded as the client does; wielding is also what works the combat stats
        // out again from the levels set above.
        give(engine, &client, 27, "abyssal_whip", 1);
        let whip = id(engine, "obj", "abyssal_whip");
        client.if_button(2, BACKPACK, 27, whip);
        watch(engine, &mut client, 3, &[]);
        assert_eq!(
            held(engine, &client, "abyssal_whip"),
            0,
            "the whip is wielded"
        );

        // Jossik, the young one, then its mother.
        talk(engine, &mut client, "horror_lighthousekeeeper_injured", &[]);
        awaited(engine, &mut client, &["horror_dagannoth_jr4"]);
        fight(engine, &mut client, &["horror_dagannoth_jr4"], 5);
        awaited(engine, &mut client, &MOTHER);
        fight(engine, &mut client, &MOTHER, 10);
        watch(engine, &mut client, 20, &[]);

        assert_eq!(
            coord(engine, &client),
            (2515, 10001, 1),
            "upstairs with Jossik"
        );
        assert_eq!(held(engine, &client, "horror_casket"), 1, "the casket");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

/// The quest's progress and the god books claimed are varbits of these; a save
/// keeps only perm varps.
#[test]
fn horrors_varps_are_saved() {
    runner::on_loaded_engine(|engine| {
        for name in ["deephorror", "godbook_multi"] {
            let varp = engine.cache.varps.get_by_debugname(name).unwrap();
            assert!(
                varp.scope == rs_pack::cache::varp::VarPlayerScope::Perm,
                "{name} is saved"
            );
        }
    });
}

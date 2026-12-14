//! Lost City at 647 (`quests/quest_zanaris`, `areas/area_entrana`, the warrior in
//! `areas/area_lumbridge`): 289's quest with 2011's changes, checked against 2011 recordings:
//! - R, YouTube gd264oVjcV8 (uploaded 2011-04-17): the warrior, Shamus's rewritten talk and his
//!   teleport, the cave monk, the tree spirit, the staff, the shed and the scroll;
//! - D, YouTube oAQD2q4O86A (uploaded 2011-01-08): the cave monk's last line and the magic door.
//!
//! 742 has only the quest's leftovers, so the suite is 647's.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const WOODCUTTING: usize = 8;
const CRAFTING: usize = 12;
/// Cache 786's quest list row for Lost City (questlist.constant ^questlist_zanaris).
const LOST_CITY_ROW: u16 = 68;
/// The 2x2 trees and the doors, from 647's maps.
const LEPRECHAUN_TREE: (u16, u16) = (3138, 3212);
const DRAMEN_TREE: (u16, u16) = (2860, 9734);
const SHED_DOOR: (u16, u16) = (3201, 3169);
const LADDER: (u16, u16) = (2820, 3374);
const MAGIC_DOOR: (u16, u16) = (2874, 9750);
/// Where the scripts put the player.
const ZANARIS: (u16, u16) = (2452, 4473);
const PORT_SARIM_PIER: (u16, u16) = (3041, 3249);
const DUNGEON: (u16, u16) = (2822, 9774);
const DRAYNOR: (u16, u16) = (3093, 3226);

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "inv" => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let v = ty(engine, "varp", "zanaris");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_stage(engine: &mut Engine, client: &HarnessClient, value: i32) {
    let v = ty(engine, "varp", "zanaris");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn give(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, name: &str) -> TypeId {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", inv);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
    o
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, name: &str) -> i32 {
    let o = ty(engine, "obj", name);
    let inv = ty(engine, "inv", inv);
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn set_level(engine: &mut Engine, client: &HarnessClient, stat: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[stat] = level;
    player.stats.base_levels[stat] = level;
}

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// A walkable square next to the `size`-square loc or npc at (x, z).
fn beside(x: u16, level: u8, z: u16, size: u16) -> (u16, u16) {
    [
        (x.wrapping_sub(1), z),
        (x + size, z),
        (x, z.wrapping_sub(1)),
        (x, z + size),
    ]
    .into_iter()
    .find(|&(x, z)| walkable(x, level, z))
    .unwrap_or_else(|| panic!("a walkable square beside {x}, {z}"))
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    for _ in 0..n {
        engine.cycle();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors: Vec<String> = engine
        .script_errors
        .take()
        .into_iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

/// Logs in at (x, level, z) with Lost City at `value`.
fn login(
    engine: &mut Engine,
    name: &str,
    value: i32,
    (x, level, z): (u16, u8, u16),
) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    ticks(engine, &mut client, 10);
    set_stage(engine, &client, value);
    engine.harness_telejump(client.pid, x, level, z);
    ticks(engine, &mut client, 3);
    client
}

fn find_npc(engine: &Engine, name: &str) -> Option<(u16, u16, u16)> {
    let want = ty(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: u16,
    choices: &[&str],
) -> Conversation {
    talk_to(client, nid);
    let t = converse(engine, client, choices, 400);
    assert!(t.unanswered.is_none(), "{:?} {:?}", t.unanswered, t.texts);
    t
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "2011 shows {line:?}; {:?}", t.texts);
    }
}

/// Whether some text set during `t` is exactly `text` (a menu option, say).
fn shows_exactly(t: &Conversation, text: &str) -> bool {
    t.texts.iter().any(|x| x.trim() == text)
}

/// Chops the leprechaun's tree with a bronze hatchet and returns Shamus' nid.
fn bring_out_shamus(engine: &mut Engine, client: &mut HarnessClient) -> u16 {
    give(engine, client, "inv", 0, "bronze_axe");
    let tree = ty(engine, "loc", "leprechauntree");
    client.op_loc(1, LEPRECHAUN_TREE.0, LEPRECHAUN_TREE.1, tree);
    ticks(engine, client, 8);
    find_npc(engine, "zanarisleprechaun")
        .expect("Shamus comes out of the tree")
        .0
}

#[test]
fn the_warrior_starts_the_quest_in_2011s_words() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (_, wx, wz) = find_npc(engine, "warrioradventurerpg").expect("the warrior is spawned");
        let (sx, sz) = beside(wx, 0, wz, 1);
        let mut client = login(engine, "lost_city_a", 0, (sx, 0, sz));
        let (nid, _, _) = find_npc(engine, "warrioradventurerpg").unwrap();
        // R 55-75s: the talk ends at the refusals.
        let t = talk(
            engine,
            &mut client,
            nid,
            &[
                "Do you know any good adventures I can go on?",
                "Please tell me.",
            ],
        );
        says(
            &t,
            &[
                "Hello there, traveller.",
                "Well, we're on an adventure right now. Mind you, this is OUR adventure and we don't want to share it - find your own!",
                "Please tell me?",
                "PLEEEEEEEEEEEEEEEEEEEEEEASE???",
            ],
        );
        assert!(
            shows_exactly(&t, "Why are you camped out here?"),
            "R 55s: {:?}",
            t.texts
        );
        assert!(
            shows_exactly(&t, "Please tell me."),
            "R 61s: the option's full stop: {:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 0);

        // R 75-130s: the path R takes to the quest's start.
        let t = talk(
            engine,
            &mut client,
            nid,
            &[
                "Why are you camped out here?",
                "What makes you think it's out here?",
                "There's no such thing!",
                "Who's Zanaris?",
                "If it's hidden, how are you planning to find it?",
                "Looks like you don't know either.",
            ],
        );
        says(
            &t,
            &[
                "We're looking for Zanaris...GAH! I mean we're not here for any particular reason at all.",
                "Ahahahaha! Zanaris isn't a person! It's a magical hidden city filled with treasures and rich... uh, nothing. It's nothing.",
                "If it's hidden, how are you planning to find it?",
                "So a leprechaun knows where Zanaris is, eh?",
                "Ye... uh, no. No, not at all. And even if he did - which he doesn't - he DEFINITELY ISN'T hiding in some tree around here. Nope, definitely not. Honestly.",
                "Help? What help? I didn't help! Please don't say I did, I'll get in trouble!",
            ],
        );
        assert!(
            shows_exactly(&t, "There's no such thing!"),
            "R 86s: {:?}",
            t.texts
        );
        assert!(
            shows_exactly(&t, "There's no such thing."),
            "R 102s: {:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 1, "Lost City is started");
        no_script_errors(engine, "the warrior");
    });
}

#[test]
fn shamus_waits_by_his_tree_and_tells_of_the_staff() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (sx, sz) = beside(LEPRECHAUN_TREE.0, 0, LEPRECHAUN_TREE.1, 2);
        let mut client = login(engine, "lost_city_b", 1, (sx, 0, sz));
        let nid = bring_out_shamus(engine, &mut client);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(
            !(241..=244).any(|i| player.is_interface_open(i)),
            "Shamus does not speak until spoken to (the 2010-11-06 recording, 103-112s)"
        );

        let t = talk(
            engine,
            &mut client,
            nid,
            &[
                "I've been in that shed",
                "No, thanks, I'll get there on my own.",
            ],
        );
        says(
            &t,
            &[
                "Ah, yer big elephant! Yer've caught me! What would an elephant like yer be wanting wid ol' Shamus, then?",
                "I want to find Zanaris.",
                "Zanaris, is it now? Well, well, well... You'll be needing that funny little shed out there in the swamp, so you will.",
                "Shed? I thought Zanaris was a city.",
                "Aye, that it is!",
                "I've been in that shed and I didn't see a city.",
                "Oh, was I forgetting to say? Ya need to be carrying a dramen staff to be getting there! Otherwise, yer'll just be ending up in the shed.",
                "Where could I get such a staff?",
                "Dramen staves are crafted from branches of the dramen tree, so they are. I hear there's a dramen tree in a cave over on the island of Entrana.",
                "There would probably be a good place for an elephant like yer to look, I reckon.",
                "The monks are running a ship from Port Sarim to Entrana, so I hear. Did yer need a teleport over to Port Sarim?",
                "The leprechaun magically disappears.",
            ],
        );
        assert!(
            shows_exactly(&t, "How does it fit in a shed, then?"),
            "R 178s: {:?}",
            t.texts
        );
        assert!(
            shows_exactly(&t, "What do you say?"),
            "R 202s: the menu's title: {:?}",
            t.texts
        );
        assert_eq!(stage(engine, &client), 2, "the staff is to be found");
        assert_eq!(
            find_npc(engine, "zanarisleprechaun"),
            None,
            "Shamus is gone"
        );
        no_script_errors(engine, "Shamus");
    });
}

#[test]
fn shamus_teleports_the_player_to_port_sarim() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert!(
            walkable(PORT_SARIM_PIER.0, 0, PORT_SARIM_PIER.1),
            "the pier square is walkable"
        );
        let (sx, sz) = beside(LEPRECHAUN_TREE.0, 0, LEPRECHAUN_TREE.1, 2);
        let mut client = login(engine, "lost_city_c", 1, (sx, 0, sz));
        let nid = bring_out_shamus(engine, &mut client);
        let t = talk(
            engine,
            &mut client,
            nid,
            &[
                "How does it fit in a shed, then?",
                "Yes, please, a teleport would be useful.",
            ],
        );
        says(&t, &["Right yer are. Hold on!"]);
        ticks(engine, &mut client, 6);
        assert_eq!(
            at(engine, &client),
            PORT_SARIM_PIER,
            "R 170s: the monks' pier"
        );
        assert_eq!(stage(engine, &client), 2);
        assert_eq!(
            find_npc(engine, "zanarisleprechaun"),
            None,
            "Shamus is gone"
        );
        no_script_errors(engine, "the teleport");
    });
}

#[test]
fn the_dramen_tree_is_guarded_until_its_spirit_is_beaten() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let (sx, sz) = beside(DRAMEN_TREE.0, 0, DRAMEN_TREE.1, 2);
        let mut client = login(engine, "lost_city_d", 1, (sx, 0, sz));
        give(engine, &client, "inv", 0, "bronze_axe");
        set_level(engine, &client, WOODCUTTING, 36);
        let tree = ty(engine, "loc", "dramentree");

        // Before Shamus: the tree is left alone (289).
        client.op_loc(1, DRAMEN_TREE.0, DRAMEN_TREE.1, tree);
        let t = converse(engine, &mut client, &[], 40);
        says(&t, &["The tree seems to have a ominous aura to it."]);
        assert_eq!(find_npc(engine, "tree_spirit"), None);

        // Strong and at full life before it appears: it is aggressive, and a fresh player can die
        // in the ticks the appearing takes, which leaves %death set and the spirit idle for good.
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            for skill in [0, 1, 2, 3] {
                player.stats.levels[skill] = 99;
                player.stats.base_levels[skill] = 99;
                player.stats.xp[skill] = 130_344_310;
            }
            life::set(player, 99 * life::SCALE);
        }
        // After Shamus: the spirit appears (R 325s).
        set_stage(engine, &client, 2);
        client.op_loc(1, DRAMEN_TREE.0, DRAMEN_TREE.1, tree);
        ticks(engine, &mut client, 6);
        let (nid, _, _) = find_npc(engine, "tree_spirit").expect("the spirit appears");
        assert_eq!(total(engine, &client, "inv", "dramen_branch"), 0);

        // Beaten, it lets the tree be cut: 1 life point and defence 1, so the first hit that
        // lands beats it (the test is the defeat's trigger, not the fight's dice).
        let stats = &mut engine.get_npc_mut(nid).unwrap().npc.stats.levels;
        stats[NpcStat::Hitpoints as usize] = 1;
        stats[NpcStat::Defence as usize] = 1;
        client.op_npc(2, nid);
        let mut texts = Vec::new();
        let mut msgs: Vec<String> = Vec::new();
        for tick in 0..600 {
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            // 647 takes hits off %life_points, not the hitpoints level: keep them full, or a run
            // of high rolls kills the player and the spirit rightly stops.
            life::set(engine.harness_player_mut(client.pid).unwrap(), 99 * life::SCALE);
            // A miss is a dice roll: keep attacking until a hit lands.
            if tick % 10 == 9 && stage(engine, &client) != 3 {
                client.op_npc(2, nid);
            }
            engine.cycle();
            let pk = client.packets();
            msgs.extend(HarnessClient::game_messages(&pk).into_iter().map(|(_, t)| t));
            texts.extend(settexts(&pk).into_iter().map(|(_, t)| t));
            if stage(engine, &client) == 3 {
                break;
            }
        }
        let hp = engine.get_npc_mut(nid).map(|n| (n.npc.active, n.npc.stats.levels[NpcStat::Hitpoints as usize]));
        let pl = engine.harness_player_mut(client.pid).map(|p| (p.stats.levels[3], p.pathing.coord.x(), p.pathing.coord.z()));
        assert_eq!(stage(engine, &client), 3, "the spirit is beaten: {texts:?} msgs {msgs:?} npc {hp:?} {:?} player {pl:?}", find_npc(engine, "tree_spirit"));
        let t = converse(engine, &mut client, &[], 40);
        texts.extend(t.texts);
        assert!(
            texts
                .iter()
                .any(|x| x == "With the Tree Spirit defeated, you can now chop the tree."),
            "R 347s: {texts:?}"
        );

        client.op_loc(1, DRAMEN_TREE.0, DRAMEN_TREE.1, tree);
        let said = ticks(engine, &mut client, 6);
        assert!(
            said.iter()
                .any(|m| m == "You cut a branch from the Dramen tree."),
            "R 354s: {said:?}"
        );
        assert_eq!(total(engine, &client, "inv", "dramen_branch"), 1);
        assert_eq!(stage(engine, &client), 4);
        no_script_errors(engine, "the dramen tree");
    });
}

#[test]
fn a_knife_carves_the_branch_into_a_staff_at_31_crafting() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "lost_city_e", 4, (3093, 0, 3243));
        let knife = give(engine, &client, "inv", 0, "knife");
        let branch = give(engine, &client, "inv", 1, "dramen_branch");
        set_level(engine, &client, CRAFTING, 30);
        client.if_button_t(BACKPACK, 0, knife, BACKPACK, 1, branch);
        let said = ticks(engine, &mut client, 3);
        assert!(
            said.iter()
                .any(|m| m == "You need at least level 31 Crafting to make this into a staff."),
            "{said:?}"
        );
        assert_eq!(total(engine, &client, "inv", "dramen_branch"), 1);

        set_level(engine, &client, CRAFTING, 31);
        client.if_button_t(BACKPACK, 0, knife, BACKPACK, 1, branch);
        let said = ticks(engine, &mut client, 3);
        assert!(
            said.iter()
                .any(|m| m == "You carve the branch into a staff."),
            "R 359s: {said:?}"
        );
        assert_eq!(total(engine, &client, "inv", "dramen_staff"), 1);
        assert_eq!(stage(engine, &client), 5);
        no_script_errors(engine, "the staff");
    });
}

#[test]
fn the_shed_takes_a_staff_wielder_to_zanaris_and_completes_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // ZANARIS is the centre of the northern fairy ring (cache 786 loc fairy_mushroom_ring, an
        // active ground decoration, so blocked to walking): R 415s shows the player standing in
        // it, the Chicken Shrine to the north-east.
        // From outside the shed: the door is on the east edge of its own tile, the floor past it.
        let mut client = login(engine, "lost_city_f", 5, (SHED_DOOR.0, 0, SHED_DOOR.1));
        let door = ty(engine, "loc", "zanarisdoor");

        // Without the staff, the door only opens.
        client.op_loc(1, SHED_DOOR.0, SHED_DOOR.1, door);
        ticks(engine, &mut client, 8);
        let inside = (SHED_DOOR.0 + 1, SHED_DOOR.1);
        assert_eq!(at(engine, &client), inside, "no staff, only the shed");

        // Nor does the staff take a player who is walking out.
        give(engine, &client, "worn", 3, "dramen_staff");
        client.op_loc(1, SHED_DOOR.0, SHED_DOOR.1, door);
        ticks(engine, &mut client, 12);
        assert_eq!(at(engine, &client), SHED_DOOR, "out of the shed");

        ticks(engine, &mut client, 3);
        client.op_loc(1, SHED_DOOR.0, SHED_DOOR.1, door);
        let t = converse(engine, &mut client, &[], 30);
        assert!(
            t.messages
                .iter()
                .any(|m| m == "The world starts to shimmer..."),
            "R 410s: {:?}",
            t.messages
        );
        assert_eq!(at(engine, &client), ZANARIS, "R 411s: the northern ring");
        assert_eq!(stage(engine, &client), 6, "Lost City is complete");
        for line in [
            "You have completed Lost City!",
            "3 Quest Points",
            "Access to Zanaris",
        ] {
            assert!(
                shows_exactly(&t, line),
                "R 422s, the scroll: {line:?} in {:?}",
                t.texts
            );
        }
        assert!(
            t.messages
                .iter()
                .any(|m| m == "Congratulations! Quest complete!"),
            "R 422s: {:?}",
            t.messages
        );
        no_script_errors(engine, "the shed");
    });
}

#[test]
fn the_cave_monk_warns_before_the_ladder_down() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert!(
            walkable(DUNGEON.0, 0, DUNGEON.1),
            "the dungeon's square is walkable"
        );
        let (sx, sz) = beside(LADDER.0, 0, LADDER.1, 1);
        let mut client = login(engine, "lost_city_g", 2, (sx, 0, sz));
        let ladder = ty(engine, "loc", "entranaladdertop");
        client.op_loc(1, LADDER.0, LADDER.1, ladder);
        let t = converse(
            engine,
            &mut client,
            &["I don't think I'm strong enough"],
            200,
        );
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        says(
            &t,
            &[
                "Be careful going in there! You are unarmed, and there is much evilness lurking down there! The evilness seems to block off our contact with our gods,",
                "so our prayers seem to have less effect down there. Oh, also, you won't be able to come back this way - This ladder only goes one way!",
                "The only exit from the caves below is a portal which is guarded by greater demons!",
            ],
        );
        assert!(
            !t.said("deepest wilderness"),
            "289's line is gone: {:?}",
            t.texts
        );
        assert!(at(engine, &client).1 < 6400, "the player stays up");

        client.op_loc(1, LADDER.0, LADDER.1, ladder);
        let t = converse(
            engine,
            &mut client,
            &["Well, that is a risk I will have to take."],
            200,
        );
        assert!(t.unanswered.is_none(), "R 272s: {:?}", t.unanswered);
        ticks(engine, &mut client, 2);
        assert_eq!(at(engine, &client), DUNGEON);
        assert!(
            t.messages.iter().any(|m| m == "You climb down the ladder."),
            "R 277s: {:?}",
            t.messages
        );
        no_script_errors(engine, "the cave monk");
    });
}

#[test]
fn the_magic_door_leads_south_of_draynor_village() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        assert!(
            walkable(DRAYNOR.0, 0, DRAYNOR.1),
            "the Draynor square is walkable"
        );
        let (sx, sz) = beside(MAGIC_DOOR.0, 0, MAGIC_DOOR.1, 1);
        let mut client = login(engine, "lost_city_h", 2, (sx, 0, sz));
        let door = ty(engine, "loc", "zanarismagicdoor");
        client.op_loc(1, MAGIC_DOOR.0, MAGIC_DOOR.1, door);
        let said = ticks(engine, &mut client, 6);
        assert!(
            said.iter()
                .any(|m| m == "You feel the world around you dissolve..."),
            "D 57s: {said:?}"
        );
        assert_eq!(
            at(engine, &client),
            DRAYNOR,
            "D 59s: south of Draynor, not the Wilderness"
        );
        no_script_errors(engine, "the magic door");
    });
}

#[test]
fn the_journal_and_the_branch_s_destroy_box_are_2011s() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "lost_city_i", 0, (3093, 0, 3243));
        set_level(engine, &client, CRAFTING, 31);
        client.if_button(1, com("questlist_v4:quests"), LOST_CITY_ROW, TypeId::NULL);
        let mut texts = Vec::new();
        for _ in 0..3 {
            engine.cycle();
            texts.extend(settexts(&client.packets()));
        }
        let line = |n: u32| -> String {
            let c = com("questjournal_scroll:qj1") as u32 + n;
            let raw = texts
                .iter()
                .find(|(x, _)| *x == c)
                .map_or(String::new(), |(_, t)| t.clone());
            let mut plain = String::new();
            let mut tag = false;
            for ch in raw.chars() {
                match ch {
                    '<' => tag = true,
                    '>' => tag = false,
                    _ if !tag => plain.push(ch),
                    _ => {}
                }
            }
            plain
        };
        // R 2s, line for line.
        assert_eq!(
            line(0),
            "I can start this quest by speaking to the Adventurers in"
        );
        assert_eq!(line(1), "the Swamp just south of Lumbridge.");
        assert_eq!(line(2), "To complete this quest I need:");
        assert_eq!(line(3), "Level 31 Crafting");
        assert_eq!(line(4), "Level 36 Woodcutting");
        assert_eq!(
            line(5),
            "and be able to defeat a Level 101 Spirit without weapons"
        );

        // The branch's Destroy: the 2011 wiki's line (Dramen branch, rev 529405).
        let branch = give(engine, &client, "inv", 0, "dramen_branch");
        // The client puts an obj's iop5 (here Destroy) on the slot's op 8 (held_ops.rs).
        client.if_button(8, BACKPACK, 0, branch);
        let mut set = Vec::new();
        for _ in 0..3 {
            engine.cycle();
            set.extend(settexts(&client.packets()));
        }
        let message = com("confirm_destroy:destroy_message") as u32;
        assert!(
            set.iter().any(|(c, t)| *c == message
                && t == "You can get another branch if you chop the dramen tree underneath Entrana again."),
            "{set:?}"
        );
        no_script_errors(engine, "the journal");
    });
}

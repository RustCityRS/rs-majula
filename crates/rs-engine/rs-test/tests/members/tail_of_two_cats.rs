//! A Tail of Two Cats at 647 (`quests/quest_tail_of_two_cats`): the Apothecary's hats, Unferth's present
//! and the present's reward. Dialogue is the wiki transcript (oldid 10276741, closest available); the
//! reward is wiki oldid 517237 (2011-05-18): two antique lamps and a mouse toy.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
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
        engine.tick();
    }
    client.packets();
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, x: u16, level: u8, z: u16) {
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// The nid of the nearest npc of that name to (x, z), and a walkable tile beside it.
fn npc_near(engine: &Engine, name: &str, x: u16, z: u16) -> (Nid, u16, u16) {
    let want = id(engine, "npc", name);
    let (nid, nx, nz) = engine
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
        .min_by_key(|&(_, nx, nz)| nx.abs_diff(x) as u32 + nz.abs_diff(z) as u32)
        .unwrap_or_else(|| panic!("{name} is spawned"));
    let (sx, sz) = [
        (1i16, 0i16),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
    ]
    .into_iter()
    .map(|(dx, dz)| (nx.wrapping_add_signed(dx), nz.wrapping_add_signed(dz)))
    .find(|&(x, z)| {
        // A wall can stand between two neighbouring tiles, so the tile must open onto the npc.
        !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000)
            && rsmod::can_travel(0, x, z, (nx as i32 - x as i32).signum() as i8, (nz as i32 - z as i32).signum() as i8, 1, 0, CollisionType::Normal)
    })
    .unwrap_or_else(|| panic!("a walkable tile beside {name}"));
    (nid, sx, sz)
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    x: u16,
    z: u16,
    choices: &[&str],
) -> Conversation {
    let (nid, sx, sz) = npc_near(engine, name, x, z);
    // Unferth's house sits where hunters can reach the player; a swing mid-talk ends the conversation, so
    // they are calmed before the player arrives.
    world::calm(engine, x, z, 16);
    tele(engine, client, sx, 0, sz);
    talk_to(client, nid);
    if !choices.is_empty() {
        return converse(engine, client, choices, 300);
    }
    // A harness client sends nothing on its own and the engine drops it after 100 silent ticks; Unferth's
    // talk is longer, so it is walked through in stretches with a keep-alive between them.
    let mut all = Conversation::default();
    for _ in 0..10 {
        client.send(ClientProt::NoTimeout, &[]);
        let part = converse(engine, client, &[], 60);
        let done = part.texts.is_empty();
        all.texts.extend(part.texts);
        all.messages.extend(part.messages);
        all.packets.extend(part.packets);
        all.timed.extend(part.timed);
        if done {
            break;
        }
    }
    all
}

fn op_held1(client: &mut HarnessClient, obj: u16, slot: u16) {
    client.if_button(1, BACKPACK, slot, TypeId::from_int(obj as i32));
}

fn login(engine: &mut Engine, name: &str) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    client
}

const ILL: i32 = 40;
const HAT: i32 = 45;
const CUTSCENE_SEEN: i32 = 65;
const COMPLETE: i32 = 70;

/// The Apothecary's hat choice moves the quest on and hands over the hat.
#[test]
fn apothecary_gives_the_doctors_hat() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tc_apoth");
        set_var(engine, &client, "twocats_varbit", ILL);
        talk(engine, &mut client, "apothecary", 3196, 3404, &["Tell the Apothecary that Unferth is ill.", "Doctor's hat."]);
        assert_eq!((var(engine, &client, "twocats_varbit") & 127), HAT);
        assert_eq!(held(engine, &client, "twocats_doctors_hat"), 1);
    });
}

/// Unferth hands over the present, which ends the quest with 2 quest points.
#[test]
fn unferth_present_completes_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tc_done");
        set_var(engine, &client, "twocats_varbit", CUTSCENE_SEEN);
        let before = var(engine, &client, "qp");
        let name = "twocats_unferth";
        let said = talk(engine, &mut client, name, 2919, 3555, &[]);
        settle(engine, &mut client, 10);
        assert_eq!(
            (var(engine, &client, "twocats_varbit") & 127),
            COMPLETE,
            "the talk said {:?} / {:?}",
            said.texts.iter().rev().take(6).collect::<Vec<_>>(),
            said.messages
        );
        assert_eq!(var(engine, &client, "qp"), before + 2);
        assert_eq!(held(engine, &client, "twocats_present"), 1);
    });
}

/// Opening the present gives two antique lamps and the mouse toy.
#[test]
fn present_holds_two_lamps_and_a_mouse_toy() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "tc_gift");
        give(engine, &client, 0, "twocats_present", 1);
        let o = id(engine, "obj", "twocats_present");
        op_held1(&mut client, o.g2(), 0);
        settle(engine, &mut client, 6);
        assert_eq!(held(engine, &client, "twocats_rewardlamp"), 2);
        assert_eq!(held(engine, &client, "twocats_mouse_toy"), 1);
        assert_eq!(held(engine, &client, "twocats_present"), 0);
    });
}

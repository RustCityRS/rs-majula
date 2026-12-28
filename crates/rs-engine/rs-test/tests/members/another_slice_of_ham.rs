//! Another Slice of H.A.M. at 2011: quest config 155, done at `slice_quest` = 11 (cache 786).
//!
//! Lines are the 2011 wiki transcript's, requirements and rewards the spec's
//! (rs-majula-spec 647/quests/another_slice_of_ham.toml). The stage values 2-10 are content's own.

#![cfg(all(since_647, before_742))]

use rs_util::Nid;
use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// Ur-tag's house (level 1, map n42_83), the swamp sergeants (n49_49), the cave's swamp ladder
/// (l49_149), the train's tied-up Zanik (l39_86): cache 786's maps.
const URTAG: (u16, u8, u16) = (2730, 1, 5365);
const SWAMP: (u16, u8, u16) = (3183, 0, 3161);
const SWAMP_LADDER: (u16, u16) = (3171, 9568);
const ZANIK: (u16, u16) = (2542, 5512);
/// `^slice_tunnel_coord`.
const TUNNEL: (u16, u16) = (2397, 5556);

const MINING: usize = 14;
const PRAYER: usize = 5;
const ATTACK: usize = 0;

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

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// `slice_quest`: bits 0-10 of `slice_base`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    varp(engine, client, "slice_base") & 0x7FF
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

fn at(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

fn no_script_errors(engine: &mut Engine, what: &str) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "{what}: {errors:?}");
}

/// Logs in with the quest at `stage` and the requirements met, standing at `(x, y, z)`.
fn login(engine: &mut Engine, name: &str, stage: i32, at_: (u16, u8, u16)) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_varp(engine, &client, "slice_base", stage);
    set_varp(engine, &client, "itexamlevel", 9);
    set_varp(engine, &client, "giantdwarf_main", 50);
    set_varp(engine, &client, "dttd_base", 13);
    let player = engine.harness_player_mut(client.pid).unwrap();
    for skill in [ATTACK, PRAYER] {
        player.stats.levels[skill] = 40;
        player.stats.base_levels[skill] = 40;
        player.stats.xp[skill] = 380_000;
    }
    engine.harness_telejump(client.pid, at_.0, at_.1, at_.2);
    settle(engine, &mut client, 3);
    client
}

/// The npc of that type nearest the player: its nid.
fn npc(engine: &Engine, client: &HarnessClient, name: &str) -> Option<Nid> {
    let want = id(engine, "npc", name);
    let (px, _, pz) = at(engine, client);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let c = n.npc.pathing.coord;
            c.x().abs_diff(px) as u32 + c.z().abs_diff(pz) as u32
        })
        .map(|n| n.npc.uid.nid())
}

fn talk(engine: &mut Engine, client: &mut HarnessClient, who: &str, choices: &[&str]) -> Conversation {
    let nid = npc(engine, client, who).unwrap_or_else(|| panic!("{who} is spawned"));
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 400);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn play(
    engine: &mut Engine,
    client: &mut HarnessClient,
    rounds: usize,
    done: impl Fn(&Engine, &HarnessClient) -> bool,
) -> Conversation {
    let mut all = Conversation::default();
    for _ in 0..rounds {
        client.send(ClientProt::NoTimeout, &[]);
        let t = converse(engine, client, &[], 20);
        all.texts.extend(t.texts);
        all.messages.extend(t.messages);
        all.packets.extend(t.packets);
        if done(engine, client) {
            break;
        }
    }
    all
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(t.said(line), "2011 shows {line:?}; {:?}", t.texts);
    }
}

fn op_loc(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16), loc: &str, ticks: usize) {
    let loc = id(engine, "loc", loc);
    client.op_loc(1, at.0, at.1, loc);
    settle(engine, client, ticks);
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

#[test]
fn start_needs_the_requirements() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slice_a", 0, URTAG);
        set_varp(engine, &client, "dttd_base", 0);
        talk(
            engine,
            &mut client,
            "dorgesh_urtaq",
            &["What are you arguing about?", "I'd love to help!"],
        );
        assert_eq!(stage(engine, &client), 0, "Death to the Dorgeshuun is required");
        no_script_errors(engine, "refused start");
    });
}

#[test]
fn start_with_ur_tag() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slice_b", 0, URTAG);
        let t = talk(
            engine,
            &mut client,
            "dorgesh_urtaq",
            &["What are you arguing about?", "I'd love to help!"],
        );
        says(
            &t,
            &[
                "It's the new underground train link being built between our city and the dwarven city of Keldagrim.",
                "Splendid! The path to the train tunnel is in the south-west of the city.",
            ],
        );
        assert_eq!(stage(engine, &client), 1);
        no_script_errors(engine, "start");
    });
}

#[test]
fn sergeants_join_and_the_swamp_ladder_opens() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slice_c", 8, SWAMP);
        let t = talk(engine, &mut client, "slice_sergeant_slimetoes_swamp", &[]);
        says(&t, &["Generals say we help you rescue Chosen Commander."]);
        assert_eq!(stage(engine, &client), 9);
        let (bx, bz) = beside(SWAMP_LADDER.0, 0, SWAMP_LADDER.1);
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        op_loc(engine, &mut client, SWAMP_LADDER, "slice_ladder_swamp", 8);
        let (x, _, z) = at(engine, &client);
        assert_eq!((x, z), TUNNEL, "the ladder leads to the tunnel");
        no_script_errors(engine, "sergeants");
    });
}

#[test]
fn untying_zanik_completes_the_quest() {
    let _g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "slice_d", 10, (ZANIK.0, 0, ZANIK.1 - 1));
        let mining = engine.harness_player(client.pid).unwrap().stats.xp[MINING];
        let prayer = engine.harness_player(client.pid).unwrap().stats.xp[PRAYER];
        op_loc(engine, &mut client, ZANIK, "slice_zanik_tied_up", 4);
        let t = play(engine, &mut client, 30, |e, c| stage(e, c) == 11);
        says(
            &t,
            &["As a reward, I suggest you keep the ancient goblin"],
        );
        assert_eq!(stage(engine, &client), 11);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.stats.xp[MINING] - mining, 30000, "3000 Mining XP");
        assert_eq!(p.stats.xp[PRAYER] - prayer, 30000, "3000 Prayer XP");
        assert_eq!(held(engine, &client, "dorgesh_teleport_artifact"), 1);
        assert_eq!(held(engine, &client, "ancient_goblin_mace"), 1);
        no_script_errors(engine, "completion");
    });
}

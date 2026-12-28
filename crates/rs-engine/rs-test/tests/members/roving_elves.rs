//! Roving Elves (647), the start: the fire remains, the quest list's journal, Islwyn and
//! Eluned. Coordinates are cache 786's (maps l35_50 and n35_49).
#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_test::names::com;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const FIRE: (u16, u16) = (2268, 3221);
const ISLWYN: (u16, u16) = (2291, 3147);
const ELUNED: (u16, u16) = (2289, 3145);
/// questlist_roving_elves.
const ROW: u16 = 90;
const JOURNAL: &str = "I have found a recently used fire pit in Isafdar. I wonder who made it, maybe I should look for them.";
const WARM: &str =
    "The firepit is still warm, there must be travellers about. Maybe I should look for them.";

fn varp_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
}

fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = varp_id(engine, name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = varp_id(engine, name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn login(engine: &mut Engine, name: &str, eligible: bool) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    if eligible {
        set_varp(engine, &client, "waterfall_quest", 10);
        set_varp(engine, &client, "regicide_quest", 15);
    }
    client
}

/// Moves the player to a walkable tile beside (x, z).
fn stand_by(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16)) {
    let (x, z) = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"));
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 3);
}

/// Searches the fire remains and returns the game messages.
fn search(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    stand_by(engine, client, FIRE);
    let fire = engine
        .cache
        .locs
        .get_by_debugname("roving_fire_remains")
        .expect("loc roving_fire_remains")
        .id;
    client.op_loc(1, FIRE.0, FIRE.1, fire);
    let mut out = Vec::new();
    for _ in 0..10 {
        engine.tick();
        out.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    out
}

/// Talks to the elf of type `name` spawned at `spawn`, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    name: &str,
    spawn: (u16, u16),
    choices: &[&str],
) -> Conversation {
    let want = engine
        .cache
        .npcs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no npc {name}"))
        .id;
    let (nid, at) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), (c.x(), c.z()))
        })
        .min_by_key(|&(_, (x, z))| x.abs_diff(spawn.0) as u32 + z.abs_diff(spawn.1) as u32)
        .unwrap_or_else(|| panic!("{name} is spawned"));
    stand_by(engine, client, at);
    talk_to(client, nid);
    let talk = converse(engine, client, choices, 90);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn islwyn(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    talk(engine, client, "roving_bowyer", ISLWYN, choices)
}

fn eluned(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    talk(engine, client, "roving_female_woodelf", ELUNED, &[])
}

/// The text of the journal's first line, opened from the quest list, without its tags.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.if_button(1, com("questlist_v4:quests"), ROW, TypeId::NULL);
    let mut packets = Vec::new();
    for _ in 0..3 {
        engine.tick();
        packets.extend(client.packets());
    }
    let first = com("questjournal_scroll:qj1") as u32;
    let text = settexts(&packets)
        .into_iter()
        .filter(|&(c, _)| c >= first && c < first + 8)
        .map(|(_, t)| t)
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = String::new();
    let mut tag = false;
    for ch in text.chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn without_the_requirements_nothing_starts() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_refused", false);
        let messages = search(engine, &mut client);
        assert!(messages.iter().any(|m| m == WARM), "{messages:?}");
        assert_eq!(varp(engine, &client, "roving_elves_bits"), 0);

        let t = islwyn(engine, &mut client, &[]);
        assert!(t.texts.is_empty(), "{:?}", t.texts);
        let t = eluned(engine, &mut client);
        assert!(t.said("I'm just looking around."), "{:?}", t.texts);
        assert_eq!(varp(engine, &client, "varplayer_402"), 0);
    });
}

#[test]
fn the_fire_islwyn_and_eluned_start_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "rove_start", true);

        // Before the fire is searched Islwyn has nothing to say.
        let t = islwyn(engine, &mut client, &[]);
        assert!(t.texts.is_empty(), "{:?}", t.texts);

        let messages = search(engine, &mut client);
        assert!(messages.iter().any(|m| m == WARM), "{messages:?}");
        assert_eq!(varp(engine, &client, "roving_elves_bits") & 1, 1);
        assert_eq!(varp(engine, &client, "varplayer_402"), 0);
        assert_eq!(journal(engine, &mut client), JOURNAL);

        let t = islwyn(
            engine,
            &mut client,
            &["Tell the truth?", "Maybe I could help."],
        );
        assert!(
            t.said("You should speak with Eluned"),
            "{:?}",
            t.texts
        );
        assert_eq!(varp(engine, &client, "varplayer_402"), 2);

        let t = eluned(engine, &mut client);
        assert!(t.said("I will re-enchant it."), "{:?}", t.texts);
        assert_eq!(varp(engine, &client, "varplayer_402"), 3);

        let t = eluned(engine, &mut client);
        assert!(t.said("Any luck finding the consecration seed?"), "{:?}", t.texts);
        let t = islwyn(engine, &mut client, &[]);
        assert!(t.said("the east lands are no place for my kind"), "{:?}", t.texts);
        assert_eq!(varp(engine, &client, "varplayer_402"), 3);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

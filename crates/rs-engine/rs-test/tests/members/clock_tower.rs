//! 2011's Clock Tower, played through: Brother Kojo sends the player for four
//! cogs, each goes on its own floor's spindle, and he pays 500 coins and a
//! quest point. 289's quest_cog on the 2011 map, with the 2011 lines of the
//! wiki's transcript.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world::{calm, meet};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const KOJO: u16 = 223;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    player.invs.get(&inv).unwrap().total(obj(engine, name))
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    let id = obj(engine, name);
    let backpack = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| backpack.get(s).is_some_and(|i| i.obj == id))
        .unwrap_or_else(|| panic!("{name} is not carried"))
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    let varp = engine.cache.varps.get_by_debugname("cogquest").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(varp.g2())
        .as_int()
}

fn go(engine: &mut Engine, client: &mut HarnessClient, x: u16, level: u8, z: u16) {
    // The cellar's strange beasts are not what is tested, and those that die (the poisoned rats)
    // come back aggressive: full life, ten points to each of the 99 hitpoints, for every step.
    let player = engine.harness_player_mut(client.pid).unwrap();
    life::set(player, 99 * life::SCALE);
    // Before arriving: the two ticks are time enough to be found.
    calm(engine, x, z, 16);
    engine.harness_telejump(client.pid, x, level, z);
    engine.tick();
    engine.tick();
    client.packets();
}

/// Runs the boxes and messages that follow an op.
fn run(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let mut all = converse(engine, client, &[], 30);
    for _ in 0..6 {
        // A silent client is logged out after 100 ticks.
        client.send(ClientProt::NoTimeout, &[]);
        let more = converse(engine, client, &[], 30);
        all.messages.extend(more.messages);
        all.texts.extend(more.texts);
    }
    all
}

fn heard(talk: &Conversation, line: &str) -> bool {
    talk.said(line) || talk.messages.iter().any(|m| m == line)
}

fn expect(talk: &Conversation, line: &str) {
    assert!(
        heard(talk, line),
        "expected {line:?}; boxes {:?}, messages {:?}",
        talk.texts,
        talk.messages
    );
}

fn take(engine: &mut Engine, client: &mut HarnessClient, cog: &str, x: u16, z: u16) -> Conversation {
    go(engine, client, x, 0, z);
    let id = obj(engine, cog);
    client.op_obj(3, x, z, id);
    run(engine, client)
}

fn use_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    item: &str,
    target: &str,
    (x, level, z): (u16, u8, u16),
) -> Conversation {
    let slot = slot_of(engine, client, item);
    let (target, item) = (loc(engine, target), obj(engine, item));
    let sides = [(x, z - 1), (x - 1, z), (x + 1, z), (x, z + 1), (x + 2, z), (x, z + 2)];
    for (from_x, from_z) in sides {
        go(engine, client, from_x, level, from_z);
        client.op_loc_t(x, z, target, BACKPACK, slot, item);
        let talk = run(engine, client);
        if !heard(&talk, "I can't reach that!") {
            return talk;
        }
    }
    panic!("no side of the loc at {x},{level},{z} can be used from");
}

fn push(
    engine: &mut Engine,
    client: &mut HarnessClient,
    target: &str,
    (x, z): (u16, u16),
    (from_x, from_z): (u16, u16),
) -> (Conversation, u16) {
    go(engine, client, from_x, 0, from_z);
    let target = loc(engine, target);
    client.op_loc(1, x, z, target);
    let talk = run(engine, client);
    let at = engine.harness_player(client.pid).unwrap();
    let x = at.pathing.coord.x();
    (talk, x)
}

fn kojo(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let nid: Nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == TypeId::new(KOJO))
        .map(|n| n.npc.uid.nid())
        .expect("Brother Kojo is spawned");
    meet(engine, client.pid, nid);
    engine.tick();
    engine.tick();
    client.packets();
    talk_to(client, nid);
    converse(engine, client, choices, 60)
}

#[test]
fn the_four_cogs_go_back_in_the_clock() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("clockmaker").expect("login");
        for _ in 0..5 {
            engine.tick();
        }
        // The test waits long among the dungeon's monsters.
        let player = engine.harness_player_mut(client.pid).unwrap();
        for stat in [1, 3] {
            player.stats.levels[stat] = 99;
            player.stats.base_levels[stat] = 99;
        }
        let coins = held(engine, &client, "coins");

        // A cog cannot be taken before the quest.
        let talk = take(engine, &mut client, "redcog", 2583, 9613);
        expect(&talk, "You must speak to Brother Kojo to begin this quest.");

        let talk = kojo(engine, &mut client, &["OK old monk, what can I do?"]);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        expect(&talk, "Do you happen to know the time?");
        expect(&talk, "the cellar is full of strange beasts.");
        assert_eq!(stage(engine, &client), 1, "Clock Tower started");

        // The red cog, ground floor.
        take(engine, &mut client, "redcog", 2583, 9613);
        assert_eq!(held(engine, &client, "redcog"), 1);
        let talk = take(engine, &mut client, "bluecog", 2574, 9633);
        expect(&talk, "The cogs are too heavy to carry more than one at a time.");
        assert_eq!(held(engine, &client, "bluecog"), 0);
        let talk = use_on_loc(engine, &mut client, "redcog", "clockpole_blue", (2569, 0, 9640));
        expect(&talk, "The cog doesn't seem to fit.");
        let talk = use_on_loc(engine, &mut client, "redcog", "brokeclockpole_red", (2568, 0, 3243));
        expect(&talk, "The cog fits perfectly.");
        assert_eq!(held(engine, &client, "redcog"), 0);

        // The blue cog, behind the secret wall, first floor.
        let (_, x) = push(engine, &mut client, "secretdoor2", (2576, 9631), (2576, 9631));
        assert_eq!(x, 2575, "the wall lets the player through");
        take(engine, &mut client, "bluecog", 2574, 9633);
        let talk = use_on_loc(engine, &mut client, "bluecog", "brokeclockpole_blue", (2569, 1, 3240));
        expect(&talk, "The cog fits perfectly.");

        // The white cog: levers, poison, the rats' gate. Second floor.
        push(engine, &mut client, "ctlevera", (2591, 9661), (2591, 9660));
        let poison = obj(engine, "rat_poison");
        let mut said = Vec::new();
        for (x, z) in [(2564, 9662), (2564, 9661), (2563, 9662), (2565, 9662), (2564, 9663)] {
            go(engine, &mut client, x, 0, z);
            client.op_obj(3, 2564, 9662, poison);
            said.extend(run(engine, &mut client).messages);
            if held(engine, &client, "rat_poison") == 1 {
                break;
            }
        }
        assert_eq!(held(engine, &client, "rat_poison"), 1, "{said:?}");
        let talk = use_on_loc(engine, &mut client, "rat_poison", "ctfoodtrough", (2586, 0, 9654));
        expect(&talk, "The rats swarm towards the poisoned food...");
        expect(&talk, "You see them smashing against the gates in a panic.");
        for _ in 0..30 {
            client.send(ClientProt::NoTimeout, &[]);
            engine.tick();
        }
        assert_eq!(stage(engine, &client) & 0xf, 3, "poisoning is not a cog");
        let (talk, x) = push(engine, &mut client, "ctratgatec", (2579, 9656), (2579, 9656));
        expect(&talk, "shaken the door");
        assert!(x < 2579, "through the gate, at {x}");
        take(engine, &mut client, "whitecog", 2577, 9655);
        let talk = use_on_loc(engine, &mut client, "whitecog", "brokeclockpole_white", (2567, 2, 3241));
        expect(&talk, "The cog fits perfectly.");

        // The black cog: red hot until watered. Basement.
        let talk = take(engine, &mut client, "blackcog", 2613, 9639);
        expect(&talk, "The cog is red hot from flames.");
        assert_eq!(held(engine, &client, "blackcog"), 0);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let water = obj(engine, "bucket_water");
        engine
            .harness_player_mut(client.pid)
            .and_then(|p| p.invs.get_mut(&inv))
            .unwrap()
            .set(27, water, 1);
        engine.tick();
        let cog = obj(engine, "blackcog");
        client.op_obj_t(2613, 9639, cog, BACKPACK, 27, water);
        let talk = run(engine, &mut client);
        expect(&talk, "You pour water over the cog.");
        if held(engine, &client, "blackcog") == 0 {
            take(engine, &mut client, "blackcog", 2613, 9639);
        }
        assert_eq!(held(engine, &client, "blackcog"), 1);
        assert_eq!(held(engine, &client, "bucket_empty"), 1);
        let talk = use_on_loc(engine, &mut client, "blackcog", "brokeclockpole_black", (2570, 0, 9642));
        expect(&talk, "The cog fits perfectly.");
        assert!(stage(engine, &client) & 0xf < 8, "Kojo still to see");

        let talk = kojo(engine, &mut client, &[]);
        expect(&talk, "I have replaced all the cogs!");
        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(stage(engine, &client) & 0xf, 8, "Clock Tower complete");
        assert_eq!(held(engine, &client, "coins") - coins, 500);
        let qp = engine.cache.varps.get_by_debugname("qp").unwrap().id;
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.vars.get(qp.g2()).as_int() >= 1, "a quest point");
    });
}

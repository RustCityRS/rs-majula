//! One Small Favour at 647 (`quests/quest_one_small_favour`): start with Yanni Salika, and the
//! hand-in that pays a key ring and two lamps (spec rs-majula-spec 647/quests/one_small_favour.toml).

#![cfg(all(since_647, before_742))]

use crate::client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, talk_to};
use rs_test::world;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const CRAFTING: usize = 12;
const SMITHING: usize = 13;
const HERBLORE: usize = 15;
const AGILITY: usize = 16;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

#[track_caller]
fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    let Some(player) = engine.harness_player(client.pid) else {
        panic!("no player at clock {}", engine.clock);
    };
    player.vars.get(v.g2()).as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

#[track_caller]
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "one_small_favour")
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn give_n(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: i32) {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count as u32);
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
        stay_on(engine, client);
        engine.tick();
    }
    client.packets();
}

/// The client's keepalive: the engine logs out a player who sends nothing for 100 ticks.
fn stay_on(engine: &mut Engine, client: &mut HarnessClient) {
    client.send(ClientProt::NoTimeout, &[]);
    let clock = engine.clock;
    if let Some(player) = engine.harness_player_mut(client.pid) {
        player.last_active = clock;
    }
}

/// `converse` for actions that may open nothing: stays under the idle logout.
fn act(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    stay_on(engine, client);
    converse(engine, client, &[], 60)
}

/// `ticks` of `converse` with life points kept full.
fn act_for(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    rs_test::life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
    stay_on(engine, client);
    converse(engine, client, &[], ticks)
}

/// Stand tiles to try for a loc indoors, where the nearest walkable side can be behind a wall.
fn around(x: u16, z: u16) -> Vec<(u16, u16)> {
    let mut tiles = vec![];
    for r in 1..=2i16 {
        for dx in -r..=r {
            for dz in -r..=r {
                let (sx, sz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
                if dx.abs().max(dz.abs()) == r && walkable(sx, 0, sz) {
                    tiles.push((sx, sz));
                }
            }
        }
    }
    tiles.sort_by_key(|&(sx, sz)| sx.abs_diff(x) + sz.abs_diff(z));
    tiles
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

/// A walkable tile beside (x, z) on `level`.
fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    let around = [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .filter(|&(x, z)| walkable(x, level, z))
        .collect::<Vec<_>>();
    // Prefer the side the walk reaches (not across a wall), then any walkable side.
    around
        .iter()
        .copied()
        .find(|&(sx, sz)| rsmod::has_line_of_walk(level, sx, sz, x, z, 1, 1, 1, 1, 0))
        .or_else(|| around.first().copied())
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Stands beside the npc and clicks Talk-to.
fn click(engine: &mut Engine, client: &mut HarnessClient, npc: &str) {
    let want = id(engine, "npc", npc);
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
        .expect("the npc is spawned");
    world::calm(engine, x, z, 12);
    let (sx, sz) = world::beside(level, x, z).unwrap_or_else(|| beside(x, level, z));
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
    talk_to(client, nid);
}

/// Prints the connection's state, so a failure names the step and why it was dropped.
fn mark(engine: &Engine, client: &HarnessClient, step: &str) {
    let now = engine.clock;
    match engine.harness_player(client.pid) {
        Some(p) => eprintln!(
            "step {step}: clock {now}, last packet {}, last input {}, disconnected {:?}, logout sent {}, idle {}",
            p.last_response,
            p.last_active,
            p.disconnected_at,
            p.logout_sent,
            p.logout_idle_requested
        ),
        None => eprintln!("step {step}: clock {now}, no player"),
    }
}

/// Talks to `npc`, taking `choices`.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    // Printed with a failure, to name the last step reached.
    eprintln!("talk to {npc} at stage {}", stage(engine, client));
    assert!(
        engine.harness_player(client.pid).is_some(),
        "gone before {npc}"
    );
    click(engine, client, npc);
    assert!(
        engine.harness_player(client.pid).is_some(),
        "gone walking to {npc}"
    );
    let talk = converse(engine, client, choices, 300);
    assert!(
        engine.harness_player(client.pid).is_some(),
        "gone talking to {npc} at clock {}: {:?}",
        engine.clock,
        talk.texts
    );
    mark(engine, client, npc);
    assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    talk
}

fn set_stat(engine: &mut Engine, client: &HarnessClient, stat: usize, level: i32) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[stat] = level as _;
    player.stats.base_levels[stat] = level as _;
}

/// Logs in having met every requirement, at stage `stage`.
fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "runemysteries", 6);
    set_var(engine, &client, "druidquest", 4);
    set_var(engine, &client, "junglepotion", 12);
    set_var(engine, &client, "zombiequeen", 15);
    set_stat(engine, &client, AGILITY, 36);
    set_stat(engine, &client, CRAFTING, 25);
    set_stat(engine, &client, HERBLORE, 18);
    set_stat(engine, &client, SMITHING, 30);
    set_var(engine, &client, "one_small_favour", stage);
    client
}

const START: [&str; 3] = [
    "Is there anything else interesting to do around here?",
    "Ok, see you in a tick!",
    "I'll get going then!",
];

#[test]
fn yanni_starts_the_quest_only_with_every_requirement() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_start", 0);
        set_stat(engine, &client, SMITHING, 29);
        click(engine, &mut client, "shiloantiques");
        let t = converse(engine, &mut client, &START[..1], 300);
        assert!(
            t.unanswered
                .as_ref()
                .is_some_and(|o| !o.iter().any(|s| s.starts_with("Ok, see you"))),
            "{:?}",
            t.unanswered
        );
        assert_eq!(stage(engine, &client), 0, "a requirement short");

        set_stat(engine, &client, SMITHING, 30);
        talk(engine, &mut client, "shiloantiques", &START);
        assert_eq!(stage(engine, &client), 5, "started");
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn yanni_pays_a_key_ring_and_two_lamps_on_the_hand_in() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_finish", 220);
        give(engine, &client, 0, "favour_mahogany_log");
        let qp = var(engine, &client, "qp");
        talk(
            engine,
            &mut client,
            "shiloantiques",
            &["Here's the red mahogany you asked for."],
        );
        assert_eq!(stage(engine, &client), 285, "complete");
        // Quest points are re-summed: the four prerequisites (1+4+1+2) plus this quest's 2, from the points held before.
        assert_eq!(var(engine, &client, "qp") - qp, 10, "quest points");
        assert_eq!(held(engine, &client, "favour_key_ring"), 1);
        assert_eq!(held(engine, &client, "thosf_reward_lamp"), 2);
        assert_eq!(held(engine, &client, "favour_mahogany_log"), 0);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn yanni_reissues_a_lost_lamp() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_lamp", 285);
        give(engine, &client, 0, "thosf_reward_lamp");
        talk(
            engine,
            &mut client,
            "shiloantiques",
            &["I've lost one of my lamps."],
        );
        assert_eq!(held(engine, &client, "thosf_reward_lamp"), 2);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

const AGGIE_TALK: &str = "Talk about One Small Favour.";

#[test]
fn aggie_johanhus_fred_and_seth_pass_the_favour_along() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_chain", 20);
        talk(
            engine,
            &mut client,
            "aggie",
            &[
                AGGIE_TALK,
                "Let me guess, you're going to ask me to do you a favour?",
                "No way...I've had enough of doing favours for people.",
            ],
        );
        assert_eq!(stage(engine, &client), 20, "declined");
        let mut client = login(engine, "favour_chain2", 20);
        let said = talk(
            engine,
            &mut client,
            "aggie",
            &[
                AGGIE_TALK,
                "Let me guess, you're going to ask me to do you a favour?",
                "Oh, Ok, I'll see if I can find Jimmy.",
            ],
        );
        assert!(
            engine.harness_player(client.pid).is_some(),
            "player gone after Aggie: {:?} {:?}",
            said.texts,
            said.messages
        );
        assert_eq!(stage(engine, &client), 25, "agreed to find Jimmy");

        talk(
            engine,
            &mut client,
            "favour_johanhus_ulsbrecht",
            &[
                "I'm looking for Jimmy the Chisel.",
                "And I suppose you need me to do you a favour?",
                "Ok, Jimmy has to be worth more than a few scrawny chickens!",
            ],
        );
        assert_eq!(stage(engine, &client), 30, "agreed to Johanhus's deal");

        talk(
            engine,
            &mut client,
            "fred_the_farmer",
            &["I need to talk to you about Jimmy."],
        );
        assert_eq!(stage(engine, &client), 35, "told Fred");

        talk(
            engine,
            &mut client,
            "favour_seth_groats",
            &["Oh, ok! I guess it's not that much further to Varrock!"],
        );
        assert_eq!(stage(engine, &client), 40, "sent to Horvik");
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn seth_takes_five_chicken_cages_and_the_news_runs_back_to_aggie() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_return", 195);
        talk(engine, &mut client, "favour_seth_groats", &[]);
        assert_eq!(stage(engine, &client), 195, "no cages");
        for slot in 0..4 {
            give(engine, &client, slot, "favour_chicken_cage");
        }
        talk(engine, &mut client, "favour_seth_groats", &[]);
        assert_eq!(stage(engine, &client), 195, "four cages");
        assert_eq!(held(engine, &client, "favour_chicken_cage"), 4);
        give(engine, &client, 4, "favour_chicken_cage");
        talk(engine, &mut client, "favour_seth_groats", &[]);
        assert_eq!(stage(engine, &client), 200, "Seth has the cages");
        assert_eq!(held(engine, &client, "favour_chicken_cage"), 0);

        talk(
            engine,
            &mut client,
            "favour_johanhus_ulsbrecht",
            &["You're in luck, I've managed to swing that chicken deal for you."],
        );
        assert_eq!(stage(engine, &client), 205, "Jimmy released");

        talk(engine, &mut client, "aggie", &[AGGIE_TALK]);
        assert_eq!(stage(engine, &client), 210, "Aggie told");
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn the_ham_trapdoor_climbs_down_and_the_ladder_climbs_back() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_trapdoor", 0);
        // The trapdoor stands open once its multivar (marketthief bits 14-15) reads 1.
        set_var(engine, &client, "marketthief", 1 << 14);
        let (sx, sz) = beside(3165, 0, 3252);
        engine.harness_telejump(client.pid, sx, 0, sz);
        settle(engine, &mut client, 3);
        assert!(walkable(3149, 0, 9652), "the tile below the trapdoor");
        assert!(walkable(3165, 0, 3251), "the tile above the ladder");
        let open = loc_id(engine, "ham_multi_trapdoor");
        client.op_loc(1, 3165, 3252, open);
        settle(engine, &mut client, 8);
        let (_, z) = coord(engine, &client);
        assert!(z > 9000, "down in the HAM cellar, at z {z}");

        let ladder = loc_id(engine, "osf_ham_ladder");
        client.op_loc(1, 3149, 9653, ladder);
        settle(engine, &mut client, 8);
        let (_, z) = coord(engine, &client);
        assert!(z < 4000, "back on the surface, at z {z}");
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

const APOTHECARY_TALK: &str = "Talk about One Small Favour.";

#[test]
fn horvik_wants_three_steel_bars_before_he_sends_for_medicine() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_horvik", 40);
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &["Hi, I need to talk to you about chicken cages!"],
        );
        assert_eq!(stage(engine, &client), 40, "no steel bars");
        give_n(engine, &client, 0, "steel_bar", 3);
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &[
                "Hi, I need to talk to you about chicken cages!",
                "Oh, no not another favour...I just can't do another one!",
            ],
        );
        assert_eq!(stage(engine, &client), 40, "declined the favour");
        assert_eq!(held(engine, &client, "steel_bar"), 3);
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &[
                "Hi, I need to talk to you about chicken cages!",
                "Ok, I guess one good turn deserves another.",
            ],
        );
        assert_eq!(stage(engine, &client), 45, "agreed to fetch medicine");
        assert_eq!(held(engine, &client, "steel_bar"), 0);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn the_apothecary_gives_the_tincture_and_drops_the_salts_pot() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_apothecary", 45);
        // Romeo and Juliet in progress does not hide the favour, and is still to be had.
        set_var(engine, &client, "rjquest", 50);
        give(engine, &client, 27, "cadavaberries");
        talk(
            engine,
            &mut client,
            "apothecary",
            &["Talk about something else."],
        );
        assert_eq!(held(engine, &client, "cadava"), 1, "the Cadava potion");
        talk(
            engine,
            &mut client,
            "apothecary",
            &[
                APOTHECARY_TALK,
                "Horvik is ill, I need breathing salts and herbal tincture.",
                "Oh, no way am I going to the Barbarian Village.",
            ],
        );
        assert_eq!(stage(engine, &client), 50, "tincture given, not agreed");
        assert_eq!(held(engine, &client, "favour_herbal_tincture"), 1);
        talk(
            engine,
            &mut client,
            "apothecary",
            &[
                APOTHECARY_TALK,
                "Horvik is ill, I need breathing salts.",
                "Oh, ok, I guess it's not that far to the Barbarian Village.",
            ],
        );
        assert_eq!(
            stage(engine, &client),
            55,
            "agreed to go to Barbarian Village"
        );

        // A lost tincture is replaced for nothing once the player has agreed to go.
        let mut client = login(engine, "favour_apothecary2", 55);
        talk(
            engine,
            &mut client,
            "apothecary",
            &[
                APOTHECARY_TALK,
                "I've lost that herbal tincture you gave me!",
            ],
        );
        assert_eq!(held(engine, &client, "favour_herbal_tincture"), 1);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn tassie_asks_for_hammerspike_and_teaches_the_pot_lid_once_he_is_gone() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_tassie", 55);
        talk(
            engine,
            &mut client,
            "favour_tassie_slipcast",
            &["No, sorry, no more blooming favours for anyone!"],
        );
        assert_eq!(stage(engine, &client), 55, "declined");
        talk(
            engine,
            &mut client,
            "favour_tassie_slipcast",
            &["Ok, I'll deal with Hammerspike!"],
        );
        assert_eq!(
            stage(engine, &client),
            60,
            "agreed to deal with Hammerspike"
        );
        talk(engine, &mut client, "favour_tassie_slipcast", &[]);
        assert_eq!(stage(engine, &client), 60, "reminded");

        let mut client = login(engine, "favour_tassie2", 180);
        talk(engine, &mut client, "favour_tassie_slipcast", &[]);
        assert_eq!(stage(engine, &client), 185, "taught");
        assert_eq!(held(engine, &client, "softclay"), 1);
        talk(engine, &mut client, "favour_tassie_slipcast", &[]);
        assert_eq!(held(engine, &client, "softclay"), 1, "taught once");
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

const WHEEL: (u16, u16) = (3087, 3409);
const OVEN: (u16, u16) = (3084, 3407);

fn tick(engine: &mut Engine, client: &mut HarnessClient, n: usize) {
    settle(engine, client, n);
}

/// Throws, fires and fits a pot lid from the soft clay held.
fn make_lidded_pot(engine: &mut Engine, client: &mut HarnessClient) {
    let clay = id(engine, "obj", "softclay");
    let wheel = loc_id(engine, "potter_s_wheel");
    let asked = around(WHEEL.0, WHEEL.1).into_iter().any(|(sx, sz)| {
        engine.harness_telejump(client.pid, sx, 0, sz);
        settle(engine, client, 3);
        let slot = slot_of(engine, client, "softclay");
        client.op_loc_t(
            WHEEL.0,
            WHEEL.1,
            wheel,
            rs_test::names::BACKPACK,
            slot,
            clay,
        );
        tick(engine, client, 8);
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(905)
    });
    assert!(
        asked,
        "the wheel asks what to make; at {:?}, tried {:?}",
        coord(engine, client),
        around(WHEEL.0, WHEEL.1)
    );
    client.resume_pausebutton(rs_test::names::com("skillmulti2010:f"), 0xFFFF);
    tick(engine, client, 8);
    assert_eq!(held(engine, client, "potlid_unfired"), 1, "thrown");
    assert_eq!(held(engine, client, "softclay"), 0);

    // Fired in the oven, a lid cracks now and then: retry until one holds.
    let oven = loc_id(engine, "fai_barbarian_pottery_oven");
    let unfired = id(engine, "obj", "potlid_unfired");
    // Find the tile the oven is used from: the lid leaves the backpack there.
    let fired_from = around(OVEN.0, OVEN.1).into_iter().any(|(sx, sz)| {
        engine.harness_telejump(client.pid, sx, 0, sz);
        settle(engine, client, 3);
        // The last tile's firing can land only now.
        if held(engine, client, "potlid_unfired") == 0 {
            return true;
        }
        let slot = slot_of(engine, client, "potlid_unfired");
        client.op_loc_t(
            OVEN.0,
            OVEN.1,
            oven,
            rs_test::names::BACKPACK,
            slot,
            unfired,
        );
        tick(engine, client, 8);
        held(engine, client, "potlid_unfired") == 0
    });
    assert!(
        fired_from,
        "the oven takes the lid; tried {:?}",
        around(OVEN.0, OVEN.1)
    );
    for _ in 0..60 {
        if held(engine, client, "potlid") > 0 {
            break;
        }
        if held(engine, client, "potlid_unfired") == 0 {
            supply(engine, client, "potlid_unfired", 1);
        }
        let slot = slot_of(engine, client, "potlid_unfired");
        client.op_loc_t(
            OVEN.0,
            OVEN.1,
            oven,
            rs_test::names::BACKPACK,
            slot,
            unfired,
        );
        tick(engine, client, 8);
    }
    assert_eq!(held(engine, client, "potlid"), 1, "fired");

    supply(engine, client, "pot_empty", 1);
    let lid = id(engine, "obj", "potlid");
    let pot = id(engine, "obj", "pot_empty");
    let b = rs_test::names::BACKPACK;
    let (from, to) = (
        slot_of(engine, client, "potlid"),
        slot_of(engine, client, "pot_empty"),
    );
    client.if_button_t(b, from, lid, b, to, pot);
    tick(engine, client, 3);
    assert_eq!(held(engine, client, "favour_airtight_pot"), 1, "lid on pot");
    assert_eq!(held(engine, client, "potlid"), 0);
    assert_eq!(held(engine, client, "pot_empty"), 0);
}

#[test]
fn a_pot_lid_is_thrown_fired_and_fitted_to_a_pot() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_lid", 185);
        give(engine, &client, 0, "softclay");
        make_lidded_pot(engine, &mut client);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn an_unfired_lid_does_not_fit_a_pot() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_unfired", 185);
        give(engine, &client, 0, "potlid_unfired");
        give(engine, &client, 1, "pot_empty");
        let lid = id(engine, "obj", "potlid_unfired");
        let pot = id(engine, "obj", "pot_empty");
        let b = rs_test::names::BACKPACK;
        client.if_button_t(b, 0, lid, b, 1, pot);
        tick(engine, &mut client, 3);
        assert_eq!(held(engine, &client, "favour_airtight_pot"), 0);
        assert_eq!(held(engine, &client, "potlid_unfired"), 1);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn the_apothecary_fills_an_airtight_pot_and_horvik_makes_the_cages() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_salts", 185);
        give(engine, &client, 0, "favour_airtight_pot");
        talk(
            engine,
            &mut client,
            "apothecary",
            &[
                APOTHECARY_TALK,
                "Hey there! I have an air-tight pot for you!",
            ],
        );
        assert_eq!(stage(engine, &client), 190, "salts given");
        assert_eq!(held(engine, &client, "favour_breathing_salts"), 1);
        assert_eq!(held(engine, &client, "favour_airtight_pot"), 0);

        // The salts alone are no good to Horvik.
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &["I have the breathing salts."],
        );
        assert_eq!(stage(engine, &client), 190);
        give(engine, &client, 1, "favour_herbal_tincture");
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &["I have the tincture and the breathing salts."],
        );
        assert_eq!(stage(engine, &client), 192, "Horvik has the medicine");
        assert_eq!(held(engine, &client, "favour_breathing_salts"), 0);
        assert_eq!(held(engine, &client, "favour_herbal_tincture"), 0);

        give_n(engine, &client, 0, "pigeoncage", 4);
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &["What did you want me to do again?"],
        );
        assert_eq!(stage(engine, &client), 192, "four cages");
        give_n(engine, &client, 0, "pigeoncage", 5);
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &["I have the five pigeon cages you asked for!"],
        );
        assert_eq!(stage(engine, &client), 195, "cages made");
        assert_eq!(held(engine, &client, "pigeoncage"), 0);
        assert_eq!(held(engine, &client, "favour_chicken_cage"), 5);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn lost_salts_and_cages_are_paid_for() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_lost", 190);
        give_n(engine, &client, 0, "coins", 200);
        give(engine, &client, 1, "favour_airtight_pot");
        talk(
            engine,
            &mut client,
            "apothecary",
            &[
                APOTHECARY_TALK,
                "I need some more breathing salts.",
                "Ok, I'll buy it!",
            ],
        );
        assert_eq!(held(engine, &client, "favour_breathing_salts"), 1);
        assert_eq!(held(engine, &client, "coins"), 0);
        assert_eq!(held(engine, &client, "favour_airtight_pot"), 0);

        let mut client = login(engine, "favour_lost2", 195);
        give_n(engine, &client, 0, "coins", 300);
        give_n(engine, &client, 1, "pigeoncage", 3);
        give_n(engine, &client, 2, "favour_chicken_cage", 2);
        // One cage a talk: no recording shows a line with a number of cages.
        for _ in 0..3 {
            talk(
                engine,
                &mut client,
                "horvik_the_armourer",
                &[
                    "I've lost a chicken cage!",
                    "Ok, I'll pay, here's the pigeon cage and 100 gold.",
                ],
            );
        }
        assert_eq!(held(engine, &client, "favour_chicken_cage"), 5);
        assert_eq!(held(engine, &client, "coins"), 0);
        assert_eq!(held(engine, &client, "pigeoncage"), 0);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

/// Uses the backpack's slot 0 on its slot 1 and lets the script run.
fn use_slot0_on_slot1(
    engine: &mut Engine,
    client: &mut HarnessClient,
    a: &str,
    b: &str,
) -> Vec<String> {
    let a = id(engine, "obj", a);
    let b = id(engine, "obj", b);
    client.if_button_t(BACKPACK, 0, a, BACKPACK, 1, b);
    let mut said = Vec::new();
    for _ in 0..4 {
        engine.tick();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// Puts `herb` in slot 0 and `cup` in slot 1, then uses one on the other.
fn mix(engine: &mut Engine, client: &mut HarnessClient, cup: &str, herb: &str) -> Vec<String> {
    give(engine, client, 0, herb);
    give(engine, client, 1, cup);
    use_slot0_on_slot1(engine, client, herb, cup)
}

#[test]
fn hammerspike_sends_you_to_sanfew_and_sanfew_agrees() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_hammer", 60);
        talk(
            engine,
            &mut client,
            "favour_hammerspike_stoutbeard",
            &[
                "Have you always been a gangster?",
                "Ok, another favour...I think I can manage that.",
            ],
        );
        assert_eq!(stage(engine, &client), 65);

        // Asking again after agreeing only repeats the task.
        let again = talk(engine, &mut client, "favour_hammerspike_stoutbeard", &[]);
        assert!(
            again
                .texts
                .join(" ")
                .contains("get him to accept me as a druid initiate"),
            "{:?}",
            again.texts
        );

        talk(
            engine,
            &mut client,
            "sanfew",
            &[
                "Are you taking any new initiates?",
                "How does someone become an initiate?",
                "Do you accept dwarves?",
                "A dwarf I know wants to become an initiate.",
                "Yep, it's a deal.",
            ],
        );
        assert_eq!(stage(engine, &client), 70);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn the_tea_is_only_brewed_once_sanfew_has_agreed() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_tea_early", 65);
        let said = mix(engine, &mut client, "cup_hot_water", "harralander");
        assert!(
            said.iter()
                .any(|m| m == "You have no idea what effect this would have."),
            "{said:?}"
        );
        assert_eq!(held(engine, &client, "harralander"), 1);

        let mut client = login(engine, "favour_tea", 70);
        for (cup, herb, made) in [
            ("cup_hot_water", "harralander", "favour_cup_harralander"),
            (
                "favour_cup_harralander",
                "guam_leaf",
                "favour_cup_harralander_guam",
            ),
            (
                "favour_cup_harralander_guam",
                "guam_leaf",
                "favour_cup_guam_guam_harralander",
            ),
            (
                "favour_cup_guam_guam_harralander",
                "marentill",
                "cup_guthix_rest_4",
            ),
        ] {
            mix(engine, &mut client, cup, herb);
            assert_eq!(held(engine, &client, made), 1, "{cup} + {herb}");
            assert_eq!(held(engine, &client, herb), 0, "{herb} used up");
        }
        // A second marrentill spoils it.
        mix(engine, &mut client, "favour_cup_marrentill", "marentill");
        assert_eq!(held(engine, &client, "favour_herbtea_ruined"), 1);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[test]
fn captain_bleemadge_takes_the_tea_and_asks_for_trash() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_bleem", 70);
        talk(
            engine,
            &mut client,
            "pilot_white_wolf",
            &["Sanfew asked me to come and talk to you."],
        );
        assert_eq!(stage(engine, &client), 70);

        let mut client = login(engine, "favour_bleem2", 70);
        give(engine, &client, 0, "cup_guthix_rest_4");
        talk(
            engine,
            &mut client,
            "pilot_white_wolf",
            &[
                "I have a special potion here for you from Sanfew!",
                "Ok, I'll go and get you some T.R.A.S.H.",
            ],
        );
        assert_eq!(held(engine, &client, "cup_guthix_rest_4"), 0);
        assert_eq!(stage(engine, &client), 75);

        talk(
            engine,
            &mut client,
            "pilot_white_wolf",
            &["What am I supposed to be doing again?"],
        );
        assert_eq!(stage(engine, &client), 75);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[cfg(since_647)]
/// Stands beside (x, z) and sends OPLOC5 (Search) on `loc`, then reads the boxes it opens.
fn search_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    x: u16,
    z: u16,
) -> Conversation {
    let loc = loc_id(engine, loc);
    let (sx, sz) = beside(x, 0, z);
    engine.harness_telejump(client.pid, sx, 0, sz);
    settle(engine, client, 3);
    let mut p = ClientPacket::new();
    p.p2_alt2(loc.int())
        .p2_alt2(x as i32)
        .p1_alt1(0)
        .p2_alt1(z as i32);
    client.send(ClientProt::OpLoc5, &p.finish());
    act(engine, client)
}

#[cfg(since_647)]
/// Uses the cut gem in slot 20 on the loc at (x, z).
fn use_gem_on_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    gem: &str,
    loc: &str,
    x: u16,
    z: u16,
) {
    give(engine, client, 20, gem);
    let gem = id(engine, "obj", gem);
    let loc = loc_id(engine, loc);
    let (sx, sz) = beside(x, 0, z);
    engine.harness_telejump(client.pid, sx, 0, sz);
    settle(engine, client, 3);
    client.op_loc_t(x, z, loc, BACKPACK, 20, gem);
    act(engine, client);
}

#[cfg(since_647)]
/// Stages 75 to 115: from Arhein to the fixed landing lights.
fn kandarin_run(engine: &mut Engine, client: &mut HarnessClient) {
    talk(
        engine,
        client,
        "arhein",
        &["I need to talk T.R.A.S.H to you.", "Yes, Ok, I'll do it!"],
    );
    assert_eq!(stage(engine, client), 80, "Arhein sends you to Phantuwti");

    talk(
        engine,
        client,
        "favour_phantuwti_farsight",
        &[
            "Hi, can you give me a weather forecast?",
            "What can I do to help?",
            "Yes, Ok, I'll do it.",
        ],
    );
    assert_eq!(stage(engine, client), 85, "Phantuwti asks for Petra");

    // The sculpture's note.
    into_cave(engine, client);
    let t = search_loc(engine, client, "favour_lady_in_wall", 2621, 9835);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    assert_eq!(
        stage(engine, client),
        90,
        "the sculpture's note names Cromperty"
    );
    out_of_cave(engine, client);

    talk(
        engine,
        client,
        "ardounge_wizard",
        &[
            "I need to talk to you about a girl stuck in some rock!",
            "Oh! Ok, one more 'small favour' isn't going to kill me...I hope!",
        ],
    );
    assert_eq!(stage(engine, client), 95, "Cromperty wants iron oxide");

    talk(
        engine,
        client,
        "tindel_marchant",
        &["Ask about iron oxide.", "Ok, I'll do it!"],
    );
    assert_eq!(
        stage(engine, client),
        100,
        "Tindel wants his mattress filled"
    );
    assert_eq!(held(engine, client, "favour_matress_stodgy"), 1);

    talk(
        engine,
        client,
        "thchomp_rantz_multi",
        &[
            "I need to talk to you about a mattress.",
            "Ok, I'll see what I can do.",
        ],
    );
    assert_eq!(stage(engine, client), 105, "Rantz sends you to Gnormadium");

    talk(
        engine,
        client,
        "gnormadium_avlafrim",
        &[
            "Rantz said I should come and help you finish this project.",
            "Yes, I'll take a look at them.",
        ],
    );
    assert_eq!(stage(engine, client), 110, "the landing lights");

    // The eight landing lights: jade, opal, red topaz and sapphire, a pair of each.
    let lights = [
        ("uncut_jade", "jade", 2554, 2969),
        ("uncut_jade", "jade", 2554, 2974),
        ("uncut_opal", "opal", 2548, 2969),
        ("uncut_opal", "opal", 2548, 2974),
        ("uncut_red_topaz", "red_topaz", 2551, 2969),
        ("uncut_red_topaz", "red_topaz", 2551, 2974),
        ("uncut_sapphire", "sapphire", 2545, 2969),
        ("uncut_sapphire", "sapphire", 2545, 2974),
    ];
    let loc_for = |gem: &str| match gem {
        "jade" => "osf_multi_landinglight_jade_1",
        "opal" => "osf_multi_landinglight_opal_1",
        "red_topaz" => "osf_multi_landinglight_redtopaz_1",
        _ => "osf_multi_landinglight_sapphire_1",
    };
    for (n, (uncut, cut, x, z)) in lights.into_iter().enumerate() {
        // The varbit: the column counting from the east, plus 4 for the north row.
        let bit = (2554 - x) / 3 + 1 + if z > 2970 { 4 } else { 0 };
        let before = held(engine, client, uncut);
        let t = search_loc(engine, client, loc_for(cut), x, z);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        assert_eq!(
            held(engine, client, uncut),
            before + 1,
            "light {n} gives an {uncut}"
        );
        // A second search finds nothing more.
        search_loc(engine, client, loc_for(cut), x, z);
        assert_eq!(
            held(engine, client, uncut),
            before + 1,
            "light {n} searched twice"
        );
        // A crushed gem: Gnormadium sells another for 500 coins.
        if n == 0 {
            let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let (jade, coins) = (id(engine, "obj", uncut), id(engine, "obj", "coins"));
            let pack = engine
                .harness_player_mut(client.pid)
                .unwrap()
                .invs
                .get_mut(&inv)
                .unwrap();
            pack.delete(jade, 1);
            pack.add(coins, 500, true);
            let purse = held(engine, client, "coins");
            talk(
                engine,
                client,
                "gnormadium_avlafrim",
                &["Ok, here's 500 gold, I'll buy one."],
            );
            assert_eq!(held(engine, client, uncut), before + 1, "a new {uncut}");
            assert_eq!(
                held(engine, client, "coins"),
                purse - 500,
                "500 coins taken"
            );
        }
        // A wrong gem is not placed.
        use_gem_on_loc(
            engine,
            client,
            if cut == "jade" { "opal" } else { "jade" },
            loc_for(cut),
            x,
            z,
        );
        assert_eq!(
            var(engine, client, "onesmallfavourmulti") >> bit & 1,
            0,
            "light {n} not fixed by a wrong gem"
        );
        use_gem_on_loc(engine, client, cut, loc_for(cut), x, z);
        assert_eq!(
            var(engine, client, "onesmallfavourmulti") >> bit & 1,
            1,
            "light {n} fixed"
        );
    }
    assert_eq!(
        var(engine, client, "onesmallfavourmulti") >> 1 & 255,
        255,
        "all eight lights"
    );

    talk(
        engine,
        client,
        "gnormadium_avlafrim",
        &["I've fixed all the lights!"],
    );
    assert_eq!(stage(engine, client), 115, "the lights are on");
    assert_eq!(
        var(engine, client, "onesmallfavourmulti") >> 25 & 1,
        1,
        "all_lights_fixed"
    );
}

#[cfg(since_647)]
#[test]
fn the_kandarin_favours_run_from_arhein_to_the_fixed_landing_lights() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_kandarin", 75);
        kandarin_run(engine, &mut client);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[cfg(since_647)]
/// The npcs of type `name` that are spawned.
fn npcs_named(engine: &Engine, name: &str) -> Vec<rs_util::Nid> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .collect()
}

#[cfg(since_647)]
/// Stands by the sculpture and reads the animate rock scroll in the backpack.
fn read_scroll(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let (sx, sz) = beside(2621, 0, 9835);
    engine.harness_telejump(client.pid, sx, 0, sz);
    settle(engine, client, 3);
    let scroll = id(engine, "obj", "favour_animate_rock");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let slot = {
        let backpack = engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap();
        (0..28u16)
            .find(|&slot| backpack.get(slot).is_some_and(|o| o.obj == scroll))
            .expect("the scroll is in the backpack")
    };
    client.if_button(1, BACKPACK, slot, scroll);
    // Tick by tick: the Slagilith it wakes hits hard enough to kill within one long wait.
    let mut all = act_for(engine, client, 1);
    for _ in 0..59 {
        let t = act_for(engine, client, 1);
        all.texts.extend(t.texts);
        all.unanswered = all.unanswered.or(t.unanswered);
    }
    all
}

#[cfg(since_647)]
/// Stages 115 to 145, the mattress already held.
fn free_petra(engine: &mut Engine, client: &mut HarnessClient) {
    talk(
        engine,
        client,
        "thchomp_rantz_multi",
        &["Ok, I've helped that Gnome, he shouldn't bother you anymore."],
    );
    assert_eq!(stage(engine, client), 120, "Rantz fills the mattress");
    assert_eq!(held(engine, client, "favour_matress_stodgy"), 0);
    assert_eq!(held(engine, client, "favour_matress_comfy"), 1);

    talk(engine, client, "tindel_marchant", &["I have the mattress."]);
    assert_eq!(stage(engine, client), 125, "Tindel pays in iron oxide");
    assert_eq!(held(engine, client, "favour_matress_comfy"), 0);
    assert_eq!(held(engine, client, "favour_iron_oxide"), 1);

    talk(
        engine,
        client,
        "ardounge_wizard",
        &["I have that iron oxide you asked for!"],
    );
    assert_eq!(stage(engine, client), 135, "Cromperty writes the scroll");
    assert_eq!(held(engine, client, "favour_iron_oxide"), 0);
    assert_eq!(held(engine, client, "favour_animate_rock"), 1);

    set_stat(engine, client, 0, 99);
    set_stat(engine, client, 2, 99);
    set_stat(engine, client, 3, 99);
    rs_test::life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
    into_cave(engine, client);
    let t = read_scroll(engine, client);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    let slagilith = npcs_named(engine, "slagilith");
    assert_eq!(
        slagilith.len(),
        1,
        "the scroll wakes the Slagilith; {:?}",
        t.texts
    );
    assert_eq!(stage(engine, client), 135);
    let nid = slagilith[0];
    engine.get_npc_mut(nid).unwrap().npc.stats.levels
        [rs_pack::types::NpcStat::Hitpoints as usize] = 1;
    let mut at = (0, 0);
    let mut heard = vec![];
    for n in 0..120 {
        let Some(npc) = engine.get_npc(nid) else {
            break;
        };
        at = (npc.npc.pathing.coord.x(), npc.npc.pathing.coord.z());
        rs_test::life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
        if n % 10 == 0 {
            client.op_npc(2, nid);
        }
        stay_on(engine, client);
        let t = converse(engine, client, &[], 1);
        heard.extend(t.messages);
    }
    converse(engine, client, &[], 10);
    let left = npcs_named(engine, "slagilith");
    let player = engine.harness_player(client.pid).map(|p| p.pathing.coord);
    assert!(
        left.is_empty(),
        "the Slagilith dies: npc at {at:?} hp {:?}, player at {:?}, heard {heard:?}",
        engine
            .get_npc(nid)
            .map(|n| n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize]),
        player.map(|c| (c.x(), c.z())),
    );
    assert_eq!(stage(engine, client), 140);
    let receiver = engine.harness_player(client.pid).unwrap().uid.username37();
    for drop in ["uncut_ruby", "uncut_diamond", "adamantite_ore"] {
        let o = id(engine, "obj", drop);
        let found = (at.0 - 3..=at.0 + 3)
            .flat_map(|x| (at.1 - 3..=at.1 + 3).map(move |z| (x, z)))
            .any(|(x, z)| engine.zones.find_obj(x, 0, z, o, Some(receiver)).is_some());
        assert!(found, "{drop} on the ground");
    }

    let t = read_scroll(engine, client);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    assert_eq!(stage(engine, client), 145, "Petra is free; {:?}", t.texts);
    assert!(
        npcs_named(engine, "favour_petra").is_empty(),
        "Petra leaves"
    );
    out_of_cave(engine, client);
}

#[cfg(since_647)]
#[test]
fn the_mattress_the_scroll_and_the_slagilith_free_petra() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_rock", 115);
        give(engine, &client, 0, "favour_matress_stodgy");
        free_petra(engine, &mut client);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[cfg(since_647)]
const LADDER: (u16, u16) = (2715, 3472);
#[cfg(since_647)]
const VANE: (u16, u16) = (2702, 3476);

#[cfg(since_647)]
fn level(engine: &Engine, client: &HarnessClient) -> u8 {
    engine.harness_player(client.pid).unwrap().pathing.coord.y()
}

#[cfg(since_647)]
/// Searches (op5) the weathervane from where the player stands, walking across the roof.
fn search_vane(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let loc = loc_id(engine, "osf_weathervane");
    let mut p = ClientPacket::new();
    p.p2_alt2(loc.int())
        .p2_alt2(VANE.0 as i32)
        .p1_alt1(0)
        .p2_alt1(VANE.1 as i32);
    client.send(ClientProt::OpLoc5, &p.finish());
    stay_on(engine, client);
    converse(engine, client, choices, 100)
}

#[cfg(since_647)]
/// Uses the obj in `slot` on the weathervane.
fn use_on_vane(
    engine: &mut Engine,
    client: &mut HarnessClient,
    slot: u16,
    name: &str,
) -> Conversation {
    let obj = id(engine, "obj", name);
    let loc = loc_id(engine, "osf_weathervane");
    client.op_loc_t(VANE.0, VANE.1, loc, BACKPACK, slot, obj);
    act(engine, client)
}

#[cfg(since_647)]
fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = id(engine, "obj", name);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.get(s).is_some_and(|i| i.obj == o))
        .unwrap_or_else(|| panic!("no {name} held"))
}

#[cfg(since_647)]
/// Uses a broken vane part on Lumbridge's anvil.
fn on_anvil(engine: &mut Engine, client: &mut HarnessClient, part: &str) -> Conversation {
    let slot = slot_of(engine, client, part);
    let part = id(engine, "obj", part);
    let loc = TypeId::from_int(12692);
    let (sx, sz) = beside(3229, 0, 3254);
    engine.harness_telejump(client.pid, sx, 0, sz);
    settle(engine, client, 3);
    client.op_loc_t(3229, 3254, loc, BACKPACK, slot, part);
    act(engine, client)
}

#[cfg(since_647)]
/// Climbs the seers' ladder to the roof from beside it.
fn climb(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    // From the street: through the house door and up its ladder.
    engine.harness_telejump(client.pid, 2718, 0, 3472);
    settle(engine, client, 3);
    open_door(engine, client, "kr_poordoor", 2716, 3472);
    let stairs = loc_id(engine, "kr_ladder");
    client.op_loc(1, 2715, 3470, stairs);
    settle(engine, client, 20);
    assert_eq!(
        level(engine, client),
        1,
        "up the house ladder, at {:?}",
        coord(engine, client)
    );
    let ladder = loc_id(engine, "favour_seer_ladder");
    client.op_loc(1, LADDER.0, LADDER.1, ladder);
    stay_on(engine, client);
    converse(engine, client, &[], 20)
}

#[cfg(since_647)]
/// Stages 145 to 156: the weather vane and its report.
fn weather_vane(engine: &mut Engine, client: &mut HarnessClient) {
    climb(engine, client);
    assert_eq!(level(engine, client), 1, "no permission to climb yet");

    talk(
        engine,
        client,
        "favour_phantuwti_farsight",
        &[
            "I've released Petra, she should have returned.",
            "I'll run you through if you don't give me that weather report.",
            "Why can't you get a clear picture?",
            "Which special Seers tools do you mean?",
            "What do you mean, 'special combination of items'?",
        ],
    );
    assert_eq!(stage(engine, client), 150, "the roof is opened");

    climb(engine, client);
    assert_eq!(level(engine, client), 3, "on the roof");

    // It takes a hammer to loosen the parts.
    supply(engine, client, "hammer", 1);
    let t = search_vane(engine, client, &["Yes, hit them with a hammer."]);
    assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
    assert_eq!(stage(engine, client), 151, "loosened; {:?}", t.texts);
    search_vane(engine, client, &[]);
    assert_eq!(stage(engine, client), 152, "parts taken");
    for part in [
        "favour_ornament_broken",
        "favour_directionals_broken",
        "favour_pillar_broken",
    ] {
        assert_eq!(held(engine, client, part), 1, "{part}");
    }

    // Down again by the trapdoor.
    let trapdoor = loc_id(engine, "favour_roof_trapdoor");
    client.op_loc(1, LADDER.0, LADDER.1, trapdoor);
    stay_on(engine, client);
    converse(engine, client, &[], 40);
    assert_eq!(level(engine, client), 1, "down from the roof");
    let stairs = loc_id(engine, "kr_laddertop");
    client.op_loc(1, 2715, 3470, stairs);
    settle(engine, client, 20);
    assert_eq!(level(engine, client), 0, "down the house ladder");

    // No bar, no repair.
    on_anvil(engine, client, "favour_ornament_broken");
    assert_eq!(held(engine, client, "favour_ornament_broken"), 1);
    for bar in ["bronze_bar", "iron_bar", "steel_bar"] {
        supply(engine, client, bar, 1);
    }
    for (broken, fixed) in [
        ("favour_ornament_broken", "favour_ornament_fixed"),
        ("favour_directionals_broken", "favour_directionals_fixed"),
        ("favour_pillar_broken", "favour_pillar_fixed"),
    ] {
        on_anvil(engine, client, broken);
        assert_eq!(held(engine, client, broken), 0, "{broken}");
        assert_eq!(held(engine, client, fixed), 1, "{fixed}");
    }
    for bar in ["bronze_bar", "iron_bar", "steel_bar"] {
        assert_eq!(held(engine, client, bar), 0, "{bar} used");
    }

    climb(engine, client);
    assert_eq!(level(engine, client), 3);
    for fixed in [
        "favour_ornament_fixed",
        "favour_directionals_fixed",
        "favour_pillar_fixed",
    ] {
        assert_eq!(stage(engine, client), 152);
        let slot = slot_of(engine, client, fixed);
        use_on_vane(engine, client, slot, fixed);
        assert_eq!(held(engine, client, fixed), 0, "{fixed} fitted");
    }
    assert_eq!(stage(engine, client), 155, "the vane is fixed");
    assert_eq!(
        var(engine, client, "onesmallfavourmulti") >> 26 & 1,
        1,
        "weathervanefixed"
    );

    talk(
        engine,
        client,
        "favour_phantuwti_farsight",
        &["I've fixed the weather vane!"],
    );
    assert_eq!(stage(engine, client), 156);
    assert_eq!(held(engine, client, "favour_weather_report"), 1);
}

#[cfg(since_647)]
#[test]
fn phantuwti_shows_the_weather_vane_and_its_repair_earns_the_report() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_vane", 145);
        weather_vane(engine, &mut client);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

/// Puts `count` of `name` into free backpack slots, leaving what is carried.
fn supply(engine: &mut Engine, client: &HarnessClient, name: &str, count: usize) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    for _ in 0..count {
        let slot = {
            let backpack = engine
                .harness_player(client.pid)
                .unwrap()
                .invs
                .get(&inv)
                .unwrap();
            (0..28u16)
                .find(|&s| backpack.get(s).is_none())
                .expect("a free slot")
        };
        give(engine, client, slot, name);
    }
}

#[cfg(since_647)]
/// Walks to (x, z) on the player's own level by map clicks, never jumping.
fn walk_to(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) {
    for _ in 0..20 {
        if coord(engine, client) == (x, z) {
            return;
        }
        rs_test::life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
        client.move_gameclick(x, z);
        settle(engine, client, 10);
    }
    panic!(
        "never walked to {x}, {z}; stuck at {:?}",
        coord(engine, client)
    );
}

#[cfg(since_647)]
/// Enters the cave by its mouth and walks to the sculpture.
fn into_cave(engine: &mut Engine, client: &mut HarnessClient) {
    engine.harness_telejump(client.pid, 2623, 0, 3391);
    settle(engine, client, 3);
    let mouth = loc_id(engine, "mcannoncave");
    client.op_loc(1, 2626, 3392, mouth);
    settle(engine, client, 20);
    assert!(
        coord(engine, client).1 > 9000,
        "in the cave, at {:?}",
        coord(engine, client)
    );
    let (x, z) = beside(2621, 0, 9835);
    walk_to(engine, client, x, z);
}

#[cfg(since_647)]
/// Walks back from the sculpture and climbs out by the mud pile.
fn out_of_cave(engine: &mut Engine, client: &mut HarnessClient) {
    walk_to(engine, client, 2620, 9797);
    let mud = loc_id(engine, "mcanmudpile");
    client.op_loc(1, 2621, 9796, mud);
    settle(engine, client, 10);
    assert!(
        coord(engine, client).1 < 4000,
        "out of the cave, at {:?}",
        coord(engine, client)
    );
}

#[cfg(since_647)]
#[test]
fn the_cave_mouth_leads_to_the_sculpture_and_the_mud_pile_leads_out() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_cave", 0);
        into_cave(engine, &mut client);
        out_of_cave(engine, &mut client);
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

const TRASH_ASK: &str = "Hey there, did you get your T.R.A.S.H?";
const GANG: [&str; 3] = [
    "favour_gangster_dwarf",
    "favour_gangster_dwarf_2",
    "favour_gangster_dwarf_3",
];

#[cfg(since_647)]
/// Stages 160 to 180: Bleemadge, Sanfew, then Hammerspike and his gang.
fn settle_hammerspike(engine: &mut Engine, client: &mut HarnessClient) {
    talk(engine, client, "pilot_white_wolf", &[TRASH_ASK]);
    assert_eq!(stage(engine, client), 165, "Bleemadge will fly Sanfew");
    talk(
        engine,
        client,
        "sanfew",
        &["Hi there, the Gnome Pilot has agreed to take you to see the ogres!"],
    );
    assert_eq!(stage(engine, client), 170, "Sanfew accepts the dwarf");
    for stat in [0, 1, 2, 3] {
        set_stat(engine, client, stat, 99);
    }
    rs_test::life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
    talk(engine, client, "favour_hammerspike_stoutbeard", &[]);
    assert_eq!(stage(engine, client), 175, "the gang attacks");
    let gang: Vec<_> = GANG
        .iter()
        .map(|name| (npcs_named(engine, name)[0], id(engine, "npc", name)))
        .collect();
    for &(nid, _) in &gang {
        engine.get_npc_mut(nid).unwrap().npc.stats.levels
            [rs_pack::types::NpcStat::Hitpoints as usize] = 1;
    }
    // Single combat: only the dwarf already fighting the player can be hit, and which one that
    // is varies, so click that one, as a player would, and otherwise each one still standing in turn.
    let alive = |engine: &Engine, (nid, want): (rs_util::Nid, _)| {
        engine.get_npc(nid).is_some_and(|npc| {
            npc.npc.uid.id() == want
                && npc.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] > 0
        })
    };
    let mut heard = vec![];
    // A dwarf that has died comes back with full hitpoints, so remember each death.
    let mut dead = vec![];
    let mut turn = 0;
    for tick in 0..360 {
        for &g in &gang {
            if !alive(engine, g) && !dead.contains(&g.0) {
                dead.push(g.0);
            }
        }
        let standing: Vec<_> = gang
            .iter()
            .copied()
            .filter(|g| !dead.contains(&g.0))
            .collect();
        if standing.is_empty() {
            break;
        }
        rs_test::life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
        if tick % 4 == 0 {
            let fighting = var(engine, client, "aggressive_npc");
            let attacker = standing.iter().find(|&&(nid, _)| {
                engine
                    .get_npc(nid)
                    .is_some_and(|npc| npc.npc.uid.raw() as i32 == fighting)
            });
            client.op_npc(2, attacker.unwrap_or(&standing[turn % standing.len()]).0);
            turn += 1;
        }
        stay_on(engine, client);
        heard.extend(converse(engine, client, &[], 1).messages);
    }
    let left: Vec<_> = gang
        .iter()
        .filter(|g| !dead.contains(&g.0))
        .map(|&(nid, _)| {
            let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
            (nid, c.x(), c.z())
        })
        .collect();
    assert!(
        left.is_empty(),
        "the gang dies: left {left:?}, player at {:?}, heard {heard:?}",
        coord(engine, client)
    );
    // The death and the lines after the last one.
    for _ in 0..8 {
        act_for(engine, client, 3);
    }
    assert_eq!(stage(engine, client), 180, "Hammerspike gives up");
}

#[cfg(since_647)]
#[test]
fn the_return_chain_wins_over_hammerspike() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_return", 160);
        settle_hammerspike(engine, &mut client);
        let t = talk(engine, &mut client, "favour_hammerspike_stoutbeard", &[]);
        assert!(
            t.texts.join(" ").contains("You looking at me?"),
            "{:?}",
            t.texts
        );
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[cfg(since_647)]
/// Gnormadium's Glider op, then the Lemantolly Undri button.
fn fly_to_feldip(engine: &mut Engine, client: &mut HarnessClient) {
    let nid = npcs_named(engine, "captain_errdo")[0];
    let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
    let (sx, sz) = beside(c.x(), c.y(), c.z());
    engine.harness_telejump(client.pid, sx, c.y(), sz);
    settle(engine, client, 3);
    client.op_npc(3, nid);
    converse(engine, client, &[], 30);
    client.if_button(
        1,
        rs_test::names::com("glidermap:com_27"),
        u16::MAX,
        TypeId::NULL,
    );
    settle(engine, client, 10);
    let (x, z) = coord(engine, client);
    assert!(
        x.abs_diff(2544) <= 2 && z.abs_diff(2975) <= 2,
        "flown to {x}, {z}"
    );
}

#[cfg(since_647)]
/// Picks Horvik's five cages off the ground on Ardougne's north bank; only three
/// lie there, so waits for them to come back.
fn catch_pigeon_cages(engine: &mut Engine, client: &mut HarnessClient) {
    let cage = id(engine, "obj", "pigeons");
    engine.harness_telejump(client.pid, 2615, 0, 3332);
    settle(engine, client, 3);
    for _ in 0..60 {
        for z in 3323..=3325u16 {
            if held(engine, client, "pigeons") == 5 {
                return;
            }
            let lying = engine.zones.zone(2618, 0, z).is_some_and(|zone| {
                zone.visible_objs(0, engine.clock)
                    .any(|o| o.is_at(2618, z) && o.id() == cage)
            });
            if lying {
                let before = held(engine, client, "pigeons");
                client.op_obj(3, 2618, z, cage);
                for _ in 0..3 {
                    settle(engine, client, 5);
                    if held(engine, client, "pigeons") > before {
                        break;
                    }
                }
            }
        }
        settle(engine, client, 10);
    }
    panic!(
        "only {} pigeon cages picked up",
        held(engine, client, "pigeons")
    );
}

#[cfg(since_647)]
#[test]
fn the_glider_reaches_the_feldip_hills_only_after_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        // From the Grand Tree's own pilot, before and after the quest.
        for (name, stage, flies) in [
            ("favour_glide_early", 220, false),
            ("favour_glide", 285, true),
        ] {
            let mut client = login(engine, name, stage);
            set_var(engine, &client, "grandtree", 160);
            let nid = npcs_named(engine, "captain_errdo")[0];
            let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
            let (sx, sz) = beside(c.x(), c.y(), c.z());
            engine.harness_telejump(client.pid, sx, c.y(), sz);
            settle(engine, &mut client, 3);
            client.op_npc(3, nid);
            converse(engine, &mut client, &[], 30);
            client.if_button(
                1,
                rs_test::names::com("glidermap:com_27"),
                u16::MAX,
                TypeId::NULL,
            );
            settle(engine, &mut client, 10);
            let (x, z) = coord(engine, &client);
            let landed = x.abs_diff(2544) <= 2 && z.abs_diff(2975) <= 2;
            assert_eq!(landed, flies, "{name} at {x}, {z}");
        }
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[cfg(since_647)]
/// Opens the shut HAM cellar door on (x, z) by its Open option, walking up to it; nothing to do if
/// it stands open.
fn open_door(engine: &mut Engine, client: &mut HarnessClient, name: &str, x: u16, z: u16) {
    let door = loc_id(engine, name);
    if engine.zones.loc_at(x, 0, z, door).is_none() {
        return;
    }
    rs_test::life::set(engine.harness_player_mut(client.pid).unwrap(), 990);
    client.op_loc(1, x, z, door);
    for _ in 0..10 {
        settle(engine, client, 10);
        if engine.zones.loc_at(x, 0, z, door).is_none() {
            return;
        }
    }
    panic!(
        "the door at {x}, {z} never opened; player at {:?}",
        coord(engine, client)
    );
}

#[cfg(since_647)]
/// Picks the HAM trapdoor, climbs down, walks to Johanhus, talks, walks back and climbs up.
fn ham_talk(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) {
    let (sx, sz) = beside(3165, 0, 3252);
    engine.harness_telejump(client.pid, sx, 0, sz);
    mark(engine, client, "HAM: beside the trapdoor");
    settle(engine, client, 3);
    mark(engine, client, "HAM: settled");
    let trapdoor = loc_id(engine, "ham_multi_trapdoor");
    // Pick-lock (op5), which the harness's op_loc does not send.
    let mut p = ClientPacket::new();
    p.p2_alt2(trapdoor.int())
        .p2_alt2(3165)
        .p1_alt1(0)
        .p2_alt1(3252);
    client.send(ClientProt::OpLoc5, &p.finish());
    act(engine, client);
    mark(engine, client, "HAM: lock picked");
    client.op_loc(1, 3165, 3252, trapdoor);
    settle(engine, client, 8);
    mark(engine, client, "HAM: climbed down");
    assert!(coord(engine, client).1 > 9000, "down in the HAM cellar");
    let nid = npcs_named(engine, "favour_johanhus_ulsbrecht")[0];
    // Across the cellar on foot, as a player goes, then talk to him beside him.
    let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
    eprintln!(
        "step HAM: Johanhus at {}, {}; player at {:?}",
        c.x(),
        c.z(),
        coord(engine, client)
    );
    let (x, z) = world::beside(c.y(), c.x(), c.z()).unwrap_or_else(|| beside(c.x(), c.y(), c.z()));
    // The cellar's two shut doors lie on the way; each is opened as a player would.
    open_door(engine, client, "poordoor", 3158, 9640);
    open_door(engine, client, "poordoor", 3159, 9620);
    walk_to(engine, client, x, z);
    mark(engine, client, "HAM: beside Johanhus");
    talk_to(client, nid);
    let t = converse(engine, client, choices, 90);
    mark(engine, client, "HAM: talked");
    assert!(
        t.unanswered.is_none() && !t.texts.is_empty(),
        "{:?} {:?}",
        t.unanswered,
        t.texts
    );
    stay_on(engine, client);
    // A door shuts again by itself after a while.
    open_door(engine, client, "poordoor", 3159, 9620);
    open_door(engine, client, "poordoor", 3158, 9640);
    walk_to(engine, client, 3149, 9652);
    let ladder = loc_id(engine, "osf_ham_ladder");
    client.op_loc(1, 3149, 9653, ladder);
    settle(engine, client, 40);
    assert!(
        coord(engine, client).1 < 4000,
        "back up, at {:?}",
        coord(engine, client)
    );
}

#[cfg(since_647)]
/// The whole quest by its own talk, items and places; no stage is set by hand. Journeys between towns
/// are jumped; the trapdoor, ladders, cave and roof this quest opens are walked.
#[test]
fn the_quest_plays_through_from_yanni_to_the_reward() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_whole", 0);
        set_var(engine, &client, "grandtree", 160);
        supply(engine, &client, "coins", 1);

        talk(engine, &mut client, "shiloantiques", &START);
        assert_eq!(stage(engine, &client), 5);
        talk(
            engine,
            &mut client,
            "jungleforester_m",
            &["Ok, I'll take your hatchet to get it sharpened."],
        );
        assert_eq!(stage(engine, &client), 10);
        talk(
            engine,
            &mut client,
            "captain_shanks",
            &["Actually I have a favour to ask."],
        );
        assert_eq!(stage(engine, &client), 15);
        talk(
            engine,
            &mut client,
            "brian",
            &[
                "Do you sharpen hatchets?",
                "Look, can you sharpen this cursed hatchet or what?",
                "Ok, ok, I'll do it! I'll go and see Aggie.",
            ],
        );
        assert_eq!(stage(engine, &client), 20);
        talk(
            engine,
            &mut client,
            "aggie",
            &[
                AGGIE_TALK,
                "Let me guess, you're going to ask me to do you a favour?",
                "Oh, Ok, I'll see if I can find Jimmy.",
            ],
        );
        assert_eq!(stage(engine, &client), 25);
        ham_talk(
            engine,
            &mut client,
            &[
                "I'm looking for Jimmy the Chisel.",
                "And I suppose you need me to do you a favour?",
                "Ok, Jimmy has to be worth more than a few scrawny chickens!",
            ],
        );
        assert_eq!(stage(engine, &client), 30);
        talk(
            engine,
            &mut client,
            "fred_the_farmer",
            &["I need to talk to you about Jimmy."],
        );
        assert_eq!(stage(engine, &client), 35);
        talk(
            engine,
            &mut client,
            "favour_seth_groats",
            &["Oh, ok! I guess it's not that much further to Varrock!"],
        );
        assert_eq!(stage(engine, &client), 40);
        supply(engine, &client, "steel_bar", 3);
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &[
                "Hi, I need to talk to you about chicken cages!",
                "Ok, I guess one good turn deserves another.",
            ],
        );
        assert_eq!(stage(engine, &client), 45);
        talk(
            engine,
            &mut client,
            "apothecary",
            &[
                APOTHECARY_TALK,
                "Horvik is ill, I need breathing salts and herbal tincture.",
                "Oh, no way am I going to the Barbarian Village.",
            ],
        );
        talk(
            engine,
            &mut client,
            "apothecary",
            &[
                APOTHECARY_TALK,
                "Horvik is ill, I need breathing salts.",
                "Oh, ok, I guess it's not that far to the Barbarian Village.",
            ],
        );
        assert_eq!(stage(engine, &client), 55);
        talk(
            engine,
            &mut client,
            "favour_tassie_slipcast",
            &["Ok, I'll deal with Hammerspike!"],
        );
        assert_eq!(stage(engine, &client), 60);
        talk(
            engine,
            &mut client,
            "favour_hammerspike_stoutbeard",
            &[
                "Have you always been a gangster?",
                "Ok, another favour...I think I can manage that.",
            ],
        );
        assert_eq!(stage(engine, &client), 65);
        talk(
            engine,
            &mut client,
            "sanfew",
            &[
                "Are you taking any new initiates?",
                "How does someone become an initiate?",
                "Do you accept dwarves?",
                "A dwarf I know wants to become an initiate.",
                "Yep, it's a deal.",
            ],
        );
        assert_eq!(stage(engine, &client), 70);
        let mut cup = "cup_hot_water";
        supply(engine, &client, cup, 1);
        for (herb, made) in [
            ("harralander", "favour_cup_harralander"),
            ("guam_leaf", "favour_cup_harralander_guam"),
            ("guam_leaf", "favour_cup_guam_guam_harralander"),
            ("marentill", "cup_guthix_rest_4"),
        ] {
            supply(engine, &client, herb, 1);
            let (a, b) = (id(engine, "obj", herb), id(engine, "obj", cup));
            let (from, to) = (
                slot_of(engine, &client, herb),
                slot_of(engine, &client, cup),
            );
            client.if_button_t(BACKPACK, from, a, BACKPACK, to, b);
            settle(engine, &mut client, 4);
            assert_eq!(held(engine, &client, made), 1, "{cup} + {herb}");
            cup = made;
        }
        talk(
            engine,
            &mut client,
            "pilot_white_wolf",
            &[
                "I have a special potion here for you from Sanfew!",
                "Ok, I'll go and get you some T.R.A.S.H.",
            ],
        );
        assert_eq!(stage(engine, &client), 75);
        kandarin_run(engine, &mut client);
        free_petra(engine, &mut client);
        weather_vane(engine, &mut client);
        talk(
            engine,
            &mut client,
            "arhein",
            &["I have the weather report for you."],
        );
        assert_eq!(stage(engine, &client), 160);
        settle_hammerspike(engine, &mut client);
        talk(engine, &mut client, "favour_tassie_slipcast", &[]);
        assert_eq!(stage(engine, &client), 185);
        make_lidded_pot(engine, &mut client);
        talk(
            engine,
            &mut client,
            "apothecary",
            &[
                APOTHECARY_TALK,
                "Hey there! I have an air-tight pot for you!",
            ],
        );
        assert_eq!(stage(engine, &client), 190);
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &["I have the tincture and the breathing salts."],
        );
        assert_eq!(stage(engine, &client), 192);
        catch_pigeon_cages(engine, &mut client);
        talk(
            engine,
            &mut client,
            "horvik_the_armourer",
            &["I have the five pigeon cages you asked for!"],
        );
        assert_eq!(stage(engine, &client), 195);
        talk(engine, &mut client, "favour_seth_groats", &[]);
        assert_eq!(stage(engine, &client), 200);
        ham_talk(
            engine,
            &mut client,
            &["You're in luck, I've managed to swing that chicken deal for you."],
        );
        assert_eq!(stage(engine, &client), 205);
        talk(engine, &mut client, "aggie", &[AGGIE_TALK]);
        assert_eq!(stage(engine, &client), 210);
        talk(
            engine,
            &mut client,
            "brian",
            &["I've returned with good news."],
        );
        assert_eq!(stage(engine, &client), 215);
        talk(engine, &mut client, "jungleforester_m", &[]);
        assert_eq!(stage(engine, &client), 220);
        talk(
            engine,
            &mut client,
            "shiloantiques",
            &["Here's the red mahogany you asked for."],
        );
        assert_eq!(stage(engine, &client), 285, "complete");
        assert_eq!(held(engine, &client, "favour_key_ring"), 1);
        assert_eq!(held(engine, &client, "thosf_reward_lamp"), 2);
        fly_to_feldip(engine, &mut client);
        let (x, z) = coord(engine, &client);
        assert!(
            x.abs_diff(2544) <= 2 && z.abs_diff(2975) <= 2,
            "in the Feldip Hills, at {x}, {z}"
        );
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

#[cfg(since_647)]
#[test]
fn tindel_restores_a_rusty_sword_for_100_coins() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "favour_rusty", 0);
        give(engine, &client, 0, "digsitesword");
        give_n(engine, &client, 1, "coins", 150);
        let nid = npcs_named(engine, "tindel_marchant")[0];
        let c = engine.get_npc(nid).unwrap().npc.pathing.coord;
        let (x, z) =
            world::beside(c.y(), c.x(), c.z()).unwrap_or_else(|| beside(c.x(), c.y(), c.z()));
        engine.harness_telejump(client.pid, x, c.y(), z);
        settle(engine, &mut client, 3);
        client.op_npc(3, nid);
        converse(engine, &mut client, &[], 30);
        assert_eq!(held(engine, &client, "digsitesword"), 0);
        assert_eq!(held(engine, &client, "coins"), 50);
        let got: i32 = [
            "bronze_sword",
            "iron_sword",
            "steel_sword",
            "mithril_sword",
            "adamant_sword",
            "rune_sword",
        ]
        .iter()
        .map(|s| held(engine, &client, s))
        .sum();
        assert_eq!(got, 1, "one restored sword");
        assert_eq!(
            counters::get(&COUNTERS.script_errors),
            errors,
            "script errors"
        );
    });
}

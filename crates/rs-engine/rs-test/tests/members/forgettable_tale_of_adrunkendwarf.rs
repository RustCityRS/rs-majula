//! Forgettable Tale of a Drunken Dwarf at 647 (`quests/quest_forgettable_tale`), part 1:
//! Veldaban's offer, the Drunken Dwarf, the beer and the first Kelda seed.
//!
//! Stage values 10 (agreed to meet him), 20 (asked about the Red Axe) and 30 (first seed) are
//! content's own.

#![cfg(all(since_647, before_742))]

use crate::client_packet;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const QUEST_LIST: i32 = 190 << 16 | 18;
const QUEST_ROW: i32 = 48;
const JOURNAL_LINE_1: u32 = 275 << 16 | 16;

const COOKING: usize = 7;
const FARMING: usize = 19;

const VELDABAN: (u16, u16) = (2826, 10215);
const DRUNK: (u16, u16) = (2912, 10222);
const BARMAN: (u16, u16) = (2841, 10197);
const BARMAID: (u16, u16) = (2916, 10195);

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

/// `forget_quest`, bits 0-7 of `forget_main_var`.
fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "forget_main_var") & 0xFF
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        client.send(ClientProt::NoTimeout, &[]);
        engine.tick();
    }
    client.packets();
}

fn walkable(x: u16, z: u16) -> bool {
    !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000)
}

fn beside((x, z): (u16, u16)) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| walkable(x, z))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// Logs in beside `at` with the requirements met and the quest's varp at `main`.
fn login(engine: &mut Engine, name: &str, main: i32, at: (u16, u16)) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "forget_main_var", main);
    set_var(engine, &client, "giantdwarf_main", 50);
    set_var(engine, &client, "fishingcompo", 5);
    for (stat, level) in [(COOKING, 22), (FARMING, 17)] {
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.levels[stat] = level;
        player.stats.base_levels[stat] = level;
    }
    stand(engine, &mut client, at);
    client
}

fn stand(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16)) {
    let (x, z) = beside(at);
    engine.harness_telejump(client.pid, x, 0, z);
    settle(engine, client, 3);
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let want = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
    let c = engine
        .harness_player(client.pid)
        .unwrap_or_else(|| panic!("logged in to talk to {npc}"))
        .pathing
        .coord;
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .min_by_key(|n| {
            let p = n.npc.pathing.coord;
            p.x().abs_diff(c.x()) as u32 + p.z().abs_diff(c.z()) as u32
        })
        .unwrap_or_else(|| panic!("npc {npc} is spawned"))
        .npc
        .uid
        .nid();
    talk_to(client, nid);
    let t = converse(engine, client, choices, 600);
    assert!(
        t.unanswered.is_none(),
        "{:?} after {:?}",
        t.unanswered,
        t.texts
    );
    t
}

/// The camera run has no chat box for longer than `converse` waits: take the talk up again.
fn after_cutscene(engine: &mut Engine, client: &mut HarnessClient) {
    let t = converse(engine, client, &[], 100);
    says(
        &t,
        &["Well, here I am... at the drunken dwarf's relative's residence, who is also drunken."],
    );
    settle(engine, client, 3);
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line) || t.messages.iter().any(|m| m.contains(line)),
            "2011 shows {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn journal(engine: &mut Engine, client: &mut HarnessClient) -> Vec<String> {
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(QUEST_ROW);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    assert!(
        texts
            .iter()
            .any(|(_, t)| t.contains("Forgettable Tale of a Drunken Dwarf")),
        "{texts:?}"
    );
    texts
        .into_iter()
        .filter(|(c, _)| (JOURNAL_LINE_1..JOURNAL_LINE_1 + 40).contains(c))
        .map(|(_, t)| t)
        .filter(|t| !t.is_empty())
        .collect()
}

const DWARF: &str = "dwarf_city_drunken_dwarf_multi";
const RED_AXE: &str = "I need to know about the Red Axe...";
const LEADER: &str = "dwarf_city_black_guard_leader";

#[test]
fn the_quests_varp_is_saved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_debugname("forget_main_var")
            .expect("forget_main_var is registered");
        assert_eq!(varp.scope, VarPlayerScope::Perm);
    });
}

#[test]
fn veldaban_offers_and_the_player_goes_to_the_drunken_dwarf() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_start", 0, VELDABAN);
        let t = talk(
            engine,
            &mut client,
            LEADER,
            &["Accept Quest", "Yes", "Sounds like just the job for me!"],
        );
        says(
            &t,
            &[
                "Have you heard?",
                "You mean, half the world has suddenly become a farmer?",
                "We need some more information about what the Red Axe is up to.",
                "That's him, poor fellow.",
                "Excellent, good luck to you in your quest! May Guthix protect you!",
            ],
        );
        assert_eq!(stage(engine, &client), 10);
        after_cutscene(engine, &mut client);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(
            at.x().abs_diff(DRUNK.0) <= 3 && at.z().abs_diff(DRUNK.1) <= 3,
            "the cutscene ends at his house: {}, {}",
            at.x(),
            at.z()
        );
        assert!(walkable(at.x(), at.z()));
        assert!(journal(engine, &mut client).is_empty());
    });
}

#[test]
fn declining_keeps_the_quest_unstarted_until_the_player_agrees() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_decline", 0, VELDABAN);
        let t = talk(
            engine,
            &mut client,
            LEADER,
            &["Not Right Now", "Good luck with that."],
        );
        // His Forgiveness of a Chaos Dwarf talk stays reachable after declining.
        says(
            &t,
            &[
                "Some other time, perhaps.",
                "Very well.",
                "Yes, what is it human?",
            ],
        );
        assert_eq!(var(engine, &client, "forget_main_var"), 0);
        let t = talk(
            engine,
            &mut client,
            LEADER,
            &[
                "Accept Quest",
                "No.",
                "No, I try to stay away from drunken dwarves.",
            ],
        );
        says(
            &t,
            &[
                "He lives in his brother's house.",
                "Very well. Come back when you change your mind.",
            ],
        );
        assert_eq!(stage(engine, &client), 0);
        let t = talk(
            engine,
            &mut client,
            LEADER,
            &["Yes", "Sounds like just the job for me!"],
        );
        says(&t, &["He talks about kebabs a lot."]);
        assert!(!t.said("Have you heard?"), "{:?}", t.texts);
        assert_eq!(stage(engine, &client), 10);
        after_cutscene(engine, &mut client);
        stand(engine, &mut client, VELDABAN);
        let t = talk(engine, &mut client, LEADER, &[]);
        says(
            &t,
            &[
                "How goes the search for the Red Axe?",
                "Haven't found them yet, sorry.",
            ],
        );
    });
}

#[test]
fn veldaban_wants_the_requirements() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_reqs", 0, VELDABAN);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[FARMING] = 16;
        let t = talk(engine, &mut client, LEADER, &["Good luck with that."]);
        says(&t, &["Yes, what is it human?"]);
        assert!(!t.said("Have you heard?"), "{:?}", t.texts);
        assert_eq!(var(engine, &client, "forget_main_var"), 0);
    });
}

#[test]
fn a_beer_gets_the_first_kelda_seed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_seed", 10, DRUNK);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(
            &t,
            &[
                "THE RED AXE WILL COME FOR YOU!",
                "right after you get me shome of the good shtuff!",
            ],
        );
        assert_eq!(stage(engine, &client), 20);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["No, sorry.", "The Laughing Miner?"]);
        give(engine, &client, 0, "beer", 1);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(
            &t,
            &[
                "Yes, here you go.",
                "Some of them original Kelda Stout!",
                "You're awfully smart for a human!",
            ],
        );
        assert_eq!(total(engine, &client, "beer"), 0);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 1);
        assert_eq!(stage(engine, &client), 30);
        assert_ne!(var(engine, &client, "forget_main_var") & (1 << 28), 0);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["Got me my Kelda stout?", "Not yet, no."]);
    });
}

#[test]
fn a_lost_seed_is_replaced() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_lost", 30 | (1 << 28), DRUNK);
        for slot in 0..28 {
            give(engine, &client, slot, "bronze_dagger", 1);
        }
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["You couldn't even... ah... eh... carry sheeds."]);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 0);
        let mut client = login(engine, "ft_lost2", 30 | (1 << 28), DRUNK);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["Oh, you bothersome human. Here."]);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 1);
    });
}

#[test]
fn before_the_quest_the_drunken_dwarf_only_chats() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_chat", 0, DRUNK);
        let t = talk(engine, &mut client, DWARF, &[]);
        says(
            &t,
            &[
                "Hello there! Are you alright?",
                "THE KEBABSH WILL COME FOR YOU!",
            ],
        );
        assert!(!t.said("Red Axe"), "{:?}", t.texts);
    });
}

#[test]
fn the_kings_axe_sells_beer_and_sends_the_player_east() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_barman", 30, BARMAN);
        give(engine, &client, 0, "coins", 10);
        let npc = "dwarf_city_barman_rich";
        let t = talk(engine, &mut client, npc, &["A beer please.", "Pay."]);
        says(&t, &["That'll be 1 gold coin please."]);
        assert_eq!(total(engine, &client, "beer"), 1);
        assert_eq!(total(engine, &client, "coins"), 9);
        let t = talk(
            engine,
            &mut client,
            npc,
            &["A dwarven stout please.", "Pay."],
        );
        says(&t, &["One dwarven stout, best in all of Keldagrim!"]);
        assert_eq!(total(engine, &client, "coins"), 7);
        let t = talk(engine, &mut client, npc, &["A Kelda stout please."]);
        says(&t, &["You might want to try the Laughing Miner in East."]);
    });
}

#[test]
fn the_laughing_miner_sells_beer_but_no_kelda_stout() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_barmaid", 30, BARMAID);
        give(engine, &client, 0, "coins", 2);
        let npc = "dwarf_city_barmaid_poor";
        let t = talk(
            engine,
            &mut client,
            npc,
            &["I'd like a beer please.", "Pay."],
        );
        says(&t, &["That'll be 2 gold coins.", "Thanks for your custom."]);
        assert_eq!(total(engine, &client, "beer"), 1);
        assert_eq!(total(engine, &client, "coins"), 0);
        let t = talk(
            engine,
            &mut client,
            npc,
            &["I'd like a Kelda stout please."],
        );
        says(&t, &["Sorry, we've stopped selling those."]);
    });
}

const ROWDY: (u16, u16) = (2906, 10198);
const GAUSS: (u16, u16) = (2838, 10195);
const KHORVAK: (u16, u16) = (2864, 9876);

/// The Rowdy dwarf's list, in `forgettabletale_rowdy_obj`'s order.
const ROWDY_ITEMS: [&str; 24] = [
    "amulet_mould",
    "acne_potion",
    "anchovie_pizza",
    "ashes",
    "banana",
    "bat_bones",
    "broken_glass",
    "burnt_chicken",
    "cabbage",
    "eye_patch",
    "feud_karidian_fakebeard",
    "flier",
    "pink_skirt",
    "potato",
    "red_cape",
    "studded_chaps",
    "horsey_brown",
    "vampire_dust",
    "spinning_plate",
    "feud_camel_pooh_bucket",
    "king_worm",
    "swamp_tar",
    "white_apron",
    "steel_dart",
];

#[test]
fn the_three_drinking_buddies_give_seeds_two_to_four() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_seeds", 30, ROWDY);
        give(engine, &client, 0, "kelda_hop_seed", 1);

        let t = talk(engine, &mut client, "dwarf_city_rowdy_dwarf", &[]);
        let pick = var(engine, &client, "forgettabletale_rowdy_item") as usize;
        assert!((1..=24).contains(&pick), "rowdy item {pick}");
        let item = ROWDY_ITEMS[pick - 1];
        let name = engine
            .cache
            .objs
            .get_by_debugname(item)
            .unwrap()
            .name
            .clone();
        let name = name.expect("item name");
        says(
            &t,
            &[
                "Hold on a second there, I need your help!",
                &format!("Lemme think... oh yesh. Get me... {name}."),
                "You can at least make the effort.",
            ],
        );
        let t = talk(engine, &mut client, "dwarf_city_rowdy_dwarf", &[]);
        says(&t, &["Look a little harder!"]);
        give(engine, &client, 1, item, 1);
        let t = talk(engine, &mut client, "dwarf_city_rowdy_dwarf", &[]);
        says(&t, &["Shplendid! Give that to me please!"]);
        assert_eq!(total(engine, &client, item), 0);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 2);

        stand(engine, &mut client, KHORVAK);
        let t = talk(
            engine,
            &mut client,
            "dwarfrock_engineer2",
            &["What if I offer you a drink?"],
        );
        says(
            &t,
            &["Shtout's are just on the table over there, help yourshelf!"],
        );
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 2);
        give(engine, &client, 1, "dwarven_stout", 1);
        let t = talk(
            engine,
            &mut client,
            "dwarfrock_engineer2",
            &["What if I offer you a drink?"],
        );
        says(&t, &["I'm still looking for some Kelda hop seeds."]);
        assert_eq!(total(engine, &client, "dwarven_stout"), 0);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 3);

        stand(engine, &mut client, GAUSS);
        let t = talk(engine, &mut client, "dwarf_city_dwarf_man6", &[]);
        says(&t, &["Then go get something from the bar!"]);
        give(engine, &client, 1, "beer", 1);
        let t = talk(engine, &mut client, "dwarf_city_dwarf_man6", &[]);
        says(&t, &["Were you going to have a toast to our good health?"]);
        assert_eq!(total(engine, &client, "beer_glass"), 1);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 4);
        // Given bits 14-16, told bits 17-19.
        assert_eq!(var(engine, &client, "forget_main_var") >> 14 & 0x3F, 0x3F);

        stand(engine, &mut client, DRUNK);
        let t = talk(
            engine,
            &mut client,
            DWARF,
            &["I need to know about the Red Axe..."],
        );
        says(
            &t,
            &["Not yet, no. I need to grow my seeds into hops first."],
        );
    });
}

// Part 3: the hop patch, Rind's letter, the vat and the long story. Stage values 40 (planted), 50
// (hops picked), 60 (stout poured) and 70 (story heard) are content's own.

const BACKPACK: i32 = 149 << 16;
const PATCH: (u16, u16) = (2853, 10203);
const RIND: (u16, u16) = (2854, 10195);
const ELSTAN: (u16, u16) = (3053, 3308);
const VAT: (u16, u16) = (2917, 10194);
const BARREL: (u16, u16) = (2917, 10193);
const VALVE: (u16, u16) = (2918, 10193);
const BLANDEBIR: (u16, u16) = (2915, 10194);
const GARDENER: &str = "dwarf_city_gardener_dwarf";

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> u16 {
    let o = engine.cache.objs.get_by_debugname(name).unwrap().id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held"))
}

/// Puts the player on a free tile of `level` near a loc.
fn stand_near(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    let (sx, sz) = [
        (-1i16, 0i16),
        (0, -1),
        (0, 1),
        (1, 0),
        (-2, 0),
        (0, -2),
        (0, 2),
        (2, 0),
    ]
    .into_iter()
    .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
    .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
    .unwrap_or_else(|| panic!("a free tile near {x}, {z}"));
    engine.harness_telejump(client.pid, sx, level, sz);
    settle(engine, client, 3);
}

/// What the player is told over `ticks`.
fn watch(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) -> Conversation {
    let mut t = Conversation::default();
    for _ in 0..ticks {
        engine.tick();
        let packets = client.packets();
        t.texts
            .extend(settexts(&packets).into_iter().map(|(_, text)| text));
        t.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
    }
    t
}

fn loc_id(engine: &Engine, loc: &str) -> i32 {
    engine.cache.locs.get_by_debugname(loc).unwrap().id.int()
}

fn use_on(
    engine: &mut Engine,
    client: &mut HarnessClient,
    obj: &str,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let slot = slot_of(engine, client, obj);
    let obj = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    let loc = loc_id(engine, loc);
    let mut p = ClientPacket::new();
    p.p2_alt2(obj.int())
        .p2_alt2(slot as i32)
        .p2(z as i32)
        .p4_alt2(BACKPACK)
        .p2_alt2(x as i32)
        .p1_alt1(0)
        .p2_alt1(loc);
    client.send(ClientProt::OpLocT, &p.finish());
    watch(engine, client, 12)
}

fn operate(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    (x, z): (u16, u16),
) -> Conversation {
    let loc = loc_id(engine, loc);
    let mut p = ClientPacket::new();
    p.p2_alt1(z as i32).p2_alt1(loc).p1(0).p2_alt2(x as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    watch(engine, client, 12)
}

fn main_var(stage: i32, farming: i32, task: i32) -> i32 {
    stage | farming << 8 | task << 20
}

fn farming(engine: &Engine, client: &HarnessClient) -> i32 {
    var(engine, client, "forget_main_var") >> 8 & 0xF
}

/// Winds a saved clock reading back, as if `minutes` had passed.
fn pass(engine: &mut Engine, client: &HarnessClient, stamp: &str, minutes: i32) {
    let then = var(engine, client, stamp);
    set_var(engine, client, stamp, then - minutes);
}

#[test]
fn rind_lets_the_hops_be_planted_and_they_grow() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let varp = engine
            .cache
            .varps
            .get_by_debugname("farming_varp_9")
            .unwrap();
        assert_eq!(varp.scope, VarPlayerScope::Perm, "the vat is saved");
        let mut client = login(engine, "ft_patch", 30, PATCH);
        give(engine, &client, 0, "rake", 1);
        give(engine, &client, 1, "dibber", 1);
        give(engine, &client, 2, "kelda_hop_seed", 4);
        let patch = "farming_hops_patch_keldagrim";
        stand_near(engine, &mut client, PATCH, 0);
        let t = use_on(engine, &mut client, "kelda_hop_seed", patch, PATCH);
        says(
            &t,
            &["I'd better ask the gardener for permission to use this patch first."],
        );
        converse(engine, &mut client, &[], 20);
        stand(engine, &mut client, RIND);
        let t = talk(engine, &mut client, GARDENER, &[]);
        says(&t, &["There is a patch in the palace garden"]);
        stand_near(engine, &mut client, PATCH, 0);
        for _ in 0..3 {
            use_on(engine, &mut client, "rake", patch, PATCH);
        }
        assert_eq!(farming(engine, &client), 3);
        use_on(engine, &mut client, "kelda_hop_seed", patch, PATCH);
        assert_eq!(farming(engine, &client), 4);
        assert_eq!(total(engine, &client, "kelda_hop_seed"), 0);
        assert_eq!(stage(engine, &client), 40);
        stand(engine, &mut client, DRUNK);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["Not yet, but I've planted the seeds."]);
        pass(engine, &client, "forget_hop_planted", 20);
        let t = watch(engine, &mut client, 60);
        says(
            &t,
            &["Perhaps I should take a look and see if my Kelda hops have grown..."],
        );
        assert_eq!(farming(engine, &client), 8);
        stand_near(engine, &mut client, PATCH, 0);
        operate(engine, &mut client, patch, PATCH);
        assert_eq!(total(engine, &client, "kelda_hops"), 1);
        assert_eq!(stage(engine, &client), 50);
        stand(engine, &mut client, RIND);
        let t = talk(engine, &mut client, GARDENER, &[]);
        says(&t, &["You will have to bring your hops to a brewery."]);
    });
}

#[test]
fn rinds_letter_earns_two_marrentill_seeds() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_letter", main_var(40, 4, 1), RIND);
        set_var(engine, &client, "forget_hop_planted", i32::MAX / 2);
        let t = talk(
            engine,
            &mut client,
            GARDENER,
            &["Alright, I'll deliver that letter for you."],
        );
        says(&t, &["he lives just south of Falador."]);
        assert_eq!(total(engine, &client, "forget_gardener_letter"), 1);
        stand(engine, &mut client, ELSTAN);
        let t = talk(engine, &mut client, "elstan", &[]);
        says(
            &t,
            &[
                "Ah, you mean Rind?",
                "I look forward to the next conference.",
            ],
        );
        assert_eq!(total(engine, &client, "forget_gardener_letter"), 0);
        stand(engine, &mut client, RIND);
        let t = talk(engine, &mut client, GARDENER, &[]);
        says(&t, &["Here, have these two seeds as a reward."]);
        assert_eq!(total(engine, &client, "marrentill_seed"), 2);
        let t = talk(engine, &mut client, GARDENER, &[]);
        says(&t, &["How are you getting along"]);
        assert_eq!(total(engine, &client, "marrentill_seed"), 2);
    });
}

#[test]
fn the_vat_brews_the_stout_and_the_dwarf_tells_his_tale() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_vat", main_var(50, 3, 1), DRUNK);
        set_var(engine, &client, "farming_varp_9", 0);
        for (slot, name) in [
            "bucket_water",
            "bucket_water",
            "barley_malt",
            "barley_malt",
            "kelda_hops",
            "ale_yeast",
            "beer_glass",
        ]
        .into_iter()
        .enumerate()
        {
            give(engine, &client, slot as u16, name, 1);
        }
        stand_near(engine, &mut client, VAT, 1);
        let vat = "loc_7494";
        for (obj, line) in [
            ("bucket_water", "You add some water to the vat."),
            ("barley_malt", "You add some barley malt to the vat."),
            ("kelda_hops", "You add some Kelda hops to the vat."),
            ("ale_yeast", "You add a pot of ale yeast to the vat."),
        ] {
            let t = use_on(engine, &mut client, obj, vat, VAT);
            says(&t, &[line]);
        }
        assert_eq!(total(engine, &client, "bucket_empty"), 2);
        assert_eq!(total(engine, &client, "pot_empty"), 1);
        assert_eq!(var(engine, &client, "farming_varp_9") & 0xFF, 69);
        pass(engine, &client, "forget_vat_started", 5);
        let t = watch(engine, &mut client, 60);
        says(
            &t,
            &["Perhaps I should have a look and see if my Kelda Stout has brewed..."],
        );
        assert_eq!(var(engine, &client, "farming_varp_9") & 0xFF, 71);
        stand_near(engine, &mut client, VALVE, 1);
        let t = operate(engine, &mut client, "vat_valve_1", VALVE);
        says(
            &t,
            &[
                "You turn the valve.",
                "The barrel now contains 1 pint of Kelda Stout.",
            ],
        );
        stand_near(engine, &mut client, BARREL, 1);
        let t = use_on(engine, &mut client, "beer_glass", "loc_7431", BARREL);
        says(
            &t,
            &[
                "You pour a glass of Kelda stout.",
                "The barrel is now empty.",
            ],
        );
        assert_eq!(total(engine, &client, "kelda_stout"), 1);
        assert_eq!(var(engine, &client, "farming_varp_9"), 0);
        assert_eq!(stage(engine, &client), 60);
        stand(engine, &mut client, DRUNK);
        let mut t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        for _ in 0..4 {
            let more = converse(engine, &mut client, &[], 100);
            t.texts.extend(more.texts);
        }
        says(
            &t,
            &[
                "Now there'sh a good human, gimme that!",
                "...pink dragons...",
                "I just want to smash up shome shtuff now.",
            ],
        );
        assert_eq!(total(engine, &client, "kelda_stout"), 0);
        assert_eq!(stage(engine, &client), 70);
        let t = talk(engine, &mut client, DWARF, &[RED_AXE]);
        says(&t, &["I don't know anyshing about the Red Kebabs."]);
        stand(engine, &mut client, VELDABAN);
        let t = talk(engine, &mut client, LEADER, &[]);
        says(
            &t,
            &[
                "I think I'm on to something!",
                "Please go and check it out!",
            ],
        );
    });
}

#[test]
fn blandebir_fills_a_pot_and_the_barmaid_replaces_a_lost_stout() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_yeast", 60, BARMAID);
        let t = talk(
            engine,
            &mut client,
            "dwarf_city_barmaid_poor",
            &["I'd like a Kelda stout please."],
        );
        says(&t, &["I found a little left over Kelda stout"]);
        assert_eq!(total(engine, &client, "kelda_stout"), 1);
        give(engine, &client, 1, "pot_empty", 1);
        give(engine, &client, 2, "coins", 30);
        stand_near(engine, &mut client, BLANDEBIR, 1);
        let t = talk(
            engine,
            &mut client,
            "blandebir",
            &[
                "Can you sell me any ale yeast?",
                "Fill your pot",
                "Nothing, thanks!",
            ],
        );
        says(&t, &["I'll want 25 coins for each pot of yeast."]);
        assert_eq!(total(engine, &client, "ale_yeast"), 1);
        assert_eq!(total(engine, &client, "coins"), 5);
    });
}

// Part 4: the boarded tunnel, the director, the cart ride and the first stone puzzle.

const TUNNEL_MAIN: i32 = 72;
const BOARDS_GONE: i32 = 1 << 13;
const CONDUCTOR: &str = "cart_conductor_2409";
const CONDUCTOR_AT: (u16, u16) = (2922, 10166);
const KELD_CART: (u16, u16) = (2926, 10162);
const CARD_BOX: (u16, u16) = (1862, 4954);
const CONTROL_BOX: (u16, u16) = (1860, 4955);
/// East of the box: a cave wall closes off its west side.
const CONTROL_SIDE: (u16, u16) = (1861, 4955);
const CAVE_CART: (u16, u16) = (1864, 4957);
const GREEN: &str = "turnleft_trackjunction_control_card";
const YELLOW: &str = "turnright_trackjunction_control_card";

/// Puts the player on a free tile by `npc`, wherever it is.
fn stand_by_npc(engine: &mut Engine, client: &mut HarnessClient, npc: &str) {
    let want = engine.cache.npcs.get_by_debugname(npc).unwrap().id;
    let at = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .unwrap_or_else(|| panic!("npc {npc} is spawned"))
        .npc
        .pathing
        .coord;
    stand_near(engine, client, (at.x(), at.z()), at.y());
}

fn cave(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = login(engine, name, TUNNEL_MAIN | BOARDS_GONE, VELDABAN);
    stand_near(engine, &mut client, CARD_BOX, 1);
    client
}

fn click(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let loc = engine.cache.locs.get_by_debugname(loc).unwrap().id;
    client.op_loc(op, x, z, loc);
    converse(engine, client, choices, 100)
}

fn press(engine: &mut Engine, client: &mut HarnessClient, switch: i32, times: usize) {
    for _ in 0..times {
        let mut p = ClientPacket::new();
        p.p4(128 << 16 | (26 + switch)).p2_alt3(-1).p2_alt1(-1);
        client.send(ClientProt::IfButton1, &p.finish());
        settle(engine, client, 2);
    }
}

/// Opens the machinery and clicks each `(switch, clicks)`, then rides.
fn ride(engine: &mut Engine, client: &mut HarnessClient, clicks: &[(i32, usize)]) -> Conversation {
    engine.harness_telejump(client.pid, CONTROL_SIDE.0, 1, CONTROL_SIDE.1);
    settle(engine, client, 3);
    let loc = "keldagrim_track_junction_control_box";
    let _opened = click(engine, client, 1, loc, CONTROL_BOX, &[]);
    let player = engine.harness_player(client.pid).unwrap();
    assert!(
        player.is_interface_open(128),
        "the machinery is open: at {:?}, told {:?}",
        player.pathing.coord,
        _opened.messages
    );
    for &(switch, times) in clicks {
        press(engine, client, switch, times);
    }
    if !clicks.is_empty() {
        assert_ne!(
            var(engine, client, "forget_puzzle_var"),
            0,
            "stones are placed"
        );
    }
    engine.harness_close_modal(client.pid);
    settle(engine, client, 2);
    stand_near(engine, client, CAVE_CART, 1);
    click(engine, client, 1, "forget_train_cart", CAVE_CART, &[])
}

#[test]
fn the_conductor_veldaban_and_the_director_have_the_boards_removed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_boards", 70, VELDABAN);
        set_var(engine, &client, "giantdwarf_main", 50 | 3 << 19);
        stand(engine, &mut client, KELD_CART);
        let t = click(
            engine,
            &mut client,
            1,
            "keldagrim_train_cart",
            KELD_CART,
            &[],
        );
        says(&t, &["That tunnel is inaccessible."]);

        stand_near(engine, &mut client, CONDUCTOR_AT, 0);
        let t = talk(
            engine,
            &mut client,
            CONDUCTOR,
            &["Ask about closed off tunnel."],
        );
        says(
            &t,
            &[
                "Tickets, tickets, get your tickets here!",
                "I don't have the authority to do that kind of thing.",
                "Perhaps you have an influential friend?",
            ],
        );
        assert_eq!(stage(engine, &client), 72);
        let t = talk(
            engine,
            &mut client,
            CONDUCTOR,
            &["Ask about closed off tunnel."],
        );
        says(&t, &["I can't help you, sorry."]);

        stand(engine, &mut client, VELDABAN);
        let t = talk(engine, &mut client, LEADER, &[]);
        says(
            &t,
            &[
                "I think I may have a good lead now!",
                "Speak to the director of Blue Opal, he may be able to help you.",
            ],
        );

        let director = "dwarf_city_director_blue_opal";
        stand_by_npc(engine, &mut client, director);
        let t = talk(engine, &mut client, director, &[]);
        says(
            &t,
            &[
                "Have you seen the statue?",
                "I'll order the removal at once!",
            ],
        );
        assert_eq!(
            var(engine, &client, "forget_main_var") & BOARDS_GONE,
            BOARDS_GONE
        );

        stand(engine, &mut client, VELDABAN);
        let t = talk(engine, &mut client, LEADER, &[]);
        says(&t, &["And? What of the Red Axe?", "Happy to hear that!"]);

        stand(engine, &mut client, KELD_CART);
        let t = click(
            engine,
            &mut client,
            1,
            "keldagrim_train_cart",
            KELD_CART,
            &[],
        );
        says(&t, &["I'm deep underground now"]);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((at.x() >> 6, at.z() >> 6, at.y()), (29, 77, 1));
    });
}

#[test]
fn the_card_box_gives_two_stones_that_cannot_be_dropped() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = cave(engine, "ft_stones");
        let card_box = "keldagrim_track_junction_card_box";
        let t = click(engine, &mut client, 1, card_box, CARD_BOX, &[]);
        says(
            &t,
            &["You find a green stone and a yellow stone in the storage box."],
        );
        assert_eq!(total(engine, &client, GREEN), 1);
        assert_eq!(total(engine, &client, YELLOW), 1);
        let t = click(engine, &mut client, 1, card_box, CARD_BOX, &[]);
        says(&t, &["There is nothing more inside this box."]);

        let slot = slot_of(engine, &client, GREEN);
        let obj = engine.cache.objs.get_by_debugname(GREEN).unwrap().id;
        let mut p = ClientPacket::new();
        p.p4(BACKPACK).p2_alt3(obj.int()).p2_alt1(slot as i32);
        client.send(ClientProt::IfButton8, &p.finish());
        let t = converse(engine, &mut client, &[], 10);
        says(&t, &["You'd better hang on to this, it looks important."]);
        assert_eq!(total(engine, &client, GREEN), 1);

        stand_near(engine, &mut client, CAVE_CART, 1);
        click(
            engine,
            &mut client,
            2,
            "forget_train_cart",
            CAVE_CART,
            &["Yes."],
        );
        assert_eq!(total(engine, &client, GREEN), 0);
        assert_eq!(total(engine, &client, YELLOW), 0);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(at.y(), 0, "back in Keldagrim");
    });
}

#[test]
fn the_stones_route_the_cart_to_both_checkpoints_and_on() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = cave(engine, "ft_route");
        let card_box = "keldagrim_track_junction_card_box";
        click(engine, &mut client, 1, card_box, CARD_BOX, &[]);

        let t = ride(engine, &mut client, &[]);
        says(&t, &["This junction is blocked."]);

        // a = yellow, c = green: the first checkpoint.
        let t = ride(engine, &mut client, &[(1, 2), (3, 1)]);
        says(
            &t,
            &[
                "another stone with a green marking",
                "You take the cart back to the start point.",
            ],
        );
        assert_eq!(total(engine, &client, GREEN), 2);

        // a = green, b = green, d = yellow: the second (a and c are cleared first).
        let t = ride(
            engine,
            &mut client,
            &[(1, 1), (3, 2), (1, 1), (2, 1), (4, 1)],
        );
        says(&t, &["another stone with a yellow marking"]);
        assert_eq!(total(engine, &client, YELLOW), 2);

        // Clear a, b, d; then a = yellow, c = yellow, f = green, g = green.
        let t = ride(
            engine,
            &mut client,
            &[(1, 2), (2, 2), (4, 1), (1, 2), (3, 2), (6, 1), (7, 1)],
        );
        says(&t, &["Pesky human, huh?"]);
        assert_eq!(stage(engine, &client), 80);
    });
}

const STORY_EXIT_2: (u16, u16) = (1889, 4982);
const STORY_EXIT_4: (u16, u16) = (1914, 4965);
const CRATE_1: (u16, u16) = (1906, 4965);
const CRATE_2: (u16, u16) = (1910, 4966);
const CRATE_3: (u16, u16) = (1903, 4970);
const BOOK: (u16, u16) = (1908, 4970);
const OTHER_CASE: (u16, u16) = (1906, 4968);
const BOOKCASE: &str = "dwarf_keldagrim_metal_bookcase";
const G: i32 = 1;
const Y: i32 = 2;

/// Empties the machinery of puzzle `iface`, lays `(switch, colour)` and rides.
fn lay(
    engine: &mut Engine,
    client: &mut HarnessClient,
    iface: i32,
    stones: &[(i32, i32)],
) -> Conversation {
    set_var(engine, client, "forget_puzzle_var", 0);
    set_var(engine, client, "forget_puzzle_var2", 0);
    engine.harness_telejump(client.pid, CONTROL_SIDE.0, 1, CONTROL_SIDE.1);
    settle(engine, client, 3);
    let loc = "keldagrim_track_junction_control_box";
    let _opened = click(engine, client, 1, loc, CONTROL_BOX, &[]);
    let player = engine.harness_player(client.pid).unwrap();
    assert!(
        player.is_interface_open(iface as u16),
        "machinery {iface} is open: told {:?}",
        _opened.messages
    );
    let base = if iface == 129 { 37 } else { 58 };
    let mut green = total(engine, client, GREEN);
    for &(switch, colour) in stones {
        // Empty, green, yellow: a colour with no stone free is passed over.
        let times = if colour == Y && green > 0 { 2 } else { 1 };
        if colour == G {
            green -= 1;
        }
        for _ in 0..times {
            let mut p = ClientPacket::new();
            p.p4(iface << 16 | (base + switch)).p2_alt3(-1).p2_alt1(-1);
            client.send(ClientProt::IfButton1, &p.finish());
            settle(engine, client, 2);
        }
    }
    engine.harness_close_modal(client.pid);
    settle(engine, client, 2);
    stand_near(engine, client, CAVE_CART, 1);
    click(engine, client, 1, "forget_train_cart", CAVE_CART, &[])
}

fn visit(
    engine: &mut Engine,
    client: &mut HarnessClient,
    loc: &str,
    at: (u16, u16),
    choices: &[&str],
) -> Conversation {
    stand_near(engine, client, at, 2);
    click(engine, client, 1, loc, at, choices)
}

fn stones(engine: &Engine, client: &HarnessClient) -> (u32, u32) {
    (total(engine, client, GREEN), total(engine, client, YELLOW))
}

#[test]
fn the_player_overhears_the_red_axe_and_crosses_the_second_and_third_chasms() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ft_rooms", 80 | BOARDS_GONE, VELDABAN);

        let t = visit(
            engine,
            &mut client,
            "forget_story_exit_next",
            STORY_EXIT_2,
            &[],
        );
        says(
            &t,
            &[
                "I should stay and listen for a bit longer...",
                "What's the new plan?",
                "Me dead human!",
                "if it wasn't for that pesky human.",
                "I'd better explore the rest of these mines.",
            ],
        );
        assert_eq!(stage(engine, &client), 80);
        let t = visit(
            engine,
            &mut client,
            "forget_story_exit_next",
            STORY_EXIT_2,
            &[],
        );
        says(&t, &["Looks like another chasm I need to cross."]);
        assert_eq!(stage(engine, &client), 90);

        stand_near(engine, &mut client, CARD_BOX, 1);
        let card_box = "keldagrim_track_junction_card_box";
        let t = click(engine, &mut client, 1, card_box, CARD_BOX, &[]);
        says(&t, &["a green stone and two yellow stones"]);
        assert_eq!(stones(engine, &client), (1, 2));

        let t = lay(engine, &mut client, 129, &[(1, G), (2, Y), (5, Y)]);
        says(&t, &["another stone with a green marking on it."]);
        assert_eq!(stones(engine, &client), (2, 2));
        let t = lay(engine, &mut client, 129, &[(1, Y), (3, Y), (6, G), (11, G)]);
        says(&t, &["yet another stone with a green marking on it."]);
        assert_eq!(stones(engine, &client), (3, 2));
        let t = lay(
            engine,
            &mut client,
            129,
            &[(1, G), (2, G), (4, G), (7, Y), (9, Y)],
        );
        says(&t, &["The box turns out to be completely empty."]);
        lay(
            engine,
            &mut client,
            129,
            &[(1, G), (2, G), (4, Y), (10, G), (12, Y)],
        );
        assert_eq!(stage(engine, &client), 100);
        assert_eq!(stones(engine, &client), (0, 0));

        let next = "forget_story_exit_next";
        let t = visit(engine, &mut client, next, STORY_EXIT_4, &[]);
        says(&t, &["I should explore this room fully before moving on."]);
        let crate_of = |n: u8| format!("forget_metal_crate_withpapers{n}");
        let t = visit(engine, &mut client, &crate_of(3), CRATE_3, &[]);
        says(&t, &["Statistical data, salary structures"]);
        let t = visit(engine, &mut client, &crate_of(1), CRATE_1, &[]);
        says(
            &t,
            &[
                "addressed to the boatman",
                "Colonel Grimsson of the Red Axe",
            ],
        );
        let t = visit(engine, &mut client, &crate_of(2), CRATE_2, &[]);
        says(
            &t,
            &["the drunken dwarf in Keldagrim", "Report on Intruder"],
        );
        let t = visit(engine, &mut client, BOOKCASE, OTHER_CASE, &[]);
        says(&t, &["Statistical data, salary structures"]);
        let t = visit(engine, &mut client, next, STORY_EXIT_4, &[]);
        says(&t, &["I should explore this room fully before moving on."]);
        let t = visit(engine, &mut client, BOOKCASE, BOOK, &[]);
        says(
            &t,
            &["You find an interesting book", "Red Axe Employee Records"],
        );
        let t = visit(engine, &mut client, BOOKCASE, BOOK, &[]);
        says(&t, &["from its shelf again."]);
        let t = visit(engine, &mut client, BOOKCASE, OTHER_CASE, &[]);
        says(&t, &["find no other books about the Red Axe."]);
        visit(engine, &mut client, next, STORY_EXIT_4, &["No"]);
        assert_eq!(stage(engine, &client), 100);
        let t = visit(engine, &mut client, next, STORY_EXIT_4, &["Yes"]);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        // The ride has no chat box for longer than `converse` waits.
        let t = if t.said("Another chasm?") {
            t
        } else {
            converse(engine, &mut client, &[], 100)
        };
        says(&t, &["What the Guthix is this? Another chasm?"]);
        assert_eq!(stage(engine, &client), 110);

        stand_near(engine, &mut client, CARD_BOX, 1);
        let t = click(engine, &mut client, 1, card_box, CARD_BOX, &[]);
        says(&t, &["two green stones and two yellow stones"]);
        let t = lay(engine, &mut client, 130, &[(1, G), (2, G), (4, Y), (6, Y)]);
        says(&t, &["one green, one yellow."]);
        assert_eq!(stones(engine, &client), (3, 3));
        let t = lay(
            engine,
            &mut client,
            130,
            &[(1, Y), (3, Y), (5, Y), (7, G), (9, G), (12, G)],
        );
        says(&t, &["you know what to do with those by now..."]);
        assert_eq!(stones(engine, &client), (4, 4));
        lay(
            engine,
            &mut client,
            130,
            &[
                (1, G),
                (2, G),
                (4, Y),
                (6, G),
                (8, Y),
                (11, G),
                (14, Y),
                (17, Y),
            ],
        );
        assert_eq!(stage(engine, &client), 120);
        let at = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!(at.y(), 2, "in the sixth room");
    });
}

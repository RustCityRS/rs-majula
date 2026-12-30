//! Contact! (quest, rev 647): the priest's offer, Kaleef's scroll, Maisa's questions, Osman's wedge
//! idea at Al Kharid, and the reward.
//!
//! Sources: runescape.wiki Transcript:Contact! (oldid 10313168, 2014-03-23); cache 786 locs, npcs and
//! maps; rs-majula-spec 647/quests/contact_qh.toml. Stage numbers are ours (no source).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::NpcStat;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::names::{BACKPACK, com};
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_ver::TypeId;

const THIEVING: usize = 17;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        "inv" => &engine.cache.invs.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// %contact is bits 0-7 of the varp contact_master (cache 786 varpbit "contact").
fn set(engine: &mut Engine, client: &HarnessClient, varp: &str, value: i32) {
    let varp = if varp == "contact" { "contact_master" } else { varp };
    let v = id(engine, "varp", varp);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn get(engine: &Engine, client: &HarnessClient, varp: &str) -> i32 {
    let mask = match varp {
        "contact" => 0xFF,
        "contact_been_downstairs" => 1 << 13,
        "contact_got_mage" => 1 << 16,
        "contact_got_lance" => 1 << 17,
        "contact_got_bow" => 1 << 18,
        "contact_people_vis" => 1 << 8,
        "contact_bankers_vis" => 1 << 9,
        "contact_maisa_invis" => 1 << 19,
        _ => -1,
    };
    let varp_is_flag = varp.starts_with("contact_got_") || varp.ends_with("_vis") || varp.ends_with("_invis");
    let varp = if varp.starts_with("contact_been") || varp.starts_with("contact_got_") || varp.ends_with("_vis") || varp.ends_with("_invis") || varp == "contact" {
        "contact_master"
    } else {
        varp
    };
    let v = id(engine, "varp", varp);
    let raw = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int();
    if varp_is_flag { (raw & mask != 0) as i32 } else { raw & mask }
}

fn login(engine: &mut Engine, name: &str, contact: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    set(engine, &client, "contact", contact);
    engine.tick();
    client.packets();
    client
}

fn total(engine: &Engine, client: &HarnessClient, name: &str) -> u32 {
    let o = id(engine, "obj", name);
    let inv = id(engine, "inv", "inv");
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
}

/// Talks to the first spawn of an npc, from the tile beside it that the engine lets us reach.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let want = id(engine, "npc", npc);
    let (nid, x, z, level) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .next()
        .unwrap_or_else(|| panic!("{npc} is spawned"));
    for (dx, dz) in [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2)] {
        let at = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
        if rsmod::is_flagged(at.0, at.1, level, 0x100 | 0x200000) {
            continue;
        }
        engine.harness_telejump(client.pid, at.0, level, at.1);
        for _ in 0..6 {
            engine.tick();
            client.packets();
        }
        talk_to(client, nid);
        let t = converse(engine, client, choices, 400);
        if !t.texts.is_empty() {
            return t;
        }
    }
    panic!("could not talk to {npc}");
}

fn no_errors(before: u64) {
    assert_eq!(counters::get(&COUNTERS.script_errors) - before, 0, "script errors");
}

#[test]
fn priest_offers_and_starts() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_a", 0);
        set(engine, &client, "princequest", 110);
        set(engine, &client, "main_ics_var", 26);
        let t = talk(engine, &mut client, "ics_little_hipriest_town", &["Sounds like a quest"]);
        assert!(t.said("Klenter"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact"), 10);
        no_errors(errs);
    });
}

#[test]
fn priest_refuses_without_the_requirements() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_g", 0);
        set(engine, &client, "princequest", 110);
        // Icthlarin's Little Helper unfinished.
        let t = talk(engine, &mut client, "ics_little_hipriest_town", &["Sounds like a quest"]);
        assert!(t.said("no quests available"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact"), 0);
        set(engine, &client, "princequest", 0);
        set(engine, &client, "main_ics_var", 26);
        let t = talk(engine, &mut client, "ics_little_hipriest_town", &["Sounds like a quest"]);
        assert!(t.said("no quests available"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact"), 0);
        no_errors(errs);
    });
}

#[test]
fn jex_sends_you_down_and_the_stage_moves() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_h", 10);
        let t = talk(engine, &mut client, "jex", &[]);
        assert!(t.said("Climb down the ladder"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact"), 20);
        no_errors(errs);
    });
}

#[test]
fn maisa_turns_away_before_the_scroll() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_b", 20);
        let t = talk(engine, &mut client, "contact_maisa_multi", &[]);
        assert!(t.said("You're not Kaleef!"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact"), 20);
        no_errors(errs);
    });
}

#[test]
fn kaleefs_body_gives_the_scroll() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_c", 20);
        // l50_144 (39, 27): the body, stood beside.
        let (x, z) = (50 * 64 + 39, 144 * 64 + 27);
        engine.harness_telejump(client.pid, x, 0, z + 1);
        engine.tick();
        client.packets();
        let loc = id(engine, "loc", "contact_dead_body_kaleef");
        client.op_loc(1, x, z, loc);
        for _ in 0..8 {
            engine.tick();
        }
        assert_eq!(total(engine, &client, "contact_kaleef_scroll"), 1);
        assert_eq!(get(engine, &client, "contact"), 30);
        no_errors(errs);
    });
}

#[test]
fn maisa_quiz_passes_on_the_right_answers() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_d", 30);
        let t = talk(
            engine,
            &mut client,
            "contact_maisa_multi",
            &["I first ran into", "Ozan and Leela"],
        );
        assert!(t.said("Bring Osman here"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact"), 40);
        no_errors(errs);
    });
}

#[test]
fn a_wrong_quiz_answer_keeps_stage_30() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_w", 30);
        let t = talk(engine, &mut client, "contact_maisa_multi", &["Pollnivneach."]);
        assert!(t.said("tell me where it was you first ran into"), "{:?}", t.texts);
        assert!(!t.said("Bring Osman here"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact"), 30);
        no_errors(errs);
    });
}

#[test]
fn the_sophanem_bankers_and_people_appear_when_the_quest_is_done() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_v", 90);
        assert_eq!(get(engine, &client, "contact_master") & 0x300, 0);
        talk(engine, &mut client, "ics_little_hipriest_town", &[]);
        for _ in 0..10 {
            engine.tick();
        }
        let master = get(engine, &client, "contact_master");
        assert_eq!(master & 0xFF, 130);
        assert_ne!(master & 0x100, 0, "contact_people_vis");
        assert_ne!(master & 0x200, 0, "contact_bankers_vis");
        no_errors(errs);
    });
}

#[test]
fn osman_agrees_to_the_wedge() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_e", 40);
        set(engine, &client, "princequest", 110);
        let t = talk(
            engine,
            &mut client,
            "npc_5282",
            &["I have it, if Al Kharid"],
        );
        assert!(t.said("Leverage"), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact"), 70);
        no_errors(errs);
    });
}

#[test]
fn the_priest_completes_the_quest() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_f", 90);
        let before = engine.harness_player(client.pid).unwrap().stats.xp[THIEVING];
        talk(engine, &mut client, "ics_little_hipriest_town", &[]);
        for _ in 0..10 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "contact"), 130);
        let after = engine.harness_player(client.pid).unwrap().stats.xp[THIEVING];
        assert_eq!(after - before, 70000, "7,000 Thieving XP");
        assert_eq!(total(engine, &client, "contact_lantern"), 1, "the lamp");
        assert_eq!(get(engine, &client, "contact_people_vis"), 1, "the exiles are back");
        assert_eq!(get(engine, &client, "contact_bankers_vis"), 1, "the bankers are back");
        assert_eq!(get(engine, &client, "contact_maisa_invis"), 1, "Maisa has left the tunnels");
        no_errors(errs);
    });
}

/// The combat lamp has two wishes of 7,000 XP each in a combat stat or in Summoning from level 30
/// (stat 23); it is used up by the second, with the wiki's line, and a non-combat stat is refused.
#[test]
fn the_combat_lamp_grants_two_wishes_of_7000_xp() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_lamp", 130);
        give(engine, &client, 0, "contact_lantern", 1);
        let lamp = id(engine, "obj", "contact_lantern");
        let none = TypeId::from_int(0xFFFF);
        let rub = |engine: &mut Engine, client: &mut HarnessClient, stat: &str| {
            client.if_button(1, BACKPACK, 0, lamp);
            for _ in 0..2 {
                engine.tick();
            }
            client.if_button(1, com(&format!("interface_134:{stat}")), 0xFFFF, none);
            engine.tick();
            client.if_button(1, com("interface_134:confirm"), 0xFFFF, none);
            converse(engine, client, &[], 20)
        };
        let refused = rub(engine, &mut client, "crafting");
        assert!(!refused.said("experience"), "{:?}", refused.texts);
        assert_eq!(engine.harness_player(client.pid).unwrap().stats.xp[2], 0);
        assert_eq!(total(engine, &client, "contact_lantern"), 1);
        let xp = |engine: &Engine, client: &HarnessClient| engine.harness_player(client.pid).unwrap().stats.xp[2];
        let before = xp(engine, &client);
        let first = rub(engine, &mut client, "strength");
        assert!(!first.said("wish"), "{:?}", first.texts);
        assert_eq!(xp(engine, &client) - before, 70000);
        assert_eq!(total(engine, &client, "contact_lantern"), 1, "one wish left");
        let summoning = |engine: &mut Engine, client: &HarnessClient, level: u16| {
            let p = engine.harness_player_mut(client.pid).unwrap();
            p.stats.base_levels[23] = level;
            p.stats.levels[23] = level;
            p.stats.xp[23]
        };
        let before_summoning = summoning(engine, &client, 29);
        rub(engine, &mut client, "lore");
        assert_eq!(engine.harness_player(client.pid).unwrap().stats.xp[23], before_summoning, "below 30");
        assert_eq!(total(engine, &client, "contact_lantern"), 1);
        summoning(engine, &client, 30);
        let last = rub(engine, &mut client, "lore");
        assert_eq!(engine.harness_player(client.pid).unwrap().stats.xp[23] - before_summoning, 70000);
        assert_eq!(total(engine, &client, "contact_lantern"), 0, "used up");
        assert!(
            last.messages.iter().any(|m| m == "The lamp dissipates into smoke that drifts away."),
            "{:?}",
            last.messages
        );
        no_errors(errs);
    });
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u8, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.y(), c.z())
}

/// l43_80 (14, 10): the barricaded trapdoor in Sophanem. Jex's trick (stage 20) opens it onto
/// the dungeon's entrance, 2_51_144_55_58.
#[test]
fn the_barricaded_trapdoor_stays_shut_until_jex_shows_the_trick() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let (x, z) = (43 * 64 + 14, 80 * 64 + 10);
        let loc = id(engine, "loc", "contact_ladder_barricaded");

        let mut client = login(engine, "contact_t1", 10);
        engine.harness_telejump(client.pid, x - 1, 0, z);
        engine.tick();
        client.packets();
        client.op_loc(1, x, z, loc);
        let t = converse(engine, &mut client, &[], 60);
        assert!(t.texts.is_empty(), "{:?}", t.texts);
        assert_eq!(get(engine, &client, "contact_been_downstairs"), 0);
        assert_ne!(coord(engine, &client).1, 2);

        let mut client = login(engine, "contact_t2", 20);
        engine.harness_telejump(client.pid, x - 1, 0, z);
        engine.tick();
        client.packets();
        client.op_loc(1, x, z, loc);
        let t = converse(engine, &mut client, &[], 60);
        assert!(t.said("trick that Jex showed you"), "{:?}", t.texts);
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "contact_been_downstairs"), 1 << 13);
        assert_eq!(coord(engine, &client), (51 * 64 + 55, 2, 144 * 64 + 58));
        no_errors(errs);
    });
}

/// l51_144 plane 2 (53, 34): a ladder in the upper dungeon leads two floors down to the lower
/// dungeon (wiki, Contact! lower dungeon step); the landing tile is the build's own (in front of
/// the twin loc on plane 0), and the way back up lands in front of the plane 2 twin.
#[test]
fn a_ladder_in_the_upper_dungeon_drops_you_into_the_lower_dungeon_and_back() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let (x, z) = (51 * 64 + 53, 144 * 64 + 34);
        let down = id(engine, "loc", "contact_ug_ladder_top_twofloors");
        let up = id(engine, "loc", "contact_ug_ladder_twofloors");
        let mut client = login(engine, "contact_t5", 20);
        engine.harness_telejump(client.pid, x - 1, 2, z);
        engine.tick();
        client.packets();
        client.op_loc(1, x, z, down);
        for _ in 0..6 {
            engine.tick();
        }
        assert_eq!(coord(engine, &client), (x - 1, 0, z));
        client.packets();
        client.op_loc(1, x, z, up);
        for _ in 0..6 {
            engine.tick();
        }
        assert_eq!(coord(engine, &client), (x - 1, 2, z));
        no_errors(errs);
    });
}

/// l51_144 plane 2 (26..27, 56): a pair of spike traps, angles 3 and 1, each approached from its
/// outer side. Unsearched they hit for 140-180 life points (wiki, Contact! dungeon step); the
/// avoiding roll is the build's own, so retry until one lands.
#[test]
fn a_spike_trap_costs_140_to_180_life_points() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let (x, z) = (51 * 64 + 26, 144 * 64 + 56);
        let loc = id(engine, "loc", "contact_spiketrap_floor");
        for dx in [0, 1] {
            assert!(
                engine
                    .zones
                    .zone(x + dx, 2, z)
                    .and_then(|zn| zn.get_loc(x + dx, z, loc))
                    .is_some(),
                "the spike trap loc is on the map"
            );
        }
        let mut client = login(engine, "contact_t3", 20);
        let mut lost = None;
        let mut seen = Vec::new();
        for n in 0..30u16 {
            let (stand, click) = if n % 2 == 0 { (x - 1, x) } else { (x + 2, x + 1) };
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.stats.levels[16] = 1;
            player.stats.base_levels[16] = 1;
            life::set(player, 990);
            engine.harness_telejump(client.pid, stand, 2, z);
            engine.tick();
            client.packets();
            client.op_loc(1, click, z, loc);
            for _ in 0..6 {
                engine.tick();
            }
            let t = converse(engine, &mut client, &[], 60);
            seen.push(format!("{:?} {:?}", t.texts, coord(engine, &client)));
            if life::get(engine, client.pid) < 990 {
                lost = Some(990 - life::get(engine, client.pid));
                break;
            }
        }
        let lost = lost.unwrap_or_else(|| panic!("a trap in thirty searches: {seen:?}"));
        assert!((140..=180).contains(&lost), "lost {lost}");
        no_errors(errs);
    });
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str, count: u32) {
    let o = id(engine, "obj", name);
    let inv = id(engine, "inv", "inv");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, count);
}

/// The first boss ladder at stage 80 plays Jex's scene and adds the giant scarab; killing it
/// drops Kaleef's keris and moves the quest to 90. The scarab is left at 1 life point and the
/// player's life is kept full (647 hits come off %life_points); the swings are bounded retries.
#[test]
fn killing_the_giant_scarab_drops_the_keris_and_sets_stage_90() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_boss", 80);
        let ladder = id(engine, "loc", "contact_ug_boss_ladder");
        let (x, z) = (51 * 64 + 4, 144 * 64 + 13);
        engine.harness_telejump(client.pid, x, 2, z + 1);
        engine.tick();
        client.packets();
        client.op_loc(1, x, z, ladder);
        let t = converse(engine, &mut client, &[], 400);
        assert!(t.said("Osman! Nooo!"), "{:?}", t.texts);
        for _ in 0..4 {
            engine.tick();
        }
        let want = id(engine, "npc", "contact_scarab_boss");
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("the giant scarab was added");
        let c = engine.get_npc_mut(nid).unwrap().npc.pathing.coord;
        let (cx, cy, cz) = (c.x(), c.y(), c.z());
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            for s in [0usize, 2] {
                p.stats.levels[s] = 99;
                p.stats.base_levels[s] = 99;
            }
        }
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        engine.harness_telejump(client.pid, cx - 1, cy, cz);
        for tick in 0..4 {
            hit_tick(engine, &mut client, tick);
            client.packets();
        }
        for tick in 0..400 {
            if get(engine, &client, "contact") == 90 {
                break;
            }
            if tick % 8 == 0 {
                client.op_npc(2, nid);
            }
            let p = engine.harness_player_mut(client.pid).unwrap();
            life::set(p, 99 * life::SCALE);
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            client.packets();
        }
        let dbg = engine.get_npc_mut(nid).map(|n| {
            (n.npc.stats.levels[NpcStat::Hitpoints as usize], n.npc.pathing.coord.x(), n.npc.pathing.coord.z())
        });
        assert_eq!(
            get(engine, &client, "contact"),
            90,
            "the scarab died: npc {dbg:?} player {:?} want {:?}",
            coord(engine, &client),
            (cx, cy, cz)
        );
        no_errors(errs);
    });
}

/// With the quest done and no keris anywhere, using coins on Osman buys it back for 20,000; talking
/// to him takes nothing.
#[test]
fn osman_sells_the_lost_keris_back() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_keris", 130);
        set(engine, &client, "princequest", 110);
        give(engine, &client, 0, "coins", 20000);
        let t = talk(engine, &mut client, "npc_5282", &[]);
        assert!(t.said("A great rescue"), "{:?}", t.texts);
        assert_eq!(total(engine, &client, "coins"), 20000);
        assert_eq!(total(engine, &client, "contact_keris"), 0);
        let want = id(engine, "npc", "npc_5282");
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("Osman is spawned");
        let coins = id(engine, "obj", "coins");
        client.op_npc_t(nid, BACKPACK, 0, coins);
        for _ in 0..10 {
            engine.tick();
            client.packets();
        }
        assert_eq!(total(engine, &client, "contact_keris"), 1);
        assert_eq!(total(engine, &client, "coins"), 0);
        no_errors(errs);
    });
}

/// Clicks View on Contact!'s row of the quest list (^questlist_contact = 24) and returns the texts set
/// on the journal: its lines, and whether its title was set.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> (bool, String) {
    client.if_button(1, com("questlist_v4:quests"), 24, TypeId::NULL);
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    let first = com("questjournal_scroll:qj1") as u32;
    let mut all = String::new();
    for (c, t) in &texts {
        if *c >= first && *c < first + 40 {
            all.push_str(t);
        }
    }
    (texts.iter().any(|(_, t)| t.ends_with("Contact!")), all)
}

/// Contact!'s row opens its own journal at every stage, and no unsourced line is shown in it.
#[test]
fn the_journal_opens_with_no_unsourced_text() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_j", 0);
        for stage in [0, 10, 30, 90, 130] {
            set(engine, &client, "contact", stage);
            let (titled, body) = journal(engine, &mut client);
            assert!(titled, "stage {stage}: the journal is titled");
            assert_eq!(body, "", "stage {stage}");
        }
        no_errors(errs);
    });
}

/// Killing a locust lance rider in the lower dungeon (l51_144 plane 0) sets contact_got_lance. The
/// rider is left at 1 life point and the player's life is kept full (647 hits come off
/// %life_points); the swings are bounded retries.
#[test]
fn killing_a_locust_lance_sets_contact_got_lance() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_lance", 30);
        assert_eq!(get(engine, &client, "contact_got_lance"), 0);
        let want = id(engine, "npc", "contact_locust_lance");
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want)
            .map(|n| n.npc.uid.nid())
            .expect("a locust lance rider is spawned");
        let c = engine.get_npc_mut(nid).unwrap().npc.pathing.coord;
        let (cx, cy, cz) = (c.x(), c.y(), c.z());
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            for s in [0usize, 2] {
                p.stats.levels[s] = 99;
                p.stats.base_levels[s] = 99;
            }
        }
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        engine.harness_telejump(client.pid, cx - 1, cy, cz);
        for tick in 0..4 {
            hit_tick(engine, &mut client, tick);
            client.packets();
        }
        for tick in 0..400 {
            if get(engine, &client, "contact_got_lance") == 1 {
                break;
            }
            if tick % 8 == 0 {
                client.op_npc(2, nid);
            }
            let p = engine.harness_player_mut(client.pid).unwrap();
            life::set(p, 99 * life::SCALE);
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            client.packets();
        }
        assert_eq!(get(engine, &client, "contact_got_lance"), 1, "the rider died");
        assert_eq!(get(engine, &client, "contact_got_mage"), 0);
        assert_eq!(get(engine, &client, "contact_got_bow"), 0);
        no_errors(errs);
    });
}

/// Comes down the boss ladder, watches the scene and returns the giant scarab's nid and tile.
fn meet_the_scarab(engine: &mut Engine, client: &mut HarnessClient) -> (rs_util::Nid, (u16, u8, u16)) {
    let ladder = id(engine, "loc", "contact_ug_boss_ladder");
    let (x, z) = (51 * 64 + 4, 144 * 64 + 13);
    engine.harness_telejump(client.pid, x, 2, z + 1);
    engine.tick();
    client.packets();
    client.op_loc(1, x, z, ladder);
    converse(engine, client, &[], 400);
    for _ in 0..4 {
        engine.tick();
    }
    let want = id(engine, "npc", "contact_scarab_boss");
    let nid = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == want)
        .map(|n| n.npc.uid.nid())
        .expect("the giant scarab was added");
    // A negative %poison is immunity, so that poison damage is not taken for a hit.
    set(engine, client, "poison", -1000);
    let c = engine.get_npc_mut(nid).unwrap().npc.pathing.coord;
    (nid, (c.x(), c.y(), c.z()))
}

/// Runs a tick with the player's life full and returns the life points it took.
fn hit_tick(engine: &mut Engine, client: &mut HarnessClient, tick: u32) -> i32 {
    let clock = engine.clock;
    let p = engine.harness_player_mut(client.pid).unwrap();
    life::set(p, 99 * life::SCALE);
    let before = life::of(p);
    // 500 ticks without a click log a player out.
    p.last_active = clock;
    if tick.is_multiple_of(20) {
        client.send(ClientProt::NoTimeout, &[]);
    }
    engine.tick();
    before - life::of(engine.harness_player(client.pid).unwrap())
}

fn npcs_of(engine: &Engine, name: &str) -> usize {
    let want = id(engine, "npc", name);
    engine.npc_list.npcs.iter().flatten().filter(|n| n.npc.uid.id() == want).count()
}

/// The giant scarab hits up to 200 life points (wiki, 9 May 2011), well over what its bare combat
/// stats give. Some 150 blows of 0 to 200: one over 120 is as good as certain.
#[test]
fn the_giant_scarab_hits_up_to_200_life_points() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_hits", 80);
        let (_, (cx, cy, cz)) = meet_the_scarab(engine, &mut client);
        // Auto retaliate off: the player must not wear it down until it calls its help.
        set(engine, &client, "option_nodef", 1);
        engine.harness_telejump(client.pid, cx - 1, cy, cz);
        let mut best = 0;
        for tick in 0..600 {
            let taken = hit_tick(engine, &mut client, tick);
            client.packets();
            assert!(taken <= 200, "hit of {taken}");
            best = best.max(taken);
        }
        assert!(best > 120, "best hit {best}");
        no_errors(errs);
    });
}

/// Out of melee range with Protect from Missiles on, the scarab poisons the player anyway.
#[test]
fn the_giant_scarab_poisons_through_protect_from_missiles_from_afar() {
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_clack", 80);
        let (_, (cx, cy, cz)) = meet_the_scarab(engine, &mut client);
        // Auto retaliate off: else a hit walks the player back in to it.
        set(engine, &client, "option_nodef", 1);
        // prayer13, Protect from Missiles, is bit 13 of activated_prayers.
        set(engine, &client, "activated_prayers", 1 << 13);
        engine.harness_telejump(client.pid, cx - 1, cy, cz);
        for tick in 0..30 {
            hit_tick(engine, &mut client, tick);
        }
        client.packets();
        // An open tile three from its three by three that it can see.
        let (x, z) = [(-3i16, 0i16), (5, 0), (0, -3), (0, 5), (-3, 2), (5, 2), (2, -3), (2, 5)]
            .map(|(dx, dz)| (cx.wrapping_add_signed(dx), cz.wrapping_add_signed(dz)))
            .into_iter()
            .find(|&(x, z)| {
                !rsmod::is_flagged(x, z, cy, 0x100 | 0x200000)
                    && rsmod::has_line_of_sight(cy, cx, cz, x, z, 3, 3, 1, 1, 0)
            })
            .expect("an open tile in the scarab's sight");
        engine.harness_telejump(client.pid, x, cy, z);
        set(engine, &client, "poison", 0);
        let mut said = false;
        for tick in 0..200 {
            hit_tick(engine, &mut client, tick);
            said |= rs_test::server::messages(&client.packets())
                .iter()
                .any(|(_, _, m)| m == "The scarab clacks its mandibles and you are mystically poisoned.");
            if said {
                break;
            }
        }
        assert!(said, "the clacking message");
        assert!(get(engine, &client, "poison") > 0, "poisoned");
        no_errors(errs);
    });
}

/// At half its life points the giant scarab calls a mage and two riders, and they go when it dies.
#[test]
fn the_giant_scarab_calls_help_that_goes_when_it_dies() {
    const HELP: [&str; 3] = ["contact_insectoid_mage_b", "contact_locust_bow_b", "contact_locust_lance_b"];
    runner::on_loaded_engine(|engine| {
        let errs = counters::get(&COUNTERS.script_errors);
        let mut client = login(engine, "contact_help", 80);
        let (nid, (cx, cy, cz)) = meet_the_scarab(engine, &mut client);
        for name in HELP {
            assert_eq!(npcs_of(engine, name), 0, "{name}");
        }
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            for s in [0usize, 2] {
                p.stats.levels[s] = 99;
                p.stats.base_levels[s] = 99;
            }
        }
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 600;
        engine.harness_telejump(client.pid, cx - 1, cy, cz);
        for tick in 0..60 {
            hit_tick(engine, &mut client, tick);
            client.packets();
        }
        for name in HELP {
            assert_eq!(npcs_of(engine, name), 1, "{name}");
        }
        engine.get_npc_mut(nid).unwrap().npc.stats.levels[NpcStat::Hitpoints as usize] = 1;
        for tick in 0..600 {
            if get(engine, &client, "contact") == 90 {
                break;
            }
            if tick % 8 == 0 {
                client.op_npc(2, nid);
            }
            hit_tick(engine, &mut client, tick);
            client.packets();
        }
        assert_eq!(get(engine, &client, "contact"), 90, "the scarab died");
        for name in HELP {
            assert_eq!(npcs_of(engine, name), 0, "{name}");
        }
        no_errors(errs);
    });
}

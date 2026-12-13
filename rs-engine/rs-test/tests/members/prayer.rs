//! Prayer ported from 289: burying bones, praying at an altar, and 289's
//! fifteen prayers on 2011's prayer book, with 2011's other fifteen.
//!
//! Each case drives the engine as the client would: Bury is the backpack's
//! first op (IF_BUTTON1), praying is OPLOC1 on the altar, and a prayer is
//! IF_BUTTON1 on the book's com8 at the prayer's slot (enum 2279's order).

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
#[cfg(since_647)]
use rs_pack::cache::VarValue;
#[cfg(since_647)]
use rs_test::life;
use rs_test::names::BACKPACK;
#[cfg(since_647)]
use rs_test::names::com;
use rs_test::runner;
#[cfg(since_647)]
use rs_test::server;
use rs_ver::TypeId;

const PRAYER: usize = 5;
/// The prayer book (271): its prayers are com8's children.
#[cfg(since_647)]
fn book() -> i32 {
    com("prayer:prayer_buttons")
}

/// 2011's active prayers, a bit each in 289's order (varpbits 5942-5956).
#[cfg(since_647)]
const ACTIVE: u16 = 1395;
/// Book slots (enum 2279) and their bits.
#[cfg(since_647)]
const THICK_SKIN: (u16, u32) = (0, 0);
#[cfg(since_647)]
const ROCK_SKIN: (u16, u32) = (5, 3);
#[cfg(since_647)]
const PROTECT_FROM_MELEE: (u16, u32) = (19, 14);
#[cfg(since_647)]
const BURST_OF_STRENGTH: (u16, u32) = (1, 1);
#[cfg(since_647)]
const CLARITY_OF_THOUGHT: (u16, u32) = (2, 2);
/// 2011's ranged and magic prayers: book slots (enum 2279) and the bits of
/// varp 1395 the client reads for them (clientscript 2296: varbits
/// 5960-5965, bits 18-23).
#[cfg(since_647)]
const SHARP_EYE: (u16, u32) = (3, 18);
#[cfg(since_647)]
const MYSTIC_WILL: (u16, u32) = (4, 19);
#[cfg(since_647)]
const HAWK_EYE: (u16, u32) = (11, 20);
#[cfg(since_647)]
const EAGLE_EYE: (u16, u32) = (20, 22);
#[cfg(since_647)]
const MYSTIC_MIGHT: (u16, u32) = (21, 23);
/// Retribution, Redemption and Smite: book slots 22-24, varbits 5957-5959
/// (bits 15-17 of varp 1395).
#[cfg(since_647)]
const RETRIBUTION: (u16, u32) = (22, 15);
#[cfg(since_647)]
const REDEMPTION: (u16, u32) = (23, 16);
#[cfg(since_647)]
const SMITE: (u16, u32) = (24, 17);
#[cfg(since_647)]
const PROTECT_FROM_MAGIC: (u16, u32) = (17, 12);
#[cfg(since_647)]
const PROTECT_ITEMS: (u16, u32) = (10, 8);
/// Chivalry, Rapid Renewal, Piety, Rigour and Augury: book slots 25-29 and
/// the bits of varp 1395 the client reads for them (clientscript 2296:
/// varbits 5967, 7768, 5968, 7381 and 7769).
#[cfg(since_647)]
const CHIVALRY: (u16, u32) = (25, 25);
#[cfg(since_647)]
const RAPID_RENEWAL: (u16, u32) = (26, 27);
#[cfg(since_647)]
const PIETY: (u16, u32) = (27, 26);
#[cfg(since_647)]
const RIGOUR: (u16, u32) = (28, 29);
#[cfg(since_647)]
const AUGURY: (u16, u32) = (29, 28);
#[cfg(since_647)]
const ATTACK: usize = 0;
#[cfg(since_647)]
const STRENGTH: usize = 2;
/// Protect from Summoning: book slot 16, varbit 5966 (bit 24 of varp 1395).
#[cfg(since_647)]
const PROTECT_FROM_SUMMONING: (u16, u32) = (16, 24);
#[cfg(since_647)]
const DEFENCE: usize = 1;
#[cfg(since_647)]
const RANGED: usize = 4;
#[cfg(since_647)]
const MAGIC: usize = 6;
/// Synths: 289's thick_skin and cancel_prayer at void-634's ids, and
/// prayer_off (2673, which clientscript 2295 plays).
#[cfg(since_647)]
const THICK_SKIN_SOUND: u16 = 2690;
#[cfg(since_647)]
const CANCEL_PRAYER: u16 = 2663;
#[cfg(since_647)]
const PRAYER_OFF: u16 = 2673;

#[test]
fn bones_bury_and_altars_recharge() {
    runner::on_loaded_engine(|engine| {
        bury(engine);
        altar(engine);
    });
}

/// 289's `bury_bone.rs2`: the hole is dug at once, and the bones go a tick
/// later with their `bone_exp` (45 tenths of an xp for plain bones).
fn bury(engine: &mut Engine) {
    let bones = engine.cache.objs.get_by_debugname("bones").unwrap().id;
    engine.harness_reset();
    let mut client = engine.harness_login_returning("buryer").expect("login");
    // Past the login's music unlock (530 unlocks Newbie Melody with a message).
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).unwrap().set(0, bones, 1);
    let xp = player.stats.xp[PRAYER];

    client.if_button(1, BACKPACK, 0, bones);
    engine.cycle();
    assert_eq!(
        HarnessClient::game_messages(&client.packets()),
        [(0, "You dig a hole in the ground...".to_string())]
    );
    let player = engine.harness_player(client.pid).unwrap();
    assert!(
        player.invs.get(&inv).unwrap().has_at(0, bones),
        "not buried yet"
    );

    engine.cycle();
    let mut said = HarnessClient::game_messages(&client.packets());
    said.retain(|(_, m)| !rs_test::talk::is_task_line(m));
    assert_eq!(said, [(0, "You bury the bones.".to_string())]);
    let player = engine.harness_player(client.pid).unwrap();
    assert!(
        player.invs.get(&inv).unwrap().get(0).is_none(),
        "the bones are gone"
    );
    assert_eq!(player.stats.xp[PRAYER] - xp, 45, "plain bones' bone_exp");
}

/// 289's `altar.rs2`, at the altar 2011's Lumbridge church has (36972; 289's
/// was 409, which the 786 map no longer places; no source found for when).
fn altar(engine: &mut Engine) {
    engine.harness_reset();
    let mut client = engine.harness_login_returning("prayer").expect("login");
    engine.cycle();
    engine.harness_telejump(client.pid, 3243, 0, 3210);
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[PRAYER] = 20;
    player.stats.levels[PRAYER] = 3;
    engine.cycle();
    client.packets();

    assert_eq!(
        pray(engine, &mut client),
        "You recharge your Prayer points."
    );
    let player = engine.harness_player(client.pid).unwrap();
    assert_eq!(player.stats.levels[PRAYER], 20, "back to the base level");

    assert_eq!(
        pray(engine, &mut client),
        "You already have full Prayer points."
    );
}

/// Clicks Pray on the Lumbridge altar and waits for the answer.
fn pray(engine: &mut Engine, client: &mut HarnessClient) -> String {
    client.op_loc(1, 3243, 3206, TypeId::from_int(36972));
    for _ in 0..10 {
        engine.cycle();
        let mut said = HarnessClient::game_messages(&client.packets());
        said.retain(|(_, m)| !rs_test::talk::is_task_line(m));
        if let Some((_, text)) = said.pop() {
            return text;
        }
    }
    panic!("the altar never answered");
}

/// Each IF_SETEVENTS: `p2_alt2(from) p4_alt3(events) p4_alt3(com) p2_alt3(to)`.
#[cfg(since_647)]
fn events(packets: &[(u16, Vec<u8>)]) -> Vec<(i32, u16, u16, i32)> {
    server::events(packets)
}

/// Each varc set, `(varc, value)`: VARC_SMALL `p1_alt2 value, p2_alt1 varc`;
/// VARC_LARGE `p4_alt1 value, p2_alt3 varc`.
#[cfg(since_647)]
fn varcs(packets: &[(u16, Vec<u8>)]) -> Vec<(u16, i32)> {
    server::varcs(packets)
}

/// Each SYNTH_SOUND's synth (`p2 synth` first).
#[cfg(since_647)]
fn synths(packets: &[(u16, Vec<u8>)]) -> Vec<u16> {
    server::synths(packets)
        .into_iter()
        .map(|(s, _)| s)
        .collect()
}

/// The varps sent: VARP_SMALL `p1_alt3 value, p2 varp`, VARP_LARGE
/// `p2 varp, p4_alt2 value`.
#[cfg(since_647)]
fn varps_sent(packets: &[(u16, Vec<u8>)]) -> Vec<u16> {
    server::varps(packets).into_iter().map(|(v, _)| v).collect()
}

/// Each IF_SETTEXT's text (`p4 com` first).
#[cfg(since_647)]
fn texts(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    server::settexts(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// A player with `level` Prayer, their login sent.
#[cfg(since_647)]
fn prayer_player(engine: &mut Engine, name: &str, level: u16) -> HarnessClient {
    engine.harness_reset();
    let client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[PRAYER] = level;
    player.stats.levels[PRAYER] = level;
    engine.cycle();
    client
}

#[cfg(since_647)]
fn active(engine: &Engine, client: &HarnessClient) -> u32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(ACTIVE)
        .as_int() as u32
}

/// Clicks Activate on a book slot and runs two ticks.
#[cfg(since_647)]
fn click(engine: &mut Engine, client: &mut HarnessClient, slot: u16) -> Vec<(u16, Vec<u8>)> {
    client.if_button(1, book(), slot, TypeId::NULL);
    let mut packets = Vec::new();
    for _ in 0..2 {
        engine.cycle();
        packets.extend(client.packets());
    }
    packets
}

/// 2011's book draws all thirty prayers and Activate goes to every one.
#[cfg(since_647)]
#[test]
fn the_book_unlocks_the_ported_prayers() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("praybook").expect("login");
        engine.cycle();
        let packets = client.packets();
        // The book offers Activate only while varc 181 (selecting quick
        // prayers) is 0; the client starts it at -1.
        let quick: Vec<(u16, i32)> = varcs(&packets)
            .into_iter()
            .filter(|(varc, _)| [181, 182].contains(varc))
            .collect();
        assert_eq!(quick, [(181, 0), (182, 0)]);
        let mut slots: Vec<(u16, u16)> = events(&packets)
            .into_iter()
            .filter(|&(com, ..)| com == book())
            .map(|(_, from, to, ops)| {
                assert_eq!(ops & 0x7fe, 1 << 1, "op1 alone");
                (from, to)
            })
            .collect();
        slots.sort();
        assert_eq!(slots, [(0, 29)]);
    });
}

/// Thick Skin lights with its sound and goes out with 289's cancel.
#[cfg(since_647)]
#[test]
fn a_prayer_turns_on_and_off() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "praying", 1);
        client.packets();
        let packets = click(engine, &mut client, THICK_SKIN.0);
        assert_eq!(active(engine, &client), 1 << THICK_SKIN.1);
        assert!(varps_sent(&packets).contains(&ACTIVE), "the book is told");
        assert_eq!(synths(&packets), [THICK_SKIN_SOUND]);

        let packets = click(engine, &mut client, THICK_SKIN.0);
        assert_eq!(active(engine, &client), 0);
        assert_eq!(synths(&packets), [CANCEL_PRAYER]);
    });
}

/// 289's conflicts: Rock Skin puts Thick Skin out.
#[cfg(since_647)]
#[test]
fn rock_skin_puts_thick_skin_out() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "rockskin", 10);
        click(engine, &mut client, THICK_SKIN.0);
        click(engine, &mut client, ROCK_SKIN.0);
        assert_eq!(active(engine, &client), 1 << ROCK_SKIN.1);
    });
}

/// Below the level: 2011's wording from the prayer's struct, and no sound,
/// which 2011's client plays itself.
#[cfg(since_647)]
#[test]
fn a_prayer_above_the_level_says_2011s_requirement() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "lowpray", 1);
        client.packets();
        let packets = click(engine, &mut client, PROTECT_FROM_MELEE.0);
        assert_eq!(active(engine, &client), 0);
        // The mesbox wraps it over 2011's chat box lines.
        let said = texts(&packets).join(" ");
        assert!(
            said.contains("You need a Prayer level of at least 43 to use Protect from Melee."),
            "{said:?}"
        );
        assert!(!synths(&packets).contains(&PRAYER_OFF));
    });
}

/// Protect from Melee draws 2011's prayer head icon 0 (the appearance's body:
/// flags, title, skull, prayer on 647; flags, skull, prayer on 742).
#[cfg(since_647)]
#[test]
fn protect_from_melee_shows_its_head_icon() {
    #[cfg(before_742)]
    const PRAYER_ICON: usize = 3;
    #[cfg(since_742)]
    const PRAYER_ICON: usize = 2;
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "protector", 43);
        click(engine, &mut client, PROTECT_FROM_MELEE.0);
        let player = engine.harness_player(client.pid).unwrap();
        let block = player
            .info
            .last_appearance_info
            .as_ref()
            .expect("appearance");
        assert_eq!(block[PRAYER_ICON] as i8, 0, "headicons_prayer[0]");

        click(engine, &mut client, PROTECT_FROM_MELEE.0);
        let player = engine.harness_player(client.pid).unwrap();
        let block = player
            .info
            .last_appearance_info
            .as_ref()
            .expect("appearance");
        assert_eq!(block[PRAYER_ICON] as i8, -1, "none");
    });
}

/// 289's drain at its resistance (60 bare, from update_bonuses at login),
/// and 2011's message when it runs out.
#[cfg(since_647)]
#[test]
fn prayer_runs_out_with_2011s_message() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "drained", 43);
        let resistance = engine
            .cache
            .varps
            .get_by_debugname("prayer_drain_resistance")
            .unwrap()
            .id;
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.vars.get(resistance.g2()).as_int(), 60);
        engine.harness_player_mut(client.pid).unwrap().stats.levels[PRAYER] = 1;
        click(engine, &mut client, PROTECT_FROM_MELEE.0);
        assert_eq!(active(engine, &client), 1 << PROTECT_FROM_MELEE.1);
        let mut said = Vec::new();
        for _ in 0..10 {
            engine.cycle();
            said.extend(HarnessClient::game_messages(&client.packets()));
        }
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.stats.levels[PRAYER], 0);
        assert_eq!(active(engine, &client), 0, "all out");
        let out = "You have run out of Prayer points; you can recharge at an altar.";
        assert!(said.contains(&(0, out.to_string())), "{said:?}");
    });
}

/// With no points left: void-634's capitalised Prayer (QuickPrayers.kt).
#[cfg(since_647)]
#[test]
fn no_points_says_recharge_at_an_altar() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "nopoints", 10);
        engine.harness_player_mut(client.pid).unwrap().stats.levels[PRAYER] = 0;
        client.packets();
        let packets = click(engine, &mut client, THICK_SKIN.0);
        assert_eq!(active(engine, &client), 0);
        assert_eq!(
            HarnessClient::game_messages(&packets),
            [(
                0,
                "You need to recharge your Prayer at an altar.".to_string()
            )]
        );
    });
}

/// The value of a varp by its name.
#[cfg(since_647)]
fn varp(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

/// Jagex's "Prayer - The Basics" (Wayback 2011-05-09): one attack-method
/// prayer at a time, Attack and Strength together counting as melee. Sharp
/// Eye puts out Clarity, Burst and Mystic Will, and keeps Thick Skin; Clarity
/// then puts Sharp Eye out.
#[cfg(since_647)]
#[test]
fn a_ranged_prayer_puts_out_the_melee_and_magic_prayers() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "sharpeye", 45);
        for slot in [THICK_SKIN.0, BURST_OF_STRENGTH.0, CLARITY_OF_THOUGHT.0] {
            click(engine, &mut client, slot);
        }
        assert_eq!(
            active(engine, &client),
            1 << THICK_SKIN.1 | 1 << BURST_OF_STRENGTH.1 | 1 << CLARITY_OF_THOUGHT.1
        );
        click(engine, &mut client, MYSTIC_WILL.0);
        assert_eq!(
            active(engine, &client),
            1 << THICK_SKIN.1 | 1 << MYSTIC_WILL.1,
            "Mystic Will puts out Burst and Clarity"
        );
        let packets = click(engine, &mut client, SHARP_EYE.0);
        assert_eq!(
            active(engine, &client),
            1 << THICK_SKIN.1 | 1 << SHARP_EYE.1
        );
        // sharp_eye (2685), as named in the synth pack and played by void-634.
        assert_eq!(synths(&packets), [2685]);

        click(engine, &mut client, HAWK_EYE.0);
        assert_eq!(
            active(engine, &client),
            1 << THICK_SKIN.1 | 1 << HAWK_EYE.1,
            "no stacking with a better version"
        );
        click(engine, &mut client, CLARITY_OF_THOUGHT.0);
        assert_eq!(
            active(engine, &client),
            1 << THICK_SKIN.1 | 1 << CLARITY_OF_THOUGHT.1
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Below Eagle Eye's level: its struct's line (struct 682, param 738).
#[cfg(since_647)]
#[test]
fn eagle_eye_needs_level_44() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "loweagle", 43);
        client.packets();
        let packets = click(engine, &mut client, EAGLE_EYE.0);
        assert_eq!(active(engine, &client), 0);
        let said = texts(&packets).join(" ");
        assert!(
            said.contains("You need a Prayer level of at least 44 to use Eagle Eye."),
            "{said:?}"
        );
    });
}

/// Sharp Eye drains 1 point per 12 seconds (20 ticks) at a Prayer bonus of 0
/// (wiki Prayer rev 547940's table).
#[cfg(since_647)]
#[test]
fn sharp_eye_drains_a_point_every_twelve_seconds() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "sharpdrain", 8);
        assert_eq!(varp(engine, &client, "prayer_drain_resistance"), 60);
        click(engine, &mut client, SHARP_EYE.0);
        let mut ticks = 0;
        while engine.harness_player(client.pid).unwrap().stats.levels[PRAYER] == 8 {
            engine.cycle();
            ticks += 1;
            assert!(ticks < 40, "never drained");
        }
        // The prayer is on from the click's first tick; settimer(prayer_drain,
        // 5) first runs 5 ticks later and adds 15 a run, so the counter reaches
        // 60 on the 4th run, 20 ticks after the click: the 19th after click()'s
        // two.
        assert_eq!(ticks, 19);
        let start = ticks;
        while engine.harness_player(client.pid).unwrap().stats.levels[PRAYER] == 7 {
            engine.cycle();
            ticks += 1;
            assert!(ticks < 80, "never drained again");
        }
        assert_eq!(ticks - start, 20, "a point per 20 ticks");
    });
}

/// Eagle Eye and Mystic Might raise Ranged and Magic by 15% (clientscript
/// 1709's stat adjustments) in the attack rolls: (level * 115 / 100 + 8 +
/// style) * (bonus + 64). Mystic Might also lifts the magic defence roll,
/// (7 * magic + 3 * defence) / 10 + 8, and nothing else.
#[cfg(since_647)]
#[test]
fn eagle_eye_and_mystic_might_raise_ranged_and_magic_rolls() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "eagle", 99);
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let player = engine.harness_player_mut(client.pid).unwrap();
        if let Some(worn) = player.invs.get_mut(&worn) {
            worn.clear();
        }
        for (stat, level) in [(RANGED, 99), (MAGIC, 99), (DEFENCE, 1)] {
            player.stats.base_levels[stat] = level;
            player.stats.levels[stat] = level;
        }
        // Clarity's own recalculation sets the bare rolls; it adds nothing to
        // Ranged or Magic.
        click(engine, &mut client, CLARITY_OF_THOUGHT.0);
        let ranged = varp(engine, &client, "com_rangeattack");
        assert_eq!(varp(engine, &client, "com_magicattack"), (99 + 8 + 1) * 64);
        assert_eq!(
            varp(engine, &client, "com_magicdef"),
            ((7 * 99 + 3) / 10 + 8) * 64
        );

        click(engine, &mut client, EAGLE_EYE.0);
        assert_eq!(
            varp(engine, &client, "com_rangeattack") - ranged,
            (99 * 115 / 100 - 99) * 64
        );
        assert_eq!(varp(engine, &client, "com_magicattack"), (99 + 8 + 1) * 64);

        click(engine, &mut client, MYSTIC_MIGHT.0);
        assert_eq!(
            varp(engine, &client, "com_rangeattack"),
            ranged,
            "Eagle Eye is out"
        );
        assert_eq!(
            varp(engine, &client, "com_magicattack"),
            (99 * 115 / 100 + 8 + 1) * 64
        );
        assert_eq!(
            varp(engine, &client, "com_magicdef"),
            ((7 * (99 * 115 / 100) + 3) / 10 + 8) * 64
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The appearance's prayer head icon: flags, title, skull, prayer on 647;
/// flags, skull, prayer on 742.
#[cfg(since_647)]
fn prayer_icon(engine: &Engine, client: &HarnessClient) -> i8 {
    #[cfg(before_742)]
    const PRAYER_ICON: usize = 3;
    #[cfg(since_742)]
    const PRAYER_ICON: usize = 2;
    let player = engine.harness_player(client.pid).unwrap();
    let block = player
        .info
        .last_appearance_info
        .as_ref()
        .expect("appearance");
    block[PRAYER_ICON] as i8
}

/// One overhead prayer at a time (the 2011 Prayer page, rev 547940: Smite
/// puts out Protect from Melee), each with its headicons_prayer frame:
/// Retribution 3, Smite 4, Redemption 5 (the sheet at 647 and 742).
#[cfg(since_647)]
#[test]
fn the_overhead_prayers_put_each_other_out_with_their_icons() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "overhead", 52);
        click(engine, &mut client, PROTECT_FROM_MELEE.0);
        click(engine, &mut client, THICK_SKIN.0);
        let packets = click(engine, &mut client, SMITE.0);
        assert_eq!(active(engine, &client), 1 << THICK_SKIN.1 | 1 << SMITE.1);
        assert_eq!(prayer_icon(engine, &client), 4, "Smite's");
        // smite (2686), as the synth pack names it and void-634 plays it.
        assert_eq!(synths(&packets), [2686]);

        click(engine, &mut client, RETRIBUTION.0);
        assert_eq!(
            active(engine, &client),
            1 << THICK_SKIN.1 | 1 << RETRIBUTION.1
        );
        assert_eq!(prayer_icon(engine, &client), 3, "Retribution's");

        click(engine, &mut client, REDEMPTION.0);
        assert_eq!(
            active(engine, &client),
            1 << THICK_SKIN.1 | 1 << REDEMPTION.1
        );
        assert_eq!(prayer_icon(engine, &client), 5, "Redemption's");

        click(engine, &mut client, PROTECT_FROM_MAGIC.0);
        assert_eq!(
            active(engine, &client),
            1 << THICK_SKIN.1 | 1 << PROTECT_FROM_MAGIC.1
        );
        assert_eq!(prayer_icon(engine, &client), 2, "Protect from Magic's");

        click(engine, &mut client, PROTECT_FROM_MAGIC.0);
        assert_eq!(prayer_icon(engine, &client), -1, "none");
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Smite needs 52 Prayer: its struct's line (struct 677, param 738).
#[cfg(since_647)]
#[test]
fn smite_needs_level_52() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "lowsmite", 51);
        client.packets();
        let packets = click(engine, &mut client, SMITE.0);
        assert_eq!(active(engine, &client), 0);
        let said = texts(&packets).join(" ");
        assert!(
            said.contains("You need a Prayer level of at least 52 to use Smite."),
            "{said:?}"
        );
    });
}

/// The three are members' prayers (structs 675-677, param 739): a free world
/// refuses them.
#[cfg(since_647)]
#[test]
fn a_free_world_refuses_retribution() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "freeret", 99);
        engine.members = false;
        client.packets();
        let packets = click(engine, &mut client, RETRIBUTION.0);
        engine.members = true;
        assert_eq!(active(engine, &client), 0);
        assert_eq!(
            HarnessClient::game_messages(&packets),
            [(
                0,
                "You need to be on a members' server to use this Prayer.".to_string()
            )]
        );
    });
}

/// `name`'s id in content's `<kind>.pack`.
#[cfg(since_647)]
fn pack_id(kind: &str, name: &str) -> i32 {
    let path = format!(
        "{}/../../{}/pack/{kind}.pack",
        env!("CARGO_MANIFEST_DIR"),
        rs_pack::CONTENT_DIR
    );
    std::fs::read_to_string(&path)
        .expect(&path)
        .lines()
        .filter_map(|l| l.split_once('='))
        .find(|(_, n)| *n == name)
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("{name} is not in {kind}.pack"))
}

/// From 15 February 2011 imps drop impious ashes and lesser and greater demons accursed ashes,
/// every time ("Impious ashes" rev 537811: "a 100% drop from imps"; "Accursed ashes" rev 517460:
/// "100% drops from Lesser demons, Greater demons"; "Ashes" rev 519901: they replaced plain
/// ashes on that date). Each one's drop table drops its `death_drop`.
#[cfg(since_647)]
#[test]
fn imps_and_demons_drop_2011_s_ashes() {
    runner::on_loaded_engine(|engine| {
        let death_drop = TypeId::from_int(pack_id("param", "death_drop"));
        let cases = [
            ("imp", "impious_ashes"),
            ("godwars_ancient_imp", "impious_ashes"),
            ("lesser_demon", "accursed_ashes"),
            ("lesser_demon_4694", "accursed_ashes"),
            ("lesser_demon_4695", "accursed_ashes"),
            ("lesser_demon_4696", "accursed_ashes"),
            ("lesser_demon_4697", "accursed_ashes"),
            ("greater_demon", "accursed_ashes"),
            ("greater_demon_4698", "accursed_ashes"),
            ("greater_demon_4699", "accursed_ashes"),
            ("greater_demon_4700", "accursed_ashes"),
            ("greater_demon_4701", "accursed_ashes"),
            // "Infernal ashes" rev 537900: "a 100% drop from black demons, abyssal demons,
            // tormented demons, nechryaels, and most demon bosses"; its list names Chronozon and
            // the Underground Pass's Doomion, Holthion and Othanian (the cache's Othainian), and
            // Chronozon's page (2011) "always drops" them. Only these have 2011 stats here; the
            // bare 1-life-point configs (abyssal demons, nechryaels and the rest) get none yet.
            ("black_demon", "infernal_ashes"),
            ("black_demon_4702", "infernal_ashes"),
            ("black_demon_4703", "infernal_ashes"),
            ("black_demon_4704", "infernal_ashes"),
            ("black_demon_4705", "infernal_ashes"),
            ("grandtree_blackdemon", "infernal_ashes"),
            ("chronozon", "infernal_ashes"),
            ("doomion", "infernal_ashes"),
            ("holthion", "infernal_ashes"),
            ("othainian", "infernal_ashes"),
        ];
        let mut wrong = Vec::new();
        for (npc, ashes) in cases {
            let want = engine.cache.objs.get_by_debugname(ashes).unwrap().id.int();
            let got = engine
                .cache
                .npcs
                .get_by_debugname(npc)
                .unwrap_or_else(|| panic!("no npc {npc}"))
                .params
                .as_deref()
                .and_then(|p| p.get(&death_drop))
                .and_then(|v| match v {
                    rs_pack::ParamValue::Int(v) => Some(*v),
                    _ => None,
                });
            if got != Some(want) {
                wrong.push(format!("{npc}: death_drop {got:?}, not {ashes} ({want})"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    });
}

/// Scattering 2011's ashes (Scatter, the backpack's first op) gives the Prayer xp each page gives:
/// impious 4, accursed 12.5, infernal 62.5 ("Infernal ashes" rev 537900) (in tenths here). No
/// source gives a message, so none is checked.
#[cfg(since_647)]
#[test]
fn scattering_2011s_ashes_gives_prayer_xp() {
    runner::on_loaded_engine(|engine| {
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for (ashes, xp) in [
            ("impious_ashes", 40),
            ("accursed_ashes", 125),
            ("infernal_ashes", 625),
        ] {
            let obj = engine.cache.objs.get_by_debugname(ashes).unwrap().id;
            engine.harness_reset();
            let mut client = engine.harness_login_returning("scatterer").expect("login");
            for _ in 0..3 {
                engine.cycle();
            }
            client.packets();
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.invs.get_mut(&inv).unwrap().set(0, obj, 1);
            let before = player.stats.xp[PRAYER];

            client.if_button(1, BACKPACK, 0, obj);
            for _ in 0..3 {
                engine.cycle();
            }
            client.packets();
            let player = engine.harness_player(client.pid).unwrap();
            assert!(
                player.invs.get(&inv).unwrap().get(0).is_none(),
                "the {ashes} are scattered"
            );
            assert_eq!(player.stats.xp[PRAYER] - before, xp, "{ashes}");
        }
    });
}

/// Falador's only prayer altar, on the White Knights' Castle's second floor ("White Knights' Castle"
/// rev 561196: "Prayer altar ... on the second floor of the castle ... the only altar in Falador").
/// It is `falador_altar`, a multiloc on `atfal_altar_rededicated` that shows `altar` (category
/// `prayer_altar`) until the quest rededicates it, so Pray-at reaches `[oploc1,_prayer_altar]`
/// through the loc it shows.
#[cfg(since_647)]
#[test]
fn falador_castle_s_altar_recharges_prayer() {
    runner::on_loaded_engine(|engine| {
        let altar = engine
            .cache
            .locs
            .get_by_debugname("falador_altar")
            .unwrap()
            .id;
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("whiteknight")
            .expect("login");
        engine.cycle();
        // On the rug in front of the altar (2x1 at 2982,3345, level 2).
        engine.harness_telejump(client.pid, 2982, 2, 3344);
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.stats.base_levels[PRAYER] = 20;
        player.stats.levels[PRAYER] = 3;
        engine.cycle();
        client.packets();

        client.op_loc(1, 2982, 3345, altar);
        let mut said = Vec::new();
        for _ in 0..10 {
            engine.cycle();
            said.extend(
                HarnessClient::game_messages(&client.packets())
                    .into_iter()
                    .map(|(_, t)| t),
            );
            if !said.is_empty() {
                break;
            }
        }
        said.retain(|m| !rs_test::talk::is_task_line(m));
        assert_eq!(said, ["You recharge your Prayer points."]);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.stats.levels[PRAYER], 20, "back to the base level");
    });
}

/// 2011's bones that 289's port left without Prayer xp (or, for bat bones,
/// with 289's 4.5): each buries for 2011's xp, in tenths. Wiki Prayer rev
/// 547940's table, and each bone's page: Bat bones 521026, Wyvern bones
/// 562188, Zogre bones 562982, Fayrg bones 531955, Raurg bones 549256, Ourg
/// bones 546257, Dagannoth bones 527558, Frost dragon bones 533456, Long bone
/// 541033, Curved bone 527296, Ancient bones 518849, Monkey bones 544005,
/// Monkey bones (Zombie) 544006, Monkey bones (large) 544007 ("18 or 20").
/// The ninja monkeys' and skeleton's bones keep 289's (no 2011 page).
#[cfg(since_647)]
#[test]
fn bones_bury_for_2011s_xp() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("bonexp").expect("login");
        for _ in 0..3 {
            engine.cycle();
        }
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for (name, xp) in [
            ("bat_bones", 53),
            ("wyvern_bones", 500),
            ("zogre_bones", 225),
            ("zogre_ancestral_bones_fayg", 840),
            ("zogre_ancestral_bones_raurg", 960),
            ("zogre_ancestral_bones_ourg", 1400),
            ("ourg_bones", 1400),
            ("dagannoth_king_bones", 1250),
            ("frost_dragon_bones", 1800),
            ("dorgesh_construction_bone", 150),
            ("dorgesh_construction_bone_curved", 150),
            ("restless_bones", 2000),
            ("mm_normal_monkey_bones", 50),
            ("mm_small_zombie_monkey_bones", 50),
            ("mm_large_zombie_monkey_bones", 50),
            ("mm_normal_gorilla_monkey_bones", 180),
            ("mm_bearded_gorilla_monkey_bones", 200),
            ("mm_small_ninja_monkey_bones", 160),
            ("mm_medium_ninja_monkey_bones", 180),
            ("mm_skeleton_bones", 30),
        ] {
            let obj = engine.cache.objs.get_by_debugname(name).unwrap().id;
            let player = engine.harness_player_mut(client.pid).unwrap();
            player.invs.get_mut(&inv).unwrap().set(0, obj, 1);
            let before = player.stats.xp[PRAYER];
            client.packets();
            client.if_button(1, BACKPACK, 0, obj);
            let mut said = Vec::new();
            for _ in 0..3 {
                engine.cycle();
                said.extend(HarnessClient::game_messages(&client.packets()));
            }
            // The xp adds up over the bones, so some of them level Prayer up
            // (levelup.rs2's "You've just advanced a Prayer level!").
            said.retain(|(_, m)| {
                !m.starts_with("You've just advanced") && !rs_test::talk::is_task_line(m)
            });
            let player = engine.harness_player(client.pid).unwrap();
            assert!(
                player.invs.get(&inv).unwrap().get(0).is_none(),
                "{name} buried"
            );
            assert_eq!(player.stats.xp[PRAYER] - before, xp, "{name}");
            assert_eq!(
                said,
                [
                    (0, "You dig a hole in the ground...".to_string()),
                    (0, "You bury the bones.".to_string()),
                ],
                "{name}"
            );
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Protect from Summoning stacks with the protect prayers and not with
/// Retribution, Redemption or Smite (Prayer rev 547940). Its icon is
/// headicons_prayer frame 7, or 8, 9 or 10 with Protect from Melee, Missiles
/// or Magic.
#[cfg(since_647)]
#[test]
fn protect_from_summoning_stacks_with_the_protect_prayers() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "summonpray", 52);
        let packets = click(engine, &mut client, PROTECT_FROM_SUMMONING.0);
        assert_eq!(active(engine, &client), 1 << PROTECT_FROM_SUMMONING.1);
        assert_eq!(prayer_icon(engine, &client), 7, "the wolf alone");
        // lore_wolf_howl2 (4265), the sound void-634 plays for it.
        assert_eq!(synths(&packets), [4265]);

        click(engine, &mut client, PROTECT_FROM_MELEE.0);
        assert_eq!(
            active(engine, &client),
            1 << PROTECT_FROM_SUMMONING.1 | 1 << PROTECT_FROM_MELEE.1
        );
        assert_eq!(prayer_icon(engine, &client), 8, "wolf and sword");
        click(engine, &mut client, PROTECT_FROM_MAGIC.0);
        assert_eq!(
            active(engine, &client),
            1 << PROTECT_FROM_SUMMONING.1 | 1 << PROTECT_FROM_MAGIC.1
        );
        assert_eq!(prayer_icon(engine, &client), 10, "wolf and staff");

        click(engine, &mut client, SMITE.0);
        assert_eq!(active(engine, &client), 1 << SMITE.1, "Smite puts both out");
        assert_eq!(prayer_icon(engine, &client), 4);
        click(engine, &mut client, PROTECT_FROM_SUMMONING.0);
        assert_eq!(active(engine, &client), 1 << PROTECT_FROM_SUMMONING.1);
        assert_eq!(prayer_icon(engine, &client), 7);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The player's level in a stat, base and current.
#[cfg(since_647)]
fn set_level(engine: &mut Engine, client: &HarnessClient, stat: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.base_levels[stat] = level;
    player.stats.levels[stat] = level;
}

/// Sets a varp by its name.
#[cfg(since_647)]
fn set_varp(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

/// King's Ransom's Knight Waves reward: `kr_knightwaves_state` (kr_varp2 bits
/// 1-4) is 8 once it is done, as clientscript 2295 checks.
#[cfg(since_647)]
fn knight_waves_done(engine: &mut Engine, client: &HarnessClient) {
    set_varp(engine, client, "kr_varp2", 8 << 1);
}

/// Chivalry needs Prayer 60, Defence 65 (its struct's text and Chivalry's
/// page, rev 525424; clientscript 2295 checks 55) and the Knight Waves reward;
/// Piety Prayer 70, Defence 70 and the same. Each refusal is the struct's
/// text (param 738), and a free world refuses both (members, param 739).
#[cfg(since_647)]
#[test]
fn chivalry_and_piety_need_their_levels_and_the_knight_waves_reward() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "chivalry", 70);
        set_level(engine, &client, DEFENCE, 70);
        client.packets();
        let packets = click(engine, &mut client, CHIVALRY.0);
        assert_eq!(active(engine, &client), 0, "the reward is not done");
        let said = texts(&packets).join(" ");
        assert!(
            said.contains(
                "You need a Prayer level of 60, a Defence level of 65 and have completed the King's Ransom quest's Knight Wave reward to use Chivalry."
            ),
            "{said:?}"
        );
        let packets = click(engine, &mut client, PIETY.0);
        assert_eq!(active(engine, &client), 0);
        let said = texts(&packets).join(" ");
        assert!(
            said.contains(
                "You need a Prayer level of 70, a Defence level of 70 and to have completed the King's Ransom quest's Knight Wave reward to use Piety."
            ),
            "{said:?}"
        );

        knight_waves_done(engine, &client);
        set_level(engine, &client, DEFENCE, 64);
        click(engine, &mut client, CHIVALRY.0);
        assert_eq!(active(engine, &client), 0, "Defence 64 is short of 65");
        set_level(engine, &client, DEFENCE, 65);
        let packets = click(engine, &mut client, CHIVALRY.0);
        assert_eq!(active(engine, &client), 1 << CHIVALRY.1);
        // kr_chivalry (3826), the synth the cache names for it.
        assert_eq!(synths(&packets), [3826]);
        click(engine, &mut client, CHIVALRY.0);
        assert_eq!(active(engine, &client), 0);

        click(engine, &mut client, PIETY.0);
        assert_eq!(active(engine, &client), 0, "Defence 65 is short of 70");
        set_level(engine, &client, DEFENCE, 70);
        let packets = click(engine, &mut client, PIETY.0);
        assert_eq!(active(engine, &client), 1 << PIETY.1);
        // kr_piety (3825).
        assert_eq!(synths(&packets), [3825]);

        set_level(engine, &client, PRAYER, 59);
        click(engine, &mut client, PIETY.0);
        assert_eq!(active(engine, &client), 0);
        let packets = click(engine, &mut client, CHIVALRY.0);
        assert_eq!(active(engine, &client), 0, "Prayer 59 is short of 60");
        assert!(texts(&packets).join(" ").contains("Prayer level of 60"));

        set_level(engine, &client, PRAYER, 70);
        engine.members = false;
        client.packets();
        let packets = click(engine, &mut client, PIETY.0);
        engine.members = true;
        assert_eq!(active(engine, &client), 0);
        assert_eq!(
            HarnessClient::game_messages(&packets),
            [(
                0,
                "You need to be on a members' server to use this Prayer.".to_string()
            )]
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Jagex's "Prayer - The Basics" (Wayback 2011-05-09): one attack-method
/// prayer and one Defence prayer at a time, and no stacking with better
/// versions. Chivalry, Piety, Rigour and Augury raise Defence and an attack
/// style, so each puts out every other attack, strength, defence, ranged and
/// magic prayer and the other three; Protect Item and the protect prayers stay.
#[cfg(since_647)]
#[test]
fn chivalry_piety_rigour_and_augury_put_the_other_boosts_out() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "boosts", 99);
        set_level(engine, &client, DEFENCE, 99);
        knight_waves_done(engine, &client);
        set_varp(engine, &client, "prayer_rigour_unlocked", 1);
        set_varp(engine, &client, "prayer_augury_unlocked", 1);
        for slot in [
            PROTECT_ITEMS.0,
            PROTECT_FROM_MAGIC.0,
            THICK_SKIN.0,
            BURST_OF_STRENGTH.0,
            CLARITY_OF_THOUGHT.0,
        ] {
            click(engine, &mut client, slot);
        }
        let kept = 1 << PROTECT_ITEMS.1 | 1 << PROTECT_FROM_MAGIC.1;
        assert_eq!(
            active(engine, &client),
            kept | 1 << THICK_SKIN.1 | 1 << BURST_OF_STRENGTH.1 | 1 << CLARITY_OF_THOUGHT.1
        );
        click(engine, &mut client, CHIVALRY.0);
        assert_eq!(active(engine, &client), kept | 1 << CHIVALRY.1);
        click(engine, &mut client, PIETY.0);
        assert_eq!(active(engine, &client), kept | 1 << PIETY.1);
        click(engine, &mut client, RIGOUR.0);
        assert_eq!(active(engine, &client), kept | 1 << RIGOUR.1);
        click(engine, &mut client, AUGURY.0);
        assert_eq!(active(engine, &client), kept | 1 << AUGURY.1);
        click(engine, &mut client, EAGLE_EYE.0);
        assert_eq!(active(engine, &client), kept | 1 << EAGLE_EYE.1);
        click(engine, &mut client, PIETY.0);
        assert_eq!(active(engine, &client), kept | 1 << PIETY.1);
        // And the other way: each of the fifteen puts the boosts out.
        for slot in [
            THICK_SKIN.0,
            BURST_OF_STRENGTH.0,
            CLARITY_OF_THOUGHT.0,
            SHARP_EYE.0,
            MYSTIC_WILL.0,
        ] {
            click(engine, &mut client, CHIVALRY.0);
            click(engine, &mut client, slot);
            assert_eq!(
                active(engine, &client) & (1 << CHIVALRY.1),
                0,
                "slot {slot} puts Chivalry out"
            );
            click(engine, &mut client, RIGOUR.0);
            click(engine, &mut client, slot);
            assert_eq!(
                active(engine, &client) & (1 << RIGOUR.1),
                0,
                "slot {slot} puts Rigour out"
            );
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Chivalry (+15% Attack, +18% Strength, +20% Defence) and Piety (+20%, +23%,
/// +25%) in the melee rolls, as clientscript 1709's stat adjustments show:
/// (level * percent / 100 + 8 + style) * (bonus + 64) for the attack and
/// defence rolls, and (the strength roll + 320) / 64 for the maximum hit.
#[cfg(since_647)]
#[test]
fn chivalry_and_piety_raise_the_melee_rolls() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "melee", 99);
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        if let Some(worn) = engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&worn)
        {
            worn.clear();
        }
        for stat in [ATTACK, STRENGTH, DEFENCE] {
            set_level(engine, &client, stat, 99);
        }
        knight_waves_done(engine, &client);
        // Protect Item changes none of the rolls.
        click(engine, &mut client, PROTECT_ITEMS.0);
        let attack = varp(engine, &client, "com_stabattack");
        let defence = varp(engine, &client, "com_stabdef");
        let max_hit = varp(engine, &client, "com_maxhit");

        click(engine, &mut client, CHIVALRY.0);
        assert_eq!(
            varp(engine, &client, "com_stabattack") - attack,
            (99 * 115 / 100 - 99) * 64
        );
        assert_eq!(
            varp(engine, &client, "com_stabdef") - defence,
            (99 * 120 / 100 - 99) * 64
        );
        assert_eq!(
            varp(engine, &client, "com_maxhit") - max_hit,
            99 * 118 / 100 - 99
        );

        click(engine, &mut client, PIETY.0);
        assert_eq!(
            varp(engine, &client, "com_stabattack") - attack,
            (99 * 120 / 100 - 99) * 64
        );
        assert_eq!(
            varp(engine, &client, "com_stabdef") - defence,
            (99 * 125 / 100 - 99) * 64
        );
        assert_eq!(
            varp(engine, &client, "com_maxhit") - max_hit,
            99 * 123 / 100 - 99
        );

        click(engine, &mut client, PIETY.0);
        assert_eq!(varp(engine, &client, "com_stabattack"), attack);
        assert_eq!(varp(engine, &client, "com_stabdef"), defence);
        assert_eq!(varp(engine, &client, "com_maxhit"), max_hit);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Rapid Renewal (65), Rigour (74) and Augury (77) need their scroll read
/// and their Prayer level: the struct's text (param 738) for either lack.
#[cfg(since_647)]
#[test]
fn rapid_renewal_rigour_and_augury_need_their_scroll_and_level() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "scrolls", 99);
        for (prayer, level, text) in [
            (
                RAPID_RENEWAL,
                65,
                "You can buy this prayer from Daemonheim. You also need a Prayer level of 65.",
            ),
            (
                RIGOUR,
                74,
                "You can buy this prayer from Daemonheim. You also need a Prayer level of 74.",
            ),
            (
                AUGURY,
                77,
                "You can buy this prayer from Daemonheim. You also need a Prayer level of 77.",
            ),
        ] {
            client.packets();
            let packets = click(engine, &mut client, prayer.0);
            assert_eq!(active(engine, &client), 0, "no scroll read");
            assert!(texts(&packets).join(" ").contains(text), "{level}");
        }
        for (name, prayer, level) in [
            ("prayer_rapid_renewal_unlocked", RAPID_RENEWAL, 65),
            ("prayer_rigour_unlocked", RIGOUR, 74),
            ("prayer_augury_unlocked", AUGURY, 77),
        ] {
            set_varp(engine, &client, name, 1);
            set_level(engine, &client, PRAYER, level - 1);
            click(engine, &mut client, prayer.0);
            assert_eq!(active(engine, &client), 0, "Prayer {} is short", level - 1);
            set_level(engine, &client, PRAYER, level);
            let packets = click(engine, &mut client, prayer.0);
            assert_eq!(active(engine, &client), 1 << prayer.1);
            // None has a synth the cache names, so none is played.
            assert!(synths(&packets).is_empty(), "{:?}", synths(&packets));
            click(engine, &mut client, prayer.0);
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Reading a scroll makes it disappear and unlocks its prayer (wiki Scroll of
/// renewal, rev 552599, with its message).
#[cfg(since_647)]
#[test]
fn reading_a_prayer_scroll_unlocks_its_prayer() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "reader", 99);
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        for (scroll, flag, prayer) in [
            (
                "rand_reward_rapid_renewal_unlocker",
                "prayer_rapid_renewal_unlocked",
                RAPID_RENEWAL,
            ),
            (
                "rand_artifact_scroll_of_rigour",
                "prayer_rigour_unlocked",
                RIGOUR,
            ),
            (
                "rand_reward_augury_unlocker",
                "prayer_augury_unlocked",
                AUGURY,
            ),
        ] {
            let obj = engine.cache.objs.get_by_debugname(scroll).unwrap().id;
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .invs
                .get_mut(&inv)
                .unwrap()
                .set(0, obj, 1);
            assert_eq!(varp(engine, &client, flag), 0);
            client.packets();
            client.if_button(1, BACKPACK, 0, obj);
            engine.cycle();
            engine.cycle();
            let said = HarnessClient::game_messages(&client.packets());
            assert_eq!(varp(engine, &client, flag), 1, "{scroll}");
            assert!(
                engine
                    .harness_player(client.pid)
                    .unwrap()
                    .invs
                    .get(&inv)
                    .unwrap()
                    .get(0)
                    .is_none(),
                "the scroll disappears"
            );
            // Only the Scroll of renewal's message is sourced (wiki rev 552599).
            if scroll == "rand_reward_rapid_renewal_unlocker" {
                assert_eq!(
                    said,
                    [(
                        0,
                        "The secret is yours! You read the scroll and unlock the ability to use the Rapid Renewal prayer."
                            .to_string()
                    )]
                );
            } else {
                assert!(said.is_empty(), "no sourced message: {said:?}");
            }
            click(engine, &mut client, prayer.0);
            assert_eq!(active(engine, &client), 1 << prayer.1);
            click(engine, &mut client, prayer.0);
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Rigour (+20% Ranged, +25% Defence) and Augury (+20% Magic, +25% Defence),
/// clientscript 1709's stat adjustments: the Ranged and Magic attack rolls,
/// the magic defence roll, which the magic level feeds, and the defence rolls.
#[cfg(since_647)]
#[test]
fn rigour_and_augury_raise_ranged_magic_and_defence() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "rigour", 99);
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        if let Some(worn) = engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&worn)
        {
            worn.clear();
        }
        for stat in [DEFENCE, RANGED, MAGIC] {
            set_level(engine, &client, stat, 99);
        }
        set_varp(engine, &client, "prayer_rigour_unlocked", 1);
        set_varp(engine, &client, "prayer_augury_unlocked", 1);
        click(engine, &mut client, PROTECT_ITEMS.0);
        let ranged = varp(engine, &client, "com_rangeattack");
        let magic = varp(engine, &client, "com_magicattack");
        let magic_def = varp(engine, &client, "com_magicdef");
        let defence = varp(engine, &client, "com_rangedef");

        click(engine, &mut client, RIGOUR.0);
        assert_eq!(
            varp(engine, &client, "com_rangeattack") - ranged,
            (99 * 120 / 100 - 99) * 64
        );
        assert_eq!(varp(engine, &client, "com_magicattack"), magic);
        assert_eq!(
            varp(engine, &client, "com_rangedef") - defence,
            (99 * 125 / 100 - 99) * 64
        );

        click(engine, &mut client, AUGURY.0);
        assert_eq!(
            varp(engine, &client, "com_rangeattack"),
            ranged,
            "Rigour is out"
        );
        assert_eq!(
            varp(engine, &client, "com_magicattack") - magic,
            (99 * 120 / 100 - 99) * 64
        );
        assert_eq!(
            varp(engine, &client, "com_rangedef") - defence,
            (99 * 125 / 100 - 99) * 64
        );
        assert!(varp(engine, &client, "com_magicdef") > magic_def);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// Ticks between two life points coming back, with `prayer` on (or none).
#[cfg(since_647)]
fn regen_ticks(engine: &mut Engine, client: &mut HarnessClient, slot: Option<u16>) -> u32 {
    if let Some(slot) = slot {
        click(engine, client, slot);
    }
    life::set(engine.harness_player_mut(client.pid).unwrap(), 30);
    let mut gaps = Vec::new();
    let mut last = 30;
    let mut since = 0;
    for _ in 0..200 {
        engine.cycle();
        since += 1;
        let now = life::get(engine, client.pid);
        if now > last {
            gaps.push(since);
            since = 0;
            last = now;
        }
        if gaps.len() == 3 {
            break;
        }
    }
    // The first gap runs from a set timer of any phase: take the last two.
    assert_eq!(gaps[1], gaps[2], "{gaps:?}");
    gaps[2]
}

/// Life points come back one per 10 ticks (stat.rs2); Rapid Heal doubles the
/// rate and Rapid Renewal makes it five times (wiki Prayer rev 547940), and
/// putting either out goes back to 10. (289's Rapid Heal set 50 and 100 ticks
/// on 289's 100-tick regeneration.)
#[cfg(since_647)]
#[test]
fn rapid_heal_and_rapid_renewal_set_the_life_point_rate() {
    runner::on_loaded_engine(|engine| {
        let mut client = prayer_player(engine, "regen", 99);
        set_level(engine, &client, 3, 20);
        set_varp(engine, &client, "prayer_rapid_renewal_unlocked", 1);
        assert_eq!(regen_ticks(engine, &mut client, None), 10);
        assert_eq!(regen_ticks(engine, &mut client, Some(9)), 5);
        assert_eq!(regen_ticks(engine, &mut client, Some(RAPID_RENEWAL.0)), 2);
        click(engine, &mut client, RAPID_RENEWAL.0);
        assert_eq!(
            regen_ticks(engine, &mut client, None),
            5,
            "Rapid Heal again"
        );
        click(engine, &mut client, 9);
        assert_eq!(regen_ticks(engine, &mut client, None), 10);
        assert!(engine.script_errors.take().is_empty());
    });
}

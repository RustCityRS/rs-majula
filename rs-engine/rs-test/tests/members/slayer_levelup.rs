//! Slayer's level-up and stats-tab guide at 2011 (647) and 742.
//!
//! 289 has no Slayer, so before this a Slayer level opened no box and the stats tab's Slayer
//! said "TODO.". Each value comes from the cache (both revisions have the same):
//! - the box's title: enum 1477's "You've just advanced a Slayer level!" (menu index 20), with
//!   the other rows' "Congratulations! " before it;
//! - the flash: varbit 4751, bit 19 of varp 1179 (`skill_stat_flash`), which clientscript 970
//!   reads for `stats:lvl_icon_slayer`; the box's icon is the stat's menu index 20 (enum 681);
//! - the jingles: cache jingles 61 and 62, `advance slayer` and `advance slayer2`, the second
//!   from level 50 as every stat's;
//! - the guide: `stats:slayer_button` opens the level-up details once while the stat flashes,
//!   then 2011's guide (499) at varp 965 = 20, which the client fills from clientscript
//!   `skill_advance_guide_entry_slayer`.

#![cfg(since_647)]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::com;
use rs_test::runner;
use rs_test::server;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

/// `slayer` in pack/stat.pack.
const SLAYER: usize = 18;
/// 83 xp, level 2, in the engine's tenths.
const LEVEL_2_XP: i32 = 830;
/// Levels 49 and 50, in the engine's tenths.
const LEVEL_49_XP: i32 = 922_240;
const LEVEL_50_XP: i32 = 1_013_330;
const LEVELUP: u16 = 740;
const LEVELUP_DETAILS: u16 = 741;
const SKILL_GUIDE: u16 = 499;
const SKILL_STAT_FLASH: u16 = 1179;
const LEVEL_UP_DETAILS: u16 = 1230;
const SKILL_GUIDE_VARP: u16 = 965;
/// Slayer's index in 2011's skill menu (enum 681).
const MENU_INDEX: i32 = 20;
/// Slayer's bit of `skill_stat_flash` (varbit 4751).
const FLASH_BIT: i32 = 19;
/// `advance slayer` and `advance slayer2`.
const ADVANCE_SLAYER: u16 = 61;
const ADVANCE_SLAYER2: u16 = 62;

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

fn is_open(engine: &Engine, client: &HarnessClient, iface: u16) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface)
}

/// Clicks `com` as the client writes it (IF_BUTTON1); the game messages said meanwhile.
fn click(engine: &mut Engine, client: &mut HarnessClient, com: i32) -> Vec<String> {
    client.if_button(1, com, 0xFFFF, TypeId::NULL);
    let mut said = Vec::new();
    for _ in 0..2 {
        engine.cycle();
        said.extend(
            HarnessClient::game_messages(&client.packets())
                .into_iter()
                .map(|(_, t)| t),
        );
    }
    said
}

/// What the next three ticks send: the components' texts, the game messages and the jingles.
type Sent = (Vec<(i32, String)>, Vec<String>, Vec<u16>);

fn three_ticks(engine: &mut Engine, client: &mut HarnessClient) -> Sent {
    let (mut texts, mut said, mut played) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..3 {
        engine.cycle();
        let packets = client.packets();
        texts.extend(server::settexts(&packets));
        said.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
        played.extend(server::jingles(&packets));
    }
    (texts, said, played)
}

fn continue_box(engine: &mut Engine, client: &mut HarnessClient) {
    client.resume_pausebutton(com("interface_740:close"), 0xFFFF);
    for _ in 0..2 {
        engine.cycle();
    }
    client.packets();
}

#[test]
fn a_slayer_level_opens_the_box_flashes_the_stat_and_opens_its_guide() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("slayerlvl").expect("login");
        engine.cycle();
        client.packets();

        engine.harness_add_xp(client.pid, SLAYER, LEVEL_2_XP);
        let (texts, said, played) = three_ticks(engine, &mut client);
        assert!(
            is_open(engine, &client, LEVELUP),
            "the level-up box; said {said:?}"
        );
        let text = |com: u32| {
            texts
                .iter()
                .find(|(c, _)| *c as u32 == (LEVELUP as u32) << 16 | com)
                .map(|(_, t)| t.as_str())
        };
        assert_eq!(
            text(0),
            Some("Congratulations! You've just advanced a Slayer level!")
        );
        assert_eq!(text(1), Some("You have now reached level 2!"));
        assert_eq!(
            said,
            ["You've just advanced a Slayer level! You have reached level 2."]
        );
        assert_eq!(played, [ADVANCE_SLAYER]);
        assert_eq!(
            varp(engine, &client, SKILL_STAT_FLASH),
            1 << FLASH_BIT | MENU_INDEX << 26,
            "Slayer's flash bit and its icon"
        );
        continue_box(engine, &mut client);
        assert!(!is_open(engine, &client, LEVELUP), "the box closes");

        // The flashing stat opens its level-up details once, then its guide.
        let said = click(engine, &mut client, com("stats:slayer_button"));
        assert!(
            is_open(engine, &client, LEVELUP_DETAILS),
            "lvl_scroll; said {said:?}"
        );
        assert_eq!(varp(engine, &client, LEVEL_UP_DETAILS), MENU_INDEX * 8);
        assert_eq!(
            varp(engine, &client, SKILL_STAT_FLASH) & 1 << FLASH_BIT,
            0,
            "the flash stops"
        );
        let said = click(engine, &mut client, com("stats:slayer_button"));
        assert!(
            is_open(engine, &client, SKILL_GUIDE),
            "skill_guide_v2; said {said:?}"
        );
        assert_eq!(varp(engine, &client, SKILL_GUIDE_VARP), MENU_INDEX);
        assert!(engine.script_errors.take().is_empty());
    });
}

#[test]
fn from_level_50_a_slayer_level_plays_the_second_jingle() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("slayer50").expect("login");
        engine.cycle();
        client.packets();

        engine.harness_add_xp(client.pid, SLAYER, LEVEL_49_XP);
        let (_, said, played) = three_ticks(engine, &mut client);
        assert_eq!(played, [ADVANCE_SLAYER], "level 49; said {said:?}");
        continue_box(engine, &mut client);

        engine.harness_add_xp(client.pid, SLAYER, LEVEL_50_XP - LEVEL_49_XP);
        let (_, said, played) = three_ticks(engine, &mut client);
        assert_eq!(
            said,
            ["You've just advanced a Slayer level! You have reached level 50."]
        );
        assert_eq!(played, [ADVANCE_SLAYER2]);
        assert!(engine.script_errors.take().is_empty());
    });
}

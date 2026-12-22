//! The Duel Arena's challenge, setup, confirm and start on 2011's screens.
//!
//! "Challenge" (op1) on a player in the challenge area opens 2011's type
//! screen (duel2_select_type, 640); "Challenge!" there sends the request, which
//! 2011's client takes as chat type 101 ("Accept challenge"). The other's
//! "Challenge" back opens the setup screen for both: interface_637 for a
//! friendly duel, interface_631 beside duel2_side (628) for a staked one. Their
//! rules are dueloptions' bits, which 2011's client draws itself. Accepting
//! twice goes to the confirm screens (interface_639 and interface_626) and
//! accepting those takes both into an arena, where a 3-2-1 countdown ends in
//! "FIGHT!".
//!
//! A fight ends in 2011's win screens (interface_633 for a friendly duel,
//! interface_634 with the spoils for a staked one) for the one who stands, and
//! the lobby for both; a trapdoor's Forfeit and a logout mid-fight end it for
//! the one who leaves; the scoreboard (632) lists the fight.
//! An IF_BUTTON{n} is `p4(com) p2_alt3(obj) p2_alt1(slot)`.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::{BACKPACK, com};
use rs_test::runner;
use rs_test::server;
use rs_util::Pid;
use rs_util::base37::to_screen_name;
use rs_ver::TypeId;
use rs_vm::subject::ScriptSubject;

const SELECT_TYPE: u16 = 640;
const FRIENDLY: u16 = 637;
const STAKED: u16 = 631;
const SIDE: u16 = 628;
const FRIENDLY_CONFIRM: u16 = 639;
const STAKED_CONFIRM: u16 = 626;

const VARP_TYPE: u16 = 283;
const VARP_STATUS: u16 = 285;
const VARP_OPTIONS: u16 = 286;

const STATUS_RECEIVED: i32 = 1;
const STATUS_ACCEPT: i32 = 3;
const STATUS_START: i32 = 6;

const INV: u16 = 93;
const WORN: u16 = 94;
const DUELOFFER: u16 = 134;

/// What a client was sent: `(opcode, payload)`.
type Packets = Vec<(u16, Vec<u8>)>;

/// The lobby (0_52_51_27_3 to 0_52_51_51_15): the challenge area.
const LOBBY: ((u16, u16), (u16, u16)) = ((3355, 3267), (3379, 3279));

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn ticks(
    engine: &mut Engine,
    a: &mut HarnessClient,
    b: &mut HarnessClient,
    n: usize,
) -> (Packets, Packets) {
    let (mut pa, mut pb) = (Vec::new(), Vec::new());
    for _ in 0..n {
        engine.cycle();
        pa.extend(a.packets());
        pb.extend(b.packets());
    }
    (pa, pb)
}

fn messages(packets: &[(u16, Vec<u8>)]) -> Vec<(i32, Option<String>, String)> {
    server::messages(packets)
}

fn said(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    messages(packets).into_iter().map(|m| m.2).collect()
}

fn varp(engine: &Engine, pid: Pid, varp: u16) -> i32 {
    engine.harness_player(pid).unwrap().vars.get(varp).as_int()
}

/// Varbit 4157, varp 283's bits 26-29.
fn duel_type(engine: &Engine, pid: Pid) -> i32 {
    (varp(engine, pid, VARP_TYPE) >> 26) & 0xF
}

fn open(engine: &Engine, pid: Pid, iface: u16) -> bool {
    engine.harness_player(pid).unwrap().is_interface_open(iface)
}

fn count(engine: &Engine, pid: Pid, inv: u16, obj: u16) -> i32 {
    let Some(inv) = engine
        .harness_player(pid)
        .unwrap()
        .invs
        .get(&TypeId::new(inv))
    else {
        return 0;
    };
    (0..inv.capacity as u16)
        .filter_map(|s| inv.get(s))
        .filter(|i| i.obj == TypeId::new(obj))
        .map(|i| i.num as i32)
        .sum()
}

fn put(engine: &mut Engine, pid: Pid, inv: u16, slot: u16, obj: u16, number: u32) {
    engine
        .harness_player_mut(pid)
        .unwrap()
        .invs
        .get_mut(&TypeId::new(inv))
        .unwrap()
        .set(slot, TypeId::new(obj), number);
}

fn button(client: &mut HarnessClient, op: u8, com: i32, obj: u16, slot: u16) {
    let op = if matches!(op, 1..=5 | 9) { op } else { 10 };
    client.if_button(op, com, slot, TypeId::new(obj));
}

fn press(client: &mut HarnessClient, name: &str) {
    button(client, 1, com(name), 0xFFFF, 0xFFFF);
}

fn in_arena(engine: &Engine, pid: Pid) -> bool {
    let c = engine.harness_player(pid).unwrap().pathing.coord;
    (3333..=3388).contains(&c.x()) && (3206..=3258).contains(&c.z())
}

/// Two players side by side in the lobby.
fn duelists(engine: &mut Engine) -> (HarnessClient, HarnessClient) {
    engine.harness_reset();
    let a = engine.harness_login_returning("duelist_a").expect("login");
    let b = engine.harness_login_returning("duelist_b").expect("login");
    let ((x0, z0), (x1, z1)) = LOBBY;
    let (x, z) = (x0..x1)
        .flat_map(|x| (z0..z1).map(move |z| (x, z)))
        .find(|&(x, z)| {
            [(0, 0), (1, 0)]
                .iter()
                .all(|&(dx, dz)| !rsmod::is_flagged(x + dx, z + dz, 0, 0x100 | 0x200000))
        })
        .expect("a walkable pair in the lobby");
    engine.harness_telejump(a.pid, x, 0, z);
    engine.harness_telejump(b.pid, x + 1, 0, z);
    (a, b)
}

/// A challenges B, choosing `kind` (1 friendly, 2 staked) on the type screen.
fn challenge(
    engine: &mut Engine,
    a: &mut HarnessClient,
    b: &mut HarnessClient,
    kind: &str,
) -> (Packets, Packets) {
    ticks(engine, a, b, 2);
    a.op_player(1, b.pid);
    ticks(engine, a, b, 3);
    press(a, kind);
    ticks(engine, a, b, 1);
    press(a, "duel2_select_type:to_options");
    ticks(engine, a, b, 2)
}

/// B challenges back: both setup screens open.
fn answer(engine: &mut Engine, a: &mut HarnessClient, b: &mut HarnessClient) -> (Packets, Packets) {
    b.op_player(1, a.pid);
    ticks(engine, a, b, 3)
}

#[test]
fn challenge_opens_the_type_screen_and_sends_a_request_of_type_101() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        engine.harness_player_mut(a.pid).unwrap().display_name = Some("Challenger".into());
        ticks(engine, &mut a, &mut b, 2);
        a.op_player(1, b.pid);
        ticks(engine, &mut a, &mut b, 3);
        assert!(open(engine, a.pid, SELECT_TYPE), "2011's type screen");
        assert!(!open(engine, b.pid, FRIENDLY), "nothing is sent yet");
        // "Challenge!" before a type is picked sends nothing.
        press(&mut a, "duel2_select_type:to_options");
        let (pa, pb) = ticks(engine, &mut a, &mut b, 2);
        assert!(open(engine, a.pid, SELECT_TYPE));
        assert!(messages(&pb).is_empty(), "sent {:?}", messages(&pb));
        assert!(!said(&pa).contains(&"Sending duel offer...".to_string()));

        press(&mut a, "duel2_select_type:staked_duel2");
        ticks(engine, &mut a, &mut b, 1);
        assert_eq!(duel_type(engine, a.pid), 2, "the radio button");
        press(&mut a, "duel2_select_type:friendly_duel");
        ticks(engine, &mut a, &mut b, 1);
        assert_eq!(duel_type(engine, a.pid), 1, "the label picks it too");
        press(&mut a, "duel2_select_type:to_options");
        let (pa, pb) = ticks(engine, &mut a, &mut b, 2);
        assert!(!open(engine, a.pid, SELECT_TYPE));
        assert!(
            said(&pa).contains(&"Sending duel offer...".to_string()),
            "the challenger's chat; sent {:?}",
            messages(&pa)
        );
        assert!(
            messages(&pb).contains(&(
                101,
                Some("Challenger".to_string()),
                "wishes to duel with you.".into()
            )),
            "a type-101 request from the challenger; sent {:?}",
            messages(&pb)
        );
        assert_eq!(varp(engine, b.pid, VARP_STATUS), STATUS_RECEIVED);
        assert!(!open(engine, b.pid, FRIENDLY));
    });
}

#[test]
fn challenging_back_opens_the_friendly_screen_for_both() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        challenge(engine, &mut a, &mut b, "duel2_select_type:friendly_duel");
        let (pa, pb) = answer(engine, &mut a, &mut b);
        for (pid, who) in [(a.pid, "challenger"), (b.pid, "accepter")] {
            assert!(open(engine, pid, FRIENDLY), "{who}: friendly setup");
            assert!(!open(engine, pid, SIDE), "{who}: no stake, no backpack");
            assert_eq!(duel_type(engine, pid), 1, "{who} has the challenger's type");
        }
        let names = |p: &Packets| -> Vec<String> {
            server::varcstrs(p).into_iter().map(|(_, v)| v).collect()
        };
        assert!(names(&pb).contains(&to_screen_name("duelist_a")));
        assert!(names(&pa).contains(&to_screen_name("duelist_b")));
        let level = |p: &Packets| -> Vec<String> {
            server::settexts(p).into_iter().map(|(_, t)| t).collect()
        };
        assert!(level(&pa).contains(&"3".to_string()), "their combat level");
    });
}

#[test]
fn a_staked_duel_opens_the_stake_screen_and_the_backpack() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        challenge(engine, &mut a, &mut b, "duel2_select_type:staked_duel");
        let (pa, _) = answer(engine, &mut a, &mut b);
        for pid in [a.pid, b.pid] {
            assert!(open(engine, pid, STAKED));
            assert!(open(engine, pid, SIDE), "the backpack beside it");
        }
        let ran: Vec<i32> = server::scripts(&pa).into_iter().map(|(s, _)| s).collect();
        assert!(ran.contains(&150), "the backpack's grid (150); ran {ran:?}");
    });
}

#[test]
fn a_rule_toggled_by_either_reaches_both_and_takes_acceptance_back() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        challenge(engine, &mut a, &mut b, "duel2_select_type:friendly_duel");
        answer(engine, &mut a, &mut b);
        assert_eq!(varp(engine, a.pid, VARP_OPTIONS), 0);
        press(&mut a, "interface_637:no_food");
        ticks(engine, &mut a, &mut b, 1);
        for pid in [a.pid, b.pid] {
            assert_eq!(varp(engine, pid, VARP_OPTIONS), 1 << 8, "No Food, bit 8");
        }
        press(&mut b, "interface_637:funweapons");
        let (_, pb) = ticks(engine, &mut a, &mut b, 1);
        assert_eq!(
            varp(engine, b.pid, VARP_OPTIONS),
            1 << 8,
            "Fun Weapons needs a fun weapon in hand"
        );
        assert!(
            said(&pb).contains(&"You need to be wielding a fun weapon for this setting.".into()),
            "sent {:?}",
            messages(&pb)
        );
        press(&mut b, "interface_637:no_melee");
        press(&mut b, "interface_637:no_forfeit");
        ticks(engine, &mut a, &mut b, 1);
        assert_eq!(
            varp(engine, a.pid, VARP_OPTIONS),
            (1 << 8) | (1 << 5),
            "No Melee, and No Forfeit refused beside it"
        );
        // A worn slot: bit 14 + wearpos (the head).
        press(&mut a, "interface_637:slot0");
        ticks(engine, &mut a, &mut b, 1);
        assert_eq!(
            varp(engine, b.pid, VARP_OPTIONS),
            (1 << 8) | (1 << 5) | (1 << 14)
        );
        // A accepts, then B changes a rule: A's acceptance is gone.
        press(&mut a, "interface_637:duel_acceptlayer");
        ticks(engine, &mut a, &mut b, 1);
        assert_eq!(varp(engine, a.pid, VARP_STATUS), 2, "pending");
        press(&mut b, "interface_637:no_prayer");
        ticks(engine, &mut a, &mut b, 1);
        assert_eq!(varp(engine, a.pid, VARP_STATUS), 0);
    });
}

#[test]
fn declining_closes_both_and_gives_the_stake_back() {
    runner::on_loaded_engine(|engine| {
        let coins = obj(engine, "coins");
        let (mut a, mut b) = duelists(engine);
        put(engine, a.pid, INV, 0, coins.g2(), 1000);
        challenge(engine, &mut a, &mut b, "duel2_select_type:staked_duel");
        answer(engine, &mut a, &mut b);
        button(&mut a, 4, com("duel2_side:side_lay"), coins.g2(), 0);
        ticks(engine, &mut a, &mut b, 1);
        assert_eq!(
            count(engine, a.pid, DUELOFFER, coins.g2()),
            1000,
            "Stake All"
        );
        assert_eq!(count(engine, a.pid, INV, coins.g2()), 0);
        button(&mut a, 2, com("duel2_side:side_lay"), coins.g2(), 0);
        press(&mut b, "interface_631:com_51");
        let (pa, _) = ticks(engine, &mut a, &mut b, 2);
        assert_eq!(count(engine, a.pid, INV, coins.g2()), 1000, "back");
        assert_eq!(count(engine, a.pid, DUELOFFER, coins.g2()), 0);
        for pid in [a.pid, b.pid] {
            assert!(!open(engine, pid, STAKED));
            assert!(!open(engine, pid, SIDE));
        }
        assert!(
            said(&pa).contains(&"Other player declined stake and duel options.".into()),
            "sent {:?}",
            messages(&pa)
        );
    });
}

#[test]
fn a_stake_moves_across_the_screens_and_both_go_to_the_arena() {
    runner::on_loaded_engine(|engine| {
        let coins = obj(engine, "coins");
        let bones = obj(engine, "bones");
        let (mut a, mut b) = duelists(engine);
        put(engine, a.pid, INV, 0, coins.g2(), 1000);
        put(engine, b.pid, INV, 0, bones.g2(), 1);
        challenge(engine, &mut a, &mut b, "duel2_select_type:staked_duel");
        answer(engine, &mut a, &mut b);
        button(&mut a, 3, com("duel2_side:side_lay"), coins.g2(), 0);
        button(&mut b, 1, com("duel2_side:side_lay"), bones.g2(), 0);
        ticks(engine, &mut a, &mut b, 1);
        assert_eq!(count(engine, a.pid, DUELOFFER, coins.g2()), 10);
        assert_eq!(count(engine, b.pid, DUELOFFER, bones.g2()), 1);
        // Both accept: the confirm screens, with the stakes kept.
        press(&mut a, "interface_631:duel_acceptlayer");
        ticks(engine, &mut a, &mut b, 1);
        assert!(open(engine, a.pid, STAKED), "still waiting");
        press(&mut b, "interface_631:duel_acceptlayer");
        ticks(engine, &mut a, &mut b, 2);
        for pid in [a.pid, b.pid] {
            assert!(open(engine, pid, STAKED_CONFIRM), "the staked confirm");
            assert!(!open(engine, pid, STAKED));
            assert_eq!(varp(engine, pid, VARP_STATUS), STATUS_ACCEPT);
        }
        assert_eq!(count(engine, a.pid, DUELOFFER, coins.g2()), 10, "kept");
        press(&mut a, "interface_626:accept");
        ticks(engine, &mut a, &mut b, 1);
        assert!(open(engine, a.pid, STAKED_CONFIRM));
        press(&mut b, "interface_626:accept");
        let (pa, _) = ticks(engine, &mut a, &mut b, 2);
        assert!(
            said(&pa).contains(&"Accepted stake and duel options.".into()),
            "sent {:?}",
            messages(&pa)
        );
        // Taken into an arena at once; the 3, 2, 1 countdown comes before the
        // fight starts.
        ticks(engine, &mut a, &mut b, 1);
        for pid in [a.pid, b.pid] {
            assert!(in_arena(engine, pid), "taken into an arena");
            assert_ne!(
                varp(engine, pid, VARP_STATUS),
                STATUS_START,
                "counting down"
            );
        }
        for _ in 0..12 {
            ticks(engine, &mut a, &mut b, 1);
        }
        for pid in [a.pid, b.pid] {
            assert!(in_arena(engine, pid), "taken into an arena");
            assert_eq!(varp(engine, pid, VARP_STATUS), STATUS_START, "fighting");
        }
        assert_eq!(
            count(engine, a.pid, DUELOFFER, coins.g2()),
            10,
            "still staked"
        );
    });
}

#[test]
fn a_locked_slot_is_taken_off_and_stays_off_in_the_arena() {
    runner::on_loaded_engine(|engine| {
        let bronze = obj(engine, "bronze_platebody");
        let (mut a, mut b) = duelists(engine);
        put(engine, a.pid, WORN, 4, bronze.g2(), 1);
        challenge(engine, &mut a, &mut b, "duel2_select_type:friendly_duel");
        answer(engine, &mut a, &mut b);
        press(&mut a, "interface_637:slot4");
        ticks(engine, &mut a, &mut b, 1);
        press(&mut a, "interface_637:duel_acceptlayer");
        press(&mut b, "interface_637:duel_acceptlayer");
        ticks(engine, &mut a, &mut b, 2);
        assert!(
            open(engine, a.pid, FRIENDLY_CONFIRM),
            "the friendly confirm"
        );
        press(&mut a, "interface_639:accept");
        press(&mut b, "interface_639:accept");
        for _ in 0..12 {
            ticks(engine, &mut a, &mut b, 1);
        }
        assert!(in_arena(engine, a.pid));
        assert_eq!(count(engine, a.pid, WORN, bronze.g2()), 0, "taken off");
        assert_eq!(
            count(engine, a.pid, INV, bronze.g2()),
            1,
            "into the backpack"
        );
        // Putting it back on is refused in the arena.
        let slot = (0..28u16)
            .find(|&s| {
                engine
                    .harness_player(a.pid)
                    .unwrap()
                    .invs
                    .get(&TypeId::new(INV))
                    .unwrap()
                    .get(s)
                    .is_some_and(|i| i.obj == bronze)
            })
            .unwrap();
        a.if_button(2, BACKPACK, slot, bronze);
        let (pa, _) = ticks(engine, &mut a, &mut b, 2);
        assert_eq!(count(engine, a.pid, WORN, bronze.g2()), 0, "still off");
        assert!(
            said(&pa).contains(&"You can't equip that during this duel.".into()),
            "sent {:?}",
            messages(&pa)
        );
    });
}

const FRIENDLY_WIN: u16 = 633;
const STAKED_WIN: u16 = 634;
const SCOREBOARD: u16 = 632;

/// Both players through the setup and confirm screens, into a fight: friendly,
/// or staked with `a`'s 10 coins against `b`'s bone.
fn fight(
    engine: &mut Engine,
    a: &mut HarnessClient,
    b: &mut HarnessClient,
    staked: bool,
) -> (u16, u16) {
    let coins = obj(engine, "coins").g2();
    let bones = obj(engine, "bones").g2();
    let (setup, confirm) = if staked {
        put(engine, a.pid, INV, 0, coins, 1000);
        put(engine, b.pid, INV, 0, bones, 1);
        challenge(engine, a, b, "duel2_select_type:staked_duel");
        answer(engine, a, b);
        button(a, 3, com("duel2_side:side_lay"), coins, 0);
        button(b, 1, com("duel2_side:side_lay"), bones, 0);
        ticks(engine, a, b, 1);
        ("interface_631", "interface_626")
    } else {
        challenge(engine, a, b, "duel2_select_type:friendly_duel");
        answer(engine, a, b);
        ("interface_637", "interface_639")
    };
    press(a, &format!("{setup}:duel_acceptlayer"));
    press(b, &format!("{setup}:duel_acceptlayer"));
    ticks(engine, a, b, 2);
    press(a, &format!("{confirm}:accept"));
    press(b, &format!("{confirm}:accept"));
    for _ in 0..14 {
        ticks(engine, a, b, 1);
    }
    for pid in [a.pid, b.pid] {
        assert!(in_arena(engine, pid), "taken into an arena");
        assert_eq!(varp(engine, pid, VARP_STATUS), STATUS_START, "fighting");
    }
    (coins, bones)
}

/// `pid`'s own `script` (a trigger's name), run as if the player did it.
fn run(engine: &mut Engine, pid: Pid, script: &str) {
    let uid = engine.harness_player(pid).unwrap().uid;
    engine
        .run_script_by_name(
            script,
            Some(ScriptSubject::Player(uid)),
            None,
            Some(true),
            Some(true),
            None,
        )
        .unwrap_or_else(|e| panic!("{script}: {e:?}"));
}

#[test]
fn a_friendly_win_shows_the_win_screen_and_both_are_back_in_the_lobby() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        fight(engine, &mut a, &mut b, false);
        run(engine, a.pid, "[queue,player_death]");
        let (pa, pb) = ticks(engine, &mut a, &mut b, 12);
        assert!(open(engine, b.pid, FRIENDLY_WIN), "the winner's screen");
        assert!(!open(engine, a.pid, FRIENDLY_WIN));
        assert!(
            said(&pb)
                .iter()
                .any(|m| m.starts_with("Well done! You have defeated")),
            "sent {:?}",
            messages(&pb)
        );
        assert!(said(&pa).contains(&"Oh dear, you are dead!".into()));
        for pid in [a.pid, b.pid] {
            assert!(!in_arena(engine, pid), "back in the lobby");
            assert_eq!(varp(engine, pid, VARP_STATUS), 0, "reset");
        }
    });
}

#[test]
fn a_staked_win_lists_the_spoils_and_claiming_moves_them_to_the_winner() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        let (coins, bones) = fight(engine, &mut a, &mut b, true);
        run(engine, a.pid, "[queue,player_death]");
        ticks(engine, &mut a, &mut b, 12);
        assert!(open(engine, b.pid, STAKED_WIN), "the spoils screen");
        assert_eq!(count(engine, b.pid, 136, coins), 10, "the spoils");
        assert_eq!(count(engine, b.pid, INV, bones), 1, "own stake back");
        press(&mut b, "interface_634:duel_claim");
        ticks(engine, &mut a, &mut b, 2);
        assert!(!open(engine, b.pid, STAKED_WIN));
        assert_eq!(count(engine, b.pid, INV, coins), 10, "claimed");
        assert_eq!(count(engine, b.pid, 136, coins), 0);
        assert_eq!(count(engine, a.pid, INV, coins), 990, "lost only the stake");
        assert_eq!(count(engine, a.pid, DUELOFFER, coins), 0);
        assert!(!in_arena(engine, a.pid) && !in_arena(engine, b.pid));
    });
}

#[test]
fn the_scoreboard_lists_the_fight_with_both_combat_levels() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        fight(engine, &mut a, &mut b, false);
        run(engine, a.pid, "[queue,player_death]");
        ticks(engine, &mut a, &mut b, 12);
        run(engine, b.pid, "[oploc1,duel_arena_scoreboard]");
        let (_, pb) = ticks(engine, &mut a, &mut b, 2);
        assert!(open(engine, b.pid, SCOREBOARD));
        let lines: Vec<String> = server::varcstrs(&pb).into_iter().map(|(_, s)| s).collect();
        assert!(
            lines
                .iter()
                .any(|l| l.contains("(3) beat") && l.ends_with("(3)")),
            "sent {lines:?}"
        );
    });
}

#[test]
fn forfeiting_through_a_trapdoor_gives_the_win_to_the_other() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        fight(engine, &mut a, &mut b, false);
        run(engine, a.pid, "[oploc1,arena_trapdoor]");
        ticks(engine, &mut a, &mut b, 2);
        a.resume_pausebutton(com("multi2:multi2a"), 0xFFFF);
        let (_, pb) = ticks(engine, &mut a, &mut b, 10);
        assert!(open(engine, b.pid, FRIENDLY_WIN), "the other wins");
        assert!(
            said(&pb).iter().any(|m| m.ends_with("resigned!")),
            "sent {:?}",
            messages(&pb)
        );
        assert!(!in_arena(engine, a.pid) && !in_arena(engine, b.pid));
    });
}

#[test]
fn logging_out_mid_fight_forfeits_the_stake_to_the_other() {
    runner::on_loaded_engine(|engine| {
        let (mut a, mut b) = duelists(engine);
        let (coins, _) = fight(engine, &mut a, &mut b, true);
        engine
            .harness_player_mut(a.pid)
            .unwrap()
            .logout_idle_requested = true;
        let (_, pb) = ticks(engine, &mut a, &mut b, 12);
        assert!(open(engine, b.pid, STAKED_WIN), "the other wins");
        assert!(
            said(&pb).iter().any(|m| m.ends_with("resigned!")),
            "sent {:?}",
            messages(&pb)
        );
        assert_eq!(count(engine, b.pid, 136, coins), 10, "the stake");
        assert!(!in_arena(engine, b.pid));
    });
}

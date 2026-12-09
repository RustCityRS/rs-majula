//! 289's bank on 2011's: bank_v2_main (762) and bank_v2_side (763).
//!
//! 289's bank opens on 2011's interfaces: the bank (inv 95, 289's) is
//! bank_v2_main's com93 and the backpack beside it bank_v2_side's com0. 2011's
//! client sends an item's ops only for slots the server enables (IF_SETEVENTS)
//! and lays the bank out itself (clientscript 1465). 289's withdraw ops 1-5
//! (1, 5, 10, All, X) are 2011's 1, 2, 3, 6 and 5; 2011 adds Withdraw-<last X>
//! (op4, varp 1249) and All but one (op7), and asks for X with clientscript 108.
//! A booth's Use-quickly opens it; 2011's booths are reached from two sides
//! (their forceapproach 10), which the server now keeps as the client does.
//! A backpack or bank op is IF_BUTTON{n}: `p4(com) p2_alt3(obj) p2_alt1(slot)`;
//! RESUME_P_COUNTDIALOG is `p4(number)`.

#![cfg(since_530)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
#[cfg(since_647)]
use rs_protocol::network::game::server_prot::ServerProt;
use rs_test::names::com;
use rs_test::runner;
use rs_test::server;
use rs_ver::TypeId;

const BANK: u16 = 762;
const SIDE: u16 = 763;
/// The bank's last slot: 496 slots before 647, 516 from.
#[cfg(before_647)]
const BANK_LAST_SLOT: u16 = 495;
#[cfg(since_647)]
const BANK_LAST_SLOT: u16 = 515;
/// Lumbridge castle's top-floor bank: a 2011 booth (36786, forceapproach 10).
const BOOTH: (u16, u8, u16, u16) = (36786, 2, 3208, 3221);
/// 289's bankcert (2011's note mode) and 2011's last X.
const BANKCERT: u16 = 115;
const LAST_AMOUNT: u16 = 1249;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id
}

fn ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<(u16, Vec<u8>)> {
    let mut packets = Vec::new();
    for _ in 0..n {
        engine.cycle();
        packets.extend(client.packets());
    }
    packets
}

fn bank_inv() -> i32 {
    com("bank_v2_main:bank_v2_inv")
}

fn side_inv() -> i32 {
    com("bank_v2_side:inventory_layer")
}

fn note_mode() -> i32 {
    com("bank_v2_main:bank_cert_button")
}

/// The clientscripts RUNCLIENTSCRIPT ran.
fn scripts(packets: &[(u16, Vec<u8>)]) -> Vec<i32> {
    server::scripts(packets)
        .into_iter()
        .map(|(s, _)| s)
        .collect()
}

fn count(engine: &Engine, pid: u16, inv: &str, obj: u16) -> i32 {
    let id = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let inv = engine.harness_player(pid).unwrap().invs.get(&id).unwrap();
    (0..inv.capacity as u16)
        .filter_map(|s| inv.get(s))
        .filter(|i| i.obj == TypeId::new(obj))
        .map(|i| i.num as i32)
        .sum()
}

/// The backpack slot holding `obj`.
fn slot_of(engine: &Engine, pid: u16, obj: u16) -> u16 {
    let id = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let inv = engine.harness_player(pid).unwrap().invs.get(&id).unwrap();
    (0..inv.capacity as u16)
        .find(|&s| inv.get(s).is_some_and(|i| i.obj == TypeId::new(obj)))
        .expect("in the backpack")
}

fn button(client: &mut HarnessClient, op: u8, com: i32, obj: u16, slot: u16) {
    let op = if op <= 7 { op } else { 10 };
    client.if_button(op, com, slot, TypeId::new(obj));
}

/// A logged-in player.
fn banker(engine: &mut Engine, name: &str) -> HarnessClient {
    engine.harness_reset();
    let client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    client
}

/// Puts `items` in the open bank (which opening it made), one to a slot.
fn fill_bank(engine: &mut Engine, client: &mut HarnessClient, items: &[(&str, i32)]) {
    let objs: Vec<(TypeId, i32)> = items.iter().map(|&(n, c)| (obj(engine, n), c)).collect();
    let id = engine.cache.invs.get_by_debugname("bank").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let inv = player
        .invs
        .get_mut(&id)
        .expect("the bank, made when it opened");
    for (slot, (o, c)) in objs.into_iter().enumerate() {
        inv.set(slot as u16, o, c as u32);
    }
    ticks(engine, client, 1);
}

/// Uses the booth's `op` from each of its sides in turn until the bank opens.
fn use_booth(engine: &mut Engine, client: &mut HarnessClient, op: u8) -> Vec<(u16, Vec<u8>)> {
    let (loc, y, x, z) = BOOTH;
    let mut packets = Vec::new();
    for (dx, dz) in [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)] {
        engine.harness_telejump(
            client.pid,
            (x as i32 + dx) as u16,
            y,
            (z as i32 + dz) as u16,
        );
        ticks(engine, client, 2);
        if op == 2 {
            client.op_loc(2, x, z, TypeId::from_int(loc as i32));
        } else {
            client.op_loc(1, x, z, TypeId::from_int(loc as i32));
        }
        packets = ticks(engine, client, 4);
        let player = engine.harness_player(client.pid).unwrap();
        if player.is_interface_open(BANK) || player.is_interface_open(241) {
            break;
        }
    }
    packets
}

#[test]
fn a_booth_s_use_quickly_opens_2011s_bank() {
    runner::on_loaded_engine(|engine| {
        let mut client = banker(engine, "booth");
        let packets = use_booth(engine, &mut client, 2);
        fill_bank(engine, &mut client, &[("coins", 1000)]);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.is_interface_open(BANK), "2011's bank");
        assert!(player.is_interface_open(SIDE), "and the backpack beside it");
        let sent: Vec<i32> = server::invs(&packets).iter().map(|i| i.inv).collect();
        assert!(sent.contains(&95), "the bank's inventory; sent {sent:?}");
        let ev = server::events(&packets);
        assert!(
            ev.iter()
                .any(|&(c, f, t, _)| c == bank_inv() && f == 0 && t == BANK_LAST_SLOT),
            "the bank's slots enabled; sent {ev:?}"
        );
        assert!(
            ev.iter()
                .any(|&(c, f, t, _)| c == side_inv() && f == 0 && t == 27),
            "the backpack's slots enabled; sent {ev:?}"
        );
        // 530 counts the slots in script (bank_spaces_used).
        #[cfg(since_647)]
        assert!(
            scripts(&packets).contains(&1465),
            "2011's bank layout script"
        );
    });
}

#[test]
fn withdraw_and_deposit_take_289s_amounts_on_2011s_ops() {
    runner::on_loaded_engine(|engine| {
        let coins = obj(engine, "coins");
        let mut client = banker(engine, "teller");
        use_booth(engine, &mut client, 2);
        fill_bank(engine, &mut client, &[("coins", 1000)]);
        let pid = client.pid;
        // Withdraw-1, -5, -10.
        for (op, n) in [(1, 1), (2, 5), (3, 10)] {
            button(&mut client, op, bank_inv(), coins.g2(), 0);
            ticks(engine, &mut client, 1);
            assert_eq!(
                count(engine, pid, "inv", coins.g2()),
                [0, 1, 6, 16][op as usize],
                "Withdraw-{n}"
            );
        }
        // Deposit-All of the backpack's coins.
        let slot = slot_of(engine, pid, coins.g2());
        button(&mut client, 6, side_inv(), coins.g2(), slot);
        ticks(engine, &mut client, 1);
        assert_eq!(count(engine, pid, "inv", coins.g2()), 0, "Deposit-All");
        assert_eq!(count(engine, pid, "bank", coins.g2()), 1000);
        // 2011's Withdraw-All but one, then Withdraw-All.
        button(&mut client, 7, bank_inv(), coins.g2(), 0);
        ticks(engine, &mut client, 1);
        assert_eq!(count(engine, pid, "inv", coins.g2()), 999, "All but one");
        button(&mut client, 6, bank_inv(), coins.g2(), 0);
        ticks(engine, &mut client, 1);
        assert_eq!(count(engine, pid, "inv", coins.g2()), 1000, "All");
    });
}

#[test]
fn withdraw_x_asks_and_withdraw_star_takes_the_same_again() {
    runner::on_loaded_engine(|engine| {
        let coins = obj(engine, "coins");
        let mut client = banker(engine, "xteller");
        use_booth(engine, &mut client, 2);
        fill_bank(engine, &mut client, &[("coins", 1000)]);
        button(&mut client, 5, bank_inv(), coins.g2(), 0);
        let asked = ticks(engine, &mut client, 1);
        assert!(
            scripts(&asked).contains(&108),
            "2011 asks how many (clientscript 108)"
        );
        client.resume_p_countdialog(7);
        ticks(engine, &mut client, 2);
        assert_eq!(
            count(engine, client.pid, "inv", coins.g2()),
            7,
            "Withdraw-X: 7"
        );
        let last = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(LAST_AMOUNT)
            .as_int();
        assert_eq!(last, 7, "the X remembered (varp 1249)");
        button(&mut client, 4, bank_inv(), coins.g2(), 0);
        ticks(engine, &mut client, 1);
        assert_eq!(
            count(engine, client.pid, "inv", coins.g2()),
            14,
            "Withdraw-7 again"
        );
    });
}

#[test]
fn note_mode_withdraws_notes() {
    runner::on_loaded_engine(|engine| {
        let (logs, cert) = (obj(engine, "logs"), obj(engine, "cert_logs"));
        let mut client = banker(engine, "notes");
        use_booth(engine, &mut client, 2);
        fill_bank(engine, &mut client, &[("logs", 10)]);
        button(&mut client, 1, note_mode(), 0xFFFF, 0xFFFF);
        ticks(engine, &mut client, 1);
        let mode = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(BANKCERT)
            .as_int();
        assert_eq!(mode, 1, "note mode on (varp 115)");
        button(&mut client, 6, bank_inv(), logs.g2(), 0);
        ticks(engine, &mut client, 1);
        assert_eq!(
            count(engine, client.pid, "inv", cert.g2()),
            10,
            "ten noted logs"
        );
        assert_eq!(count(engine, client.pid, "inv", logs.g2()), 0);
        // Off again.
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(BANKCERT, VarValue::Int(1));
        button(&mut client, 1, note_mode(), 0xFFFF, 0xFFFF);
        ticks(engine, &mut client, 1);
        let mode = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(BANKCERT)
            .as_int();
        assert_eq!(mode, 0, "note mode off");
    });
}

#[cfg(since_647)]
#[test]
fn the_2011_booths_keep_their_two_sided_approach() {
    runner::on_loaded_engine(|engine| {
        let booth = engine
            .cache
            .locs
            .get_by_id(TypeId::new(BOOTH.0))
            .expect("booth");
        assert_eq!(
            booth.forceapproach as u8, 10,
            "open north and south, as the cache has it"
        );
    });
}

#[cfg(since_647)]
#[cfg(before_742)]
#[test]
fn a_varrock_booth_s_use_talks_to_the_teller_behind_it() {
    runner::on_loaded_engine(|engine| {
        // Varrock west bank: 2011's booth 782 at 3181,3436 and, behind it at
        // 3180,3436, npc 45, a banker whose ops are memberops; the player in
        // the hall at 3182,3436. Use finds the teller (bank_teller) and talks.
        engine.harness_reset();
        let mut client = engine.harness_login_returning("varrock").expect("login");
        engine.cycle();
        engine.harness_telejump(client.pid, 3182, 0, 3436);
        ticks(engine, &mut client, 3);
        client.op_loc(1, 3181, 3436, TypeId::from_int(782));
        let packets = ticks(engine, &mut client, 4);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(
            player.is_interface_open(241),
            "the teller answers (npc_chat1); said {:?}",
            HarnessClient::game_messages(&packets)
        );
    });
}

// --- 2011's bank buttons, Equipment Stats screen and tabs -----------------

#[cfg(since_647)]
const SCREEN: u16 = 667;
#[cfg(since_647)]
const WEAR_SIDE: u16 = 670;
/// The tab buttons: all of the bank, then tabs 1-8.
fn tab_button(tab: i32) -> i32 {
    com(&format!("bank_v2_main:tab_{}", tab + 1))
}

/// The stats screen's component `name`.
#[cfg(since_647)]
fn screen(name: &str) -> i32 {
    com(&format!("equip_screen2:{name}"))
}

fn varp(engine: &Engine, client: &HarnessClient, id: u16) -> u32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int() as u32
}

/// A tab's item count: varpbits 4885-4892, ten bits each, three to a varp from
/// 1246.
fn tab_size(engine: &Engine, client: &HarnessClient, tab: u16) -> u32 {
    let varp_id = 1246 + (tab - 1) / 3;
    (varp(engine, client, varp_id) >> (((tab - 1) % 3) * 10)) & 0x3FF
}

/// The tab on view (varpbit 4893: varp 1248 bits 27-30), 1 for all.
fn open_tab(engine: &Engine, client: &HarnessClient) -> u32 {
    (varp(engine, client, 1248) >> 27) & 0xF
}

/// "Show bank" on the stats screen (varpbit 4894: varp 1248 bit 31).
#[cfg(since_647)]
fn from_bank(engine: &Engine, client: &HarnessClient) -> u32 {
    varp(engine, client, 1248) >> 31
}

/// The bank hidden by its client (varpbit 8348: varp 638 bit 19).
#[cfg(since_647)]
fn bank_hidden(engine: &Engine, client: &HarnessClient) -> u32 {
    (varp(engine, client, 638) >> 19) & 1
}

/// The bank, slot by slot, up to its first empty slot.
fn bank_objs(engine: &Engine, client: &HarnessClient) -> Vec<TypeId> {
    let id = engine.cache.invs.get_by_debugname("bank").unwrap().id;
    let inv = engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&id)
        .unwrap();
    (0..inv.capacity as u16)
        .map_while(|s| inv.get(s).map(|i| i.obj))
        .collect()
}

fn give(engine: &mut Engine, client: &HarnessClient, inv: &str, slot: u16, obj: u16, n: u32) {
    let id = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player
        .invs
        .get_mut(&id)
        .unwrap()
        .set(slot, TypeId::new(obj), n);
}

/// Each IF_SETTEXT on `iface` as `(com, text)`.
#[cfg(since_647)]
fn texts_on(packets: &[(u16, Vec<u8>)], iface: u16) -> Vec<(i32, String)> {
    server::settexts(packets)
        .into_iter()
        .filter(|(com, _)| (com >> 16) as u16 == iface)
        .collect()
}

/// Each MESSAGE_GAME's text.
#[cfg(since_647)]
fn game_messages(packets: &[(u16, Vec<u8>)]) -> Vec<String> {
    HarnessClient::game_messages(packets)
        .into_iter()
        .map(|(_, t)| t)
        .collect()
}

/// A drag from the bank's slot `from` onto `to_com` (a tab button: no slot) or
/// onto bank slot `to_slot`.
fn bank_drag(
    engine: &Engine,
    client: &mut HarnessClient,
    from: u16,
    from_obj: u16,
    to_com: i32,
    to_slot: i32,
) {
    let bank = engine.cache.invs.get_by_debugname("bank").unwrap().id;
    let target = if to_com == bank_inv() {
        engine
            .harness_player(client.pid)
            .unwrap()
            .invs
            .get(&bank)
            .and_then(|inv| inv.get(to_slot as u16))
            .map_or(-1, |item| item.obj.int())
    } else {
        -1
    };
    client.if_button_d(
        bank_inv(),
        from,
        TypeId::from_int(from_obj as i32),
        to_com,
        to_slot as u16,
        TypeId::from_int(target),
    );
}

/// A player at the booth with its bank open.
fn at_the_bank(engine: &mut Engine, name: &str) -> HarnessClient {
    let mut client = banker(engine, name);
    use_booth(engine, &mut client, 2);
    assert!(
        engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(BANK)
    );
    client
}

#[cfg(since_647)]
#[test]
fn deposit_carried_and_worn_empty_them_into_the_bank() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "depositor");
        let (logs, sword) = (obj(engine, "logs"), obj(engine, "bronze_sword"));
        give(engine, &client, "inv", 0, logs.g2(), 1);
        give(engine, &client, "inv", 5, logs.g2(), 1);
        give(engine, &client, "worn", 3, sword.g2(), 1);
        ticks(engine, &mut client, 1);

        button(
            &mut client,
            1,
            com("bank_v2_main:bank_inv_button"),
            0xFFFF,
            0xFFFF,
        );
        ticks(engine, &mut client, 2);
        assert_eq!(
            count(engine, client.pid, "inv", logs.g2()),
            0,
            "the backpack emptied"
        );
        assert_eq!(count(engine, client.pid, "bank", logs.g2()), 2);

        button(
            &mut client,
            1,
            com("bank_v2_main:bank_worn_button"),
            0xFFFF,
            0xFFFF,
        );
        ticks(engine, &mut client, 2);
        assert_eq!(
            count(engine, client.pid, "worn", sword.g2()),
            0,
            "nothing worn"
        );
        assert_eq!(count(engine, client.pid, "bank", sword.g2()), 1);

        // Both empty now, and no familiar: each says so.
        button(
            &mut client,
            1,
            com("bank_v2_main:bank_inv_button"),
            0xFFFF,
            0xFFFF,
        );
        button(
            &mut client,
            1,
            com("bank_v2_main:bank_worn_button"),
            0xFFFF,
            0xFFFF,
        );
        button(
            &mut client,
            1,
            com("bank_v2_main:bank_bob_button"),
            0xFFFF,
            0xFFFF,
        );
        let said = game_messages(&ticks(engine, &mut client, 2));
        for line in [
            "You have no items in your inventory to deposit.",
            "You have no equipped items to deposit.",
            "You do not have a beast of burden.",
        ] {
            assert!(said.iter().any(|m| m == line), "{line:?} in {said:?}");
        }
    });
}

#[cfg(since_647)]
#[test]
fn the_banks_equipment_button_shows_the_stats_screen_and_show_bank_returns() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "statsbank");
        let sword = obj(engine, "bronze_sword");
        give(engine, &client, "worn", 3, sword.g2(), 1);
        ticks(engine, &mut client, 1);

        button(
            &mut client,
            1,
            com("bank_v2_main:equipscreen_button"),
            0xFFFF,
            0xFFFF,
        );
        let packets = ticks(engine, &mut client, 2);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.is_interface_open(SCREEN), "the stats screen");
        assert!(
            player.is_interface_open(WEAR_SIDE),
            "the backpack beside it"
        );
        assert!(!player.is_interface_open(BANK), "the bank gone");
        assert_eq!(from_bank(engine, &client), 1, "Show bank shows");
        assert_eq!(bank_hidden(engine, &client), 1);
        // 289's lines for a bronze sword, at 2011's components and labels.
        let lines = texts_on(&packets, SCREEN);
        for (name, text) in [
            ("stabatt", "Stab: +4"),
            ("slashatt", "Slash: +3"),
            ("crushatt", "Crush: -2"),
            ("rangeatt", "Ranged: +0"),
            ("slashdef", "Slash: +2"),
            ("crushdef", "Crush: +1"),
            ("wearstrength", "Strength: +5"),
            ("wearprayer", "Prayer: +0"),
        ] {
            assert!(
                lines.iter().any(|(c, t)| *c == screen(name) && t == text),
                "{name} {text:?} in {lines:?}"
            );
        }

        button(&mut client, 1, screen("bank_button"), 0xFFFF, 0xFFFF);
        ticks(engine, &mut client, 2);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.is_interface_open(BANK), "the bank again");
        assert!(!player.is_interface_open(SCREEN));
        assert_eq!(bank_hidden(engine, &client), 0, "and shown");
    });
}

#[cfg(since_647)]
#[test]
fn the_worn_tabs_button_shows_the_screen_without_show_bank() {
    runner::on_loaded_engine(|engine| {
        let mut client = banker(engine, "statstab");
        button(
            &mut client,
            1,
            com("wornitems:equipscreen_container"),
            0xFFFF,
            0xFFFF,
        );
        let packets = ticks(engine, &mut client, 2);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SCREEN)
        );
        // The screen's root starts hidden: proc 2319 shows it, which no bank is
        // open to run here. Content runs it through
        // [clientscript,bank_v2_showequipscreen] (2317 in clientscript.pack),
        // whose whole body calls the proc. It must reach the client after the
        // screen's open, or the open loads the root hidden again.
        let open = ServerProt::IfOpensub as u16;
        let last_open = packets.iter().rposition(|(op, _)| *op == open);
        let reveal = packets.iter().position(|(op, p)| {
            *op == ServerProt::RunClientScript as u16 && scripts(&[(*op, p.clone())]) == [2317]
        });
        assert!(
            matches!((last_open, reveal), (Some(o), Some(r)) if r > o),
            "open at {last_open:?}, 2317 at {reveal:?}"
        );
        assert_eq!(from_bank(engine, &client), 0);
        // Show bank does nothing from here.
        button(&mut client, 1, screen("bank_button"), 0xFFFF, 0xFFFF);
        ticks(engine, &mut client, 2);
        assert!(
            !engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(BANK)
        );
    });
}

/// 2011's Equipment Stats screen totals the worn armour's soak percents
/// (player/scripts/damage.rs2 `~worn_absorb`): full dragon is the 2011 wiki's
/// 30% absorb ranged (Damage soaking), 14% melee and nothing against magic.
#[cfg(since_647)]
#[test]
fn the_stats_screen_totals_the_worn_absorb() {
    runner::on_loaded_engine(|engine| {
        let mut client = banker(engine, "statsabsorb");
        for (slot, name) in [
            (0, "brut_dragon_full_helm"),
            (4, "luc2_dragonplate_torso"),
            (7, "dragon_platelegs"),
            (5, "dragon_sq_shield"),
        ] {
            let id = obj(engine, name);
            give(engine, &client, "worn", slot, id.g2(), 1);
        }
        ticks(engine, &mut client, 1);
        button(
            &mut client,
            1,
            com("wornitems:equipscreen_container"),
            0xFFFF,
            0xFFFF,
        );
        let packets = ticks(engine, &mut client, 2);
        let lines = texts_on(&packets, SCREEN);
        for (name, text) in [
            ("com_41", "Absorb Melee: +14%"),
            ("com_42", "Absorb Magic: +0%"),
            ("com_43", "Absorb Ranged: +30%"),
        ] {
            assert!(
                lines.iter().any(|(c, t)| *c == screen(name) && t == text),
                "{name} {text:?} in {lines:?}"
            );
        }
    });
}

#[cfg(since_647)]
#[test]
fn remove_and_equip_on_the_stats_screen_keep_it_open() {
    runner::on_loaded_engine(|engine| {
        let mut client = banker(engine, "statsequip");
        let sword = obj(engine, "bronze_sword");
        give(engine, &client, "worn", 3, sword.g2(), 1);
        ticks(engine, &mut client, 1);
        button(
            &mut client,
            1,
            com("wornitems:equipscreen_container"),
            0xFFFF,
            0xFFFF,
        );
        ticks(engine, &mut client, 2);

        button(&mut client, 1, screen("worn_items_layer"), sword.g2(), 3);
        let packets = ticks(engine, &mut client, 2);
        assert_eq!(count(engine, client.pid, "worn", sword.g2()), 0, "removed");
        assert_eq!(count(engine, client.pid, "inv", sword.g2()), 1);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SCREEN)
        );
        assert!(
            texts_on(&packets, SCREEN)
                .iter()
                .any(|(c, t)| *c == screen("stabatt") && t == "Stab: +0"),
            "the bonuses follow"
        );

        let slot = slot_of(engine, client.pid, sword.g2());
        button(
            &mut client,
            1,
            com("inventory_wear2:layer_1"),
            sword.g2(),
            slot,
        );
        let packets = ticks(engine, &mut client, 2);
        assert_eq!(
            count(engine, client.pid, "worn", sword.g2()),
            1,
            "equipped again"
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(SCREEN)
        );
        assert!(
            texts_on(&packets, SCREEN)
                .iter()
                .any(|(c, t)| *c == screen("stabatt") && t == "Stab: +4")
        );
    });
}

#[test]
fn a_drag_onto_a_tab_button_makes_a_tab_and_taking_it_all_out_ends_it() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "tabmaker");
        fill_bank(
            engine,
            &mut client,
            &[("logs", 5), ("coins", 100), ("bronze_bar", 3)],
        );
        let (logs, coins, bar) = (
            obj(engine, "logs"),
            obj(engine, "coins"),
            obj(engine, "bronze_bar"),
        );

        // The bar onto the new-tab button (tab 1): it leads the bank in tab 1.
        bank_drag(engine, &mut client, 2, bar.g2(), tab_button(1), -1);
        ticks(engine, &mut client, 1);
        assert_eq!(bank_objs(engine, &client), vec![bar, logs, coins]);
        assert_eq!(tab_size(engine, &client, 1), 1);

        // Coins onto tab 2's button, past the first empty one: tab 2.
        bank_drag(engine, &mut client, 2, coins.g2(), tab_button(5), -1);
        ticks(engine, &mut client, 1);
        assert_eq!(bank_objs(engine, &client), vec![bar, coins, logs]);
        assert_eq!(
            (tab_size(engine, &client, 1), tab_size(engine, &client, 2)),
            (1, 1)
        );

        // Viewing tab 2, all of the bar out: tab 1 goes, tab 2 becomes it,
        // and the view follows its items.
        button(&mut client, 1, tab_button(2), 0xFFFF, 0xFFFF);
        ticks(engine, &mut client, 1);
        assert_eq!(open_tab(engine, &client), 3);
        button(&mut client, 6, bank_inv(), bar.g2(), 0);
        ticks(engine, &mut client, 1);
        assert_eq!(bank_objs(engine, &client), vec![coins, logs], "no gap left");
        assert_eq!(
            (tab_size(engine, &client, 1), tab_size(engine, &client, 2)),
            (1, 0)
        );
        assert_eq!(open_tab(engine, &client), 2, "still on the coins");
    });
}

#[test]
fn a_new_item_goes_into_the_tab_on_view_and_collapse_returns_it() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "tabdeposit");
        fill_bank(engine, &mut client, &[("logs", 5), ("coins", 100)]);
        let (logs, coins, bar) = (
            obj(engine, "logs"),
            obj(engine, "coins"),
            obj(engine, "bronze_bar"),
        );
        bank_drag(engine, &mut client, 1, coins.g2(), tab_button(1), -1);
        ticks(engine, &mut client, 1);
        button(&mut client, 1, tab_button(1), 0xFFFF, 0xFFFF);
        give(engine, &client, "inv", 0, bar.g2(), 1);
        ticks(engine, &mut client, 1);

        // Deposit-1 from the backpack beside the bank.
        button(&mut client, 1, side_inv(), bar.g2(), 0);
        ticks(engine, &mut client, 1);
        assert_eq!(bank_objs(engine, &client), vec![coins, bar, logs]);
        assert_eq!(tab_size(engine, &client, 1), 2);

        // Collapse tab 1: its items after the rest, in their order.
        button(&mut client, 2, tab_button(1), 0xFFFF, 0xFFFF);
        ticks(engine, &mut client, 1);
        assert_eq!(bank_objs(engine, &client), vec![logs, coins, bar]);
        assert_eq!(tab_size(engine, &client, 1), 0);
        assert_eq!(open_tab(engine, &client), 1, "back to all of it");
    });
}

#[test]
fn inserting_into_another_tab_moves_the_item_to_it() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "tabinsert");
        fill_bank(
            engine,
            &mut client,
            &[("logs", 5), ("coins", 100), ("bronze_bar", 3)],
        );
        let (logs, coins, bar) = (
            obj(engine, "logs"),
            obj(engine, "coins"),
            obj(engine, "bronze_bar"),
        );
        bank_drag(engine, &mut client, 2, bar.g2(), tab_button(1), -1);
        ticks(engine, &mut client, 1);
        // Insert mode (com15), then logs from the rest onto the bar.
        button(
            &mut client,
            1,
            com("bank_v2_main:bank_sort_button"),
            0xFFFF,
            0xFFFF,
        );
        ticks(engine, &mut client, 1);
        bank_drag(engine, &mut client, 1, logs.g2(), bank_inv(), 0);
        ticks(engine, &mut client, 1);
        assert_eq!(bank_objs(engine, &client), vec![logs, bar, coins]);
        assert_eq!(tab_size(engine, &client, 1), 2, "the logs joined tab 1");
    });
}

/// Withdraw-All but one of the only one of an item withdraws nothing and says
/// so: "You only have one of this item, so withdrawing all but one does
/// nothing." (2011 wiki, Bank, 2011-05-21).
#[test]
fn all_but_one_of_one_says_it_does_nothing() {
    runner::on_loaded_engine(|engine| {
        let gloves = obj(engine, "leather_gloves");
        let mut client = banker(engine, "lonelyitem");
        use_booth(engine, &mut client, 2);
        fill_bank(engine, &mut client, &[("leather_gloves", 1)]);
        let pid = client.pid;
        button(&mut client, 7, bank_inv(), gloves.g2(), 0);
        let said: Vec<String> = HarnessClient::game_messages(&ticks(engine, &mut client, 2))
            .into_iter()
            .map(|(_, m)| m)
            .collect();
        assert_eq!(
            count(engine, pid, "inv", gloves.g2()),
            0,
            "nothing withdrawn"
        );
        assert_eq!(count(engine, pid, "bank", gloves.g2()), 1, "still banked");
        assert!(
            said.contains(
                &"You only have one of this item, so withdrawing all but one does nothing."
                    .to_string()
            ),
            "{said:?}"
        );
    });
}

/// Falador's east bank deposit box: cache 786's bank_deposit_box (loc 9398),
/// which 647's map places at 0_47_52_9_30.
#[cfg(rev = "647")]
const DEPOSIT_BOX: (u16, u16, u16) = (9398, 47 * 64 + 9, 52 * 64 + 30);

/// The deposit box window (interface 11) and its backpack grid (11:17).
#[cfg(rev = "647")]
const DEPOSIT_WINDOW: u16 = 11;

#[cfg(rev = "647")]
fn box_grid() -> i32 {
    com("bank_deposit_box:icons")
}

/// Puts `items` in the backpack, slot by slot from 0.
#[cfg(rev = "647")]
fn fill_backpack(engine: &mut Engine, client: &mut HarnessClient, items: &[(&str, u32)]) {
    for (slot, &(name, n)) in items.iter().enumerate() {
        let o = obj(engine, name).g2();
        give(engine, client, "inv", slot as u16, o, n);
    }
    ticks(engine, client, 1);
}

/// Stands beside the box, on each of its sides in turn, and does `act` there
/// until `done` holds; what the client was sent.
#[cfg(rev = "647")]
fn at_box(
    engine: &mut Engine,
    client: &mut HarnessClient,
    act: impl Fn(&mut HarnessClient),
    done: impl Fn(&Engine, u16, &[(u16, Vec<u8>)]) -> bool,
) -> Vec<(u16, Vec<u8>)> {
    let (_, x, z) = DEPOSIT_BOX;
    let mut packets = Vec::new();
    for (dx, dz) in [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)] {
        engine.harness_telejump(
            client.pid,
            (x as i32 + dx) as u16,
            0,
            (z as i32 + dz) as u16,
        );
        ticks(engine, client, 2);
        act(client);
        packets = ticks(engine, client, 4);
        if done(engine, client.pid, &packets) {
            break;
        }
    }
    packets
}

#[cfg(rev = "647")]
#[test]
fn a_deposit_box_shows_the_backpack_and_deposits_from_it() {
    runner::on_loaded_engine(|engine| {
        let (coins, logs, bar) = (
            obj(engine, "coins").g2(),
            obj(engine, "logs").g2(),
            obj(engine, "bronze_bar").g2(),
        );
        let mut client = banker(engine, "boxer");
        let mut items = vec![("coins", 100)];
        items.extend([("logs", 1); 12]);
        items.extend([("bronze_bar", 1); 2]);
        fill_backpack(engine, &mut client, &items);
        let pid = client.pid;
        // The box's Deposit opens 2011's window (interface 11), its grid the
        // backpack seven across, four down (clientscript 150).
        let (loc, x, z) = DEPOSIT_BOX;
        let opened = at_box(
            engine,
            &mut client,
            |c| c.op_loc(1, x, z, TypeId::from_int(loc as i32)),
            |e, pid, _| {
                e.harness_player(pid)
                    .unwrap()
                    .is_interface_open(DEPOSIT_WINDOW)
            },
        );
        let grid = server::scripts(&opened)
            .into_iter()
            .find(|(s, _)| *s == 150)
            .expect("the grid built (clientscript 150)");
        assert!(
            grid.1.contains(&server::Arg::Int(box_grid()))
                && grid.1.contains(&server::Arg::Int(7))
                && grid.1.contains(&server::Arg::Int(4))
                && grid.1.contains(&server::Arg::Str("Deposit-1".into()))
                && grid.1.contains(&server::Arg::Str("Deposit-All".into())),
            "{:?}",
            grid.1
        );
        // Deposit-1, -5 and -10 of the logs (12): 10 left, then 6 to take.
        for (op, inv, bank) in [(1, 11, 1), (2, 6, 6), (3, 0, 12)] {
            let slot = slot_of(engine, pid, logs);
            button(&mut client, op, box_grid(), logs, slot);
            ticks(engine, &mut client, 1);
            assert_eq!(count(engine, pid, "inv", logs), inv, "op {op}");
            assert_eq!(count(engine, pid, "bank", logs), bank, "op {op}");
        }
        // Deposit-X asks how many (clientscript 108).
        button(&mut client, 5, box_grid(), coins, 0);
        let asked = ticks(engine, &mut client, 1);
        assert!(scripts(&asked).contains(&108), "Deposit-X asks");
        client.resume_p_countdialog(40);
        ticks(engine, &mut client, 2);
        assert_eq!(count(engine, pid, "inv", coins), 60, "Deposit-X: 40");
        // Deposit-All.
        button(&mut client, 6, box_grid(), coins, 0);
        ticks(engine, &mut client, 1);
        assert_eq!(count(engine, pid, "inv", coins), 0, "Deposit-All");
        assert_eq!(count(engine, pid, "bank", coins), 100);
        // "Deposit carried items": the rest; then nothing to deposit.
        button(
            &mut client,
            1,
            com("bank_deposit_box:deposit_inv"),
            0xFFFF,
            0xFFFF,
        );
        ticks(engine, &mut client, 1);
        assert_eq!(count(engine, pid, "inv", bar), 0, "carried items");
        assert_eq!(count(engine, pid, "bank", bar), 2);
        button(
            &mut client,
            1,
            com("bank_deposit_box:deposit_inv"),
            0xFFFF,
            0xFFFF,
        );
        let said = ticks(engine, &mut client, 1);
        assert!(
            game_messages(&said)
                .iter()
                .any(|m| m == "You have no items in your inventory to deposit."),
            "{:?}",
            game_messages(&said)
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(rev = "647")]
#[test]
fn an_item_used_on_a_deposit_box_asks_how_many() {
    runner::on_loaded_engine(|engine| {
        let logs = obj(engine, "logs").g2();
        let mut client = banker(engine, "user");
        fill_backpack(
            engine,
            &mut client,
            &[("logs", 1), ("logs", 1), ("logs", 1)],
        );
        let pid = client.pid;
        let (loc, x, z) = DEPOSIT_BOX;
        // "A window will open in the player's chat screen, asking the number
        // of items" (2011 wiki, Deposit Box).
        let asked = at_box(
            engine,
            &mut client,
            |c| {
                c.op_loc_t(
                    x,
                    z,
                    TypeId::from_int(loc as i32),
                    rs_test::names::BACKPACK,
                    0,
                    TypeId::new(logs),
                )
            },
            |_, _, packets| scripts(packets).contains(&108),
        );
        assert!(scripts(&asked).contains(&108), "asks how many");
        client.resume_p_countdialog(2);
        ticks(engine, &mut client, 2);
        assert_eq!(count(engine, pid, "inv", logs), 1, "two of three");
        assert_eq!(count(engine, pid, "bank", logs), 2);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// 2011's bank chests open the bank with one click ("Bank chest" rev 520682, 19 April 2011:
/// "one click is all you need to open your bank"). One placement of each of the five chests with
/// a bank op in cache 786; the Duel Arena's op is Bank, its second.
#[cfg(since_647)]
#[test]
fn bank_chests_open_2011s_bank() {
    runner::on_loaded_engine(|engine| {
        let chests: [(&str, u8, u16, u16); 5] = [
            ("castlewars_bankchest", 1, 2445, 3083),
            ("activity_cave_bank", 1, 3003, 9679),
            ("fris_bank_chest_open", 1, 2334, 3808),
            ("duel2_chestopen", 2, 3381, 3269),
            ("bank_chest_42192", 1, 1893, 3180),
        ];
        let mut shut = Vec::new();
        for (i, (name, op, x, z)) in chests.into_iter().enumerate() {
            let loc = engine
                .cache
                .locs
                .get_by_debugname(name)
                .unwrap_or_else(|| panic!("no loc {name}"))
                .id;
            let mut client = banker(engine, &format!("chest{i}"));
            // From each side in turn until the bank opens, as `use_booth` does.
            let mut opened = false;
            for (dx, dz) in [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)] {
                engine.harness_telejump(
                    client.pid,
                    (x as i32 + dx) as u16,
                    0,
                    (z as i32 + dz) as u16,
                );
                ticks(engine, &mut client, 2);
                client.op_loc(op, x, z, loc);
                ticks(engine, &mut client, 4);
                if engine
                    .harness_player(client.pid)
                    .unwrap()
                    .is_interface_open(BANK)
                {
                    opened = true;
                    break;
                }
            }
            if !opened {
                shut.push(name);
            }
        }
        assert!(shut.is_empty(), "no bank from {shut:?}");
    });
}

// --- 2011's Bank PIN (content/<rev>/scripts/interface_bank/scripts/bankpin.rs2) ---
//
// The keypad (bankpin_main, 13, with bankpin_numbers, 759, in it) takes the first
// three digits as ops on bankpin_numbers' buttons (enum 3554) and the fourth as a
// pause button on bankpin_main's (enum 3555); "I don't know it." is a pause button
// the client makes. The settings (bankpin_settings, 14) read the PIN's state from
// varc 98 and their message from varc 344.

#[cfg(since_647)]
const KEYPAD: u16 = 13;
#[cfg(since_647)]
const SETTINGS: u16 = 14;
#[cfg(since_647)]
const NO_SLOT: u16 = 0xFFFF;
#[cfg(all(since_647, before_742))]
const REMINDER: &str = "Customers are reminded that they should NEVER tell anyone their Bank PINs or passwords, nor should they ever enter their PINs on any website form.<br><br>Have you read the PIN guide on the website?";

#[cfg(since_647)]
fn pin_var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

#[cfg(since_647)]
fn set_pin_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let id = engine.cache.varps.get_by_debugname(name).unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

/// date_minutes, as the engine reads it.
#[cfg(since_647)]
fn now_minutes() -> i32 {
    (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis()
        / 60_000) as i32
}

/// A player with a set PIN.
#[cfg(since_647)]
fn with_pin(engine: &mut Engine, client: &HarnessClient, pin: i32) {
    set_pin_var(engine, client, "bankpin_pin", pin);
    set_pin_var(engine, client, "bankpin_status", 2);
}

#[cfg(since_647)]
fn is_open(engine: &Engine, client: &HarnessClient, iface: u16) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface)
}

/// The npc standing on `x`,`z` (level 0): a teller behind a booth.
#[cfg(since_742)]
fn teller_at(engine: &Engine, x: u16, z: u16) -> u16 {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| {
            let c = n.npc.pathing.coord;
            c.x() == x && c.z() == z && c.y() == 0
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("an npc stands on {x},{z}"))
}

/// Clicks the keypad's buttons for `pin`, as 2011's client sends them.
#[cfg(since_647)]
fn type_pin(engine: &mut Engine, client: &mut HarnessClient, pin: &str) -> Vec<(u16, Vec<u8>)> {
    let mut packets = Vec::new();
    for (i, d) in pin.chars().map(|c| c.to_digit(10).unwrap()).enumerate() {
        if i < 3 {
            let button = com(&format!("bankpin_numbers:com_{}", 4 + 4 * d));
            client.if_button(1, button, NO_SLOT, TypeId::NULL);
        } else {
            client.resume_pausebutton(com(&format!("bankpin_main:com_{}", 6 + d)), NO_SLOT);
        }
        packets.extend(ticks(engine, client, 1));
    }
    packets.extend(ticks(engine, client, 2));
    packets
}

#[cfg(since_647)]
fn pause(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> Vec<(u16, Vec<u8>)> {
    client.resume_pausebutton(com(name), NO_SLOT);
    ticks(engine, client, 2)
}

/// Use-quickly on the booth the player stands at.
#[cfg(since_647)]
fn booth_again(engine: &mut Engine, client: &mut HarnessClient) -> Vec<(u16, Vec<u8>)> {
    let (loc, _, x, z) = BOOTH;
    engine.harness_close_modal(client.pid);
    ticks(engine, client, 1);
    client.op_loc(2, x, z, TypeId::from_int(loc as i32));
    ticks(engine, client, 4)
}

/// The settings' message (varc 344), last sent.
#[cfg(since_647)]
fn settings_message(packets: &[(u16, Vec<u8>)]) -> Option<String> {
    server::varcstrs(packets)
        .into_iter()
        .rev()
        .find(|(id, _)| *id == 344)
        .map(|(_, s)| s)
}

/// The PIN's state for the client (varc 98), last sent.
#[cfg(since_647)]
fn pin_state(packets: &[(u16, Vec<u8>)]) -> Option<i32> {
    server::varcs(packets)
        .into_iter()
        .rev()
        .find(|(id, _)| *id == 98)
        .map(|(_, v)| v)
}

#[cfg(since_647)]
fn said_on(packets: &[(u16, Vec<u8>)], iface: u16, text: &str) -> bool {
    texts_on(packets, iface).iter().any(|(_, t)| t == text)
}

#[cfg(all(since_647, before_742))]
#[test]
fn a_banker_offers_2011s_four_options_and_the_pin_settings() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("pinbanker").expect("login");
        engine.cycle();
        engine.harness_telejump(client.pid, 3182, 0, 3436);
        ticks(engine, &mut client, 3);
        client.op_loc(1, 3181, 3436, TypeId::from_int(782));
        let talk = rs_test::talk::converse(
            engine,
            &mut client,
            &["I'd like to check my PIN settings."],
            40,
        );
        // m1QiE5YwItY @33-41 (6 May 2011).
        assert!(
            talk.said("Good day. How may I help you?"),
            "{:?}",
            talk.texts
        );
        for line in [
            "What would you like to say?",
            "I'd like to access my bank account, please.",
            "I'd like to check my PIN settings.",
            "I'd like to see my collection box.",
            "What is this place?",
        ] {
            assert!(
                talk.texts.iter().any(|t| t == line),
                "{line}: {:?}",
                talk.texts
            );
        }
        assert!(is_open(engine, &client, SETTINGS), "the PIN settings");
        assert_eq!(pin_state(&talk.packets), Some(0), "No PIN set, 3 days");
        assert_eq!(settings_message(&talk.packets).as_deref(), Some(REMINDER));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(since_647)]
#[test]
fn a_new_pin_comes_in_7_days_then_the_bank_asks_for_it() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "pinset");
        // No PIN: the bank offers "Set a Bank PIN" (varc 169).
        let packets = booth_again(engine, &mut client);
        assert!(is_open(engine, &client, BANK));
        assert!(
            server::varcs(&packets).contains(&(169, 1)),
            "the PIN button"
        );
        client.if_button(1, com("bank_v2_main:bankpin_button"), NO_SLOT, TypeId::NULL);
        ticks(engine, &mut client, 2);
        assert!(is_open(engine, &client, SETTINGS), "its settings");
        // Set a PIN: the warning first (m1QiE5YwItY @44).
        let packets = pause(engine, &mut client, "bankpin_settings:button1");
        assert!(
            pin_state(&packets).is_some_and(|s| s < 0),
            "the warning (bit 31)"
        );
        assert!(said_on(
            &packets,
            SETTINGS,
            "Do you really wish to set a PIN on your bank account?"
        ));
        assert!(said_on(
            &packets,
            SETTINGS,
            "Yes, I really want a Bank PIN. I will never forget it!"
        ));
        assert!(said_on(&packets, SETTINGS, "No, I might forget it!"));
        let packets = pause(engine, &mut client, "bankpin_settings:warning_yes");
        assert!(is_open(engine, &client, KEYPAD), "the keypad");
        assert!(said_on(&packets, KEYPAD, "Set new PIN"));
        assert!(said_on(
            &packets,
            KEYPAD,
            "Please choose a new FOUR DIGIT PIN using the buttons below."
        ));
        let packets = type_pin(engine, &mut client, "2468");
        assert!(said_on(&packets, KEYPAD, "Confirm new PIN"));
        assert!(said_on(
            &packets,
            KEYPAD,
            "Now please enter that number again."
        ));
        let packets = type_pin(engine, &mut client, "2468");
        assert!(is_open(engine, &client, SETTINGS), "back to the settings");
        assert_eq!(
            pin_var(engine, &client, "bankpin_status"),
            1,
            "PIN coming soon"
        );
        assert_eq!(pin_state(&packets), Some(3));
        assert_eq!(pin_var(engine, &client, "bankpin_pin"), 2468);
        let due = pin_var(engine, &client, "bankpin_due") - now_minutes();
        assert!(
            (7 * 1440 - 2..=7 * 1440).contains(&due),
            "7 days, with a 3-day recovery delay: {due}"
        );
        assert_eq!(
            settings_message(&packets).as_deref(),
            Some(
                "You have requested that a PIN be set on your bank account. This will take effect in 7 days.<br><br>If you wish to cancel this PIN, please use the button on the left."
            )
        );
        // Coming, the PIN keeps nobody out.
        booth_again(engine, &mut client);
        assert!(
            is_open(engine, &client, BANK),
            "the bank, while the PIN is coming"
        );
        // The 7 days pass: the bank asks for it.
        set_pin_var(engine, &client, "bankpin_due", now_minutes() - 1);
        let packets = booth_again(engine, &mut client);
        assert!(is_open(engine, &client, KEYPAD) && !is_open(engine, &client, BANK));
        assert!(said_on(&packets, KEYPAD, "Bank of RuneScape"));
        assert!(said_on(
            &packets,
            KEYPAD,
            "Please enter your PIN using the buttons below."
        ));
        let packets = type_pin(engine, &mut client, "2468");
        assert!(
            game_messages(&packets).contains(&"You have correctly entered your PIN.".to_string()),
            "{:?}",
            game_messages(&packets)
        );
        assert!(is_open(engine, &client, BANK), "then the bank");
        assert!(
            server::varcs(&packets).contains(&(169, 0)),
            "with no PIN button now"
        );
        // Until logout, the bank doesn't ask again.
        booth_again(engine, &mut client);
        assert!(is_open(engine, &client, BANK));
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(since_647)]
#[test]
fn too_easy_and_mismatched_pins_are_refused() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "pineasy");
        client.if_button(1, com("bank_v2_main:bankpin_button"), NO_SLOT, TypeId::NULL);
        ticks(engine, &mut client, 2);
        for (first, again) in [("3333", ""), ("1234", ""), ("9876", ""), ("1357", "1358")] {
            pause(engine, &mut client, "bankpin_settings:button1");
            pause(engine, &mut client, "bankpin_settings:warning_yes");
            let mut packets = type_pin(engine, &mut client, first);
            if !again.is_empty() {
                packets = type_pin(engine, &mut client, again);
            }
            let want = if again.is_empty() {
                "That number wouldn't be very hard to guess. Please try something different!"
            } else {
                "Those numbers did not match.<br><br>Your PIN has not been set; please try again if you wish to set a new PIN."
            };
            assert_eq!(
                settings_message(&packets).as_deref(),
                Some(want),
                "{first} {again}"
            );
            assert!(is_open(engine, &client, SETTINGS));
            assert_eq!(
                pin_var(engine, &client, "bankpin_status"),
                0,
                "{first}: no PIN"
            );
        }
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(since_647)]
#[test]
fn wrong_pins_lock_the_keypad_for_10_seconds_after_2() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "pinwrong");
        with_pin(engine, &client, 1357);
        for fails in 1..=2 {
            booth_again(engine, &mut client);
            assert!(is_open(engine, &client, KEYPAD), "try {fails}");
            type_pin(engine, &mut client, "7531");
            assert!(!is_open(engine, &client, KEYPAD) && !is_open(engine, &client, BANK));
            assert_eq!(pin_var(engine, &client, "bankpin_fails"), fails);
        }
        // Locked out: 10 seconds is 17 ticks; it outlasts a logout (by the minute).
        assert!(pin_var(engine, &client, "bankpin_lockout") > now_minutes());
        booth_again(engine, &mut client);
        assert!(!is_open(engine, &client, KEYPAD), "locked out");
        ticks(engine, &mut client, 12);
        booth_again(engine, &mut client);
        assert!(is_open(engine, &client, KEYPAD), "10 seconds on");
        type_pin(engine, &mut client, "1357");
        assert!(is_open(engine, &client, BANK));
        assert_eq!(pin_var(engine, &client, "bankpin_fails"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The keypad's number pad mounts as type 3, not the keypad's own type 0, and
/// after the keypad. The 647 client empties the menu when it reaches a type-0
/// sub, after the layer under it (bankpin_main:numberbuttons) has added its
/// children's options, so with type 0 the fourth digit's pause buttons
/// (bankpin_main:com_6..15) offer nothing and the client never sends that
/// click. Type 3 also closes with the keypad, and with a keypad that mounts
/// over itself (confirming a PIN), so the pad goes out after the keypad.
#[cfg(all(since_647, before_742))]
#[test]
fn the_number_pad_lets_the_fourth_digit_be_clicked() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "pinpad");
        with_pin(engine, &client, 1357);
        let packets = booth_again(engine, &mut client);
        assert!(is_open(engine, &client, KEYPAD));
        let numbers = com("bankpin_numbers:com_4") as u32 >> 16;
        let mounts = server::sub_kinds(&packets);
        let pad = mounts.iter().find(|(sub, _, _)| u32::from(*sub) == numbers);
        // After the keypad: the client closes a modal's type-3 subs when it
        // mounts the modal over itself, as the confirming keypad does.
        assert!(
            mounts.iter().position(|&(sub, _, _)| sub == KEYPAD)
                < mounts
                    .iter()
                    .position(|&(sub, _, _)| u32::from(sub) == numbers),
            "the pad mounts after the keypad, in {mounts:?}"
        );
        assert_eq!(
            pad.map(|&(_, parent, kind)| (parent, kind)),
            Some((com("bankpin_main:numberbuttons"), 3)),
            "the number pad, in {mounts:?}"
        );
        assert!(
            mounts
                .iter()
                .any(|&(sub, _, kind)| sub == KEYPAD && kind == 0),
            "the keypad itself is a modal"
        );
        type_pin(engine, &mut client, "1357");
        assert!(is_open(engine, &client, BANK));
        assert!(
            !is_open(engine, &client, numbers as u16),
            "the pad closed with the keypad"
        );
        assert!(engine.script_errors.take().is_empty());
    });
}

#[cfg(since_647)]
#[test]
fn i_dont_know_it_deletes_the_pin_after_the_recovery_delay() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "pinforgot");
        with_pin(engine, &client, 1357);
        let packets = booth_again(engine, &mut client);
        assert!(is_open(engine, &client, KEYPAD));
        assert_eq!(pin_state(&packets), Some(1), "\"I don't know it.\" shows");
        assert!(
            server::events(&packets)
                .iter()
                .any(|&(c, _, _, e)| c == com("bankpin_main:forgotten") && e & 1 == 1),
            "as a pause button"
        );
        client.resume_pausebutton(com("bankpin_main:forgotten"), NO_SLOT);
        let talk = rs_test::talk::converse(engine, &mut client, &[], 12);
        // JI3Zd4XDnHA @24-31 (2012).
        assert!(
            talk.said("Since you don't know your PIN, it will be deleted <col=800000>in 3 days</col>. If you wish to cancel this change, you may do so by entering your PIN correctly next time you attempt to use your bank."),
            "{:?}",
            talk.texts
        );
        assert_eq!(pin_var(engine, &client, "bankpin_status"), 3);
        // Being deleted, the keypad says when (ThIvC4efCw4 @22-30); the right PIN
        // stops it.
        let packets = booth_again(engine, &mut client);
        assert!(said_on(
            &packets,
            KEYPAD,
            "Your Bank PIN will be deleted in 3 days."
        ));
        type_pin(engine, &mut client, "1357");
        assert!(is_open(engine, &client, BANK));
        assert_eq!(
            pin_var(engine, &client, "bankpin_status"),
            2,
            "not deleted now"
        );
        // Forgotten again, and the days pass: the PIN goes.
        set_pin_var(engine, &client, "bankpin_status", 3);
        set_pin_var(engine, &client, "bankpin_due", now_minutes() - 1);
        set_pin_var(engine, &client, "bankpin_unlocked", 0);
        booth_again(engine, &mut client);
        assert!(is_open(engine, &client, BANK), "no PIN now");
        assert_eq!(pin_var(engine, &client, "bankpin_status"), 0);
        assert_eq!(pin_var(engine, &client, "bankpin_pin"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

// 742's Varrock west booth is not 647's loc 782, as with the other booth tests here.
#[cfg(all(since_647, before_742))]
#[test]
fn the_settings_cancel_change_and_delete_a_pin_and_set_the_recovery_delay() {
    runner::on_loaded_engine(|engine| {
        let mut client = at_the_bank(engine, "pinsettings");
        // A coming PIN: "Cancel the PIN", no warning (4kju39lVcxg @159-162).
        set_pin_var(engine, &client, "bankpin_pin", 1357);
        set_pin_var(engine, &client, "bankpin_status", 1);
        set_pin_var(engine, &client, "bankpin_due", now_minutes() + 5 * 1440);
        // The bank opened before the PIN was set: its button is still there.
        client.if_button(1, com("bank_v2_main:bankpin_button"), NO_SLOT, TypeId::NULL);
        let packets = ticks(engine, &mut client, 2);
        assert!(is_open(engine, &client, SETTINGS));
        assert!(
            settings_message(&packets)
                .is_some_and(|m| m.contains("This will take effect in 5 days.")),
            "{:?}",
            settings_message(&packets)
        );
        let packets = pause(engine, &mut client, "bankpin_settings:button1");
        assert_eq!(
            settings_message(&packets).as_deref(),
            Some(
                "The PIN has been cancelled and will NOT be set.<br><br>You still do not have a Bank PIN."
            )
        );
        assert_eq!(pin_var(engine, &client, "bankpin_status"), 0);
        // The recovery delay: 3 days, then 7 (GUmU9MGqUd0, 2012).
        let packets = pause(engine, &mut client, "bankpin_settings:button2");
        assert_eq!(
            settings_message(&packets).as_deref(),
            Some(
                "Your recovery delay has now been set to 7 days.<br><br>You would have to wait this long to delete your PIN if you set one and then forgot it."
            )
        );
        assert_eq!(pin_state(&packets), Some(1 << 10));
        // A set PIN: a banker's settings ask for it first, then change it (Old
        // School's text). Varrock west's booth has a teller behind it.
        with_pin(engine, &client, 1357);
        engine.harness_close_modal(client.pid);
        engine.harness_telejump(client.pid, 3182, 0, 3436);
        ticks(engine, &mut client, 3);
        #[cfg(before_742)]
        client.op_loc(1, 3181, 3436, TypeId::from_int(782));
        // 742's booth does not find the teller behind it (see
        // a_varrock_booth_s_use_talks_to_the_teller_behind_it): talk to him.
        #[cfg(since_742)]
        client.op_npc(1, teller_at(engine, 3180, 3436));
        let talk = rs_test::talk::converse(
            engine,
            &mut client,
            &["I'd like to check my PIN settings."],
            30,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(is_open(engine, &client, KEYPAD), "the PIN first");
        type_pin(engine, &mut client, "1357");
        assert!(is_open(engine, &client, SETTINGS));
        let packets = pause(engine, &mut client, "bankpin_settings:button1");
        assert!(said_on(
            &packets,
            SETTINGS,
            "Do you really wish to change your Bank PIN?"
        ));
        pause(engine, &mut client, "bankpin_settings:warning_yes");
        let packets = type_pin(engine, &mut client, "8642");
        assert!(said_on(&packets, KEYPAD, "Confirm new PIN"));
        let packets = type_pin(engine, &mut client, "8642");
        assert_eq!(
            settings_message(&packets).as_deref(),
            Some(
                "Your PIN has been changed to the number you entered.<br><br>This takes effect immediately.<br><br>If you cannot remember your new PIN, you should delete it now."
            )
        );
        assert_eq!(pin_var(engine, &client, "bankpin_pin"), 8642);
        assert_eq!(pin_var(engine, &client, "bankpin_status"), 2);
        // Delete it: at once.
        pause(engine, &mut client, "bankpin_settings:button2");
        assert_eq!(pin_var(engine, &client, "bankpin_status"), 0);
        assert!(engine.script_errors.take().is_empty());
    });
}

/// The varc 2011's bank reads for the account's email status (`varclient_1324`, the same id
/// in caches 786 and 742).
#[cfg(since_647)]
const EMAIL_VARC: u16 = 1324;

/// A returning player whose account has email status `status` (the lobby's 0-4), and the
/// packets of their login.
#[cfg(since_647)]
fn banker_with_email(
    engine: &mut Engine,
    name: &str,
    status: u8,
) -> (HarnessClient, Vec<(u16, Vec<u8>)>) {
    engine.harness_reset();
    engine.harness_set_email_status(status);
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let packets = client.packets();
    (client, packets)
}

/// 2011's server sends the account's email status in the varc its client's bank reads
/// (cache 786 procs `bank_v2_get_size` and `script3287`; cache 742's are the same varc).
#[cfg(since_647)]
#[test]
fn login_sends_the_account_s_email_status() {
    runner::on_loaded_engine(|engine| {
        for status in [0u8, 2, 3, 4] {
            let (_client, packets) = banker_with_email(engine, &format!("email{status}"), status);
            let sent = server::varcs(&packets);
            assert!(
                sent.contains(&(EMAIL_VARC, i32::from(status))),
                "status {status}: sent {sent:?}"
            );
        }
    });
}

/// `n` distinct objs that are not notes, none of them `except`.
#[cfg(all(since_647, before_742))]
fn kinds(engine: &Engine, n: usize, except: &[TypeId]) -> Vec<TypeId> {
    let kinds: Vec<TypeId> = engine
        .cache
        .objs
        .types
        .iter()
        .filter(|o| o.certtemplate.is_none() && o.name.is_some() && !except.contains(&o.id))
        .map(|o| o.id)
        .take(n)
        .collect();
    assert_eq!(kinds.len(), n, "enough kinds of obj");
    kinds
}

/// 2011's bank holds 68 kinds of item for a free player and 506 for a member, and 10 more
/// with a registered email: "Bank" rev 520675 (21 May 2011) for free players' 78 and 68,
/// cache 786's client (`bank_v2_get_size`) for members' 516 and 506. A bank one short of the
/// limit takes a new kind; a full one refuses the next.
#[cfg(all(since_647, before_742))]
#[test]
fn the_bank_holds_2011s_kinds_by_email_status() {
    runner::on_loaded_engine(|engine| {
        let first = obj(engine, "tinderbox");
        let second = obj(engine, "hammer");
        for (status, member, limit) in [
            (0u8, false, 68usize),
            (2, false, 68),
            (3, false, 78),
            (4, false, 78),
            (0, true, 506),
            (3, true, 516),
        ] {
            let case = format!("status {status}, member {member}");
            let (mut client, _) =
                banker_with_email(engine, &format!("space{status}{member}"), status);
            let pid = client.pid;
            engine.harness_player_mut(pid).unwrap().is_member = member;
            use_booth(engine, &mut client, 2);
            let bank = engine.cache.invs.get_by_debugname("bank").unwrap().id;
            let backpack = engine.cache.invs.get_by_debugname("inv").unwrap().id;
            let filler = kinds(engine, limit, &[first, second]);
            // One short of the limit: a new kind goes in.
            {
                let player = engine.harness_player_mut(pid).unwrap();
                let inv = player.invs.get_mut(&bank).expect("the bank");
                for (slot, o) in filler.iter().take(limit - 1).enumerate() {
                    inv.set(slot as u16, *o, 1);
                }
                let pack = player.invs.get_mut(&backpack).expect("the backpack");
                pack.set(0, first, 1);
                pack.set(1, second, 1);
            }
            ticks(engine, &mut client, 1);
            button(&mut client, 6, side_inv(), first.g2(), 0);
            ticks(engine, &mut client, 1);
            assert_eq!(
                count(engine, pid, "bank", first.g2()),
                1,
                "{case}: the {limit}th kind"
            );
            // At the limit: the next new kind stays in the backpack.
            let packets = {
                button(&mut client, 6, side_inv(), second.g2(), 1);
                ticks(engine, &mut client, 1)
            };
            assert_eq!(
                count(engine, pid, "bank", second.g2()),
                0,
                "{case}: kind {}",
                limit + 1
            );
            assert_eq!(count(engine, pid, "inv", second.g2()), 1, "{case}: kept");
            let said: Vec<String> = HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t)
                .collect();
            let expected: &[&str] = if member {
                &["You don't have enough space in your bank account."]
            } else {
                &[
                    "You need to subscribe for a members account if you want to",
                    "store any more items in the bank.",
                ]
            };
            assert_eq!(said, expected, "{case}");
        }
    });
}

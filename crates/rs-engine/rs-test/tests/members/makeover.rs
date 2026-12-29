//! The Make-over Mage's and Thessalia's makeovers, on 2011's interfaces.
//!
//! The mage (`makeover_mage`, 900) changes gender and skin colour for 3,000 coins or the makeover voucher; its
//! two choices are the varp bits `player_kit_mom_gender` and `varplayerbit_6099` of varp 1057, which the
//! interface's clientscripts draw. Thessalia's (`player_kit_tailor`, 729) is free: its tabs, kits and colours
//! come to the server as IF_BUTTON (a kit or a colour is two components, so the slot is twice the index), and
//! confirm applies what the player chose. Both open on what the player has now, which the server mirrors from
//! the player's body and colours into the `playerdesign3` varcs whenever the appearance is built.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::{com, iface};
use rs_test::runner;
use rs_test::server;
use rs_test::talk;
use rs_util::{Nid, Pid};
use rs_ver::TypeId;

/// gimp_temp_var, the varp the makeover interfaces keep their bits in.
const GIMP_TEMP_VAR: u16 = 1057;
/// The varcs: player_kit_body_layer and the playerdesign3 torso, arms, hands, legs, torso and legs colours.
const LAYER: u16 = 778;
const TORSO: u16 = 1010;
const ARMS: u16 = 1011;
const HANDS: u16 = 1012;
const LEGS: u16 = 1013;
const TORSO_COLOUR: u16 = 1016;
const LEGS_COLOUR: u16 = 1017;

fn obj(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("obj {name}"))
        .id
}

fn count(engine: &Engine, pid: Pid, name: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = obj(engine, name);
    engine
        .harness_player(pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(obj))
}

/// A player beside the first `npc` spawned, holding `items`, a woman or a man of skin colour `skin`.
fn visitor(
    engine: &mut Engine,
    npc: &str,
    name: &str,
    items: &[(&str, u32)],
    female: bool,
    skin: u8,
) -> (HarnessClient, Nid) {
    let npc_id = engine
        .cache
        .npcs
        .get_by_debugname(npc)
        .unwrap_or_else(|| panic!("npc {npc}"))
        .id;
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .map(|n| (n.npc.uid.nid(), n.npc.uid.id(), n.npc.pathing.coord))
        .find(|(_, id, _)| *id == npc_id)
        .map(|(nid, _, c)| (nid, c.x(), c.z()))
        .unwrap_or_else(|| panic!("{npc} spawned"));
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    engine.harness_telejump(client.pid, x + 1, 0, z);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let stacks: Vec<(TypeId, u32)> = items.iter().map(|(o, n)| (obj(engine, o), *n)).collect();
    let player = engine.harness_player_mut(client.pid).unwrap();
    for (slot, (o, n)) in stacks.into_iter().enumerate() {
        player.invs.get_mut(&inv).unwrap().set(slot as u16, o, n);
    }
    player.colours[4] = skin;
    if female {
        player.gender = 1;
        // A woman's default kits, as the character design gives them.
        player.body = [45, -1, 56, 61, 68, 72, 79];
    }
    engine.tick();
    client.packets();
    (client, nid)
}

fn varp_bits(engine: &Engine, pid: Pid) -> (i32, i32) {
    let v = engine
        .harness_player(pid)
        .unwrap()
        .vars
        .get(GIMP_TEMP_VAR)
        .as_int();
    (v & 1, (v >> 1) & 0xf)
}

fn tabs(engine: &Engine, pid: Pid) -> i32 {
    (engine
        .harness_player(pid)
        .unwrap()
        .vars
        .get(GIMP_TEMP_VAR)
        .as_int()
        >> 23)
        & 3
}

/// Talk-to the mage and take the "Sure. Do it." way to the interface.
fn talk_to_mage(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> talk::Conversation {
    talk::talk_to(client, nid);
    talk::converse(engine, client, &["Sure. Do it."], 60)
}

fn click(client: &mut HarnessClient, name: &str) {
    client.if_button(1, com(name), u16::MAX, TypeId::NULL);
}

fn tick(engine: &mut Engine, client: &mut HarnessClient) -> Vec<(u16, Vec<u8>)> {
    engine.tick();
    client.packets()
}

#[test]
fn the_mage_opens_on_the_players_gender_and_skin_colour() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "mageopen",
            &[("coins", 3000)],
            false,
            3,
        );
        let said = talk_to_mage(engine, &mut client, nid);
        assert!(said.said("You of course agree that if by some accident"));
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(iface("makeover_mage")),
            "the interface opens: {:?}",
            said.messages
        );
        assert_eq!(varp_bits(engine, client.pid), (0, 3), "a man of skin 3");
        assert_eq!(count(engine, client.pid, "coins"), 3000, "nothing paid yet");
    });
}

#[test]
fn the_mage_opens_on_a_womans_gender_too() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "mageopen2",
            &[("coins", 3000)],
            true,
            9,
        );
        talk_to_mage(engine, &mut client, nid);
        assert_eq!(varp_bits(engine, client.pid), (1, 9), "a woman of skin 9");
    });
}

#[test]
fn confirm_changes_gender_and_skin_for_3000_coins() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "magepay",
            &[("coins", 3500)],
            false,
            3,
        );
        talk_to_mage(engine, &mut client, nid);
        click(&mut client, "makeover_mage:choosefemale");
        click(&mut client, "makeover_mage:colour9");
        tick(engine, &mut client);
        assert_eq!(varp_bits(engine, client.pid), (1, 9), "the choice is held");
        assert_eq!(count(engine, client.pid, "coins"), 3500, "not yet paid");
        click(&mut client, "makeover_mage:confirm");
        let said = talk::converse(engine, &mut client, &[], 40);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.gender, 1, "now a woman");
        assert_eq!(player.colours[4], 9, "skin colour 9");
        assert!(
            !player.is_interface_open(iface("makeover_mage")),
            "the interface closes"
        );
        assert!(said.said("Uh... Thanks, I guess."), "{:?}", said.texts);
        assert_eq!(count(engine, client.pid, "coins"), 500, "3,000 paid");
    });
}

#[test]
fn a_skin_colour_alone_leaves_the_gender_and_a_gender_alone_the_skin() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "mageskin",
            &[("coins", 6000)],
            false,
            3,
        );
        talk_to_mage(engine, &mut client, nid);
        click(&mut client, "makeover_mage:colour11");
        click(&mut client, "makeover_mage:confirm");
        talk::converse(engine, &mut client, &[], 40);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!((player.gender, player.colours[4]), (0, 11));
        assert_eq!(count(engine, client.pid, "coins"), 3000);
    });
}

#[test]
fn confirming_no_change_costs_nothing_and_keeps_the_interface() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "magenone",
            &[("coins", 3000)],
            false,
            3,
        );
        talk_to_mage(engine, &mut client, nid);
        click(&mut client, "makeover_mage:confirm");
        tick(engine, &mut client);
        tick(engine, &mut client);
        let player = engine.harness_player(client.pid).unwrap();
        assert!(player.is_interface_open(iface("makeover_mage")));
        assert_eq!(count(engine, client.pid, "coins"), 3000);
    });
}

#[test]
fn the_voucher_pays_instead_of_the_coins() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "magevoucher",
            &[("rd_makeover_ticket", 1)],
            false,
            3,
        );
        talk_to_mage(engine, &mut client, nid);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(iface("makeover_mage")),
            "a voucher is enough to open it"
        );
        click(&mut client, "makeover_mage:choosefemale");
        click(&mut client, "makeover_mage:confirm");
        talk::converse(engine, &mut client, &[], 40);
        assert_eq!(engine.harness_player(client.pid).unwrap().gender, 1);
        assert_eq!(
            count(engine, client.pid, "rd_makeover_ticket"),
            0,
            "the voucher is used"
        );
    });
}

#[test]
fn without_coins_or_a_voucher_the_mage_sends_the_player_away() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "magepoor",
            &[("coins", 2999)],
            false,
            3,
        );
        let said = talk_to_mage(engine, &mut client, nid);
        assert!(said.said("Come back with 3000 coins"), "{:?}", said.texts);
        assert!(
            !engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(iface("makeover_mage"))
        );
    });
}

#[test]
fn the_makeover_option_opens_the_interface_without_the_talk() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "mageop3",
            &[("coins", 3000)],
            false,
            3,
        );
        client.op_npc(3, nid);
        talk::converse(engine, &mut client, &[], 60);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(iface("makeover_mage"))
        );
    });
}

/// The values Thessalia's interface was sent: its varcs by id.
fn sent(packets: &[(u16, Vec<u8>)], id: u16) -> Option<i32> {
    server::varcs(packets)
        .into_iter()
        .rev()
        .find(|(v, _)| *v == id)
        .map(|(_, v)| v)
}

/// Opens Thessalia's interface by Change-clothes (op 4); the packets of it.
fn change_clothes(
    engine: &mut Engine,
    client: &mut HarnessClient,
    nid: Nid,
) -> Vec<(u16, Vec<u8>)> {
    client.op_npc(4, nid);
    let mut packets = Vec::new();
    for _ in 0..12 {
        engine.tick();
        packets.extend(client.packets());
        if engine
            .harness_player(client.pid)
            .unwrap()
            .is_interface_open(iface("player_kit_tailor"))
        {
            engine.tick();
            packets.extend(client.packets());
            break;
        }
    }
    packets
}

fn tailor(engine: &mut Engine, name: &str, female: bool) -> (HarnessClient, Nid) {
    visitor(engine, "thessalia", name, &[("coins", 10)], female, 3)
}

#[test]
fn thessalia_s_interface_opens_on_the_players_own_kits_and_colours() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = tailor(engine, "tailoropen", false);
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            p.body = [0, 14, 21, 27, 33, 40, 42];
            p.colours = [1, 101, 48, 5, 3];
        }
        let packets = change_clothes(engine, &mut client, nid);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(iface("player_kit_tailor"))
        );
        assert_eq!(sent(&packets, TORSO), Some(21), "the top");
        assert_eq!(sent(&packets, ARMS), Some(27), "the sleeves");
        assert_eq!(sent(&packets, HANDS), Some(33), "the wrists");
        assert_eq!(sent(&packets, LEGS), Some(40), "the legs");
        assert_eq!(sent(&packets, TORSO_COLOUR), Some(101));
        assert_eq!(sent(&packets, LEGS_COLOUR), Some(48));
        assert_eq!(tabs(engine, client.pid), 0, "the top tab");
    });
}

#[test]
fn a_top_and_a_colour_chosen_are_worn_on_confirm_and_cost_nothing() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = tailor(engine, "tailortop", false);
        engine.harness_player_mut(client.pid).unwrap().body = [0, 14, 18, 26, 34, 38, 42];
        change_clothes(engine, &mut client, nid);
        let menu = com("player_kit_tailor:menu");
        let colours = com("player_kit_tailor:colours");
        // Index 41 of the men's tops is idkit 21 (Jacket); colour index 1 is 101 (enum_3282).
        client.if_button(1, menu, 41 * 2 + 1, TypeId::NULL);
        client.if_button(1, colours, 2 + 1, TypeId::NULL);
        let packets = tick(engine, &mut client);
        assert_eq!(sent(&packets, TORSO), Some(21), "the preview");
        assert_eq!(sent(&packets, TORSO_COLOUR), Some(101));
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.body[2], 18, "nothing is worn before confirm");
        click(&mut client, "player_kit_tailor:confirm");
        talk::converse(engine, &mut client, &[], 40);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.body, [0, 14, 21, 26, 34, 38, 42], "only the top changed");
        assert_eq!(p.colours[1], 101, "the top's colour");
        assert_eq!(p.colours[2], 0, "the legs' colour is as it was");
        assert!(!p.is_interface_open(iface("player_kit_tailor")));
        assert_eq!(count(engine, client.pid, "coins"), 10, "it is free");
    });
}

#[test]
fn an_outfit_top_brings_its_own_sleeves_and_wrists() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = tailor(engine, "tailoroutfit", false);
        engine.harness_player_mut(client.pid).unwrap().body = [0, 14, 18, 26, 34, 38, 42];
        change_clothes(engine, &mut client, nid);
        // Index 0 is idkit 457, the builder's top: struct 1048 pairs it with idkit 588 and 364.
        client.if_button(1, com("player_kit_tailor:menu"), 1, TypeId::NULL);
        let packets = tick(engine, &mut client);
        assert_eq!(sent(&packets, TORSO), Some(457));
        assert_eq!(sent(&packets, ARMS), Some(588));
        assert_eq!(sent(&packets, HANDS), Some(364));
        // With it chosen the sleeves tab stays shut.
        client.if_button(1, com("player_kit_tailor:arms_tab"), u16::MAX, TypeId::NULL);
        let packets = tick(engine, &mut client);
        assert_eq!(sent(&packets, LAYER), None, "the sleeves tab does not open");
        click(&mut client, "player_kit_tailor:confirm");
        talk::converse(engine, &mut client, &[], 40);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.body[2..5], [457, 588, 364]);
        // Back to an ordinary top: the outfit's sleeves and wrists give way to the bare ones.
        change_clothes(engine, &mut client, nid);
        client.if_button(1, com("player_kit_tailor:menu"), 38 * 2, TypeId::NULL);
        let packets = tick(engine, &mut client);
        assert_eq!(sent(&packets, TORSO), Some(18));
        assert_eq!(sent(&packets, ARMS), Some(26));
        assert_eq!(sent(&packets, HANDS), Some(34));
    });
}

#[test]
fn the_tabs_choose_sleeves_wrists_and_legs() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = tailor(engine, "tailortabs", false);
        engine.harness_player_mut(client.pid).unwrap().body = [0, 14, 18, 26, 34, 38, 42];
        change_clothes(engine, &mut client, nid);
        let menu = com("player_kit_tailor:menu");
        // Sleeves: index 2 of enum_711 is idkit 106.
        click(&mut client, "player_kit_tailor:arms_tab");
        tick(engine, &mut client);
        client.if_button(1, menu, 2 * 2, TypeId::NULL);
        // Wrists: index 3 of enum_749 is idkit 117.
        click(&mut client, "player_kit_tailor:hands_tab");
        tick(engine, &mut client);
        client.if_button(1, menu, 3 * 2 + 1, TypeId::NULL);
        // Legs: index 0 of enum_1586's is whatever the cache names; the colour is enum_3284's index 2: 48.
        click(&mut client, "player_kit_tailor:legs_tab");
        tick(engine, &mut client);
        client.if_button(1, menu, 4 * 2, TypeId::NULL);
        client.if_button(1, com("player_kit_tailor:colours"), 2 * 2 + 1, TypeId::NULL);
        tick(engine, &mut client);
        click(&mut client, "player_kit_tailor:confirm");
        talk::converse(engine, &mut client, &[], 40);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.body[2], 18, "the top is as it was");
        assert_eq!(p.body[3], 106, "the sleeves");
        assert_eq!(p.body[4], 117, "the wrists");
        assert_ne!(p.body[5], 38, "the legs changed");
        assert_eq!(p.colours[2], 48, "the legs' colour");
        assert_eq!(p.colours[1], 0, "the top's colour is as it was");
    });
}

#[test]
fn a_woman_chooses_from_the_womens_lists() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = tailor(engine, "tailorwoman", true);
        change_clothes(engine, &mut client, nid);
        // enum_1591's index 0, the first of the women's tops.
        client.if_button(1, com("player_kit_tailor:menu"), 1, TypeId::NULL);
        let packets = tick(engine, &mut client);
        assert_eq!(sent(&packets, TORSO), Some(565), "enum_1591's first top");
        click(&mut client, "player_kit_tailor:confirm");
        talk::converse(engine, &mut client, &[], 40);
        assert_eq!(engine.harness_player(client.pid).unwrap().body[2], 565);
    });
}

#[test]
fn talk_to_thessalia_leads_to_her_makeover_on_the_legs_tab() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = tailor(engine, "tailortalk", false);
        talk::talk_to(&mut client, nid);
        let said = talk::converse(
            engine,
            &mut client,
            &[
                "What have you got?",
                "Tell me more about this makeover.",
                "I'd like to change my legwear please.",
            ],
            80,
        );
        assert!(said.said("totally revamp your outfit"), "{:?}", said.texts);
        assert!(
            !said.said("500"),
            "2011's makeover is free: no fee in what she says"
        );
        let p = engine.harness_player(client.pid).unwrap();
        assert!(p.is_interface_open(iface("player_kit_tailor")));
        assert_eq!(tabs(engine, client.pid), 3, "the legs tab");
    });
}

#[test]
fn thessalia_still_trades() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = tailor(engine, "tailortrade", false);
        talk::talk_to(&mut client, nid);
        talk::converse(
            engine,
            &mut client,
            &["What have you got?", "I'd just like to buy some clothes."],
            80,
        );
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(iface("shop_template")),
            "the talk reaches her shop"
        );
    });
}

/// The gender change moves each 2011 kit to its place in the other gender's list (cache enums 2338/2341 hair,
/// 690/1591 top, 711/693 sleeves, 749/751 wrists, 1586/1607 legs, 1136/1137 shoes), so the player keeps a
/// head; a woman has no jaw and a man comes back clean shaven (enum_703 0, idkit_14).
#[test]
fn the_gender_change_keeps_the_head_and_moves_each_kit_to_the_other_list() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "mageswap",
            &[("coins", 7000)],
            false,
            3,
        );
        // Each kit third in its man's list; the beard is enum_3307's third.
        engine.harness_player_mut(client.pid).unwrap().body = [2, 98, 459, 106, 84, 623, 429];
        engine.tick();
        client.packets();
        talk_to_mage(engine, &mut client, nid);
        click(&mut client, "makeover_mage:choosefemale");
        click(&mut client, "makeover_mage:confirm");
        talk::converse(engine, &mut client, &[], 40);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.gender, 1, "now a woman");
        assert_eq!(
            p.body,
            [47, -1, 568, 148, 127, 478, 541],
            "each kit third in the woman's list, no jaw"
        );
        talk_to_mage(engine, &mut client, nid);
        click(&mut client, "makeover_mage:choosemale");
        click(&mut client, "makeover_mage:confirm");
        talk::converse(engine, &mut client, &[], 40);
        let p = engine.harness_player(client.pid).unwrap();
        assert_eq!(p.gender, 0, "a man again");
        assert_eq!(
            p.body,
            [2, 14, 459, 106, 84, 623, 429],
            "back to the man's kits, clean shaven"
        );
    });
}

/// A man with Wild spikes under a partyhat, whose saved hair is the hat's version (kit 181,
/// appearance_variant.rs2), turned into a woman: her hair is the style at the same place, Close-cropped
/// (kit 52), and under the partyhat its pressed-down version (kit 205).
#[test]
fn the_mage_keeps_the_style_under_a_hat() {
    runner::on_loaded_engine(|engine| {
        let (mut client, nid) = visitor(
            engine,
            "make_over_mage_2676",
            "magehat",
            &[("coins", 3000)],
            false,
            3,
        );
        let worn = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let hat = obj(engine, "red_partyhat");
        let player = engine.harness_player_mut(client.pid).unwrap();
        player.invs.get_mut(&worn).unwrap().set(0, hat, 1);
        player.body[0] = 181;
        talk_to_mage(engine, &mut client, nid);
        click(&mut client, "makeover_mage:choosefemale");
        tick(engine, &mut client);
        click(&mut client, "makeover_mage:confirm");
        talk::converse(engine, &mut client, &[], 40);
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.gender, 1, "now a woman");
        assert_eq!(
            player.body[0], 205,
            "Close-cropped, pressed down under the partyhat"
        );
    });
}

//! The hair under a hat: cache 786's hairstyles each have a pressed-down version (param_790) for
//! hats with param_624 and a trimmed one (param_791) for items with param_625, and the server
//! sends it in the appearance's hair slot (the client draws whatever kit it is sent).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::names::BACKPACK;
use rs_test::runner;

const KIT: u16 = 0x100;

/// Logs in a player with hairstyle `hair` (an idkit) and `gender`.
fn player(engine: &mut Engine, name: &str, gender: u8, hair: i32) -> HarnessClient {
    engine.harness_reset();
    let client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.gender = gender;
    player.body[0] = hair;
    client
}

/// Wears `name` from the backpack (Wear, as the client clicks it) and returns what the
/// appearance then sends in the hair slot: a kit, an obj, or nothing (0).
fn wear(engine: &mut Engine, client: &mut HarnessClient, name: &str) -> u16 {
    let obj = engine
        .cache
        .objs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no obj {name}"))
        .id;
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.invs.get_mut(&inv).expect("backpack").set(0, obj, 1);
    client.if_button(2, BACKPACK, 0, obj);
    engine.cycle();
    engine.cycle();
    hair_slot(engine, client)
}

fn hair_slot(engine: &Engine, client: &HarnessClient) -> u16 {
    let player = engine.harness_player(client.pid).unwrap();
    let block = player
        .info
        .last_appearance_info
        .as_ref()
        .expect("appearance");
    // gender, unused, skull, prayer, visible; then a byte 0 for an empty slot or two bytes.
    let mut at = 5;
    for slot in 0..=8 {
        let value = if block[at] == 0 {
            at += 1;
            0
        } else {
            at += 2;
            u16::from_be_bytes([block[at - 2], block[at - 1]])
        };
        if slot == 8 {
            return value;
        }
    }
    unreachable!()
}

#[test]
fn hats_press_down_or_trim_the_hair() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // Male Wild spikes (idkit 7): 181 pressed down, 182 trimmed (struct of enum_2338).
        let mut client = player(engine, "spiky", 0, 7);
        assert_eq!(
            wear(engine, &mut client, "amulet_of_strength"),
            KIT + 7,
            "no hat"
        );
        assert_eq!(
            wear(engine, &mut client, "red_partyhat"),
            KIT + 181,
            "a partyhat (param_624)"
        );
        assert_eq!(
            wear(engine, &mut client, "headband_red"),
            KIT + 182,
            "a headband (param_625)"
        );
        assert_eq!(
            wear(engine, &mut client, "xmas10_salty_claws_hat"),
            KIT + 181,
            "the Salty claws hat"
        );
        assert_eq!(
            wear(engine, &mut client, "bronze_full_helm"),
            0,
            "a full helm hides the hair"
        );
        let kept = engine.harness_player(client.pid).unwrap().body[0];
        assert_eq!(kept, 7, "the hairstyle itself is kept");

        // Female Long (idkit 48): 201 pressed down, 223 trimmed (struct of enum_2341).
        let mut client = player(engine, "longhair", 1, 48);
        assert_eq!(
            wear(engine, &mut client, "santa_hat"),
            KIT + 201,
            "a Santa hat"
        );
        assert_eq!(
            wear(engine, &mut client, "bunnyears"),
            KIT + 223,
            "bunny ears"
        );

        // Bald stays bald.
        let mut client = player(engine, "bald", 0, 0);
        assert_eq!(
            wear(engine, &mut client, "red_partyhat"),
            KIT,
            "bald under a partyhat"
        );
    });
}

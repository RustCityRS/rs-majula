//! 2011's Wilderness ends at level 56 (z 3967).
//!
//! The wiki's Mage Arena page, rev 4271782 (2011-05-12): "Head out into level 56 Wilderness";
//! Rogues' Castle, rev 4108138 (2011-04-04): "levels 52-56". Cache 786's clientscript
//! wilderness_level_update gives the level as (z - 3520) / 8 + 1, so level 56 is z 3960-3967.
//! 289's zone table ran to mapsquare z 99, which made 2011's areas north of the map (such as
//! mapsquare 49,71) count as levels 57 and up: teleports were blocked there.
//!
//! Lumbridge Home Teleport (magic:sb48) refuses beyond level 20.

#![cfg(since_647)]
#![cfg(before_742)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_ver::TypeId;

/// magic:sb48, 192:24.
const HOME_TELEPORT: i32 = 192 << 16 | 24;
const REFUSAL: &str = "A mysterious force blocks your teleport spell!";

fn refused_at(engine: &mut Engine, client: &mut HarnessClient, x: u16, z: u16) -> bool {
    engine.harness_telejump(client.pid, x, 0, z);
    for _ in 0..4 {
        engine.cycle();
    }
    client.packets();
    client.if_button(1, HOME_TELEPORT, 0xFFFF, TypeId::from_int(-1));
    let mut packets = Vec::new();
    for _ in 0..3 {
        engine.cycle();
        packets.extend(client.packets());
    }
    HarnessClient::game_messages(&packets)
        .iter()
        .any(|(_, t)| t == REFUSAL)
}

#[test]
fn the_wilderness_stops_at_level_56() {
    runner::on_loaded_engine(|engine| {
        engine.harness_reset();
        let mut client = engine.harness_login_returning("edgewalker").expect("login");
        engine.cycle();
        // Level 56, the top row.
        assert!(
            refused_at(engine, &mut client, 3100, 3967),
            "level 56 should refuse"
        );
        // Mapsquare 49,71: north of the map, not Wilderness in 2011.
        assert!(
            !refused_at(engine, &mut client, 3160, 4570),
            "mapsquare 49,71 is not Wilderness"
        );
        // One row past the top.
        assert!(
            !refused_at(engine, &mut client, 3100, 3968),
            "z 3968 is past level 56"
        );
    });
}

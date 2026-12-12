//! A tool leprechaun's Teleport on a free world: Vinesweeper's square (25_73) is not loaded
//! there, so he sends nobody.

#![cfg(all(since_647, before_742))]

use rs_engine::counters::{self, COUNTERS};
use rs_engine::harness::HarnessClient;
use rs_test::runner;

#[test]
fn a_free_worlds_leprechaun_does_not_teleport() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let errors = counters::get(&COUNTERS.script_errors);
        engine.harness_reset();
        let lep = engine
            .cache
            .npcs
            .get_by_debugname("farming_tools_leprechaun")
            .expect("npc")
            .id;
        let (nid, at) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == lep)
            .map(|n| (n.npc.uid.nid(), n.npc.pathing.coord))
            .expect("the Lumbridge leprechaun is on a free world");
        let mut client = engine.harness_login_returning("lep_free").expect("login");
        for _ in 0..10 {
            engine.cycle();
        }
        engine.harness_telejump(client.pid, at.x() + 1, 0, at.z());
        engine.cycle();
        client.packets();
        client.op_npc(4, nid);
        let mut said = Vec::new();
        for _ in 0..12 {
            engine.cycle();
            said.extend(HarnessClient::game_messages(&client.packets()));
        }
        assert!(
            said.iter()
                .any(|(_, t)| t == "You need to be on a members' server to use this feature."),
            "{said:?}"
        );
        let c = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(c.x() >> 6 == at.x() >> 6 && c.z() >> 6 == at.z() >> 6);
        assert_eq!(counters::get(&COUNTERS.script_errors), errors);
    });
}

//! Brian's Archery Supplies in Rimmington, as 2011 had it (wiki rev 523250, 2011-04-17; members No):
//! Brian (cache 786's `salesman_ranging`) trades from cache 786's `salesman_ranging` inventory, stocked as
//! the wiki and cache 742 stock it. The case checks his shop's stock opening rather than the shop
//! interface, which 742 draws differently. No source gives his Talk-to, so it isn't tested.

// 742's shopkeepers say "This shop is not open on this world yet." until its shop runs on
// interface 1265, so the stock never opens there.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_test::runner;
use rs_ver::TypeId;

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

#[test]
fn brian_trades_his_archery_supplies() {
    runner::on_loaded_engine(|engine| {
        let brian = id(engine, "npc", "salesman_ranging");
        let (nid, x, z) = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == brian)
            .map(|n| {
                (
                    n.npc.uid.nid(),
                    n.npc.pathing.coord.x(),
                    n.npc.pathing.coord.z(),
                )
            })
            .expect("Brian is spawned in Rimmington");
        engine.harness_reset();
        let mut client = engine.harness_login_returning("archer").expect("login");
        engine.cycle();
        engine.harness_telejump(client.pid, x, 0, z + 1);
        for _ in 0..3 {
            engine.cycle();
        }
        client.packets();
        let _ = engine.script_errors.take();

        client.op_npc(3, nid);
        let shop = id(engine, "inv", "salesman_ranging");
        let mut opened = false;
        for _ in 0..10 {
            engine.cycle();
            client.packets();
            if engine
                .harness_player(client.pid)
                .unwrap()
                .vars
                .get(118)
                .as_int()
                == shop.int()
            {
                opened = true;
                break;
            }
        }
        assert!(opened, "Trade sets the shop varp to Brian's stock");
        // The player's own copy when shops are per player (647's `scope=temp`), else the world's.
        let pid = client.pid;
        let stock = |engine: &Engine, obj: &str| {
            let obj = id(engine, "obj", obj);
            engine
                .harness_player(pid)
                .and_then(|p| p.invs.get(&shop))
                .or_else(|| engine.invs.get(&shop))
                .map(|inv| inv.total(obj))
        };
        assert_eq!(stock(engine, "steel_arrow"), Some(100));
        assert_eq!(stock(engine, "mithril_arrow"), Some(30));
        assert_eq!(stock(engine, "adamant_arrow"), Some(0));
        assert_eq!(stock(engine, "maple_longbow"), Some(10));
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

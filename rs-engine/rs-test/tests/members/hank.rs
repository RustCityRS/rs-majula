//! Hank's Fishing Shop in Lumbridge, as 2011 had it (wiki "Hank's Fishing Shop" rev 536539,
//! 2011-04-10): Hank (cache 786's `lum_fish_shopkeeper`, npc 8864) trades from cache 786's
//! `fishingshop_lum`, stocked as the wiki and cache 742 stock it. Trade opens it; Talk-to asks first
//! (Void's lines, unconfirmed). The cases check the shop's stock opening rather than the shop
//! interface, which 742 draws differently.

// 742's shopkeepers say "This shop is not open on this world yet." until its shop runs on
// interface 1265, so the stock never opens there.
#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_test::runner;
use rs_test::talk::{converse, talk_to};
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        _ => engine.cache.invs.get_by_debugname(name).map(|t| t.id),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// A player beside Hank: the client and Hank's nid.
fn at_hank(engine: &mut Engine, name: &str) -> (HarnessClient, u16) {
    let hank = id(engine, "npc", "lum_fish_shopkeeper");
    let (nid, x, z) = engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == hank)
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
        .expect("Hank is spawned");
    // Hank stands behind his counter: stand on a free tile he could step to.
    let (sx, sz) = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dz)| {
            rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !rsmod::is_flagged(
                    x.wrapping_add_signed(dx as i16),
                    z.wrapping_add_signed(dz as i16),
                    0,
                    0x100 | 0x200000,
                )
        })
        .map(|(dx, dz)| {
            (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            )
        })
        .expect("a tile beside Hank");
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.cycle();
    engine.harness_telejump(client.pid, sx, 0, sz);
    for _ in 0..3 {
        engine.cycle();
    }
    client.packets();
    (client, nid)
}

/// Hank's stock of `obj`, if his shop has opened: the player's own copy when shops are per
/// player (647's `scope=temp`), else the world's (`scope=shared`).
fn stock(engine: &Engine, obj: &str) -> Option<u32> {
    let shop = id(engine, "inv", "fishingshop_lum");
    let obj = id(engine, "obj", obj);
    engine
        .player_list
        .players
        .iter()
        .flatten()
        .find_map(|p| p.player.invs.get(&shop))
        .or_else(|| engine.invs.get(&shop))
        .map(|inv| inv.total(obj))
}

#[test]
fn hank_trades_and_talks_his_way_to_his_shop() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // Talk-to, then Farewell: nothing opens.
        let (mut client, nid) = at_hank(engine, "hank_browser");
        let _ = engine.script_errors.take();
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["Farewell."], 30);
        // The chat box splits a long line over its text components: read them as one.
        let said = talk
            .texts
            .join(" ")
            .replace("<br>", " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            said.contains(
                "Good day to you! Welcome to my fishing shop. Would you like to buy some fishing equipment or sell some fish?"
            ),
            "{:?}",
            talk.texts
        );
        assert!(
            stock(engine, "fishing_rod").is_none(),
            "Farewell opens nothing"
        );

        // Talk-to, then the supplies: his shop opens with 2011's stock.
        let (mut client, nid) = at_hank(engine, "hank_customer");
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &["Can I see your fishing supplies?"],
            30,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(stock(engine, "fishing_rod"), Some(10), "{:?}", talk.texts);
        assert_eq!(stock(engine, "net"), Some(5));
        assert_eq!(stock(engine, "crayfish_cage"), Some(10));
        assert_eq!(stock(engine, "feather"), Some(1000));

        // Trade opens it too.
        let (mut client, nid) = at_hank(engine, "hank_trader");
        client.op_npc(3, nid);
        let mut opened = false;
        for _ in 0..10 {
            engine.cycle();
            client.packets();
            let player = engine.harness_player(client.pid).unwrap();
            let shop = id(engine, "inv", "fishingshop_lum");
            if player.vars.get(118).as_int() == shop.int() {
                opened = true;
                break;
            }
        }
        assert!(opened, "Trade sets the shop varp to Hank's stock");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// Hank's restock rates (ticks per unit): each item's rate in 289's fishing shops (the same
/// across them: net, rods 100; bait, feathers 1; raw shrimps 300, herring 900, anchovies 1200,
/// trout 1500, pike 1800, salmon 2100; raw sardine 600 from Catherby's, the one 289 shop whose
/// base for it is 0 as Hank's). 289 has no crayfish cage or raw crayfish and no dated source
/// gives theirs: they carry no rate (0, never restocking).
#[test]
fn hank_restocks_at_289s_rates_and_leaves_crayfish_unrated() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let shop = engine
            .cache
            .invs
            .get_by_debugname("fishingshop_lum")
            .expect("fishingshop_lum");
        let rates: Vec<i32> = shop
            .stockrate
            .as_deref()
            .expect("stock rates")
            .iter()
            .map(|&r| r as i32)
            .collect();
        assert_eq!(
            rates,
            [100, 100, 100, 0, 1, 1, 300, 600, 900, 1200, 1500, 1800, 2100, 0]
        );
    });
}

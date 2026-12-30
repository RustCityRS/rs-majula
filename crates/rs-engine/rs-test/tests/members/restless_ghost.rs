//! 2011's reworked Restless Ghost, played through as the client does:
//! Father Aereck (456) starts it; Father Urhney (458) gives the Amulet of
//! Ghostspeak; the ghost (457), risen from the opened coffin (2145 at
//! 3249,3192), tells of its skull; the swamp rocks (47713 at 3234,3145) give
//! the muddy skull and raise a skeleton warlock; the skull in the open coffin
//! (15061) ends it with the 2011 wiki's reward (The Restless Ghost,
//! 2011-05-22): 125 Prayer experience and 5 ancient bones.

#![cfg(since_530)]

/// 647's dialogue follows the 2011 recordings (#205); 530 and the 742 port keep main's wording.
const TEXT_2011: bool = cfg!(all(since_647, before_742));

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
#[cfg(since_647)]
use rs_protocol::network::game::client_prot::ClientProt;
#[cfg(since_647)]
use rs_test::life;
#[cfg(all(since_647, before_742))]
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::world;
#[cfg(since_647)]
use rs_test::talk::settexts;
use rs_test::talk::{converse, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rsmod::rsmod::collision::collision_strategy::CollisionType;

#[cfg(all(since_647, before_742))]
const AERECK: u16 = 456;
#[cfg(since_647)]
const GHOST: u16 = 457;
const URHNEY: u16 = 458;
#[cfg(since_647)]
const WARLOCK: u16 = 459;
const PRIESTSTART: u16 = 107;
#[cfg(all(since_647, before_742))]
const PRAYER: usize = 5;
#[cfg(since_647)]
const COFFIN: (u16, u16, u16) = (2145, 3249, 3192);
#[cfg(since_647)]
const OPEN_COFFIN: u16 = 15061;
#[cfg(since_647)]
const ROCKS: (u16, u16, u16) = (47713, 3234, 3145);

fn id(engine: &Engine, obj: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(obj).unwrap().id
}

/// A player at `stage`, beside the npc `npc` (or at `at`), carrying `objs`
/// and wearing `worn`.
fn player(
    engine: &mut Engine,
    stage: i32,
    objs: &[&str],
    worn: Option<&str>,
    at: (u16, u16),
) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning("ghostbuster")
        .expect("login");
    for _ in 0..10 {
        engine.tick();
    }
    engine.harness_telejump(client.pid, at.0, 0, at.1);
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let worn_inv = engine.cache.invs.get_by_debugname("worn").unwrap().id;
    let ids: Vec<TypeId> = objs.iter().map(|o| id(engine, o)).collect();
    let worn_id = worn.map(|o| id(engine, o));
    let p = engine.harness_player_mut(client.pid).unwrap();
    p.vars.set(PRIESTSTART, VarValue::Int(stage));
    let backpack = p.invs.get_mut(&inv).unwrap();
    for (slot, id) in ids.into_iter().enumerate() {
        backpack.set(slot as u16, id, 1);
    }
    if let Some(w) = worn_id {
        // The amulet's slot: wearpos front is 2.
        p.invs.get_mut(&worn_inv).unwrap().set(2, w, 1);
    }
    for _ in 0..3 {
        engine.tick();
    }
    client.packets();
    client
}

fn npc_near(engine: &Engine, npc: u16) -> Option<(Nid, u16, u16)> {
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == TypeId::new(npc))
        .map(|n| {
            (
                n.npc.uid.nid(),
                n.npc.pathing.coord.x(),
                n.npc.pathing.coord.z(),
            )
        })
}

fn stage(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(PRIESTSTART)
        .as_int()
}

fn total(engine: &Engine, client: &HarnessClient, inv: &str, obj: &str) -> i64 {
    let inv = engine.cache.invs.get_by_debugname(inv).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(id(engine, obj)) as i64
}

#[cfg(since_647)]
fn oploc1(client: &mut HarnessClient, (loc, x, z): (u16, u16, u16)) {
    client.op_loc(1, x, z, TypeId::new(loc));
}

/// Opens the shut coffin. A case before this one on the shared engine may have left it
/// open (300 ticks, and the harness reset leaves locs as they are): closed first, then.
#[cfg(since_647)]
fn open_the_coffin(engine: &mut Engine, client: &mut HarnessClient) {
    let (shut, x, z) = COFFIN;
    let here = |engine: &Engine, id: u16| {
        engine
            .zones
            .zone(x, 0, z)
            .and_then(|zone| zone.get_loc(x, z, TypeId::from(id)))
            .is_some()
    };
    if !here(engine, shut) {
        assert!(here(engine, OPEN_COFFIN), "the coffin is open or shut");
        oploc1(client, (OPEN_COFFIN, x, z));
        // The open coffin is reached from another tile than the shut one: a few steps.
        let mut said = Vec::new();
        for _ in 0..12 {
            if here(engine, shut) {
                break;
            }
            said.extend(messages(engine, client, 1));
        }
        assert!(here(engine, shut), "the open coffin closes: {said:?}");
    }
    oploc1(client, COFFIN);
}

#[cfg(since_647)]
fn messages(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..n {
        engine.tick();
        let packets = client.packets();
        said.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
        // Interface texts too (the quest scroll's lines).
        said.extend(settexts(&packets).into_iter().map(|(_, t)| t));
    }
    said
}

/// The npc's nid and a tile beside it that one step from the npc reaches, so no wall stands
/// between (npcs wander: Father Urhney's east was at times the outside of his shack).
fn beside(engine: &Engine, npc: u16) -> (Nid, (u16, u16)) {
    let (nid, x, z) = npc_near(engine, npc).expect("spawned");
    let at = [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)]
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
        .expect("a tile beside the npc");
    (nid, at)
}

/// "I'm looking for a quest." opens 2011's quest-start window (interface 178), and its Yes
/// (component 73, IF_BUTTON1 `p4(com) p2_alt3(obj) p2_alt1(slot)`) starts the quest with 2011's
/// lines (2011-04-20 and 2011-06-24 recordings).
#[cfg(before_742)]
#[cfg(since_647)]
#[test]
fn father_aereck_starts_the_quest() {
    runner::on_loaded_engine(|engine| {
        let (nid, at) = beside(engine, AERECK);
        let mut client = player(engine, 0, &[], None, at);
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &["I'm looking for a quest."], 60);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .is_interface_open(178),
            "the quest-start window; {:?}",
            talk.texts
        );
        client.if_button(1, (178 << 16) | 73, 0xFFFF, TypeId::NULL);
        let talk = converse(engine, &mut client, &[], 60);
        assert!(
            talk.said("He's currently living in a little shack in the south of Lumbridge Swamps, near the coast."),
            "{:?}",
            talk.texts
        );
        assert_eq!(stage(engine, &client), 1);
    });
}

#[test]
fn father_urhney_gives_the_amulet() {
    runner::on_loaded_engine(|engine| {
        let (nid, at) = beside(engine, URHNEY);
        let mut client = player(engine, 1, &[], None, at);
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[
                "Father Aereck sent me to talk to you.",
                if TEXT_2011 {
                    "A ghost is haunting his graveyard."
                } else {
                    "He's got a ghost haunting his graveyard."
                },
            ],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert_eq!(
            stage(engine, &client),
            2,
            "{:?} {:?}",
            talk.texts,
            talk.messages
        );
        assert_eq!(total(engine, &client, "inv", "amulet_of_ghostspeak"), 1);
        let amulet = if TEXT_2011 {
            "It is a ghostspeak amulet."
        } else {
            "It is an Amulet of Ghostspeak."
        };
        assert!(talk.said(amulet), "{:?}", talk.texts);
    });
}

// 2011's rework; 530 has the quest before it.
#[cfg(since_647)]
#[test]
fn the_ghost_rises_and_asks_for_its_skull() {
    runner::on_loaded_engine(|engine| {
        let mut client = player(engine, 2, &[], Some("amulet_of_ghostspeak"), (3249, 3191));
        open_the_coffin(engine, &mut client);
        messages(engine, &mut client, 6);
        let (nid, _, _) = npc_near(engine, GHOST).expect("the ghost rises from the coffin");
        talk_to(&mut client, nid);
        let talk = converse(
            engine,
            &mut client,
            &[if TEXT_2011 {
                "Yep. Now, tell me what the problem is."
            } else {
                "Yep, now tell me what the problem is."
            }],
            80,
        );
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
        assert!(talk.said("attacked by a warlock"), "{:?}", talk.texts);
        assert_eq!(stage(engine, &client), 3);
    });
}

// 2011's rework; 530 has the quest before it.
#[cfg(since_647)]
#[test]
fn the_rocks_give_the_skull_and_raise_a_warlock() {
    runner::on_loaded_engine(|engine| {
        // A walkable tile beside the 2x2 rocks.
        let at = [
            (-1, 0),
            (-1, 1),
            (0, -1),
            (1, -1),
            (2, 0),
            (2, 1),
            (0, 2),
            (1, 2),
        ]
        .into_iter()
        .map(|(dx, dz)| {
            (
                ROCKS.1.wrapping_add_signed(dx),
                ROCKS.2.wrapping_add_signed(dz),
            )
        })
        .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
        .expect("a walkable tile beside the rocks");
        let mut client = player(engine, 3, &[], None, at);
        oploc1(&mut client, ROCKS);
        // "You take the skull from the pile of rocks." is a message box.
        let said = converse(engine, &mut client, &[], 30).messages;
        assert!(
            said.iter().any(|m| m == "A skeleton warlock has appeared."),
            "{said:?}"
        );
        assert_eq!(total(engine, &client, "inv", "ghostskull"), 1);
        assert_eq!(stage(engine, &client), 4);
        assert!(npc_near(engine, WARLOCK).is_some(), "the warlock");
        // rocks_restless_ghost (varpbit 2130): bit 2 of varp 728.
        let v = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(728)
            .as_int();
        assert_eq!(v >> 2 & 1, 1, "the rocks show no skull");
    });
}

// 2011's rework; 530 has the quest before it.
#[cfg(all(since_647, before_742))]
#[test]
fn the_skull_in_the_coffin_lays_the_ghost_to_rest() {
    runner::on_loaded_engine(|engine| {
        let skull = id(engine, "ghostskull");
        let mut client = player(engine, 4, &["ghostskull"], None, (3249, 3191));
        let prayer = engine.harness_player(client.pid).unwrap().stats.xp[PRAYER];
        open_the_coffin(engine, &mut client);
        messages(engine, &mut client, 6);
        client.op_loc_t(
            COFFIN.1,
            COFFIN.2,
            TypeId::new(OPEN_COFFIN),
            BACKPACK,
            0,
            skull,
        );
        // The thanks is a cutscene in a copy of the graveyard (wF-YAXF6z6c,
        // 2011-05-22, 309s to 331s): tick by tick, where the player stands and
        // what is sent.
        let mut said = Vec::new();
        let mut ticks = Vec::new();
        for _ in 0..50 {
            engine.tick();
            let packets = client.packets();
            said.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, t)| t),
            );
            said.extend(settexts(&packets).into_iter().map(|(_, t)| t));
            let c = engine.harness_player(client.pid).unwrap().pathing.coord;
            ticks.push(((c.x(), c.z()), packets));
        }
        // Five 2011 recordings have "into" (void-634's "in").
        assert!(
            said.iter().any(|m| m == "You put the skull into the coffin."),
            "{said:?}"
        );
        // The ghost's chat box, with no continue (wF-YAXF6z6c 311.5s).
        assert!(
            said.iter().any(|m| m == "Release! Thank you, stranger."),
            "{said:?}"
        );
        let sent = |packets: &[(u16, Vec<u8>)], text: &str| {
            packets
                .iter()
                .any(|(_, b)| b.windows(text.len()).any(|w| w == text.as_bytes()))
        };
        // Overhead, "Release! Thank you" (312s) then "stranger." (314s), in
        // ticks of their own (the chat box's line has both).
        let release = ticks
            .iter()
            .position(|(_, p)| sent(p, "Release! Thank you") && !sent(p, "Release! Thank you,"))
            .expect("the ghost says Release! Thank you overhead");
        let stranger = ticks
            .iter()
            .position(|(_, p)| sent(p, "stranger.") && !sent(p, "Release!"))
            .expect("the ghost says stranger. overhead");
        assert!(stranger > release, "{release} then {stranger}");
        // Out of the world into the copy, then back to the coffin.
        let (x, z) = ticks[release].0;
        assert!(
            x.abs_diff(3249) > 64 || z.abs_diff(3191) > 64,
            "the thanks is in a copy, not at the coffin: {x},{z}"
        );
        // Back on the tile the skull was put in from.
        let away = ticks
            .iter()
            .position(|((x, z), _)| x.abs_diff(3249) > 64 || z.abs_diff(3191) > 64)
            .expect("into the copy");
        assert!(away > 0);
        let stood = ticks[away - 1].0;
        assert!(
            stood.0.abs_diff(COFFIN.1) <= 2 && stood.1.abs_diff(COFFIN.2) <= 2,
            "the skull is put in beside the coffin: {stood:?}"
        );
        assert_eq!(ticks.last().unwrap().0, stood, "back at the coffin");
        assert!(npc_near(engine, GHOST).is_none(), "the ghost is gone");
        // 2011's scroll (2011-04-20 i7PABMV6o2k, 351s).
        for line in [
            "You have completed The Restless Ghost!",
            "1 Quest Point,",
            "125 Prayer XP and five",
            "ancient bones",
        ] {
            assert!(
                said.iter().any(|m| m == line),
                "the 2011 scroll shows {line:?}; {said:?}"
            );
        }
        assert_eq!(stage(engine, &client), 5, "complete");
        assert_eq!(total(engine, &client, "inv", "ghostskull"), 0);
        assert_eq!(total(engine, &client, "inv", "restless_bones"), 5);
        assert_eq!(
            engine.harness_player(client.pid).unwrap().stats.xp[PRAYER] - prayer,
            1250,
            "125 Prayer xp, in tenths"
        );
        let v = engine
            .harness_player(client.pid)
            .unwrap()
            .vars
            .get(728)
            .as_int();
        assert_eq!(v >> 1 & 1, 1, "the coffin shows the skull");
    });
}

// The skeleton warlock drops a pile of regular bones and nothing else (2011
// wiki, Skeleton warlock, rev 557408, 2011-05-22; 289's skull skeleton drops
// bones only): the default drop.
#[cfg(since_647)]
#[test]
fn the_warlock_leaves_bones() {
    runner::on_loaded_engine(|engine| {
        let at = [(-1, 0), (-1, 1), (0, -1), (1, -1), (2, 0), (2, 1), (0, 2), (1, 2)]
            .into_iter()
            .map(|(dx, dz)| {
                (
                    ROCKS.1.wrapping_add_signed(dx),
                    ROCKS.2.wrapping_add_signed(dz),
                )
            })
            .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
            .expect("a walkable tile beside the rocks");
        let mut client = player(engine, 3, &[], None, at);
        oploc1(&mut client, ROCKS);
        converse(engine, &mut client, &[], 30);
        let (nid, _, _) = npc_near(engine, WARLOCK).expect("the warlock");
        let p = engine.harness_player_mut(client.pid).unwrap();
        for skill in [0, 1, 2, 3] {
            p.stats.levels[skill] = 99;
            p.stats.base_levels[skill] = 99;
            p.stats.xp[skill] = 13_034_431;
        }
        life::set(p, 99 * life::SCALE);
        world::ready_to_fight(&mut client);
        client.op_npc(2, nid);
        let mut last = None;
        for tick in 0..120 {
            match engine.get_npc_mut(nid) {
                Some(n) if n.npc.uid.id() == TypeId::new(WARLOCK) => {
                    n.npc.stats.levels[rs_pack::types::NpcStat::Hitpoints as usize] = 1;
                    let c = n.npc.pathing.coord;
                    last = Some((c.x(), c.z()));
                }
                _ => {}
            }
            if let Some(p) = engine.harness_player_mut(client.pid) {
                life::set(p, 99 * life::SCALE);
            }
            engine.tick();
            client.packets();
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
        }
        assert!(npc_near(engine, WARLOCK).is_none(), "the warlock is dead");
        let (x, z) = last.expect("the warlock stood somewhere");
        let bones = id(engine, "bones");
        let me = engine.harness_player(client.pid).unwrap().uid.username37();
        assert!(
            engine.zones.find_obj(x, 0, z, bones, Some(me)).is_some(),
            "bones where the warlock fell ({x},{z})"
        );
    });
}

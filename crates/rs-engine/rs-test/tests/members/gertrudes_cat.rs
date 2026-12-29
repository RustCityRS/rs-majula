//! Gertrude's Cat at 2011 (rev 647): searching the crates for the kitten.
//!
//! Sources: 289's quest_fluffs (Gertrude's Cat, the sardine step picks a crate
//! and the search finds the kitten); the crates are 647 locs (gertrudeempty_crate,
//! l51_54.jm2), so the search is on the loc. The crate coordinates are a pick
//! of 647 crate locs (listed in the PR for Tyler).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use crate::client_packet::ClientPacket;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse};
use rs_util::Nid;
use rs_ver::TypeId;

const COOKING: usize = 7;

/// Crate loc at square 51_54, tile 40 44.
const CRATE: (u16, u16) = (3304, 3500);
const OTHER: (u16, u16) = (3310, 3498);

fn ty(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let id = match kind {
        "obj" => engine.cache.objs.get_by_debugname(name).map(|t| t.id),
        "varp" => engine.cache.varps.get_by_debugname(name).map(|t| t.id),
        "npc" => engine.cache.npcs.get_by_debugname(name).map(|t| t.id),
        "loc" => engine.cache.locs.get_by_debugname(name).map(|t| t.id),
        _ => unreachable!(),
    };
    id.unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn kittens(engine: &mut Engine, name: &str, stage: i32, crate_xz: (u16, u16)) -> bool {
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    engine.tick();
    let packed = (i32::from(CRATE.0) << 14) | i32::from(CRATE.1);
    for (v, val) in [("fluffs", stage), ("fluffs_crate", packed)] {
        let id = ty(engine, "varp", v);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(id.g2(), VarValue::Int(val));
    }
    engine.tick();
    client.packets();
    engine.harness_telejump(client.pid, crate_xz.0 + 1, 0, crate_xz.1);
    for _ in 0..2 {
        engine.tick();
    }
    client.packets();
    let l = ty(engine, "loc", "gertrudeempty_crate");
    client.op_loc(1, crate_xz.0, crate_xz.1, l);
    for _ in 0..16 {
        engine.tick();
    }
    let o = ty(engine, "obj", "kittenobject");
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o)
        > 0
}

/// The sardine step's crate holds the kitten; any other crate is empty.
#[test]
fn crate_search_finds_kitten_only_in_the_chosen_crate() {
    runner::on_loaded_engine(|engine| {
        assert!(kittens(engine, "gc_hit", 4, CRATE), "chosen crate");
        assert!(!kittens(engine, "gc_miss", 4, OTHER), "other crate");
        assert!(!kittens(engine, "gc_early", 3, CRATE), "before the sardine");
    });
}

/// The six crates the kitten can be in, and the ways in and out of the lumber mill.
const CRATES: [(u16, u16); 6] = [
    (3304, 3500),
    (3310, 3498),
    (3302, 3508),
    (3303, 3509),
    (3310, 3513),
    (3302, 3514),
];
const GERTRUDE: (u16, u16) = (3151, 3410);
const FENCE: (u16, u16) = (3295, 3498);
const LADDER: (u16, u16) = (3310, 3509);
/// Doogle leaves on the ground south of Gertrude's house (o49_53), the dairy cow (l50_51).
const LEAVES: (u16, u16) = (3151, 3399);
const COW: (u16, u16) = (3252, 3275);

struct Play<'a> {
    engine: &'a mut Engine,
    client: HarnessClient,
}

impl Play<'_> {
    fn settle(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.engine.tick();
        }
        self.client.packets();
    }

    fn at(&self) -> (u16, u8, u16) {
        let c = self.engine.harness_player(self.client.pid).unwrap().pathing.coord;
        (c.x(), c.y(), c.z())
    }

    fn var(&self, name: &str) -> i32 {
        let id = ty(self.engine, "varp", name);
        self.engine
            .harness_player(self.client.pid)
            .unwrap()
            .vars
            .get(id.g2())
            .as_int()
    }

    fn count(&self, name: &str) -> i32 {
        let o = ty(self.engine, "obj", name);
        let inv = self.engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let player = self.engine.harness_player(self.client.pid);
        let player = player.unwrap_or_else(|| panic!("logged out before counting {name}"));
        player.invs.get(&inv).unwrap().total(o) as i32
    }

    fn slot(&self, name: &str) -> u16 {
        let o = ty(self.engine, "obj", name);
        let inv = self.engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let player = self.engine.harness_player(self.client.pid).unwrap();
        let bag = player.invs.get(&inv).unwrap();
        (0..28u16)
            .find(|&slot| bag.has_at(slot, o))
            .unwrap_or_else(|| panic!("{name} is held"))
    }

    fn give(&mut self, slot: u16, name: &str, count: u32) {
        let o = ty(self.engine, "obj", name);
        let inv = self.engine.cache.invs.get_by_debugname("inv").unwrap().id;
        self.engine
            .harness_player_mut(self.client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(slot, o, count);
    }

    /// A long journey between towns.
    fn travel(&mut self, (x, z): (u16, u16)) {
        self.client.send(ClientProt::NoTimeout, &[]);
        self.engine.harness_telejump(self.client.pid, x, 0, z);
        self.settle(3);
    }

    /// Clicks the floor at or beside a thing, as a player does before using it.
    fn walk(&mut self, (x, z): (u16, u16)) {
        self.client.send(ClientProt::NoTimeout, &[]);
        self.client.move_gameclick(x, z);
        self.settle(30);
    }

    fn talk(&mut self, choices: &[&str]) -> Conversation {
        // An op that opens no box runs the whole count: it must end before the
        // server drops a silent client (100 ticks).
        self.client.send(ClientProt::NoTimeout, &[]);
        let t = converse(self.engine, &mut self.client, choices, 80);
        assert!(t.unanswered.is_none(), "{:?}", t.unanswered);
        t
    }

    /// The nearest npc of the type: shilop is also spawned far away.
    fn nid(&self, name: &str) -> Nid {
        let want = ty(self.engine, "npc", name);
        let (x, _, z) = self.at();
        self.engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| n.npc.uid.id() == want)
            .min_by_key(|n| {
                let c = n.npc.pathing.coord;
                c.x().abs_diff(x).max(c.z().abs_diff(z))
            })
            .unwrap_or_else(|| panic!("{name} is spawned"))
            .npc
            .uid
            .nid()
    }

    fn talk_npc(&mut self, name: &str, choices: &[&str]) -> Conversation {
        let nid = self.nid(name);
        self.client.op_npc(1, nid);
        self.talk(choices)
    }

    fn use_on_npc(&mut self, obj: &str, name: &str) -> Conversation {
        let (nid, slot, id) = (self.nid(name), self.slot(obj), ty(self.engine, "obj", obj));
        let at = self.engine.npc_list.npcs.iter().flatten();
        let at = at.into_iter().find(|n| n.npc.uid.nid() == nid).unwrap();
        let at = at.npc.pathing.coord;
        self.walk((at.x(), at.z()));
        self.client.op_npc_t(nid, BACKPACK, slot, id);
        self.talk(&[])
    }

    fn op_loc1(&mut self, name: &str, (x, z): (u16, u16)) {
        let loc = ty(self.engine, "loc", name);
        self.client.op_loc(1, x, z, loc);
        self.talk(&[]);
    }

    /// Searches the crates in turn until one holds the kitten.
    fn search_crates(&mut self) -> (u16, u16) {
        for crate_at in CRATES {
            self.walk(crate_at);
            self.op_loc1("gertrudeempty_crate", crate_at);
            if self.count("kittenobject") == 1 {
                return crate_at;
            }
        }
        panic!("no crate holds the kitten");
    }

    fn squeeze_in(&mut self) {
        self.op_loc1("qip_gertrude_tall_fence_broken", FENCE);
        assert_eq!(self.at(), (FENCE.0 + 1, 0, FENCE.1), "into the lumber mill");
    }

    fn climb_up(&mut self) {
        self.walk(LADDER);
        self.op_loc1("fai_varrock_ladder", LADDER);
        assert_eq!(self.at().1, 1, "up the ladder, stood at {:?}", self.at());
    }

    fn climb_down(&mut self) {
        self.walk(LADDER);
        self.op_loc1("fai_varrock_laddertop", LADDER);
        assert_eq!(self.at().1, 0, "down the ladder, stood at {:?}", self.at());
    }
}

/// From the first talk to the reward, through the spawned npcs, the fence, the ladder and
/// the crates. Long journeys between towns are moved; bought things are handed over.
#[test]
fn gertrudes_cat_plays_from_gertrude_to_the_reward() {
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let client = engine.harness_login_returning("gc_full").expect("login");
        let mut p = Play { engine, client };
        p.settle(5);
        for name in ["fluffs", "fluffs_crate", "cat_growth"] {
            let id = ty(p.engine, "varp", name);
            let varp = p.engine.cache.varps.get_by_id(id).unwrap();
            assert_eq!(varp.scope, VarPlayerScope::Perm, "{name} is saved");
        }
        p.give(0, "coins", 100);
        p.give(1, "bucket_empty", 1);
        p.give(2, "raw_sardine", 1);

        p.travel((GERTRUDE.0 + 1, GERTRUDE.1));
        p.talk_npc("gertrude", &["Well, I suppose I could."]);
        assert_eq!(p.var("fluffs"), 1, "started");

        p.travel((3222, 3436));
        // The boys wander the market: stand by the one spoken to.
        let boy = p.nid("shilop");
        let at = p.engine.npc_list.npcs.iter().flatten().find(|n| n.npc.uid.nid() == boy);
        let at = at.unwrap().npc.pathing.coord;
        p.travel((at.x(), at.z()));
        let t = p.talk_npc("shilop", &["What will make you tell me?", "Okay then, I'll pay."]);
        let errors = p.engine.script_errors.take();
        assert_eq!(
            p.var("fluffs"),
            2,
            "paid the boy: said {:?}, chat {:?}, errors {errors:?}",
            t.texts,
            t.messages
        );
        assert_eq!(p.count("coins"), 0);

        p.travel((COW.0 - 1, COW.1));
        p.op_loc1("fat_cow", COW);
        assert_eq!(p.count("bucket_milk"), 1, "milked the cow");

        p.travel((LEAVES.0, LEAVES.1 + 2));
        let leaves = ty(p.engine, "obj", "doogleleaves");
        p.client.op_obj(3, LEAVES.0, LEAVES.1, leaves);
        p.talk(&[]);
        assert_eq!(p.count("doogleleaves"), 1, "picked the leaves");
        let (used, target) = (p.slot("doogleleaves"), p.slot("raw_sardine"));
        let sardine = ty(p.engine, "obj", "raw_sardine");
        p.client
            .if_button_t(BACKPACK, used, leaves, BACKPACK, target, sardine);
        p.talk(&[]);
        assert_eq!(p.count("seasoned_sardine"), 1, "doogle sardine");

        p.travel((FENCE.0, FENCE.1 - 2));
        p.squeeze_in();
        p.climb_up();
        p.use_on_npc("bucket_milk", "gertrudescat");
        assert_eq!(p.var("fluffs"), 3, "gave milk");
        p.use_on_npc("seasoned_sardine", "gertrudescat");
        assert_eq!(p.var("fluffs"), 4, "gave the sardine");
        p.climb_down();

        let first = p.search_crates();
        // Dropped, it runs back to another crate.
        let mut drop = ClientPacket::new();
        let kitten = ty(p.engine, "obj", "kittenobject");
        drop.p4(BACKPACK)
            .p2_alt3(kitten.int())
            .p2_alt1(i32::from(p.slot("kittenobject")));
        p.client.send(ClientProt::IfButton8, &drop.finish());
        p.talk(&[]);
        assert_eq!(p.count("kittenobject"), 0, "dropped");
        assert_ne!(p.search_crates(), first, "in another crate");
        p.climb_up();
        p.use_on_npc("kittenobject", "gertrudescat");
        assert_eq!(p.var("fluffs"), 5, "Fluffs went home");
        p.climb_down();
        p.walk((FENCE.0 + 1, FENCE.1));
        p.op_loc1("qip_gertrude_tall_fence_broken", FENCE);
        assert_eq!(p.at(), (FENCE.0, 0, FENCE.1), "out of the lumber mill");

        p.travel((GERTRUDE.0 + 1, GERTRUDE.1));
        let cooking = p.engine.harness_player(p.client.pid).unwrap().stats.xp[COOKING];
        let qp = p.var("qp");
        p.talk_npc("gertrude", &[]);
        p.settle(10);
        assert_eq!(p.var("fluffs"), 6, "complete");
        assert_eq!(p.var("qp"), qp + 1);
        let player = p.engine.harness_player(p.client.pid).unwrap();
        assert_eq!(player.stats.xp[COOKING] - cooking, 15250);
        assert_eq!(p.count("chocolate_cake"), 1);
        assert_eq!(p.count("stew"), 1);
        assert!(p.var("follower_obj") > 0, "a kitten follows");

        // The cat by the house takes the trigger of the type the map spawns.
        p.travel((3148, 3412));
        let t = p.talk_npc("gertrudescat_done", &[]);
        assert!(
            !t.messages.iter().any(|m| m.contains("Nothing interesting")),
            "{:?}",
            t.messages
        );
        let errors = p.engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

#[test]
fn lumberyard_dump() {
    runner::on_loaded_engine(|_engine| {
        use rsmod::rsmod::collision::collision_strategy::CollisionType;
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![(3296u16, 3498u16)];
        seen.insert(todo[0]);
        while let Some((x, z)) = todo.pop() {
            for (dx, dz) in [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)] {
                if !rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal) {
                    continue;
                }
                let next = ((x as i32 + dx as i32) as u16, (z as i32 + dz as i32) as u16);
                if (3285..=3325).contains(&next.0)
                    && (3485..=3525).contains(&next.1)
                    && seen.insert(next)
                {
                    todo.push(next);
                }
            }
        }
        for z in (3486..=3522u16).rev() {
            let row: String = (3290..=3322u16)
                .map(|x| match (seen.contains(&(x, z)), rsmod::is_flagged(x, z, 0, 0x100 | 0x200000)) {
                    (true, _) => '.',
                    (false, true) => '#',
                    (false, false) => ' ',
                })
                .collect();
            println!("MAP {z} {row}");
        }
    });
}

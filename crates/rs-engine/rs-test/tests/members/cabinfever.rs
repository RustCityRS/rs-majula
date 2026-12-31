//! Cabin Fever at 647: the hull repair that moves the quest on, and the sinking that ends it. The
//! stage numbers are this port's (the cache gives only varplayer_655 and its complete value 140;
//! see content/647/scripts/quests/quest_cabinfever/configs). The minigame's tiles are the map
//! l28_75's (origin 1792, 4800).

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::cache::varp::VarPlayerScope;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::converse;
use rs_test::world;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

fn varp(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .varps
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no varp {name}"))
        .id
}

/// A varbit's base varp and bits, from the cache's varpbit config (fever_* on fever_cannon_var and
/// fever_extra_var); a plain varp name has none.
fn bits(name: &str) -> Option<(&'static str, u32, u32)> {
    Some(match name {
        "fever_cannon" => ("fever_cannon_var", 1, 4),
        "fever_cannon_ammo" => ("fever_cannon_var", 7, 8),
        "fever_holes_in_the_hull" => ("fever_cannon_var", 28, 31),
        "fever_hole_1" => ("fever_extra_var", 2, 3),
        "fever_hole_2" => ("fever_extra_var", 6, 7),
        "fever_hole_3" => ("fever_extra_var", 8, 9),
        _ => return None,
    })
}

fn raw(engine: &Engine, client: &HarnessClient, base: &str) -> i32 {
    let id = varp(engine, base);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id.g2())
        .as_int()
}

fn set(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let (base, value) = match bits(name) {
        Some((base, start, end)) => {
            let mask = (((1u64 << (end - start + 1)) - 1) as i32) << start;
            let old = raw(engine, client, base);
            (base, (old & !mask) | ((value << start) & mask))
        }
        None => (name, value),
    };
    let id = varp(engine, base);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(id.g2(), VarValue::Int(value));
}

fn get(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    match bits(name) {
        Some((base, start, end)) => {
            let mask = ((1u64 << (end - start + 1)) - 1) as i32;
            (raw(engine, client, base) >> start) & mask
        }
        None => raw(engine, client, name),
    }
}

fn total(engine: &Engine, client: &HarnessClient, obj: &str) -> u32 {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let obj = engine.cache.objs.get_by_debugname(obj).unwrap().id;
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .map_or(0, |i| i.total(obj))
}

fn loc(engine: &Engine, name: &str) -> TypeId {
    engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"))
        .id
}

#[test]
fn sealing_the_last_hole_plugs_the_hull() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("cf_holes").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        // Our ship's third hole: level 0, 24,30 of l28_75.
        let (x, z) = (1792 + 24, 4800 + 30);
        engine.harness_telejump(client.pid, x, 0, z - 1);
        set(engine, &client, "varplayer_655", 30);
        set(engine, &client, "fever_hole_1", 2);
        set(engine, &client, "fever_hole_2", 2);
        set(engine, &client, "fever_hole_3", 1);
        let paste = engine.cache.objs.get_by_debugname("swamppaste").unwrap().id;
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .set(0, paste, 1);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        let hull = loc(engine, "fever_multi_hole_3");
        client.op_loc(1, x, z, hull);
        for _ in 0..12 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "fever_hole_3"), 2, "sealed");
        assert_eq!(get(engine, &client, "varplayer_655"), 40, "holes plugged");
        assert_eq!(total(engine, &client, "swamppaste"), 0, "the paste is used");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

#[test]
fn the_third_cannonball_sinks_the_enemy_and_ends_the_quest() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("cf_sink").expect("login");
        for _ in 0..10 {
            engine.tick();
        }
        // Our cannon: level 1, 24,33 of l28_75.
        let (x, z) = (1792 + 24, 4800 + 33);
        engine.harness_telejump(client.pid, x - 1, 1, z);
        set(engine, &client, "varplayer_655", 70);
        set(engine, &client, "fever_holes_in_the_hull", 2);
        set(engine, &client, "fever_cannon_ammo", 2);
        set(engine, &client, "fever_cannon", 3);
        for _ in 0..3 {
            engine.tick();
        }
        client.packets();
        let qp = get(engine, &client, "qp");
        let cannon = loc(engine, "fever_multi_cannon");
        client.op_loc(1, x, z, cannon);
        for _ in 0..30 {
            engine.tick();
        }
        assert_eq!(get(engine, &client, "varplayer_655"), 140, "complete");
        assert_eq!(get(engine, &client, "qp"), qp + 2, "two quest points");
        assert_eq!(total(engine, &client, "fever_piracy_book"), 1, "the book");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

// The whole quest, from Bill in the Green Ghost Inn to his coins in The Other Inn, through the
// spawned npcs and the map's locs. Only the requirements are set by hand. Moves between towns
// (and to the Port Phasmatys dock) are telejumps; every door, ladder, net and swing is played.

const SHIPS: (u16, u16) = (1792, 4800);

struct Sailor {
    client: HarnessClient,
}

impl Sailor {
    fn at(&self, engine: &Engine) -> (u16, u8, u16) {
        let c = engine
            .harness_player(self.client.pid)
            .unwrap()
            .pathing
            .coord;
        (c.x(), c.y(), c.z())
    }

    /// The player's tile as (level, x, z) local to the two ships' mapsquare.
    fn aboard(&self, engine: &Engine) -> (u8, u16, u16) {
        let (x, level, z) = self.at(engine);
        (level, x - SHIPS.0, z - SHIPS.1)
    }

    /// Runs `ticks`, clicking the chat on and taking `choices`; pirates are not what is tested.
    fn wait(&mut self, engine: &mut Engine, ticks: usize, choices: &[&str]) {
        let player = engine.harness_player_mut(self.client.pid).unwrap();
        life::set(player, 99 * life::SCALE);
        self.client.send(ClientProt::NoTimeout, &[]);
        let (x, _, z) = self.at(engine);
        world::calm(engine, x, z, 40);
        let talk = converse(engine, &mut self.client, choices, ticks);
        assert!(talk.unanswered.is_none(), "{:?}", talk.unanswered);
    }

    fn talk(&mut self, engine: &mut Engine, npc: &str, op: u8, choices: &[&str]) {
        let want = engine
            .cache
            .npcs
            .get_by_debugname(npc)
            .unwrap_or_else(|| panic!("no npc {npc}"))
            .id;
        let level = self.at(engine).1;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == want && n.npc.pathing.coord.y() == level)
            .unwrap_or_else(|| panic!("{npc} is not spawned on level {level}"))
            .npc
            .uid
            .nid();
        world::meet(engine, self.client.pid, nid);
        self.wait(engine, 2, &[]);
        self.client.op_npc(op, nid);
        self.wait(engine, 120, choices);
    }

    /// Op `op` on the loc at the ships' local tile; the player must be on its level already.
    fn ship(&mut self, engine: &mut Engine, op: u8, name: &str, level: u8, x: u16, z: u16) {
        assert_eq!(self.at(engine).1, level, "{name} is on level {level}");
        let id = loc(engine, name);
        self.client.op_loc(op, SHIPS.0 + x, SHIPS.1 + z, id);
        self.wait(engine, 20, &[]);
    }

    fn slot(&self, engine: &Engine, obj: &str) -> u16 {
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let id = engine.cache.objs.get_by_debugname(obj).unwrap().id;
        let bag = engine
            .harness_player(self.client.pid)
            .unwrap()
            .invs
            .get(&inv)
            .unwrap();
        (0..28)
            .find(|&s| bag.has_at(s, id))
            .unwrap_or_else(|| panic!("{obj} is not held"))
    }

    fn use_on(&mut self, engine: &mut Engine, obj: &str, name: &str, level: u8, x: u16, z: u16) {
        assert_eq!(self.at(engine).1, level, "{name} is on level {level}");
        let slot = self.slot(engine, obj);
        let item = engine.cache.objs.get_by_debugname(obj).unwrap().id;
        let target = loc(engine, name);
        self.client.op_loc_t(
            SHIPS.0 + x,
            SHIPS.1 + z,
            target,
            149 << 16,
            slot,
            item,
        );
        self.wait(engine, 20, &[]);
    }

    fn have(&self, engine: &Engine, obj: &str) -> u32 {
        total(engine, &self.client, obj)
    }

    fn var(&self, engine: &Engine, name: &str) -> i32 {
        get(engine, &self.client, name)
    }

    /// Below the Adventurous's deck: the locker at local (x, z), one button per item wanted.
    fn locker(&mut self, engine: &mut Engine, name: &str, spot: (u16, u16), buttons: &[&str]) {
        self.ship(engine, 1, name, 0, spot.0, spot.1);
        let interface = if name == "fever_repair_locker" {
            "quest_fever_repair_locker"
        } else {
            "quest_fever_gun_locker"
        };
        for button in buttons {
            let com = rs_test::names::com(&format!("{interface}:{button}_button"));
            self.client.if_button(1, com, 0xffff, TypeId::NULL);
            self.wait(engine, 2, &[]);
        }
        engine.harness_close_modal(self.client.pid);
        self.wait(engine, 2, &[]);
    }

    fn down_own(&mut self, engine: &mut Engine) {
        self.ship(engine, 1, "fever_ship_laddertop", 1, 23, 36);
        assert_eq!(self.aboard(engine), (0, 23, 35), "our hold");
    }

    fn up_own(&mut self, engine: &mut Engine) {
        self.ship(engine, 1, "fever_ship_ladder", 0, 23, 36);
        assert_eq!(self.aboard(engine), (1, 23, 35), "our deck");
    }

    /// From our deck to theirs on the rope. A swing may miss; the rope then stays tied.
    fn swing_across(&mut self, engine: &mut Engine) {
        self.ship(engine, 1, "fever_climbing_net", 1, 24, 31);
        assert_eq!(self.aboard(engine), (2, 24, 30), "up our mast");
        let ropes = self.have(engine, "fever_rope");
        self.use_on(engine, "fever_rope", "fever_sail1_hoistedl_climb", 2, 24, 30);
        assert!(self.have(engine, "fever_rope") < ropes, "rope tied");
        for _ in 0..60 {
            self.ship(engine, 1, "fever_climb_down_location", 2, 24, 31);
            if self.aboard(engine).0 == 1 {
                break;
            }
        }
        assert_eq!(self.aboard(engine), (1, 31, 33), "their deck");
    }

    fn swing_back(&mut self, engine: &mut Engine) {
        self.ship(engine, 1, "fever_climbing_net", 1, 31, 34);
        assert_eq!(self.aboard(engine), (2, 31, 35), "up their mast");
        let ropes = self.have(engine, "fever_rope");
        self.use_on(engine, "fever_rope", "fever_sail1_hoistedl_climb", 2, 29, 35);
        assert!(self.have(engine, "fever_rope") < ropes, "rope tied");
        for _ in 0..60 {
            self.ship(engine, 1, "fever_climb_down_location", 2, 31, 34);
            if self.aboard(engine).0 == 1 {
                break;
            }
        }
        assert_eq!(self.aboard(engine), (1, 24, 32), "our deck");
    }

    /// Powder, ramrod, ammunition, fuse, flame, fire, ramrod: from our deck by the cannon.
    fn shoot(&mut self, engine: &mut Engine, ammo: &str) {
        self.ship(engine, 1, "fever_your_gunpowder_barrel", 1, 25, 32);
        for obj in ["fever_gunpowder", "fever_cannon_prod", ammo, "fever_fuse", "fever_tinderbox"] {
            self.use_on(engine, obj, "fever_multi_cannon", 1, 24, 33);
        }
        assert_eq!(self.var(engine, "fever_cannon"), 3, "lit");
        self.ship(engine, 1, "fever_multi_cannon", 1, 24, 33);
    }

    /// Fires until `done`, fetching ammunition and fuse from the gun locker as they run out.
    fn bombard(&mut self, engine: &mut Engine, ammo: &str, done: i32) {
        for _ in 0..40 {
            if self.have(engine, ammo) == 0 || self.have(engine, "fever_fuse") == 0 {
                self.down_own(engine);
                let button = if ammo == "fever_cannister" {
                    "cannon_canister"
                } else {
                    "cannon_ball"
                };
                self.locker(engine, "fever_weapons_locker", (24, 33), &[button, "fuse"]);
                self.up_own(engine);
            }
            self.shoot(engine, ammo);
            if self.var(engine, "varplayer_655") >= done {
                return;
            }
            self.use_on(engine, "fever_cannon_prod", "fever_multi_cannon", 1, 24, 33);
        }
        panic!("forty shots and the stage is not {done}");
    }
}

#[test]
fn the_quest_plays_from_the_inn_to_bills_coins() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let client = engine.harness_login_returning("cf_whole").expect("login");
        let mut me = Sailor { client };
        for _ in 0..10 {
            engine.tick();
        }
        set(engine, &me.client, "hunt", 4);
        set(engine, &me.client, "rum_deal_quest", 19);
        let player = engine.harness_player_mut(me.client.pid).unwrap();
        for (stat, level) in [(4, 40), (12, 45), (13, 50), (16, 42)] {
            player.stats.base_levels[stat] = level;
            player.stats.levels[stat] = level;
        }
        for name in [
            "varplayer_655",
            "rum_deal_quest",
            "fever_cannon_var",
            "fever_extra_var",
            "fever_storage_var",
        ] {
            let scope = engine.cache.varps.get_by_debugname(name).unwrap().scope;
            assert!(scope == VarPlayerScope::Perm, "{name} is saved");
        }
        let qp = me.var(engine, "qp");

        // Port Phasmatys: the inn, the gangplank and Bill on his deck.
        engine.harness_telejump(me.client.pid, 3678, 0, 3496);
        me.wait(engine, 3, &[]);
        me.talk(
            engine,
            "bill_teach_3156",
            1,
            &["Yes, I've always wanted", "Yes, I am a"],
        );
        assert_eq!(me.var(engine, "varplayer_655"), 10, "started");
        engine.harness_telejump(me.client.pid, 3709, 0, 3496);
        me.wait(engine, 3, &[]);
        let gangplank = loc(engine, "fever_gangplank");
        me.client.op_loc(1, 3710, 3496, gangplank);
        me.wait(engine, 10, &[]);
        assert_eq!(me.at(engine), (3714, 1, 3496), "aboard");
        me.talk(engine, "npc_3157", 1, &["Let's go Cap'n!"]);
        assert_eq!(me.var(engine, "varplayer_655"), 20, "boarded");
        assert_eq!(me.aboard(engine), (1, 22, 34), "at sea");

        // Stores, then across to silence their cannon.
        me.down_own(engine);
        let tinderbox = engine.cache.objs.get_by_debugname("fever_tinderbox").unwrap().id;
        me.client.op_obj(3, SHIPS.0 + 22, SHIPS.1 + 25, tinderbox);
        me.wait(engine, 20, &[]);
        assert_eq!(me.have(engine, "fever_tinderbox"), 1, "a tinderbox aboard");
        me.locker(engine, "fever_repair_locker", (22, 32), &["rope", "rope"]);
        me.locker(engine, "fever_weapons_locker", (24, 33), &["fuse"]);
        me.up_own(engine);
        me.swing_across(engine);
        me.use_on(engine, "fever_fuse", "fever_multi_gunpowder_barrel", 1, 30, 31);
        me.use_on(engine, "fever_tinderbox", "fever_multi_fuse_1", 1, 31, 31);
        assert_eq!(me.var(engine, "varplayer_655"), 30, "their cannon is gone");
        me.swing_back(engine);

        // Three holes in our hull.
        me.down_own(engine);
        me.locker(
            engine,
            "fever_repair_locker",
            (22, 32),
            &[
                "hammer", "tack", "tack", "tack", "plank", "plank", "plank", "plank", "plank",
                "plank", "swamp_paste", "swamp_paste", "swamp_paste", "rope", "rope",
            ],
        );
        for (hole, z) in [(1, 34), (2, 32), (3, 30)] {
            let name = format!("fever_multi_hole_{hole}");
            me.ship(engine, 1, &name, 0, 24, z);
            me.ship(engine, 1, &name, 0, 24, z);
        }
        assert_eq!(me.var(engine, "varplayer_655"), 40, "holes plugged");

        // The ladders at the ships' sides lead up to the bridges and back.
        me.up_own(engine);
        me.ship(engine, 1, "fever_shipladder_angled", 1, 21, 28);
        assert_eq!(me.aboard(engine), (2, 21, 27), "our bridge");
        me.ship(engine, 1, "fever_shipladder_top_angled", 2, 21, 28);
        assert_eq!(me.aboard(engine), (1, 21, 29), "our deck again");
        me.swing_across(engine);
        me.ship(engine, 1, "fever_shipladder_angled", 1, 30, 37);
        assert_eq!(me.aboard(engine), (2, 30, 38), "their bridge");
        me.ship(engine, 1, "fever_shipladder_top_angled", 2, 30, 37);
        assert_eq!(me.aboard(engine), (1, 30, 36), "their deck again");

        // Ten loads from their hold: each container refills in its own time.
        me.ship(engine, 1, "fever_ship_laddertop", 1, 32, 29);
        assert_eq!(me.aboard(engine), (0, 32, 30), "their hold");
        let containers = [
            ("fever_multi_crate", 32, 41, 2),
            ("fever_multi_chest", 31, 40, 3),
            ("fever_multi_barrel", 33, 40, 1),
        ];
        let mut held = 0;
        for (name, x, z, loads) in containers {
            me.ship(engine, 1, name, 0, x, z);
            held += loads;
            assert_eq!(me.have(engine, "fever_plunder"), held, "{name}");
        }
        for _ in 0..60 {
            if me.have(engine, "fever_plunder") >= 10 {
                break;
            }
            for _ in 0..3 {
                me.wait(engine, 10, &[]);
            }
            for (name, x, z, _) in containers {
                me.ship(engine, 1, name, 0, x, z);
            }
        }
        assert!(me.have(engine, "fever_plunder") >= 10, "restocked");
        me.ship(engine, 1, "fever_ship_ladder", 0, 32, 29);
        assert_eq!(me.aboard(engine), (1, 32, 30), "their deck from the hold");
        me.swing_back(engine);
        me.down_own(engine);
        me.ship(engine, 2, "fever_plunder_deposit", 0, 23, 24);
        assert_eq!(me.var(engine, "varplayer_655"), 50, "plundered");

        // A new barrel for our cannon, then canister into their sails and three balls below.
        me.locker(
            engine,
            "fever_weapons_locker",
            (24, 33),
            &["cannon_barrel", "fuse"],
        );
        me.up_own(engine);
        me.ship(engine, 1, "fever_multi_cannon", 1, 24, 33);
        me.ship(engine, 1, "fever_multi_cannon", 1, 24, 33);
        assert_eq!(me.var(engine, "varplayer_655"), 60, "cannon fixed");
        me.down_own(engine);
        me.locker(
            engine,
            "fever_weapons_locker",
            (24, 33),
            &["ramrod", "cannon_canister"],
        );
        me.up_own(engine);
        me.bombard(engine, "fever_cannister", 70);
        me.use_on(engine, "fever_cannon_prod", "fever_multi_cannon", 1, 24, 33);
        me.bombard(engine, "fever_cannon_ball", 130);
        me.wait(engine, 20, &[]);
        assert_eq!(me.var(engine, "varplayer_655"), 140, "complete");
        // qp is a recount at completion, which also picks up the two points each of
        // Pirate's Treasure and A Rum Deal, set by hand above.
        assert_eq!(me.var(engine, "qp"), qp + 2 + 2 + 2, "two quest points");
        assert_eq!(me.have(engine, "fever_piracy_book"), 1, "the book");

        // Ashore on Mos Le'Harmless: Bill pays, once, and replaces a lost book.
        engine.harness_close_modal(me.client.pid);
        me.wait(engine, 3, &[]);
        let coins = me.have(engine, "coins");
        me.talk(engine, "bill_teach_3159", 1, &["No thanks."]);
        assert_eq!(me.have(engine, "coins"), coins + 10_000, "paid");
        let book = me.slot(engine, "fever_piracy_book");
        let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        engine
            .harness_player_mut(me.client.pid)
            .unwrap()
            .invs
            .get_mut(&inv)
            .unwrap()
            .remove(book, 1);
        me.talk(engine, "bill_teach_3159", 1, &["No thanks."]);
        assert_eq!(me.have(engine, "coins"), coins + 10_000, "paid once");
        assert_eq!(me.have(engine, "fever_piracy_book"), 1, "a new book");

        // His deck Bill now sails there on request.
        engine.harness_telejump(me.client.pid, 3714, 1, 3496);
        me.wait(engine, 3, &[]);
        me.talk(engine, "npc_3157", 3, &[]);
        assert_eq!(me.at(engine), (3683, 0, 2952), "to Mos Le'Harmless");

        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

// The lines of the 2009 recording (https://youtu.be/_ebxFmYskNc): the gun locker refuses what the
// stage has no use for, and names what it hands out.
#[test]
fn the_gun_locker_refuses_the_ramrod_until_the_barrel_is_fitted() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let client = engine.harness_login_returning("cf_locker").expect("login");
        let mut me = Sailor { client };
        for _ in 0..10 {
            engine.tick();
        }
        set(engine, &me.client, "varplayer_655", 50);
        engine.harness_telejump(me.client.pid, SHIPS.0 + 23, 0, SHIPS.1 + 33);
        me.wait(engine, 3, &[]);
        me.ship(engine, 1, "fever_weapons_locker", 0, 24, 33);
        let press = |engine: &mut Engine, me: &mut Sailor, button: &str| {
            let com = rs_test::names::com(&format!("quest_fever_gun_locker:{button}_button"));
            me.client.packets();
            me.client.if_button(1, com, 0xffff, TypeId::NULL);
            for _ in 0..2 {
                engine.tick();
            }
            rs_test::server::messages(&me.client.packets())
                .into_iter()
                .map(|(_, _, text)| text)
                .collect::<Vec<_>>()
        };
        let said = press(engine, &mut me, "ramrod");
        assert_eq!(said, ["You do not need a Ramrod right now."]);
        assert_eq!(me.have(engine, "fever_cannon_prod"), 0);
        set(engine, &me.client, "varplayer_655", 60);
        let said = press(engine, &mut me, "ramrod");
        assert_eq!(said, ["You take a Ramrod."]);
        let said = press(engine, &mut me, "ramrod");
        assert_eq!(said, ["You already have a Ramrod."]);
        assert_eq!(me.have(engine, "fever_cannon_prod"), 1);
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

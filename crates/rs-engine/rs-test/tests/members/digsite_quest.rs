//! The Dig Site at May 2011 (quests/quest_itexam), played from the first talk to the reward.
//! Source: rs-majula-spec 647/quests/digsite_quest.toml.

#![cfg(all(since_647, before_742))]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::varp::VarPlayerScope;
use rs_test::names::BACKPACK;
use rs_test::runner;
use rs_test::talk::{Conversation, converse};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

const MINING: usize = 14;
const HERBLORE: usize = 15;
const AGILITY: usize = 16;
const THIEVING: usize = 17;

/// Items the run keeps; anything else dug, panned or pickpocketed is thrown away.
const KEEP: &[&str] = &[
    "rope", "tinderbox", "chisel", "pestle_and_mortar", "vial_empty", "cup_of_tea",
    "digplainletter", "recommendedletter", "trowel", "specimen_jar", "specimen_brush",
    "rockpick", "tray_empty", "tray_mud", "rock_sample1", "rock_sample2", "rock_sample3",
    "uncut_opal", "opal", "digtalisman", "digexpertscroll", "digchestkey",
    "unidentified_powder", "ammonium_nitrate", "unidentified_liquid", "nitroglycerin",
    "charcoal", "ground_charcoal", "precharcoalmixture", "postcharcoalmixture",
    "arcenia_root", "digcompound", "zarosstonetablet", "level1certificate",
    "level2certificate", "level3certificate",
];

struct Run<'a> {
    engine: &'a mut Engine,
    client: HarnessClient,
    log: Vec<String>,
}

impl Run<'_> {
    fn obj(&self, name: &str) -> TypeId {
        self.engine.cache.objs.get_by_debugname(name).unwrap_or_else(|| panic!("obj {name}")).id
    }
    fn loc_id(&self, name: &str) -> TypeId {
        self.engine.cache.locs.get_by_debugname(name).unwrap_or_else(|| panic!("loc {name}")).id
    }
    fn inv_id(&self, name: &str) -> TypeId {
        self.engine.cache.invs.get_by_debugname(name).unwrap().id
    }
    fn varp(&self, name: &str) -> i32 {
        let v = self.engine.cache.varps.get_by_debugname(name).unwrap().id;
        self.engine.harness_player(self.client.pid).unwrap().vars.get(v.g2()).as_int()
    }
    fn progress(&self) -> i32 {
        self.varp("itexamlevel") & 0xF
    }
    fn at(&self) -> (u16, u8, u16) {
        let c = self.engine.harness_player(self.client.pid).unwrap().pathing.coord;
        (c.x(), c.y(), c.z())
    }
    fn held(&self, name: &str) -> u32 {
        let (o, inv) = (self.obj(name), self.inv_id("inv"));
        self.engine.harness_player(self.client.pid).unwrap().invs.get(&inv).unwrap().total(o)
    }
    fn slot(&self, name: &str) -> u16 {
        let (o, inv) = (self.obj(name), self.inv_id("inv"));
        let inv = self.engine.harness_player(self.client.pid).unwrap().invs.get(&inv).unwrap();
        (0..28)
            .find(|&s| inv.has_at(s, o))
            .unwrap_or_else(|| panic!("{name} is not carried"))
    }
    /// An item from outside the quest: a shop's, or a tea stall's.
    fn bring(&mut self, name: &str, slot: u16) {
        let (o, inv) = (self.obj(name), self.inv_id("inv"));
        let player = self.engine.harness_player_mut(self.client.pid).unwrap();
        player.invs.get_mut(&inv).unwrap().set(slot, o, 1);
    }
    fn tidy(&mut self) {
        let keep: Vec<TypeId> = KEEP.iter().map(|n| self.obj(n)).collect();
        let inv = self.inv_id("inv");
        let player = self.engine.harness_player_mut(self.client.pid).unwrap();
        let inv = player.invs.get_mut(&inv).unwrap();
        for s in 0..28 {
            if inv.get(s).is_some() && !keep.iter().any(|&o| inv.has_at(s, o)) {
                inv.delete_slot(s);
            }
        }
    }

    fn settle(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.engine.tick();
        }
        self.client.packets();
    }
    /// Answers every box that follows a click, walking there first if need be.
    fn follow(&mut self, choices: &[&str], what: &str) -> Conversation {
        let t = converse(self.engine, &mut self.client, choices, 60);
        assert!(t.unanswered.is_none(), "{what}: {:?}", t.unanswered);
        assert!(
            !t.messages.iter().any(|m| m.contains("I can't reach that")),
            "{what}: can't reach, from {:?}",
            self.at()
        );
        self.settle(2);
        self.log.extend(t.messages.iter().cloned());
        let errors = self.engine.script_errors.take();
        assert!(errors.is_empty(), "{what}: {errors:?}");
        t
    }
    /// The long journeys between the exam centre, Varrock and the digsite.
    fn journey(&mut self, x: u16, level: u8, z: u16) {
        rs_test::world::calm(self.engine, x, z, 20);
        let (x, z) = rs_test::world::beside(level, x, z).unwrap_or_else(|| beside(x, level, z));
        self.engine.harness_telejump(self.client.pid, x, level, z);
        self.settle(3);
    }
    fn npc(&self, name: &str) -> (Nid, u16, u8, u16) {
        let want = self.engine.cache.npcs.get_by_debugname(name).unwrap_or_else(|| panic!("npc {name}")).id;
        let (px, py, pz) = self.at();
        self.engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| n.npc.uid.id() == want)
            .map(|n| {
                let c = n.npc.pathing.coord;
                (n.npc.uid.nid(), c.x(), c.y(), c.z())
            })
            .min_by_key(|&(_, x, y, z)| {
                (y != py) as u32 * 100_000 + x.abs_diff(px) as u32 + z.abs_diff(pz) as u32
            })
            .unwrap_or_else(|| panic!("{name} is spawned"))
    }
    /// Goes to an npc if it is in another part of the world.
    fn near(&mut self, name: &str) -> Nid {
        let (nid, x, y, z) = self.npc(name);
        let (px, py, pz) = self.at();
        if y != py || x.abs_diff(px) > 12 || z.abs_diff(pz) > 12 {
            rs_test::world::meet(self.engine, self.client.pid, nid);
            self.settle(3);
        } else {
            rs_test::world::hold(self.engine, nid);
            rs_test::world::calm(self.engine, x, z, 8);
        }
        nid
    }
    fn talk(&mut self, name: &str, choices: &[&str]) -> Conversation {
        let nid = self.near(name);
        self.client.op_npc(1, nid);
        self.follow(choices, name)
    }
    fn use_on_npc(&mut self, obj: &str, name: &str) -> Conversation {
        let nid = self.near(name);
        let (slot, o) = (self.slot(obj), self.obj(obj));
        self.client.op_npc_t(nid, BACKPACK, slot, o);
        self.follow(&[], obj)
    }
    fn op_loc(&mut self, op: u8, loc: &str, (x, z): (u16, u16)) -> Conversation {
        let id = self.loc_id(loc);
        self.client.op_loc(op, x, z, id);
        self.follow(&[], loc)
    }
    fn use_on_loc(&mut self, obj: &str, loc: &str, (x, z): (u16, u16)) -> Conversation {
        let id = self.loc_id(loc);
        let (slot, o) = (self.slot(obj), self.obj(obj));
        self.client.op_loc_t(x, z, id, BACKPACK, slot, o);
        self.follow(&[], obj)
    }
    fn use_on(&mut self, from: &str, to: &str) -> Conversation {
        let (a, ao) = (self.slot(from), self.obj(from));
        let (b, bo) = (self.slot(to), self.obj(to));
        self.client.if_button_t(BACKPACK, a, ao, BACKPACK, b, bo);
        self.follow(&[], from)
    }
    fn held_op(&mut self, op: u8, obj: &str) -> Conversation {
        let (slot, o) = (self.slot(obj), self.obj(obj));
        self.client.if_button(op, BACKPACK, slot, o);
        self.follow(&[], obj)
    }
    /// A click on a digsite workman; a caught hand hurts, so life is topped up first.
    fn pickpocket(&mut self) {
        let nid = self.near("digsite_workman");
        let player = self.engine.harness_player_mut(self.client.pid).unwrap();
        rs_test::life::set(player, 99 * rs_test::life::SCALE);
        self.client.op_npc(3, nid);
        self.follow(&[], "pickpocket");
        self.settle(8);
    }
    fn take(&mut self, obj: &str, (x, z): (u16, u16)) {
        let o = self.obj(obj);
        let before = self.held(obj);
        self.client.op_obj(3, x, z, o);
        self.follow(&[], obj);
        assert_eq!(self.held(obj), before + 1, "{obj} lies at {x}, {z}; at {:?}", self.at());
    }
    fn until(&mut self, obj: &str, tries: usize, mut act: impl FnMut(&mut Self)) {
        for _ in 0..tries {
            if self.held(obj) > 0 {
                return;
            }
            act(self);
            self.tidy();
        }
        let carried: Vec<&str> = KEEP.iter().copied().filter(|n| self.held(n) > 0).collect();
        let last = &self.log[self.log.len().saturating_sub(20)..];
        let player = self.engine.harness_player(self.client.pid).unwrap();
        panic!(
            "no {obj} after {tries} tries, at {:?}; progress {}, errands {}, thieving {}, life {}, carried {carried:?}, last {last:?}",
            self.at(),
            self.progress(),
            self.varp("itexam_errands"),
            player.stats.levels[THIEVING],
            rs_test::life::of(player),
        );
    }
}

fn beside(x: u16, level: u8, z: u16) -> (u16, u16) {
    [(1i16, 0i16), (-1, 0), (0, 1), (0, -1), (0, 0)]
        .into_iter()
        .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
        .find(|&(x, z)| !rsmod::is_flagged(x, z, level, 0x100 | 0x200000))
        .unwrap_or_else(|| panic!("a walkable tile beside {x}, {z}"))
}

/// World tiles, from the maps' local tiles.
const fn centre(x: u16, z: u16) -> (u16, u16) {
    (52 * 64 + x, 52 * 64 + z)
}
const fn site(x: u16, z: u16) -> (u16, u16) {
    (52 * 64 + x, 53 * 64 + z)
}
const fn cave(x: u16, z: u16) -> (u16, u16) {
    (52 * 64 + x, 153 * 64 + z)
}
const fn blown(x: u16, z: u16) -> (u16, u16) {
    (52 * 64 + x, 152 * 64 + z)
}

#[test]
fn the_quest_varps_are_saved() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        for name in ["itexamlevel", "itexam_errands", "itdigsitemulti"] {
            let v = engine.cache.varps.get_by_debugname(name).unwrap();
            assert_eq!(v.scope, VarPlayerScope::Perm, "{name}");
        }
    });
}

#[test]
fn the_dig_site_plays_from_the_first_talk_to_the_reward() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("digger").expect("login");
        {
            let player = engine.harness_player_mut(client.pid).unwrap();
            // Experience is held at ten to a point; a level follows from it at the next gain.
            for (stat, level, xp) in [(HERBLORE, 10, 11_540), (AGILITY, 10, 11_540), (THIEVING, 25, 78_420)] {
                player.stats.xp[stat] = xp;
                player.stats.levels[stat] = level;
                player.stats.base_levels[stat] = level;
            }
        }
        client.packets();
        let mut run = Run { engine, client, log: Vec::new() };
        run.settle(10);

        // The exam centre, and the letter to the museum.
        run.talk("examiner", &["Can I take an exam?"]);
        assert_eq!(run.held("digplainletter"), 1, "the examiner's letter");
        run.talk("curator", &[]);
        assert_eq!(run.held("recommendedletter"), 1, "the curator seals it");
        run.talk("examiner", &["The study of gardening", "Magic users", "Heat-resistant"]);
        assert_eq!(run.progress(), 2, "the first exam is open");

        // The three students' lost things.
        run.talk("student", &[]);
        run.until("rock_sample1", 200, |run| {
            run.pickpocket();
        });
        run.talk("student", &[]);
        run.talk("student2", &[]);
        let (bx, bz) = centre(29, 44);
        run.journey(bx, 0, bz);
        run.op_loc(1, "digsitebushsample", (bx, bz));
        run.talk("student2", &[]);

        // Tea for the panning guide, then a tray.
        run.talk("student3", &[]);
        run.bring("cup_of_tea", 27);
        run.talk("panning_guide", &[]);
        let tray = centre(41, 50);
        run.journey(tray.0, 0, tray.1);
        run.take("tray_empty", tray);
        let pan = centre(48, 44);
        run.until("rock_sample2", 300, |run| {
            if run.held("tray_mud") == 0 {
                run.op_loc(1, "panning_point", pan);
            }
            run.held_op(2, "tray_mud");
        });
        run.talk("student3", &[]);

        run.talk("examiner", &["Yes, I certainly am.", "The study of the earth", "All that have passed", "Gloves and boots"]);
        assert_eq!(run.progress(), 3, "the first exam is passed");

        // The second exam.
        for student in ["student", "student2", "student3"] {
            run.talk(student, &[]);
        }
        run.talk("examiner", &["I am ready for the next exam.", "Samples taken in rough form", "Finds must be carefully handled", "Always handle with care"]);
        assert_eq!(run.progress(), 4, "the second exam is passed");
        assert_eq!(run.held("trowel"), 1, "the examiner's trowel");

        // The third exam, for which the female student wants an opal.
        run.talk("student", &[]);
        run.talk("student3", &[]);
        run.talk("student2", &[]);
        run.bring("chisel", 26);
        run.journey(pan.0, 0, pan.1);
        run.until("uncut_opal", 300, |run| {
            if run.held("tray_mud") == 0 {
                run.op_loc(1, "panning_point", pan);
            }
            run.held_op(2, "tray_mud");
        });
        for _ in 0..40 {
            run.use_on("chisel", "uncut_opal");
            if run.held("opal") > 0 {
                break;
            }
            run.until("uncut_opal", 300, |run| {
                if run.held("tray_mud") == 0 {
                    run.op_loc(1, "panning_point", pan);
                }
                run.held_op(2, "tray_mud");
            });
        }
        run.talk("student2", &[]);
        assert_eq!(run.held("opal"), 0, "she takes the opal");
        run.talk("examiner", &["I am ready for the last exam", "Samples cleaned, and carried only", "Brush carefully and slowly", "Handle bones very carefully"]);
        assert_eq!(run.progress(), 5, "the third exam is passed");

        // A talisman from the level 3 dig, for the expert.
        let jar = centre(26, 4);
        run.journey(jar.0, 0, jar.1);
        run.op_loc(1, "qip_digsite_cupboardshut", jar);
        run.op_loc(2, "qip_digsite_cupboardopen", jar);
        assert_eq!(run.held("specimen_jar"), 1, "the cupboard's specimen jar");
        let cupboard = centre(27, 9);
        run.op_loc(1, "cupboard_35222", cupboard);
        run.op_loc(2, "cupboard_35223", cupboard);
        assert_eq!(run.held("rockpick"), 1, "the cupboard's rock pick");
        run.until("specimen_brush", 300, |run| {
            run.pickpocket();
        });
        {
            let (gloves, boots, worn) = (run.obj("leather_gloves"), run.obj("leather_boots"), run.inv_id("worn"));
            let player = run.engine.harness_player_mut(run.client.pid).unwrap();
            let worn = player.invs.get_mut(&worn).unwrap();
            worn.set(9, gloves, 1);
            worn.set(10, boots, 1);
        }
        let soil = site(22, 13);
        run.journey(soil.0, 0, soil.1);
        run.until("digtalisman", 600, |run| {
            run.use_on_loc("trowel", "digdugupsoil1", soil);
        });
        run.use_on_npc("digtalisman", "archaeological_expert");
        assert_eq!(run.held("digexpertscroll"), 1, "the invitation");
        run.use_on_npc("digexpertscroll", "digsite_workman");
        assert_eq!(run.progress(), 6, "the mineshaft is open to the player");

        // Down the west shaft for Doug Deeping's chest key.
        run.bring("rope", 25);
        let west = site(42, 36);
        run.journey(west.0, 0, west.1);
        run.use_on_loc("rope", "digwinch2", west);
        run.op_loc(1, "digwinch2", west);
        assert_eq!(run.at().2 / 64, 153, "down the west shaft");
        run.talk("digworkman2", &["I have been invited to research here.", "Do you know where to find a chest key?", "I don't suppose I could use it?", "Please?", "Aww... go on.", "Pretty please!", "Pretty please with sugar on top!"]);
        assert_eq!(run.held("digchestkey"), 1, "Doug's key");
        run.take("arcenia_root", cave(20, 27));
        run.op_loc(1, "winchladder1", cave(24, 24));
        assert_eq!(run.at().2 / 64, 53, "up again");

        // The chemicals.
        let chest = centre(46, 50);
        run.journey(chest.0, 0, chest.1);
        run.use_on_loc("digchestkey", "digchestclosed", chest);
        run.op_loc(1, "digchestopen", chest);
        assert_eq!(run.held("unidentified_powder"), 1, "the chest's powder");
        let barrel = centre(36, 50);
        run.use_on_loc("trowel", "digbarrelclosed", barrel);
        run.bring("vial_empty", 24);
        run.use_on_loc("vial_empty", "digbarrelclosed", barrel);
        run.use_on_npc("unidentified_powder", "archaeological_expert");
        run.use_on_npc("unidentified_liquid", "archaeological_expert");
        let tray = centre(25, 58);
        run.journey(tray.0, 0, tray.1);
        run.until("charcoal", 600, |run| {
            run.op_loc(2, "specimen_tray", tray);
        });
        run.bring("pestle_and_mortar", 23);
        run.use_on("pestle_and_mortar", "charcoal");
        run.use_on("ammonium_nitrate", "nitroglycerin");
        run.use_on("ground_charcoal", "precharcoalmixture");
        run.use_on("arcenia_root", "postcharcoalmixture");
        assert_eq!(run.held("digcompound"), 1, "the explosive compound");

        // The east shaft, the bricks, and the tablet behind them.
        run.bring("rope", 22);
        run.bring("tinderbox", 21);
        let east = site(24, 25);
        run.journey(east.0, 0, east.1);
        run.use_on_loc("rope", "digwinch1", east);
        run.op_loc(1, "digwinch1", east);
        assert_eq!(run.at().2 / 64, 153, "down the east shaft");
        let brick = cave(50, 32);
        run.use_on_loc("digcompound", "digblastbrick", brick);
        assert_eq!(run.progress(), 7, "the compound is poured");
        run.use_on_loc("tinderbox", "digblastbrick", brick);
        run.settle(10);
        assert_eq!(run.progress(), 8, "the bricks are gone");
        run.op_loc(1, "qip_digsite_zaros_stone_tablet_multiloc", blown(45, 18));
        assert_eq!(run.held("zarosstonetablet"), 1, "the stone tablet; at {:?}", run.at());
        run.op_loc(1, "winchladder2", blown(41, 34));
        assert_eq!(run.at().2 / 64, 53, "up again");

        let gold = run.held("gold_bar");
        let qp = run.varp("qp");
        let xp = |run: &Run, stat: usize| run.engine.harness_player(run.client.pid).unwrap().stats.xp[stat];
        let (mining, herblore) = (xp(&run, MINING), xp(&run, HERBLORE));
        run.use_on_npc("zarosstonetablet", "archaeological_expert");
        run.settle(5);
        assert_eq!(run.progress(), 9, "the quest is complete");
        assert_eq!(run.held("gold_bar"), gold + 2, "2 gold bars");
        assert_eq!(run.varp("qp"), qp + 2, "2 quest points");
        assert_eq!(xp(&run, MINING) - mining, 153_000, "15,300 Mining xp");
        assert_eq!(xp(&run, HERBLORE) - herblore, 20_000, "2,000 Herblore xp");

        // The player shuts the scroll, then each level-up box that was waiting behind it. A box
        // that opens as they click the curator would take the click's place.
        for _ in 0..4 {
            run.engine.harness_close_modal(run.client.pid);
            run.settle(5);
        }

        // The curator takes the three certificates and offers something to eat or drink.
        let certificates = ["level1certificate", "level2certificate", "level3certificate"];
        let held = |run: &Run| certificates.map(|c| run.held(c));
        assert_eq!(held(&run), [1, 1, 1], "the three certificates are still carried");
        for (choices, left) in [
            (&[][..], [0, 1, 1]),
            (&[][..], [0, 0, 1]),
            (&["Something to eat please."][..], [0, 0, 0]),
        ] {
            let t = run.talk("curator", choices);
            assert_eq!(held(&run), left, "the curator takes one; {:?} {:?}", t.texts, t.messages);
        }
        assert_eq!(run.held("chocolate_cake"), 1, "the curator's cake");
        let errors = run.engine.script_errors.take();
        assert!(errors.is_empty(), "{errors:?}");
    });
}

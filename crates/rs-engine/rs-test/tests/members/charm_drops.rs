//! Charm drops (`skill_animallore/scripts/lore_charm.rs2`): a waterfiend is killed, the charm it
//! leaves is taken from the ground and infused into a pouch. Its log (Charm:Waterfiend revision
//! 4298585, 2011-05-20) has a charm from 33737 of 35481 kills.

#![cfg(all(since_647, before_742))]

use std::sync::Mutex;

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_pack::types::{NpcStat, ParamValue};
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::names::com;
use rs_test::runner;
use rs_test::world::{around, calm, hold};
use rs_util::Nid;
use rs_ver::TypeId;

static TURN: Mutex<()> = Mutex::new(());

const ANIMALLORE: usize = 23;
/// Wolf Whistle done (`wolf_quest`, bits 1-10 of varp 1178).
const WOLF_COMPLETE: i32 = 110;
const CHARMS: [&str; 4] = [
    "lore_creature_charm",
    "lore_insect_charm",
    "lore_leech_charm",
    "lore_outsider_charm",
];
/// The druids' charged obelisk in Taverley's cave.
const OBELISK: (&str, u16, u16) = ("wolf_obelisk_druid01", 2209, 5344);

fn obj(engine: &Engine, name: &str) -> TypeId {
    *engine.cache.objs.debugnames.get(name).expect(name)
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn backpack<'a>(engine: &'a mut Engine, client: &HarnessClient) -> &'a mut rs_inv::Inventory {
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .expect("backpack")
}

/// The charm of the four that lies on (x, z) for the player.
fn charm_at(engine: &Engine, client: &HarnessClient, x: u16, z: u16) -> Option<TypeId> {
    let me = engine.harness_player(client.pid).unwrap().uid.username37();
    CHARMS
        .iter()
        .map(|c| obj(engine, c))
        .find(|&o| engine.zones.find_obj(x, 0, z, o, Some(me)).is_some())
}

/// Attacks npc `nid` (1 life point, so a hit kills) until a charm lies where it stood.
fn kill(engine: &mut Engine, client: &mut HarnessClient, nid: Nid) -> Option<(TypeId, u16, u16)> {
    hold(engine, nid);
    let at = engine.get_npc(nid)?.npc.pathing.coord;
    calm(engine, at.x(), at.z(), 32);
    let from = *around(engine, nid).first()?;
    engine.harness_telejump(client.pid, from.0, 0, from.1);
    settle(engine, client, 3);
    client.op_npc(2, nid);
    for tick in 0..60 {
        if let Some(n) = engine.get_npc_mut(nid) {
            let hp = &mut n.npc.stats.levels[NpcStat::Hitpoints as usize];
            *hp = (*hp).min(1);
        }
        life::set(
            engine.harness_player_mut(client.pid).unwrap(),
            99 * life::SCALE,
        );
        engine.tick();
        if let Some(charm) = charm_at(engine, client, at.x(), at.z()) {
            return Some((charm, at.x(), at.z()));
        }
        if tick % 20 == 0 {
            client.packets();
            client.send(ClientProt::NoTimeout, &[]);
        }
    }
    None
}

/// The pouch whose recipe takes `charm`, its grid slot, and the rest of its recipe.
fn recipe(engine: &Engine, charm: TypeId) -> (TypeId, u16, Vec<(TypeId, u32)>) {
    let pouches = engine.cache.enums.get_by_id(TypeId::new(1182)).unwrap();
    for slot in 1..=78 {
        let Some(ParamValue::Int(pouch)) = pouches.values.get(&slot) else {
            continue;
        };
        let pouch = TypeId::from_int(*pouch);
        let params = engine.cache.objs.get_by_id(pouch).unwrap().params.as_ref();
        let int = |p: u16| match params.and_then(|m| m.get(&TypeId::new(p))) {
            Some(ParamValue::Int(v)) if *v >= 0 => Some(*v),
            _ => None,
        };
        let parts: Vec<(TypeId, u32)> = [(538, 539), (540, 541), (542, 543), (697, 698), (699, 700)]
            .into_iter()
            .filter_map(|(o, n)| Some((TypeId::from_int(int(o)?), int(n)? as u32)))
            .collect();
        if parts.iter().any(|&(o, _)| o == charm) {
            let rest = parts.into_iter().filter(|&(o, _)| o != charm).collect();
            return (pouch, ((slot - 1) * 5 + 2) as u16, rest);
        }
    }
    panic!("no pouch takes {charm:?}");
}

#[test]
fn a_waterfiends_charm_is_taken_and_infused_into_a_pouch() {
    let _turn = runner::take_turn(&TURN);
    runner::on_loaded_engine(|engine| {
        let _ = engine.script_errors.take();
        engine.harness_reset();
        let mut client = engine.harness_login_returning("charm_drops").expect("login");
        settle(engine, &mut client, 10);
        let wolf = engine.cache.varps.debugnames.get("wolf_var").unwrap().g2();
        {
            let p = engine.harness_player_mut(client.pid).unwrap();
            p.vars.set(wolf, VarValue::Int(WOLF_COMPLETE << 1));
            for stat in [0, 1, 2, 3, ANIMALLORE] {
                p.stats.base_levels[stat] = 99;
                p.stats.levels[stat] = 99;
            }
            p.stats.xp[ANIMALLORE] = 130_344_310;
            p.combat_level = 126;
        }
        backpack(engine, &client).clear();

        let fiend = *engine.cache.npcs.debugnames.get("waterfiend").unwrap();
        let fiends: Vec<Nid> = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .filter(|n| n.npc.uid.id() == fiend)
            .map(|n| n.npc.uid.nid())
            .collect();
        assert!(!fiends.is_empty(), "waterfiends are spawned");
        let (charm, x, z) = fiends
            .iter()
            .take(8)
            .find_map(|&nid| kill(engine, &mut client, nid))
            .expect("a charm from one of the waterfiends");

        client.op_obj(3, x, z, charm);
        settle(engine, &mut client, 8);
        assert_eq!(backpack(engine, &client).total(charm), 1, "the charm is taken");

        let (pouch, child, rest) = recipe(engine, charm);
        let mut slot = 1;
        for (o, n) in rest {
            if engine.cache.objs.get_by_id(o).unwrap().stackable {
                backpack(engine, &client).set(slot, o, n);
                slot += 1;
            } else {
                for _ in 0..n {
                    backpack(engine, &client).set(slot, o, 1);
                    slot += 1;
                }
            }
        }
        let (loc, ox, oz) = OBELISK;
        let loc = engine.cache.locs.get_by_debugname(loc).unwrap().id;
        let (bx, bz) = (ox..ox + 2)
            .map(|x| (x, oz - 1))
            .find(|&(x, z)| !rsmod::is_flagged(x, z, 0, 0x100 | 0x200000))
            .expect("a tile south of the obelisk");
        engine.harness_telejump(client.pid, bx, 0, bz);
        settle(engine, &mut client, 3);
        client.op_loc(1, ox, oz, loc);
        settle(engine, &mut client, 6);
        client.if_button(
            1,
            com("lore_pouch_creation_combined:lore_pouch_layer"),
            child,
            pouch,
        );
        settle(engine, &mut client, 4);
        assert_eq!(backpack(engine, &client).total(pouch), 1, "a pouch is made");
        assert_eq!(backpack(engine, &client).total(charm), 0, "of that charm");
        let errors = engine.script_errors.take();
        assert!(errors.is_empty(), "no script errors: {errors:?}");
    });
}

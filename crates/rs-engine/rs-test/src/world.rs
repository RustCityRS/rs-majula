//! Placing players and locs in a test's world.

use rs_engine::Engine;
#[cfg(all(since_647, before_742))]
use rs_engine::harness::HarnessClient;
use rs_entity::interaction::InteractionTarget;
use rs_grid::CoordGrid;
use rs_pack::types::{LocAngle, LocShape, NpcMode};
use rs_util::{Nid, Pid};
use rsmod::rsmod::collision::collision_strategy::CollisionType;

/// Place a test loc with its cached dimensions and collision.
pub fn place_loc(
    engine: &mut Engine,
    name: &str,
    (x, level, z): (u16, u8, u16),
    shape: LocShape,
    angle: LocAngle,
) {
    let loc = engine
        .cache
        .locs
        .get_by_debugname(name)
        .unwrap_or_else(|| panic!("no loc {name}"));
    engine.add_or_change_loc(
        CoordGrid::new(x, level, z),
        loc.id,
        shape,
        angle,
        loc.width,
        loc.length,
        loc.blockwalk,
        loc.blockrange,
        loc.breakroutefinding,
        0,
    );
}

/// A walkable tile beside (x, z) that (x, z) itself can step to: a walkable tile can be across a
/// wall or fence from it.
pub fn beside(level: u8, x: u16, z: u16) -> Option<(u16, u16)> {
    [
        (1i8, 0i8),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
    ]
    .into_iter()
    .filter(|&(dx, dz)| rsmod::can_travel(level, x, z, dx, dz, 1, 0, CollisionType::Normal))
    .map(|(dx, dz)| {
        (
            x.wrapping_add_signed(dx as i16),
            z.wrapping_add_signed(dz as i16),
        )
    })
    .find(|&(tx, tz)| !rsmod::is_flagged(tx, tz, level, 0x100 | 0x200000))
}

/// Stops every npc within `radius` tiles of (x, z) hunting: an aggressive npc's swing redirects
/// the player's op through auto-retaliate, or kills them, on ticks its wander rolls decide.
pub fn calm(engine: &mut Engine, x: u16, z: u16, radius: u16) {
    for active in engine.npc_list.npcs.iter_mut().flatten() {
        let c = active.npc.pathing.coord;
        if c.x().abs_diff(x) <= radius && c.z().abs_diff(z) <= radius {
            active.npc.hunt_range = 0;
        }
    }
}

/// Makes a player whose combat levels were set by hand fight at those levels, before the next
/// attack: a click on the first combat style, which works out the attack roll and max hit. In the
/// game a level's `[changestat]` does; without either the player fights as they logged in, like a
/// level 1. The player must not be busy.
#[cfg(all(since_647, before_742))]
pub fn ready_to_fight(client: &mut HarnessClient) {
    let style = crate::names::com("combat_side:button1");
    client.if_button(1, style, 0xFFFF, rs_ver::TypeId::NULL);
}

/// Keeps npc `nid` on the tile it stands on: no more wandering or patrolling. Whatever else it is
/// doing, and what a player or a script makes it do, goes on.
pub fn hold(engine: &mut Engine, nid: Nid) {
    const ROAMS: [NpcMode; 2] = [NpcMode::Wander, NpcMode::Patrol];
    let npc = &mut engine.get_npc_mut(nid).expect("the npc to hold").npc;
    if ROAMS.contains(&npc.default_mode) {
        npc.default_mode = NpcMode::None;
    }
    if ROAMS
        .map(|m| Some(m as u8))
        .contains(&npc.interaction.target_op)
    {
        npc.interaction.target_op = Some(NpcMode::None as u8);
        npc.pathing.clear_waypoints();
    }
}

/// The tiles npc `nid` can be reached from where it stands now: beside it, with no wall between.
/// An npc behind a counter has none; it is met from the walkable tiles two away.
pub fn around(engine: &Engine, nid: Nid) -> Vec<(u16, u16)> {
    let pathing = &engine.get_npc(nid).expect("the npc to meet").npc.pathing;
    let (at, size) = (pathing.coord, pathing.size as i16);
    let (x, level, z) = (at.x(), at.y(), at.z());
    let open = |&(tx, tz): &(u16, u16)| !rsmod::is_flagged(tx, tz, level, 0x100 | 0x200000);
    let step = |dx: i16, dz: i16| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
    let beside: Vec<(u16, u16)> = (0..size)
        .flat_map(|i| {
            [
                ((size - 1, i), (1i8, 0i8)),
                ((0, i), (-1, 0)),
                ((i, size - 1), (0, 1)),
                ((i, 0), (0, -1)),
            ]
        })
        .filter(|&((fx, fz), (dx, dz))| {
            let (fx, fz) = step(fx, fz);
            rsmod::can_travel(level, fx, fz, dx, dz, 1, 0, CollisionType::Normal)
        })
        .map(|((fx, fz), (dx, dz))| step(fx + i16::from(dx), fz + i16::from(dz)))
        .filter(open)
        .collect();
    if !beside.is_empty() {
        return beside;
    }
    [(size + 1, 0), (-2, 0), (0, size + 1), (0, -2)]
        .map(|(dx, dz)| step(dx, dz))
        .into_iter()
        .filter(open)
        .collect()
}

/// Puts the player where npc `nid` can be reached (see [`around`]), holds it there (see [`hold`]),
/// calms what would attack them (see [`calm`]) and ends the fight of what already does. A test that goes to where a wandering npc was,
/// or to a fixed side of it, passes or fails by the npc's rolls: "I can't reach that!"; and a
/// swing from something aggressive closes the talk.
pub fn meet(engine: &mut Engine, pid: Pid, nid: Nid) {
    hold(engine, nid);
    let at = engine.get_npc(nid).unwrap().npc.pathing.coord;
    let level = at.y();
    calm(engine, at.x(), at.z(), 32);
    const FIGHTS: [NpcMode; 2] = [NpcMode::OpPlayer2, NpcMode::ApPlayer2];
    for active in engine.npc_list.npcs.iter_mut().flatten() {
        let npc = &mut active.npc;
        let on_player = matches!(npc.interaction.target, Some(InteractionTarget::Player { pid: p }) if p == pid);
        if on_player
            && FIGHTS
                .iter()
                .any(|&m| npc.interaction.target_op == Some(m as u8))
        {
            npc.clear_interaction();
        }
    }
    let &(x, z) = around(engine, nid).first().expect("a tile by the npc");
    engine.harness_telejump(pid, x, level, z);
}

#[cfg(since_647)]
use crate::active_player_mut;
#[cfg(since_289)]
use crate::engine::ScriptPlayer;
use crate::engine::{ScriptEngine, engine, engine_mut};
use crate::iterators;
use crate::iterators::LocIteratorState;
#[cfg(since_530)]
use crate::ops::test;
use crate::register::OpsRegistry;
use crate::session::EngineHost;
#[cfg(since_647)]
use crate::state::{LocRef, ScriptState};
#[cfg(since_647)]
use crate::util::pop_loc;
#[cfg(since_289)]
use crate::util::{get_active_player, require_active_player};
use crate::util::{loc_type, pop_coord, pop_param, pop_seq, set_active_loc};
use crate::{ScriptError, active_loc, handlers, none};
use num_enum::TryFromPrimitive;
use rs_pack::ParamValue;
use rs_pack::types::{LocAngle, LocShape};
use rs_ver::TypeId;
use runec::opcodes::*;

/// Registers location (scenery) opcodes for adding, removing, changing,
/// finding, animating, and querying world locations.
///
/// # Opcodes Registered
///
/// Key opcodes include:
/// - **Lifecycle:** `LOC_ADD`, `LOC_DEL`, `LOC_CHANGE`
/// - **Queries:** `LOC_COORD`, `LOC_TYPE`, `LOC_ANGLE`, `LOC_SHAPE`,
///   `LOC_CATEGORY`, `LOC_PARAM`
/// - **Animation:** `LOC_ANIM`
/// - **Search / iterators:** `LOC_FIND`, `LOC_FINDALLZONE`, `LOC_FINDNEXT`
/// - **Model prefetch (647):** `LOC_PREFETCH`, `LOC_PREFETCHALL`
/// - **Size:** `LOC_WIDTH`, `LOC_LENGTH`
/// - **Look (647):** `LOC_CUSTOMISE`
///
/// # Call Stack
///
/// **Called by:** `Engine::new` (in `rs-engine/src/engine.rs`) via `ops::loc::build`
/// **Calls:** `OpsRegistry::new`, `OpsRegistry::insert` via the `handlers!` /
/// `active_loc!` / `active_player_mut!` / `none!` macros
pub fn build<E: ScriptEngine + 'static>() -> OpsRegistry<EngineHost<E>> {
    handlers! { |m|
        // 3000
        none!(m, LOC_ADD => |s| {
            let duration = s.pop_int();
            let shape = s.pop_int_as::<u8>()?;
            let angle = s.pop_int_as::<u8>()?;
            let id = s.pop_int_as::<TypeId>()?;
            let coord = pop_coord(s)?;

            let shape = LocShape::try_from_primitive(shape)
                .map_err(|_| ScriptError::Runtime(format!("Invalid loc shape: {}", shape)))?;
            let angle = LocAngle::try_from_primitive(angle)
                .map_err(|_| ScriptError::Runtime(format!("Invalid loc angle: {}", angle)))?;

            let loc = engine_mut::<E>().add_or_change_loc(coord, id, shape, angle, duration as u64)?;
            set_active_loc(s, loc, s.int_operand() != 0);
        });

        // 3001
        active_loc!(m, LOC_ANGLE => |s, loc| {
            s.push_int(engine::<E>().live_loc(loc).angle as i32);
        });

        // 3002
        // https://x.com/JagexAsh/status/1773801749175812307
        active_loc!(m, LOC_ANIM => |s, loc| {
            let seq = pop_seq::<E>(s)?;
            engine_mut::<E>().anim_loc(loc, seq.id);
        });

        // 3003
        active_loc!(m, LOC_CATEGORY => |s, loc| {
            let category = loc_type::<E>(engine::<E>().live_loc(loc))?
                .category
                .map(|c| c.int())
                .unwrap_or(-1);
            s.push_int(category);
        });

        // 3004
        active_loc!(m, LOC_CHANGE => |s, loc| {
            let duration = s.pop_int();
            let id = s.pop_int_as::<TypeId>()?;
            #[cfg(since_530)]
            test::record_call(LOC_CHANGE, "loc_change", &id.to_string());
            if let Some(changed) = engine_mut::<E>().change_loc(loc, id, duration as u64)? {
                set_active_loc(s, changed, s.int_operand() != 0);
            }
        });

        // 3005
        active_loc!(m, LOC_COORD => |s, loc| {
            s.push_int(loc.coord.raw() as i32);
        });

        // 3006
        active_loc!(m, LOC_DEL => |s, loc| {
            engine_mut::<E>().remove_loc(loc, s.pop_int() as u64);
        });

        // 3007
        none!(m, LOC_FIND => |s| {
            let id = s.pop_int();
            let coord = pop_coord(s)?;
            if let Some(loc) = engine::<E>().find_loc(coord, TypeId::from_int(id)) {
                set_active_loc(s, loc, s.int_operand() != 0);
                s.push_int(1);
            } else {
                s.push_int(0);
            }
        });

        // 3008
        none!(m, LOC_FINDALLZONE => |s| {
            let locs = iterators::loc_zone::<E>(pop_coord(s)?);
            s.loc_iterator = Some(LocIteratorState { matches: locs, cursor: 0 });
        });

        // 3009
        none!(m, LOC_FINDNEXT => |s| {
            let found = if let Some(iter) = &mut s.loc_iterator
                && iter.cursor < iter.matches.len()
            {
                let loc_ref = iter.matches[iter.cursor];
                iter.cursor += 1;

                set_active_loc(s, loc_ref, s.int_operand() != 0);
                true
            } else {
                false
            };
            s.push_int(found as i32);
        });

        // 3010
        active_loc!(m, LOC_NAME => |s, loc| {
            let loc = loc_type::<E>(engine::<E>().live_loc(loc))?;
            #[cfg(since_289)]
            let loc = if loc.multiloc.is_some()
                && let Ok(player) = get_active_player::<E>(s, false)
                && let Some(id) = player.shown_loc(loc.id)
                && let Some(shown) = engine::<E>().locs().get_by_id(id)
            {
                shown
            } else {
                loc
            };
            s.push_string(loc.name.as_deref().unwrap_or(&loc.debugname));
        });

        // 3011
        active_loc!(m, LOC_PARAM => |s, loc| {
            let param = pop_param::<E>(s)?;
            let value = loc_type::<E>(engine::<E>().live_loc(loc))?
                .params
                .as_ref()
                .and_then(|p| param.get_param_or_default(p))
                .cloned()
                .unwrap_or_else(|| param.default_param());
            match value {
                ParamValue::Int(v) => s.push_int(v),
                ParamValue::String(v) => s.push_string(&v),
            }
        });

        // 3012
        active_loc!(m, LOC_SHAPE => |s, loc| {
            s.push_int(engine::<E>().live_loc(loc).shape as i32);
        });

        // 3013
        active_loc!(m, LOC_TYPE => |s, loc| {
            s.push_int(engine::<E>().live_loc(loc).id.int());
        });

        // 3014
        #[cfg(since_647)]
        active_player_mut!(m, LOC_PREFETCH => |s, player| {
            let (id, shape) = pop_prefetch::<E>(s)?;
            player.loc_prefetch(id, shape);
        });

        // 3015
        #[cfg(since_647)]
        none!(m, LOC_PREFETCHALL => |s| {
            let (id, shape) = pop_prefetch::<E>(s)?;
            let coord = pop_coord(s)?;
            engine_mut::<E>().loc_prefetchall(coord, id, shape);
        });

        // 3016
        #[cfg(since_647)]
        active_loc!(m, LOC_CUSTOMISE => |s, loc| {
            let look = s.pop_int();
            let loc = engine::<E>().live_loc(loc);
            let (models, recol, retex) = customise_look::<E>(loc, look)?;
            engine_mut::<E>().loc_customise(loc, models, recol, retex);
        });

        // 3017
        active_loc!(m, LOC_WIDTH => |s, loc| {
            let loc = loc_type::<E>(engine::<E>().live_loc(loc))?;
            s.push_int(loc.width as i32);
        });

        // 3018
        active_loc!(m, LOC_LENGTH => |s, loc| {
            let loc = loc_type::<E>(engine::<E>().live_loc(loc))?;
            s.push_int(loc.length as i32);
        });

        // 3019
        #[cfg(since_289)]
        active_loc!(m, LOC_GETMULTILOC => |s, loc| {
            require_active_player(s)?;
            let id = engine::<E>().live_loc(loc).id;
            let shown = get_active_player::<E>(s, false)?.shown_loc(id);
            s.push_int(shown.unwrap_or(id).int());
        });
    }
}

/// Pops a loc type and shape for `LOC_PREFETCH` / `LOC_PREFETCHALL`.
///
/// Returns the type's id and the shape its models are stored under: the client
/// looks a diagonal centrepiece up as a straight one and every wall decoration
/// as the unoffset straight one, but reads a prefetch's shape as sent.
#[cfg(since_647)]
fn pop_prefetch<E: ScriptEngine + 'static>(s: &mut ScriptState) -> crate::Result<(TypeId, u8)> {
    let shape = s.pop_int_as::<u8>()?;
    let loc = pop_loc::<E>(s)?;
    let shape = LocShape::try_from_primitive(shape)
        .map_err(|_| ScriptError::Runtime(format!("Invalid loc shape: {}", shape)))?;
    Ok((loc.id, shape.model_shape() as u8))
}

/// The lists `LOC_CUSTOMISE` sends to make `loc` look like loc type `look`: each
/// of its models for `loc`'s shape, recolours and retextures that `look` has
/// as many of, where they differ. `null` resets it.
///
/// The client sizes each list by `loc`'s type and customises only a loc it
/// draws animated, so neither a loc it would draw static nor a multiloc, which
/// it draws as another type, can be customised. Nor can one whose model sets differ,
/// as the client picks one by a detail option, or one with no models for its
/// shape, which the client fails to look up.
#[cfg(since_647)]
fn customise_look<E: ScriptEngine + 'static>(
    loc: LocRef,
    look: i32,
) -> crate::Result<CustomiseLists> {
    if look == -1 {
        return Ok((None, None, None));
    }
    let locs = engine::<E>().locs();
    let base = loc_type::<E>(loc)?;
    let refuse = |why: &str| ScriptError::Runtime(format!("{} {why}", base.debugname));
    let have = base.look();
    let shape = loc.shape.model_shape();
    if base.multiloc.is_some() {
        return Err(refuse("is a multiloc"));
    }
    if !have.animated {
        return Err(refuse("isn't animated, so the client draws it static"));
    }
    if have.two_model_sets {
        return Err(refuse("has two model sets"));
    }
    if have.shapes && have.models(shape).is_none() {
        return Err(refuse(&format!("has no models for shape {}", shape as u8)));
    }
    let id = TypeId::try_from(look).map_err(|_| ScriptError::LocNotFound(look))?;
    let want = locs
        .get_by_id(id)
        .ok_or(ScriptError::LocNotFound(look))?
        .look();
    let models = matching(
        have.models(shape)
            .zip(want.models(shape).filter(|_| !want.two_model_sets)),
    );
    let recol = matching(Some((have.recol, want.recol)));
    let retex = matching(Some((have.retex, want.retex)));
    if id != loc.id && models.is_none() && recol.is_none() && retex.is_none() {
        return Err(refuse(&format!(
            "has no models, recolours or retextures as many as {look}'s"
        )));
    }
    let models = changed(models);
    let recol = changed(recol);
    let retex = changed(retex);
    if models.map_or(0, <[_]>::len) + recol.map_or(0, <[_]>::len) + retex.map_or(0, <[_]>::len)
        > 125
    {
        return Err(refuse(&format!("takes over 125 values from {look}")));
    }
    let models = models.map(Box::from);
    Ok((models, recol.map(Box::from), retex.map(Box::from)))
}

/// A list pair whose lists are as long as each other, and not empty.
#[cfg(since_647)]
fn matching<'a, T>(pair: Option<(&'a [T], &'a [T])>) -> Option<(&'a [T], &'a [T])> {
    pair.filter(|(have, want)| !have.is_empty() && have.len() == want.len())
}

/// The wanted list, when it differs from the one the loc has.
#[cfg(since_647)]
fn changed<'a, T: PartialEq>(pair: Option<(&'a [T], &'a [T])>) -> Option<&'a [T]> {
    pair.filter(|(have, want)| have != want)
        .map(|(_, want)| want)
}

/// Models, recolours and retextures for `LOC_CUSTOMISE`.
#[cfg(since_647)]
type CustomiseLists = (
    Option<Box<[TypeId]>>,
    Option<Box<[u16]>>,
    Option<Box<[u16]>>,
);

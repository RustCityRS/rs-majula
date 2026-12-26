use crate::engine::{ScriptEngine, ScriptPlayer, engine, engine_mut};
use crate::register::OpsRegistry;
use crate::session::EngineHost;
use crate::state::ObjRef;
use crate::state::{ExecutionState, ScriptState};
use crate::util::*;
use crate::{ScriptError, active_player_mut, handlers, none};
use rs_inv::{Item, StackMode};
use rs_pack::cache::inv::{InvScope, InvType};
use rs_pack::types::DummyItem;
#[cfg(since_530)]
use rs_util::bits::{fits_bit_range, getbit_range, setbit_range_toint};
use rs_ver::{ComId, TypeId};
use runec::opcodes::*;

/// Registers inventory management opcodes for adding, removing, moving,
/// querying, and transmitting item data to the client.
///
/// Most operations enforce protected-access checks for inventories that
/// require it, and handle overflow by dropping excess items on the ground.
///
/// # Opcodes Registered
///
/// Key opcodes include:
/// - **Add / remove:** `INV_ADD`, `INV_DEL`, `INV_DELSLOT`, `INV_CLEAR`, `INV_SETSLOT`
/// - **Movement:** `INV_MOVEITEM`, `INV_MOVEITEM_CERT`, `INV_MOVEITEM_UNCERT`,
///   `INV_MOVEFROMSLOT`, `INV_MOVETOSLOT`
/// - **Queries:** `INV_GETOBJ`, `INV_GETNUM`, `INV_TOTAL`, `INV_TOTALCAT`,
///   `INV_TOTALPARAM`, `INV_TOTALPARAM_STACK`, `INV_FREESPACE`,
///   `INV_ITEMSPACE`, `INV_ITEMSPACE2`, `INV_SIZE`, `INV_STOCKBASE`
/// - **Drops:** `INV_DROPSLOT`, `INV_DROPITEM_DELAYED`
/// - **Client sync:** `INV_TRANSMIT`, `INV_STOPTRANSMIT`
/// - **Varobjs (530+):** `INV_GETVAR`, `INV_SETVAR`
///
/// # Call Stack
///
/// **Called by:** `Engine::new` (in `rs-engine/src/engine.rs`) via `ops::inv::build`
/// **Calls:** `OpsRegistry::new`, `OpsRegistry::insert` via the `handlers!` /
/// `active_player_mut!` / `none!` macros
pub fn build<E: ScriptEngine + 'static>() -> OpsRegistry<EngineHost<E>> {
    handlers! { |m|
        // 4300
        active_player_mut!(m, BOTH_DROPSLOT => |s, player| {
            let duration = s.pop_int();
            let slot = s.pop_int();
            let coord = pop_coord(s)?;
            let inv = pop_inv::<E>(s)?;
            let secondary = s.int_operand() as usize;
            require_inv_access(s, inv, secondary)?;
            let to_uid = if secondary != 0 { s.active_player } else { s.active_player2 }
                .ok_or_else(|| ScriptError::Runtime("player is null".into()))?;

            let inventory = get_inv_mut::<E>(inv.id, player)?;
            let item = inventory.get(slot as u16).copied()
                .ok_or_else(|| ScriptError::Runtime(format!("Slot: {} is empty", slot)))?;
            let obj_type = engine::<E>().objs().get_by_id(item.obj)
                .ok_or_else(|| ScriptError::Runtime(format!("Invalid obj: {}", item.obj)))?;

            inventory.remove(slot as u16, item.num);
            if !obj_type.tradeable {
                return Ok(());
            }
            player.log_floor(false, coord, item.obj, item.num as i32);
            engine_mut::<E>().add_obj(coord, item, Some(to_uid), duration as u64)?;
        });

        // 4301
        // https://x.com/JagexAsh/status/1681295591639248897
        // https://x.com/JagexAsh/status/1799020087086903511
        active_player_mut!(m, BOTH_MOVEINV => |s, player| {
            let to_inv = pop_inv::<E>(s)?;
            let from_inv = pop_inv::<E>(s)?;
            let secondary = s.int_operand() as usize;
            require_inv_access(s, from_inv, secondary)?;
            require_inv_access(s, to_inv, secondary ^ 1)?;
            let to_player = get_active_player_mut::<E>(s, secondary == 0)?;
            let to_uid = to_player.uid();
            let to_coord = to_player.coord();
            let inventory = get_inv_mut::<E>(from_inv.id, player)?;
            let items: Vec<_> = inventory.slots.iter().filter_map(|s| *s).collect();
            inventory.clear();
            let from_name = &from_inv.debugname;
            for item in &items {
                player.log_handover(from_name, item.obj, item.num as i32, to_uid.username37());
            }

            let objs = engine::<E>().objs();

            for item in items {
                let obj_type = objs.get_by_id(item.obj)
                    .ok_or_else(|| ScriptError::Runtime(format!("Invalid obj: {}", item.obj)))?;
                let overflow = get_inv_mut::<E>(to_inv.id, to_player)?.add_item(item, obj_type.stackable);
                if overflow > 0 {
                    let rest = Item { num: overflow, ..item };
                    add_obj_split::<E>(to_coord, rest, obj_type.stackable, Some(to_uid), LOOTDROP_DURATION)?;
                }
            }
        });

        // 4302
        active_player_mut!(m, INV_ADD => |s, player| {
            let count = pop_count(s)?;
            let obj = pop_obj::<E>(s)?;
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            if !inv.dummyinv && obj.dummyitem != DummyItem::None {
                return Err(ScriptError::Runtime(format!("dummyitem in non-dummyinv: {} -> {}", obj.debugname, inv.debugname)));
            }
            if refuses_shared::<E>(s, inv, player) {
                return Ok(());
            }
            let coord = player.coord();
            let obj_id = obj.id;
            let overflow = get_inv_mut::<E>(inv.id, player)?.add(obj_id, count, obj.stackable);
            if overflow > 0 {
                let receiver = Some(player.uid());
                add_obj_split::<E>(coord, Item::new(obj_id, overflow), obj.stackable, receiver, LOOTDROP_DURATION)?;
            }
        });

        // 4303
        none!(m, INV_ALLSTOCK => |s| {
            let inv = pop_inv::<E>(s)?;
            s.push_int(inv.allstock as i32);
        });

        // 4304
        active_player_mut!(m, INV_CHANGESLOT => |s, player| {
            let replace_count = pop_count(s)?;
            let replace_obj = pop_obj::<E>(s)?;
            let find_obj = pop_obj::<E>(s)?;
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            if refuses_shared::<E>(s, inv, player) {
                return Ok(());
            }
            let inventory = get_inv_mut::<E>(inv.id, player)?;
            for slot in 0..inventory.capacity {
                if let Some(item) = inventory.get(slot as u16) {
                    if item.obj == find_obj.id {
                        inventory.set(slot as u16, replace_obj.id, replace_count);
                        return Ok(());
                    }
                }
            }
        });

        // 4305
        active_player_mut!(m, INV_CLEAR => |s, player| {
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            get_inv_mut::<E>(inv.id, player)?.clear();
        });

        // 4306
        none!(m, INV_DEBUGNAME => |s| {
            let inv = pop_inv::<E>(s)?;
            s.push_string(&inv.debugname);
        });

        // 4307
        // https://x.com/JagexAsh/status/1679942100249464833
        // https://x.com/JagexAsh/status/1708084689141895625
        active_player_mut!(m, INV_DEL => |s, player| {
            let count = pop_count(s)?;
            let obj = pop_obj::<E>(s)?;
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            get_inv_mut::<E>(inv.id, player)?.delete(obj.id, count);
        });

        // 4308
        active_player_mut!(m, INV_DELSLOT => |s, player| {
            let slot = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            get_inv_mut::<E>(inv.id, player)?.delete_slot(slot as u16);
        });

        // 4309
        // https://x.com/JagexAsh/status/1778879334167548366
        active_player_mut!(m, INV_DROPALL => |s, player| {
            let duration = s.pop_int();
            let coord = pop_coord(s)?;
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            let inventory = get_inv_mut::<E>(inv.id, player)?;

            let objs = engine::<E>().objs();

            let mut dropped = Vec::new();
            for slot in 0..inventory.capacity {
                let Some(item) = inventory.get(slot as u16).copied() else {
                    continue
                };
                let obj_type = objs.get_by_id(item.obj)
                    .ok_or_else(|| ScriptError::Runtime(format!("Invalid obj: {}", item.obj)))?;
                inventory.delete_slot(slot as u16);
                if !obj_type.tradeable {
                    continue;
                }
                dropped.push(item);
                engine_mut::<E>().add_obj(coord, item, None, duration as u64)?;
            }
            for item in dropped {
                player.log_floor(false, coord, item.obj, item.num as i32);
            }
        });

        // 4310
        active_player_mut!(m, INV_DROPITEM_DELAYED => |s, player| {
            let delay = s.pop_int();
            let duration = s.pop_int();
            let count = pop_count(s)?;
            let obj = pop_obj::<E>(s)?;
            let coord = pop_coord(s)?;
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            let (completed, with_vars) = get_inv_mut::<E>(inv.id, player)?.delete_with_vars(obj.id, count);
            if completed == 0 {
                return Ok(());
            }
            player.log_floor(false, coord, obj.id, completed as i32);
            let receiver = Some(player.uid());
            for item in taken_items(obj.id, completed, with_vars) {
                engine_mut::<E>().add_obj_delayed(coord, item, receiver, duration as u64, delay);
            }
        });

        // 4311
        // https://x.com/JagexAsh/status/1679942100249464833
        active_player_mut!(m, INV_DROPITEM => |s, player| {
            let duration = s.pop_int();
            let count = pop_count(s)?;
            let obj = pop_obj::<E>(s)?;
            let coord = pop_coord(s)?;
            let inv = pop_inv::<E>(s)?;
            let secondary = s.int_operand() as usize;
            require_inv_access(s, inv, secondary)?;
            let (completed, with_vars) = get_inv_mut::<E>(inv.id, player)?.delete_with_vars(obj.id, count);
            if completed == 0 {
                return Ok(());
            }
            player.log_floor(false, coord, obj.id, completed as i32);
            let receiver = Some(player.uid());
            for item in taken_items(obj.id, completed, with_vars) {
                let serial = engine_mut::<E>().add_obj(coord, item, receiver, duration as u64)?;
                set_active_obj(s, ObjRef { coord, id: obj.id, serial }, secondary != 0);
            }
        });

        // 4312
        // https://x.com/JagexAsh/status/1679942100249464833
        active_player_mut!(m, INV_DROPSLOT => |s, player| {
            let duration = s.pop_int();
            let slot = s.pop_int();
            let coord = pop_coord(s)?;
            let inv = pop_inv::<E>(s)?;
            let secondary = s.int_operand() as usize;
            require_inv_access(s, inv, secondary)?;

            let inventory = get_inv_mut::<E>(inv.id, player)?;
            let Some(item) = inventory.get(slot as u16).copied() else {
                return Err(ScriptError::Runtime(format!("Slot: {} is empty", slot)));
            };

            let obj_type = engine::<E>()
                .objs()
                .get_by_id(item.obj)
                .ok_or_else(|| ScriptError::Runtime(format!("Invalid obj: {}", item.obj)))?;

            let stackable = obj_type.stackable;

            inventory.remove(slot as u16, item.num);
            player.log_floor(false, coord, item.obj, item.num as i32);

            let receiver = Some(player.uid());
            if let Some(serial) =
                add_obj_split::<E>(coord, item, stackable, receiver, duration as u64)?
            {
                set_active_obj(s, ObjRef { coord, id: item.obj, serial }, secondary != 0);
            }
        });

        // 4313
        active_player_mut!(m, INV_FREESPACE => |s, player| {
            let inv = pop_inv::<E>(s)?;
            let inventory = get_inv::<E>(inv, player)?;
            s.push_int(inventory.freespace() as i32);
        });

        // 4314
        active_player_mut!(m, INV_GETNUM => |s, player| {
            let slot = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            let inventory = get_inv::<E>(inv, player)?;
            s.push_int(inventory.get(slot as u16).map(|x| x.num).unwrap_or(0) as i32);
        });

        // 4315
        active_player_mut!(m, INV_GETOBJ => |s, player| {
            let slot = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            let inventory = get_inv::<E>(inv, player)?;
            s.push_int(inventory.get(slot as u16).map(|x| x.obj).map_or(-1, |v| v.int()));
        });

        // 4316
        active_player_mut!(m, INV_ITEMSPACE => |s, player| {
            let size = s.pop_int();
            let count = s.pop_int();
            let obj = pop_obj::<E>(s)?;
            let inv = pop_inv::<E>(s)?;
            if count == 0 {
                s.push_int(1); return Ok(());
            }
            if size < 0 || size > inv.size as i32 {
                return Err(ScriptError::Runtime(format!("size is out of range: {}", size)));
            }
            let remaining = inv_itemspace(inv, obj, get_inv::<E>(inv, player)?, count, size);
            s.push_int(if remaining == 0 { 1 } else { 0 });
        });

        // 4317
        active_player_mut!(m, INV_ITEMSPACE2 => |s, player| {
            let size = s.pop_int();
            let count = s.pop_int();
            let obj = pop_obj::<E>(s)?;
            let inv = pop_inv::<E>(s)?;
            if count == 0 {
                s.push_int(0); return Ok(());
            }
            s.push_int(inv_itemspace(inv, obj, get_inv::<E>(inv, player)?, count, size));
        });

        // 4318
        // https://x.com/JagexAsh/status/1706983568805704126
        active_player_mut!(m, INV_MOVEFROMSLOT => |s, player| {
            let slot = s.pop_int();
            let to_inv = pop_inv::<E>(s)?;
            let from_inv = pop_inv::<E>(s)?;
            require_inv_access(s, from_inv, s.int_operand() as usize)?;
            require_inv_access(s, to_inv, s.int_operand() as usize)?;
            if from_inv.id != to_inv.id && refuses_shared::<E>(s, to_inv, player) {
                return Ok(());
            }
            let coord = player.coord();
            if from_inv.id == to_inv.id {
                let inv = get_inv_mut::<E>(from_inv.id, player)?;
                let Some(item) = inv.get(slot as u16).copied() else {
                    return Ok(());
                };
                let stackable = engine::<E>()
                    .objs()
                    .get_by_id(item.obj)
                    .is_some_and(|o| o.stackable);
                let overflow = inv.move_from_slot(slot as u16, stackable);
                if overflow > 0 {
                    let receiver = Some(player.uid());
                    add_obj_split::<E>(coord, Item { num: overflow, ..item }, stackable, receiver, LOOTDROP_DURATION)?;
                }
            } else {
                let (from, to) = get_inv_pair_mut::<E>(from_inv.id, to_inv.id, player)?;
                let Some(item) = from.get(slot as u16).copied() else {
                    return Ok(());
                };
                let stackable = engine::<E>()
                    .objs()
                    .get_by_id(item.obj)
                    .is_some_and(|o| o.stackable);
                let overflow = from.move_from_slot_to(to, slot as u16, stackable);
                if overflow > 0 {
                    let receiver = Some(player.uid());
                    add_obj_split::<E>(coord, Item { num: overflow, ..item }, stackable, receiver, LOOTDROP_DURATION)?;
                }
            }
        });

        // 4319
        // https://x.com/JagexAsh/status/1681616480763367424
        active_player_mut!(m, INV_MOVEITEM_CERT => |s, player| {
            let count = pop_count(s)?;
            let obj = pop_obj::<E>(s)?;
            let to_inv = pop_inv::<E>(s)?;
            let from_inv = pop_inv::<E>(s)?;
            require_inv_access(s, from_inv, s.int_operand() as usize)?;
            require_inv_access(s, to_inv, s.int_operand() as usize)?;
            if from_inv.id != to_inv.id && refuses_shared::<E>(s, to_inv, player) {
                return Ok(());
            }
            let completed = get_inv_mut::<E>(from_inv.id, player)?.delete(obj.id, count);
            if completed == 0 {
                return Ok(());
            }
            let cert_id = cert(obj);
            let stackable = engine::<E>()
                .objs()
                .get_by_id(cert_id)
                .is_some_and(|o| o.stackable);
            let overflow = get_inv_mut::<E>(to_inv.id, player)?.add(cert_id, completed, stackable);
            if overflow > 0 {
                let receiver = Some(player.uid());
                add_obj_split::<E>(player.coord(), Item::new(cert_id, overflow), stackable, receiver, LOOTDROP_DURATION)?;
            }
        });

        // 4320
        // https://x.com/JagexAsh/status/1681616480763367424
        active_player_mut!(m, INV_MOVEITEM_UNCERT => |s, player| {
            let count = pop_count(s)?;
            let obj = pop_obj::<E>(s)?;
            let to_inv = pop_inv::<E>(s)?;
            let from_inv = pop_inv::<E>(s)?;
            require_inv_access(s, from_inv, s.int_operand() as usize)?;
            require_inv_access(s, to_inv, s.int_operand() as usize)?;
            if from_inv.id != to_inv.id && refuses_shared::<E>(s, to_inv, player) {
                return Ok(());
            }
            let completed = get_inv_mut::<E>(from_inv.id, player)?.delete(obj.id, count);
            if completed == 0 {
                return Ok(());
            }
            let uncert_id = uncert(obj);
            let stackable = engine::<E>()
                .objs()
                .get_by_id(uncert_id)
                .is_some_and(|o| o.stackable);
            let overflow = get_inv_mut::<E>(to_inv.id, player)?.add(uncert_id, completed, stackable);
            if overflow > 0 {
                let receiver = Some(player.uid());
                add_obj_split::<E>(player.coord(), Item::new(uncert_id, overflow), stackable, receiver, LOOTDROP_DURATION)?;
            }
        });

        // 4321
        // https://x.com/TheCrazy0neTv/status/1681181722811957248
        active_player_mut!(m, INV_MOVEITEM => |s, player| {
            let count = pop_count(s)?;
            let obj = pop_obj::<E>(s)?;
            let to_inv = pop_inv::<E>(s)?;
            let from_inv = pop_inv::<E>(s)?;
            require_inv_access(s, from_inv, s.int_operand() as usize)?;
            require_inv_access(s, to_inv, s.int_operand() as usize)?;
            if from_inv.id != to_inv.id && refuses_shared::<E>(s, to_inv, player) {
                return Ok(());
            }
            let coord = player.coord();
            let obj_id = obj.id;
            let (completed, with_vars) = get_inv_mut::<E>(from_inv.id, player)?.delete_with_vars(obj_id, count);
            for item in taken_items(obj_id, completed, with_vars) {
                let overflow = get_inv_mut::<E>(to_inv.id, player)?.add_item(item, obj.stackable);
                if overflow > 0 {
                    let receiver = Some(player.uid());
                    add_obj_split::<E>(coord, Item { num: overflow, ..item }, obj.stackable, receiver, LOOTDROP_DURATION)?;
                }
            }
        });

        // 4322
        // https://x.com/JagexAsh/status/1706983568805704126
        active_player_mut!(m, INV_MOVETOSLOT => |s, player| {
            let to_slot = s.pop_int();
            let from_slot = s.pop_int();
            let to_inv = pop_inv::<E>(s)?;
            let from_inv = pop_inv::<E>(s)?;
            require_inv_access(s, from_inv, s.int_operand() as usize)?;
            require_inv_access(s, to_inv, s.int_operand() as usize)?;
            if from_inv.id != to_inv.id && refuses_shared::<E>(s, to_inv, player) {
                return Ok(());
            }
            if from_inv.id == to_inv.id {
                get_inv_mut::<E>(from_inv.id, player)?.move_to_slot(from_slot as u16, to_slot as u16);
            } else {
                let (from, to) = get_inv_pair_mut::<E>(from_inv.id, to_inv.id, player)?;
                from.move_to_slot_to(to, from_slot as u16, to_slot as u16);
            }
        });

        // 4323
        active_player_mut!(m, INV_SETSLOT => |s, player| {
            let count = pop_count(s)?;
            let obj = pop_obj::<E>(s)?;
            let slot = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            if !inv.dummyinv && obj.dummyitem != DummyItem::None {
                return Err(ScriptError::Runtime(format!("dummyitem in non-dummyinv: {} -> {}", obj.debugname, inv.debugname)));
            }
            if refuses_shared::<E>(s, inv, player) {
                return Ok(());
            }
            get_inv_mut::<E>(inv.id, player)?.set(slot as u16, obj.id, count);
        });

        // 4324
        none!(m, INV_SIZE => |s| {
            let inv = pop_inv::<E>(s)?;
            s.push_int(inv.size as i32);
        });

        // 4325
        none!(m, INV_STOCKBASE => |s| {
            let obj = pop_obj::<E>(s)?;
            let inv = pop_inv::<E>(s)?;
            let result = match (&inv.stockobj, &inv.stockcount) {
                (Some(stockobj), Some(stockcount)) => {
                    stockobj.iter().position(|&id| id == obj.id)
                        .map(|i| stockcount[i] as i32)
                        .unwrap_or(-1)
                }
                _ => -1,
            };
            s.push_int(result);
        });

        // 4326
        active_player_mut!(m, INV_STOPTRANSMIT => |s, player| {
            let com = ComId::from_int(s.pop_int());
            if player.has_inv_transmit(com).is_some() {
                player.clear_inv_transmits(com);
            }
        });

        // 4327
        active_player_mut!(m, INV_TOTAL => |s, player| {
            let obj = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            if obj == -1 {
                s.push_int(0);
                return Ok(());
            }
            let inventory = get_inv::<E>(inv, player)?;
            s.push_int(inventory.total(TypeId::from_int(obj)) as i32);
        });

        // 4328
        active_player_mut!(m, INV_TOTALCAT => |s, player| {
            let category = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            let inv = get_inv::<E>(inv, player)?;
            let objs = engine::<E>().objs();
            let total: u32 = inv
                .slots
                .iter()
                .filter_map(|s| s.as_ref())
                .filter(|item| {
                    objs
                        .get_by_id(item.obj)
                        .and_then(|o| o.category)
                        .is_some_and(|cat| cat.int() == category)
                })
                .map(|item| item.num)
                .fold(0u32, |a, b| a.saturating_add(b));
            s.push_int(total as i32);
        });

        // 4329
        active_player_mut!(m, INV_TOTALPARAM_STACK => |s, player| {
            let param = pop_param::<E>(s)?;
            let inv = pop_inv::<E>(s)?;
            s.push_int(inv_total_param::<E>(inv, param, true, player)?);
        });

        // 4330
        active_player_mut!(m, INV_TOTALPARAM => |s, player| {
            let param = pop_param::<E>(s)?;
            let inv = pop_inv::<E>(s)?;
            s.push_int(inv_total_param::<E>(inv, param, false, player)?);
        });

        // 4331
        active_player_mut!(m, INV_TRANSMIT => |s, player| {
            let com = ComId::from_int(s.pop_int());
            let inv = pop_inv::<E>(s)?;
            if player.has_inv_transmit(com).is_some_and(|id| id == inv.id) {
                return Ok(());
            }
            player.clear_inv_transmits(com);
            let stackmode = if inv.stackall { StackMode::Always } else { StackMode::Normal };
            match inv.scope {
                InvScope::Temp | InvScope::Perm => {
                    player.get_or_create_inv(inv.id, inv.size as usize, stackmode);
                }
                InvScope::Shared => {
                    engine_mut::<E>().get_shared_inv(inv.id, inv.size as usize, stackmode);
                }
            }
            player.add_inv_transmit(inv.id, com);
        });

        // 4332
        active_player_mut!(m, INVOTHER_TRANSMIT => |s, player| {
            // invother_transmit(player_uid, inv, component): component is on top.
            let com = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            let uid = s.pop_int();
            if uid == -1 {
                return Err(ScriptError::Runtime("invother_transmit: uid is null".into()));
            }
            if com == -1 {
                return Err(ScriptError::Runtime("invother_transmit: com is null".into()));
            }
            let com = ComId::from_int(com);
            if player.has_inv_other_transmit(com) == Some((uid, inv.id)) {
                return Ok(());
            }
            player.clear_inv_transmits(com);
            player.add_inv_other_transmit(com, inv.id, uid);
        });

        // 4333
        #[cfg(since_530)]
        active_player_mut!(m, INV_GETVAR => |s, player| {
            let varobj = pop_varobj::<E>(s)?;
            let slot = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            let item = get_inv::<E>(inv, player)?.get(slot as u16).copied()
                .ok_or_else(|| ScriptError::Runtime(format!("Slot: {} is empty", slot)))?;
            require_objvar::<E>(item.obj, varobj)?;
            s.push_int(getbit_range(item.var, varobj.start_bit as i32, varobj.end_bit as i32));
        });

        // 4334
        #[cfg(since_530)]
        active_player_mut!(m, INV_SETVAR => |s, player| {
            let value = s.pop_int();
            let varobj = pop_varobj::<E>(s)?;
            let slot = s.pop_int();
            let inv = pop_inv::<E>(s)?;
            require_inv_access(s, inv, s.int_operand() as usize)?;
            let inventory = get_inv_mut::<E>(inv.id, player)?;
            let item = inventory.get(slot as u16).copied()
                .ok_or_else(|| ScriptError::Runtime(format!("Slot: {} is empty", slot)))?;
            require_objvar::<E>(item.obj, varobj)?;
            let (start, end) = (varobj.start_bit as i32, varobj.end_bit as i32);
            if !fits_bit_range(value, start, end) {
                return Err(ScriptError::Runtime(format!("Varobj value out of range: {value}")));
            }
            inventory.set_var(slot as u16, setbit_range_toint(item.var, value, start, end));
        });
    }
}

/// Whether `player`, as isolated staff, would be putting items into the
/// shared inventory `inv` (a shop's stock, the party room chest) where
/// others could take them. If so the whole script stops there, so nothing it
/// does next (paying for a sale) happens either.
fn refuses_shared<E: ScriptEngine + 'static>(
    s: &mut ScriptState,
    inv: &InvType,
    player: &mut impl ScriptPlayer,
) -> bool {
    if inv.scope != InvScope::Shared || !engine::<E>().isolates_staff(player.staffmodlevel()) {
        return false;
    }
    player.mes("Staff can't sell or give items away.");
    s.execution = ExecutionState::Aborted;
    true
}

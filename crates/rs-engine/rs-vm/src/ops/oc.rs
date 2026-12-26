use crate::engine::ScriptEngine;
use crate::register::OpsRegistry;
use crate::session::EngineHost;
use crate::util::{cert, op_name, pop_obj, pop_param, uncert};
use crate::{handlers, none};
use rs_pack::ParamValue;
use runec::opcodes::*;

/// Registers object config (OC) opcodes for querying static item definitions
/// from the cache, such as cost, name, equipment slots, and parameters.
///
/// # Opcodes Registered
///
/// Key opcodes include:
/// - **Identity:** `OC_NAME`, `OC_DEBUGNAME`, `OC_DESC`, `OC_CATEGORY`
/// - **Properties:** `OC_COST`, `OC_STACKABLE`, `OC_TRADEABLE`, `OC_MEMBERS`, `OC_WEIGHT`
/// - **Equipment:** `OC_WEARPOS`, `OC_WEARPOS2`, `OC_WEARPOS3`
/// - **Certificates:** `OC_CERT`, `OC_UNCERT`
/// - **Params:** `OC_PARAM`
/// - **Interactions:** `OC_IOP`, `OC_OP`
///
/// # Call Stack
///
/// **Called by:** `Engine::new` (in `rs-engine/src/engine.rs`) via `ops::oc::build`
/// **Calls:** `OpsRegistry::new`, `OpsRegistry::insert` via the `handlers!` / `none!` macros
pub fn build<E: ScriptEngine + 'static>() -> OpsRegistry<EngineHost<E>> {
    handlers! { |m|
        // 4200
        none!(m, OC_CATEGORY => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.category.map(|x| x.int()).unwrap_or(-1));
        });

        // 4201
        none!(m, OC_CERT => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(cert(obj).int());
        });

        // 4202
        none!(m, OC_COST => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.cost);
        });

        // 4203
        none!(m, OC_DEBUGNAME => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_string(&obj.debugname);
        });

        // 4204
        none!(m, OC_DESC => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_string(obj.desc.as_deref().unwrap_or("null"));
        });

        // 4205
        none!(m, OC_IOP => |s| {
            let op = s.pop_int();
            let obj = pop_obj::<E>(s)?;
            s.push_string(op_name(obj.iop.as_deref(), op));
        });

        // 4206
        none!(m, OC_MEMBERS => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.members as i32);
        });

        // 4207
        none!(m, OC_NAME => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_string(obj.name.as_deref().unwrap_or(&obj.debugname));
        });

        // 4208
        none!(m, OC_OP => |s| {
            let op = s.pop_int();
            let obj = pop_obj::<E>(s)?;
            s.push_string(op_name(obj.op.as_deref(), op));
        });

        // 4209
        none!(m, OC_PARAM => |s| {
            let param = pop_param::<E>(s)?;
            let obj = pop_obj::<E>(s)?;
            let value = obj.params
                .as_ref()
                .and_then(|p| param.get_param_or_default(p))
                .cloned()
                .unwrap_or_else(|| param.default_param());
            match value {
                ParamValue::Int(v) => s.push_int(v),
                ParamValue::String(v) => s.push_string(&v),
            }
        });

        // 4210
        none!(m, OC_STACKABLE => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.stackable as i32);
        });

        // 4211
        none!(m, OC_TRADEABLE => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.tradeable as i32);
        });

        // 4212
        none!(m, OC_UNCERT => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(uncert(obj).int());
        });

        // 4213
        none!(m, OC_WEARPOS => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.wearpos.map_or(-1, |v| v as i32));
        });

        // 4214
        none!(m, OC_WEARPOS2 => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.wearpos2.map_or(-1, |v| v as i32));
        });

        // 4215
        none!(m, OC_WEARPOS3 => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.wearpos3.map_or(-1, |v| v as i32));
        });

        // 4216
        none!(m, OC_WEIGHT => |s| {
            let obj = pop_obj::<E>(s)?;
            s.push_int(obj.weight as i32);
        });
    }
}

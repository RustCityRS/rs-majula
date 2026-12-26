use crate::engine::ScriptEngine;
use crate::register::OpsRegistry;
use crate::session::EngineHost;
use crate::util::{op_name, pop_loc, pop_param};
use crate::{handlers, none};
use rs_pack::ParamValue;
use runec::opcodes::*;

pub fn build<E: ScriptEngine + 'static>() -> OpsRegistry<EngineHost<E>> {
    handlers! { |m|
        // 4100
        none!(m, LC_CATEGORY => |s| {
            let loc = pop_loc::<E>(s)?;
            s.push_int(loc.category.map(|x| x.int()).unwrap_or(-1));
        });

        // 4101
        none!(m, LC_DEBUGNAME => |s| {
            let loc = pop_loc::<E>(s)?;
            s.push_string(&loc.debugname);
        });

        // 4102
        none!(m, LC_DESC => |s| {
            let loc = pop_loc::<E>(s)?;
            s.push_string(loc.desc.as_deref().unwrap_or("null"));
        });

        // 4103
        none!(m, LC_LENGTH => |s| {
            let loc = pop_loc::<E>(s)?;
            s.push_int(loc.length as i32);
        });

        // 4104
        none!(m, LC_NAME => |s| {
            let loc = pop_loc::<E>(s)?;
            s.push_string(loc.name.as_deref().unwrap_or(&loc.debugname));
        });

        // 4105
        none!(m, LC_OP => |s| {
            let op = s.pop_int();
            let loc = pop_loc::<E>(s)?;
            s.push_string(op_name(loc.op.as_deref(), op));
        });

        // 4106
        none!(m, LC_PARAM => |s| {
            let param = pop_param::<E>(s)?;
            let loc = pop_loc::<E>(s)?;
            let value = loc.params
                .as_ref()
                .and_then(|p| param.get_param_or_default(p))
                .cloned()
                .unwrap_or_else(|| param.default_param());
            match value {
                ParamValue::Int(v) => s.push_int(v),
                ParamValue::String(v) => s.push_string(&v),
            }
        });

        // 4107
        none!(m, LC_WIDTH => |s| {
            let loc = pop_loc::<E>(s)?;
            s.push_int(loc.width as i32);
        });

        // 4108
        #[cfg(since_289)]
        none!(m, LC_GETMULTILOC => |s| {
            let value = s.pop_int();
            let loc = pop_loc::<E>(s)?;
            s.push_int(loc.multi_loc(value).unwrap_or(loc.id).int());
        });
    }
}

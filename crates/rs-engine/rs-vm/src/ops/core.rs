use crate::engine::{ScriptEngine, ScriptNpc, engine, engine_mut};
#[cfg(since_647)]
use crate::ops::controller::active_controller;
use crate::register::OpsRegistry;
use crate::session::{EngineHost, HostKind, ScriptHost};
use crate::state::{ExecutionState, ScriptState};
use crate::util::*;
use crate::{Result, ScriptError, handlers, none};
use rs_pack::cache::ScriptVarType;
use rs_pack::cache::VarValue;
#[cfg(since_647)]
use rs_util::bits::{fits_bit_range, getbit_range, setbit_range_toint};
use rs_ver::TypeId;
use runec::opcodes::*;

const MAX_ARRAY_SIZE: i32 = 5000;

/// Registers the core virtual machine opcodes that handle stack manipulation,
/// control flow, variable access, and subroutine management.
///
/// # Opcodes Registered
///
/// Key opcodes include:
/// - **Constants:** `PUSH_CONSTANT_INT`, `PUSH_CONSTANT_INT_PAIR`, `PUSH_CONSTANT_STRING`
/// - **NPC variables:** `PUSH_VARN`, `POP_VARN`
/// - **Shared variables:** `PUSH_VARS`, `POP_VARS`
/// - **Controller variables (647):** `PUSH_VARCON`, `POP_VARCON`, on the active controller
/// - **Clan, obj and npc-bit variables (647):** `PUSH_VARCLAN` ...
///   `PUSH_CLANSETTING_STRING` (stubs; the server keeps no owner for them yet)
/// - **Branching:** `BRANCH`, `BRANCH_NOT`, `BRANCH_EQUALS`, `BRANCH_LESS_THAN`,
///   `BRANCH_GREATER_THAN`, `BRANCH_LESS_THAN_OR_EQUALS`, `BRANCH_GREATER_THAN_OR_EQUALS`
/// - **Flow control:** `RETURN`, `GOSUB`, `JUMP`, `SWITCH`,
///   `GOSUB_WITH_PARAMS`, `JUMP_WITH_PARAMS`
/// - **Locals:** `PUSH_INT_LOCAL`, `POP_INT_LOCAL`, `SET_INT_LOCAL`, `PUSH_STRING_LOCAL`, `POP_STRING_LOCAL`
/// - **Stack housekeeping:** `POP_INT_DISCARD`, `POP_STRING_DISCARD`, `JOIN_STRING`
/// - **Arrays:** `DEFINE_ARRAY`, `PUSH_ARRAY_INT`, `POP_ARRAY_INT`
///
/// # Call Stack
///
/// **Called by:** `Engine::new` (in `rs-engine/src/engine.rs`) via `ops::core::build`
/// **Calls:** `OpsRegistry::new`, `OpsRegistry::insert` via the `handlers!` / `none!` macros
pub fn build<E: ScriptEngine + 'static>() -> OpsRegistry<EngineHost<E>> {
    let mut ops = language::<EngineHost<E>>();
    ops.extend(handlers! { |m|
        // 4
        none!(m, PUSH_VARN => |s| {
            let operand = s.int_operand();
            let secondary = ((operand >> 16) & 0x1) != 0;
            let id = (operand & 0xFFFF) as u16;
            let value = get_active_npc::<E>(s, secondary)?.get_var(id);
            if let VarValue::String(v) = value {
                s.push_string(&v);
            } else {
                s.push_int(value.as_int());
            }
        });

        // 5
        none!(m, POP_VARN => |s| {
            let operand = s.int_operand();
            let secondary = ((operand >> 16) & 0x1) != 0;
            let id = (operand & 0xFFFF) as u16;
            let varn = engine::<E>()
                .varns()
                .get_by_id(TypeId::new(id))
                .ok_or(ScriptError::VarnNotFound(id as i32))?;
            let value = if varn.var_type == ScriptVarType::String {
                VarValue::String(s.pop_string())
            } else {
                VarValue::from_int(varn.var_type, s.pop_int())
            };
            get_active_npc_mut::<E>(s, secondary)?.set_var(id, value);
        });

        // 11
        none!(m, PUSH_VARS => |s| {
            let operand = s.int_operand();
            let id = (operand & 0xFFFF) as u16;
            let value = engine::<E>().get_var(id);
            if let VarValue::String(v) = value {
                s.push_string(&v);
            } else {
                s.push_int(value.as_int());
            }
        });

        // 12
        none!(m, POP_VARS => |s| {
            let operand = s.int_operand();
            let id = (operand & 0xFFFF) as u16;
            let vars = engine::<E>()
                .varss()
                .get_by_id(TypeId::new(id))
                .ok_or(ScriptError::VarsNotFound(id as i32))?;
            let value = if vars.var_type == ScriptVarType::String {
                VarValue::String(s.pop_string())
            } else {
                VarValue::from_int(vars.var_type, s.pop_int())
            };
            engine_mut::<E>().set_var(id, value);
        });

        // 74
        #[cfg(since_647)]
        none!(m, PUSH_VARCLAN => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 75
        #[cfg(since_647)]
        none!(m, POP_VARCLAN => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 76
        #[cfg(since_647)]
        none!(m, PUSH_VAROBJ => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 77
        #[cfg(since_647)]
        none!(m, POP_VAROBJ => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 78
        #[cfg(since_647)]
        none!(m, PUSH_VARNBIT => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 79
        #[cfg(since_647)]
        none!(m, POP_VARNBIT => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 80
        #[cfg(since_647)]
        none!(m, PUSH_VARCON => |s| {
            let operand = s.int_operand();
            let secondary = ((operand >> 16) & 0x1) != 0;
            let id = (operand & 0xFFFF) as u16;
            let value = engine::<E>().controller_var(active_controller(s, secondary)?, id)?;
            if let VarValue::String(v) = value {
                s.push_string(&v);
            } else {
                s.push_int(value.as_int());
            }
        });

        // 81
        #[cfg(since_647)]
        none!(m, POP_VARCON => |s| {
            let operand = s.int_operand();
            let secondary = ((operand >> 16) & 0x1) != 0;
            let id = (operand & 0xFFFF) as u16;
            let varcon = engine::<E>()
                .varcons()
                .get_by_id(TypeId::new(id))
                .ok_or_else(|| ScriptError::Runtime(format!("Varcon not found: {id}")))?;
            let value = if varcon.var_type == ScriptVarType::String {
                VarValue::String(s.pop_string())
            } else {
                VarValue::from_int(varcon.var_type, s.pop_int())
            };
            engine_mut::<E>().set_controller_var(active_controller(s, secondary)?, id, value)?;
        });

        // 82
        #[cfg(since_647)]
        none!(m, POP_CLANSETTING_INT => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 83
        #[cfg(since_647)]
        none!(m, POP_CLANSETTING_VARBIT => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 84
        #[cfg(since_647)]
        none!(m, POP_CLANSETTING_LONG => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 85
        #[cfg(since_647)]
        none!(m, POP_CLANSETTING_STRING => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        #[cfg(since_647)]
        none!(m, PUSH_VARCONBIT => |s| {
            let operand = s.int_operand();
            let secondary = ((operand >> 16) & 0x1) != 0;
            let id = (operand & 0xFFFF) as u16;
            let varpbit = engine::<E>()
                .varconbits()
                .get_by_id(TypeId::new(id))
                .ok_or(ScriptError::VarConBitNotFound(id as i32))?;
            let base = engine::<E>()
                .controller_var(active_controller(s, secondary)?, varpbit.basevar)?
                .as_int();
            s.push_int(getbit_range(base, varpbit.start_bit as i32, varpbit.end_bit as i32));
        });

        #[cfg(since_647)]
        none!(m, POP_VARCONBIT => |s| {
            let operand = s.int_operand();
            let secondary = ((operand >> 16) & 0x1) != 0;
            let id = (operand & 0xFFFF) as u16;
            let varpbit = engine::<E>()
                .varconbits()
                .get_by_id(TypeId::new(id))
                .ok_or(ScriptError::VarConBitNotFound(id as i32))?;
            let varcon = engine::<E>()
                .varcons()
                .get_by_id(TypeId::new(varpbit.basevar))
                .ok_or_else(|| ScriptError::Runtime(format!("Varcon not found: {}", varpbit.basevar)))?;
            let uid = active_controller(s, secondary)?;
            let base = engine::<E>().controller_var(uid, varpbit.basevar)?.as_int();
            let (start, end) = (varpbit.start_bit as i32, varpbit.end_bit as i32);
            let value = s.pop_int();
            let value = if fits_bit_range(value, start, end) { value } else { 0 };
            let value = VarValue::from_int(varcon.var_type, setbit_range_toint(base, value, start, end));
            engine_mut::<E>().set_controller_var(uid, varpbit.basevar, value)?;
        });

        // 112
        #[cfg(since_647)]
        none!(m, PUSH_CLANSETTING_INT => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 113
        #[cfg(since_647)]
        none!(m, PUSH_CLANSETTING_VARBIT => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 114
        #[cfg(since_647)]
        none!(m, PUSH_CLANSETTING_LONG => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });

        // 115
        #[cfg(since_647)]
        none!(m, PUSH_CLANSETTING_STRING => |_s| {
            Err(ScriptError::Runtime("Not implemented".to_string()))?;
        });
    });
    ops
}

pub fn language<K: HostKind>() -> OpsRegistry<K>
where
    for<'a> K::Host<'a>: ScriptHost,
{
    handlers! { |m: OpsRegistry<K>|
        // 0
        none!(m, PUSH_CONSTANT_INT => |s| {
            s.push_int(s.int_operand());
        });

        // 3
        none!(m, PUSH_CONSTANT_STRING => |s| {
            s.push_string_operand();
        });

        // 6
        none!(m, BRANCH => |s| {
            s.pc += s.int_operand();
        });

        // 7
        m.insert(BRANCH_NOT, |s, _| branch_if(s, |a, b| a != b));

        // 8
        m.insert(BRANCH_EQUALS, |s, _| branch_if(s, |a, b| a == b));

        // 9
        m.insert(BRANCH_LESS_THAN, |s, _| branch_if(s, |a, b| a < b));

        // 10
        m.insert(BRANCH_GREATER_THAN, |s, _| branch_if(s, |a, b| a > b));

        register_pairs(&mut m);

        // 21
        none!(m, RETURN => |s| {
            if s.gosub_frame_stack.is_empty() {
                s.execution = ExecutionState::Finished;
            } else {
                s.pop_frame();
            }
        });

        // 22
        none!(m, GOSUB => |s, host| {
            let id = s.pop_int();
            let script = host.get_script(id).ok_or(ScriptError::ScriptNotFound(id))?;
            s.gosub_frame(script)?;
        });

        // 23
        none!(m, JUMP => |s, host| {
            let id = s.pop_int();
            let script = host.get_script(id).ok_or(ScriptError::ScriptNotFound(id))?;
            s.goto_frame(script)?;
        });

        // 24
        none!(m, SWITCH => |s| {
            let key = s.pop_int();
            let off = s.script.switch_tables
                .get(s.int_operand() as usize)
                .and_then(|table| table.get(&key))
                .copied()
                .unwrap_or(0);
            s.pc += off;
        });

        // 31
        m.insert(BRANCH_LESS_THAN_OR_EQUALS, |s, _| branch_if(s, |a, b| a <= b));

        // 32
        m.insert(BRANCH_GREATER_THAN_OR_EQUALS, |s, _| branch_if(s, |a, b| a >= b));

        // 33
        none!(m, PUSH_INT_LOCAL => |s| {
            s.push_int(s.int_locals[s.int_base + s.int_operand() as usize]);
        });

        // 34
        none!(m, POP_INT_LOCAL => |s| {
            let idx = s.int_base + s.int_operand() as usize;
            s.int_locals[idx] = s.pop_int();
        });

        // 35
        none!(m, PUSH_STRING_LOCAL => |s| {
            let idx = s.int_operand() as usize;
            s.push_string_local(idx);
        });

        // 36
        none!(m, POP_STRING_LOCAL => |s| {
            let idx = s.string_base + s.int_operand() as usize;
            s.string_locals[idx] = s.pop_string();
        });

        // 37
        none!(m, JOIN_STRING => |s| {
            let count = s.int_operand() as usize;
            s.join_strings(count);
        });

        // 38
        none!(m, POP_INT_DISCARD => |s| {
            s.isp -= 1;
        });

        // 39
        none!(m, POP_STRING_DISCARD => |s| {
            s.ssp -= 1;
        });

        // 40
        none!(m, GOSUB_WITH_PARAMS => |s, host| {
            let id = s.int_operand();
            let script = host.get_script(id).ok_or(ScriptError::ScriptNotFound(id))?;
            s.gosub_frame(script)?;
        });

        // 41
        none!(m, JUMP_WITH_PARAMS => |s, host| {
            let id = s.int_operand();
            let script = host.get_script(id).ok_or(ScriptError::ScriptNotFound(id))?;
            s.goto_frame(script)?;
        });

        // 44
        m.insert(DEFINE_ARRAY, |s, _| define_array(s));

        // 45
        m.insert(PUSH_ARRAY_INT, |s, _| push_array_int(s));

        // 46
        m.insert(POP_ARRAY_INT, |s, _| pop_array_int(s));
    }
}

pub fn register_pairs<K: HostKind>(m: &mut OpsRegistry<K>) {
    none!(m, PUSH_CONSTANT_INT_PAIR => |s| {
        let [first, second] = s.pair_operand();
        s.push_int(first);
        s.push_int(second);
    });

    none!(m, SET_INT_LOCAL => |s| {
        let [value, local] = s.pair_operand();
        s.int_locals[s.int_base + local as usize] = value;
    });

    m.insert(BRANCH_NOT_CONSTANT, |s, _| {
        branch_constant(s, |a, b| a != b)
    });
    m.insert(BRANCH_EQUALS_CONSTANT, |s, _| {
        branch_constant(s, |a, b| a == b)
    });
    m.insert(BRANCH_LESS_THAN_CONSTANT, |s, _| {
        branch_constant(s, |a, b| a < b)
    });
    m.insert(BRANCH_GREATER_THAN_CONSTANT, |s, _| {
        branch_constant(s, |a, b| a > b)
    });
    m.insert(BRANCH_LESS_THAN_OR_EQUALS_CONSTANT, |s, _| {
        branch_constant(s, |a, b| a <= b)
    });
    m.insert(BRANCH_GREATER_THAN_OR_EQUALS_CONSTANT, |s, _| {
        branch_constant(s, |a, b| a >= b)
    });
}

fn branch_constant(s: &mut ScriptState, pred: fn(i32, i32) -> bool) -> Result<()> {
    let [constant, offset] = s.pair_operand();
    if pred(s.pop_int(), constant) {
        s.pc += offset;
    }
    Ok(())
}

fn branch_if(s: &mut ScriptState, pred: fn(i32, i32) -> bool) -> Result<()> {
    let b = s.pop_int();
    let a = s.pop_int();
    if pred(a, b) {
        s.pc += s.int_operand();
    }
    Ok(())
}

fn define_array(s: &mut ScriptState) -> Result<()> {
    let operand = s.int_operand();
    let id = operand >> 16;
    let kind = operand & 0xFFFF;
    let size = s.pop_int();
    if !(0..=MAX_ARRAY_SIZE).contains(&size) {
        return Err(ScriptError::Runtime(format!("Invalid array size: {size}")));
    }
    let array = s
        .arrays
        .get_mut(id as usize)
        .ok_or_else(|| ScriptError::Runtime(format!("Invalid array: {id}")))?;
    let default = if kind == i32::from(b'i') { 0 } else { -1 };
    array.clear();
    array.resize(size as usize, default);
    Ok(())
}

fn push_array_int(s: &mut ScriptState) -> Result<()> {
    let id = s.int_operand();
    let index = s.pop_int();
    let value = *array_element(s, id, index)?;
    s.push_int(value);
    Ok(())
}

fn pop_array_int(s: &mut ScriptState) -> Result<()> {
    let id = s.int_operand();
    let value = s.pop_int();
    let index = s.pop_int();
    *array_element(s, id, index)? = value;
    Ok(())
}

fn array_element(s: &mut ScriptState, id: i32, index: i32) -> Result<&mut i32> {
    let array = s
        .arrays
        .get_mut(id as usize)
        .ok_or_else(|| ScriptError::Runtime(format!("Invalid array: {id}")))?;
    let size = array.len();
    array.get_mut(index as usize).ok_or_else(|| {
        ScriptError::Runtime(format!(
            "Array {id} index out of bounds: {index} (size {size})"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{self, MAX_INSTRUCTIONS};
    use rs_pack::cache::script::ScriptProvider;
    use runec::project::{Options, Project, Target};
    use runec::sources::Scope;
    use runec::symbol::SymbolRegistry;
    use runec::types::{BaseVarType, Type};
    use runec::writer::encode_bundle;
    use std::sync::Arc;

    fn compile_script(body: &str) -> ScriptState {
        let mut project = Project::new(Target::Rune, SymbolRegistry::new(), Options::default());
        project.open("test.rs2", Scope::Rune, 1, format!("[proc,test]\n{body}"));
        let result = project.compile();
        assert!(
            !result.analysis.diagnostics.has_errors(),
            "{:?}",
            result.analysis.diagnostics
        );
        let (dat, idx) = encode_bundle(&[result.artifacts.into_iter().next().unwrap().bytes]);
        let scripts = ScriptProvider::from_bytes(&dat, &idx);
        ScriptState::init(Arc::clone(scripts.get_by_id(0).unwrap()), None, None, None)
    }

    struct NoHost;

    impl HostKind for NoHost {
        type Host<'a> = ();
    }

    fn run_script(s: &mut ScriptState) -> Result<()> {
        let mut ops = OpsRegistry::<NoHost>::new();
        register_pairs(&mut ops);
        none!(ops, PUSH_CONSTANT_INT => |s| { s.push_int(s.int_operand()); });
        ops.insert(DEFINE_ARRAY, |s, _| define_array(s));
        ops.insert(PUSH_ARRAY_INT, |s, _| push_array_int(s));
        ops.insert(POP_ARRAY_INT, |s, _| pop_array_int(s));
        none!(ops, RETURN => |s| { s.execution = ExecutionState::Finished; });
        vm::run(s, &ops, &mut ())
    }

    #[test]
    fn paired_instructions_keep_stack_order_frame_locals_and_cost() {
        let mut s = compile_script("");
        let script = Arc::get_mut(&mut s.script).unwrap();
        script.opcodes = Box::new([
            PUSH_CONSTANT_INT_PAIR,
            BRANCH_NOT_CONSTANT,
            SET_INT_LOCAL,
            RETURN,
        ]);
        script.int_operands = Box::new([0, 1, 2, 0]);
        script.pairs = Box::new([[42, 0], [0, 1], [-7, 0]]);
        s.int_base = 1;
        for (opcode, taken) in [
            (BRANCH_NOT_CONSTANT, [true, false, true]),
            (BRANCH_EQUALS_CONSTANT, [false, true, false]),
            (BRANCH_LESS_THAN_CONSTANT, [true, false, false]),
            (BRANCH_GREATER_THAN_CONSTANT, [false, false, true]),
            (BRANCH_LESS_THAN_OR_EQUALS_CONSTANT, [true, true, false]),
            (BRANCH_GREATER_THAN_OR_EQUALS_CONSTANT, [false, true, true]),
        ] {
            for (value, taken) in [-1, 0, 1].into_iter().zip(taken) {
                let script = Arc::get_mut(&mut s.script).unwrap();
                script.opcodes[1] = opcode;
                script.pairs[0][1] = value;
                s.pc = -1;
                s.opcount = 0;
                s.int_locals = vec![99, 0];
                run_script(&mut s).unwrap();
                assert_eq!(s.int_locals, [99, if taken { 0 } else { -7 }]);
                assert_eq!(s.opcount, if taken { 5 } else { 7 });
                assert_eq!(s.isp, 1);
                assert_eq!(s.pop_int(), 42);
            }
        }
    }

    #[test]
    fn paired_store_requires_two_instructions_before_it_runs() {
        let mut s = compile_script("def_int $value = 42;");
        assert_eq!(s.script.opcodes[0], SET_INT_LOCAL);
        s.opcount = MAX_INSTRUCTIONS - 1;
        assert!(matches!(run_script(&mut s), Err(ScriptError::Runtime(_))));
        assert_eq!(s.int_locals, [0]);
        s.pc = -1;
        s.opcount = MAX_INSTRUCTIONS - 3;
        run_script(&mut s).unwrap();
        assert_eq!(s.int_locals, [42]);
        assert_eq!(s.opcount, MAX_INSTRUCTIONS);
    }

    #[test]
    fn arrays_execute_compiled_definitions_reads_and_writes() {
        let mut s = compile_script(
            "def_int $ints(3); def_obj $objs(2); def_boolean $bools(1);\n\
             def_coord $coords(1); def_component $components(5000);\n\
             $ints(2) = 42; $ints(0) = $ints(2); $objs(1) = null;\n\
             $components(4999) = $components(0);",
        );
        run_script(&mut s).unwrap();
        assert_eq!(s.arrays[0], [42, 0, 42]);
        assert_eq!(s.arrays[1], [-1, -1]);
        assert_eq!(s.arrays[2], [-1]);
        assert_eq!(s.arrays[3], [-1]);
        assert_eq!(s.arrays[4], vec![-1; 5000]);
        assert_eq!((s.isp, s.ssp), (0, 0));

        let mut s = compile_script("def_int $intarray4(1); $intarray4(0) = 5;");
        run_script(&mut s).unwrap();
        assert!(s.arrays[..4].iter().all(Vec::is_empty));
        assert_eq!(s.arrays[4], [5]);
    }

    #[test]
    fn arrays_support_every_integer_backed_client_type() {
        for kind in Type::CHARS.chars() {
            let ty = Type::from_char(kind).unwrap();
            if ty.base_type() != BaseVarType::Integer {
                continue;
            }
            let mut s = compile_script(&format!(
                "def_{} $items(2); $items(1) = $items(0);",
                ty.name(),
            ));
            run_script(&mut s).unwrap();
            let default = if kind == 'i' { 0 } else { -1 };
            assert_eq!(s.arrays[0], [default; 2], "{}", ty.name());
            assert_eq!((s.isp, s.ssp), (0, 0), "{}", ty.name());
        }
    }

    #[test]
    fn arrays_reinitialize_values_and_enforce_runtime_bounds() {
        let mut s = compile_script("def_int $items(3); $items(1) = 42; def_int $items(2);");
        run_script(&mut s).unwrap();
        assert_eq!(s.arrays[0], [0, 0]);
        let mut s = compile_script("def_int $items(0);");
        run_script(&mut s).unwrap();
        assert!(s.arrays[0].is_empty());

        for body in [
            "def_int $items(-1);",
            "def_int $items(5001);",
            "def_int $items(0); $items(0) = 1;",
            "def_int $items(2); $items(-1) = 1;",
            "def_int $items(2); $items(2) = 1;",
            "def_int $items(2); $items(0) = $items(-1);",
            "def_int $items(2); $items(0) = $items(2);",
            "def_int $items(2); def_int $items(1); $items(1) = 1;",
            "def_int $items(); $items(0) = 1;",
        ] {
            let mut s = compile_script(body);
            assert!(run_script(&mut s).is_err(), "{body}");
        }

        let mut s = compile_script("def_int $items(1);");
        for id in [-1, 5, i32::MAX] {
            assert!(array_element(&mut s, id, 0).is_err());
            let mut script = Arc::try_unwrap(s.script).unwrap();
            script.int_operands = Box::new([id << 16 | i32::from(b'i')]);
            s.script = Arc::new(script);
            s.pc = 0;
            s.push_int(1);
            assert!(define_array(&mut s).is_err());
        }
    }
}

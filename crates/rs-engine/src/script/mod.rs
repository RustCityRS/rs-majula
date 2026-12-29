mod engine;
pub(crate) mod errors;
mod npc;
mod player;
mod runner;

use crate::core::Engine;
use rs_vm::ops;
use rs_vm::register::OpsRegistry;
use rs_vm::session::EngineHost;

/// Builds and returns the complete [`OpsRegistry`] for the script VM.
///
/// Collects opcode handler functions from the operation modules (core, db, debug,
/// enum, interface, inv, lc, loc, nc, npc, number, obj, oc, player, server, string, struct, vars,
/// region from rev 530, controller from rev 647, and the Grand Exchange's
/// stockmarket at 647) and registers them in a single
/// registry that the VM uses at runtime to dispatch script opcodes.
///
/// # Returns
///
/// A fully populated [`OpsRegistry`] ready to be installed in the engine.
///
/// # Call Stack
///
/// **Called by:** `Engine::new`
/// **Calls:** `ops::core::build`, `ops::db::build`, `ops::debug::build`, etc.
pub fn register_ops() -> OpsRegistry<EngineHost<Engine>> {
    let mut ops = OpsRegistry::new();
    ops.extend(ops::core::build::<Engine>());
    ops.extend(ops::db::build::<Engine>());
    ops.extend(ops::debug::build());
    ops.extend(ops::r#enum::build::<Engine>());
    ops.extend(ops::interface::build());
    ops.extend(ops::inv::build::<Engine>());
    ops.extend(ops::lc::build::<Engine>());
    ops.extend(ops::loc::build::<Engine>());
    ops.extend(ops::nc::build::<Engine>());
    ops.extend(ops::npc::build::<Engine>());
    ops.extend(ops::number::build::<Engine>());
    ops.extend(ops::obj::build::<Engine>());
    ops.extend(ops::oc::build::<Engine>());
    ops.extend(ops::player::build::<Engine>());
    ops.extend(ops::server::build::<Engine>());
    ops.extend(ops::string::build::<Engine>());
    ops.extend(ops::r#struct::build::<Engine>());
    ops.extend(ops::vars::build());
    #[cfg(since_530)]
    ops.extend(ops::region::build::<Engine>());
    #[cfg(since_647)]
    ops.extend(ops::controller::build::<Engine>());
    #[cfg(all(since_647, before_742))]
    ops.extend(ops::stockmarket::build::<Engine>());
    ops
}

/// A command can go unused for many revisions after the engine supports it.
/// Check the public script API even when no current script calls a command.
#[test]
fn revision_exposes_supported_script_commands() {
    use rs_pack::pack::pack_registry::{PackFile, PackId};
    use runec::opcodes::{self, ASSERT_EQ, P_REST};
    use std::collections::BTreeSet;
    use std::fs::read_to_string;
    use std::path::Path;

    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut public = BTreeSet::new();
    let mut declared = BTreeSet::new();
    for &rev in rs_ver::REVS {
        let source = read_to_string(content.join(rev).join("scripts/engine.rs2")).unwrap();
        for line in source.lines() {
            let Some((name, _)) = line
                .trim_start()
                .strip_prefix("[command,")
                .and_then(|s| s.split_once(']'))
            else {
                continue;
            };
            // The compiler emits variadic queues under their own internal names.
            if name.ends_with('*') {
                continue;
            }
            public.insert(name.to_owned());
            if rev == env!("REV") {
                declared.insert(name.to_owned());
            }
        }
    }
    let pack = PackFile::load(&content.join(env!("REV")).join("pack/command.pack")).unwrap();
    let ops = register_ops();
    for name in public {
        let command = name.trim_start_matches('.');
        let id = opcodes::opcode(command).unwrap_or_else(|| panic!("unknown command {name}"));
        // Test commands run on the headless runner. The musician's p_rest
        // is the known missing handler tracked by rs-test/script_opcodes.
        if id >= ASSERT_EQ || id == P_REST {
            continue;
        }
        let available = ops.contains(id);
        assert_eq!(declared.contains(&name), available, "engine.rs2: {name}");
        assert_eq!(
            pack.get_by_debugname(command),
            available.then_some(id as PackId),
            "command.pack: {command}"
        );
    }
}

#[cfg(all(test, since_647))]
mod tests {
    use super::register_ops;
    use runec::opcodes::{CONSOLE, IF_SETCOLOUR, IF_SETRESUMEBUTTONS, P_LOGOUT, POP_VARPBIT};

    #[test]
    fn world_registers_shared_opcode_families() {
        let ops = register_ops();
        for opcode in [
            CONSOLE,
            IF_SETCOLOUR,
            IF_SETRESUMEBUTTONS,
            POP_VARPBIT,
            P_LOGOUT,
        ] {
            assert!(ops.contains(opcode), "missing opcode {opcode}");
        }
    }

    /// The Grand Exchange's commands (rs-runec 0.7.6) run at 647, but for
    /// the history's four, which the trading PR adds.
    #[cfg(before_742)]
    #[test]
    fn world_registers_the_grand_exchange_commands() {
        use runec::opcodes::*;
        let ops = register_ops();
        for opcode in [
            STOCKMARKET_BUY,
            STOCKMARKET_SELL,
            STOCKMARKET_ABORT,
            STOCKMARKET_GETOFFERTYPE,
            STOCKMARKET_GETOFFERITEM,
            STOCKMARKET_GETOFFERPRICE,
            STOCKMARKET_GETOFFERCOUNT,
            STOCKMARKET_GETOFFERCOMPLETEDCOUNT,
            STOCKMARKET_GETOFFERCOMPLETEDGOLD,
            STOCKMARKET_ISOFFEREMPTY,
            STOCKMARKET_ISOFFERSTABLE,
            STOCKMARKET_ISOFFERADDING,
            STOCKMARKET_ISOFFERFINISHED,
            STOCKMARKET_GUIDEPRICE,
        ] {
            assert!(ops.contains(opcode), "missing opcode {opcode}");
        }
    }
}

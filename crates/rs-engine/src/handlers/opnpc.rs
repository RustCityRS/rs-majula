use crate::active_player::{ActivePlayer, EnginePlayer};
use crate::core::engine;
use crate::handlers::ClientGameHandler;
use crate::watch::Op;
use rs_entity::InteractionTarget;
use rs_protocol::network::game::client::opnpc1::OpNpc1;
use rs_protocol::network::game::client::opnpc2::OpNpc2;
use rs_protocol::network::game::client::opnpc3::OpNpc3;
use rs_protocol::network::game::client::opnpc4::OpNpc4;
use rs_protocol::network::game::client::opnpc5::OpNpc5;
#[cfg(since_530)]
use rs_protocol::network::game::client::opnpc6::OpNpc6;
use rs_util::Nid;
use rs_vm::ScriptError;
use rs_vm::engine::ScriptEngine;
use rs_vm::trigger::ServerTriggerType;

/// Handles the `OpNpc1` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 1.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpNpc1 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(1, self.nid, active)
    }
}

/// Handles the `OpNpc2` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 2.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpNpc2 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(2, self.nid, active)
    }
}

/// Handles the `OpNpc3` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 3.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpNpc3 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(3, self.nid, active)
    }
}

/// Handles the `OpNpc4` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 4.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpNpc4 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(4, self.nid, active)
    }
}

/// Handles the `OpNpc5` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 5.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpNpc5 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(5, self.nid, active)
    }
}

/// Handles the `OpNpc6` client protocol message: Examine. The client sends
/// only the npc type it shows, which an npc in the player's build area must
/// show as, and walks nowhere; the answer is the type's `desc`.
#[cfg(since_530)]
impl ClientGameHandler for OpNpc6 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        active.watch_op(Op::Other);
        let engine = engine();
        let shown = active
            .player
            .build_area
            .npcs
            .iter()
            .iter()
            .filter_map(|&nid| engine.get_npc(nid))
            .any(|npc| active.shown_npc(npc.npc.uid.id()) == Some(self.npc));
        if !shown {
            return Ok(());
        }
        let desc = engine.npcs().get_by_id(self.npc);
        if let Some(desc) = desc.and_then(|t| t.desc.as_deref()) {
            active.message_game(desc);
        } else {
            active.message_game("This examine is missing!")
        }
        Ok(())
    }
}

/// Shared handler for NPC operations (ops 1-5).
///
/// Processes a right-click menu operation on an NPC. Validates the NPC exists,
/// is not delayed, is within the player's build area, and has the requested
/// operation option. Sets up an approach-style interaction (`ApNpc1`-`ApNpc5`)
/// that will trigger the corresponding script once the player reaches the NPC.
///
/// # Arguments
///
/// * `op` - The operation number (1-5), corresponding to a right-click menu option.
/// * `nid` - The NPC instance ID (slot index in the engine's NPC list).
/// * `active` - The active player whose client sent this message.
///
/// # Returns
///
/// * `Ok(())` on success or if the player/NPC is delayed or the target is invalid.
///
/// # Side Effects
///
/// * Clears pending action and unsets map flag on early exit conditions.
/// * Sets up an `InteractionTarget::Npc` interaction with approach mode on the player.
/// * Sets `opcalled` to `true` on the player.
///
/// # Call Stack
///
/// **Called by:** `OpNpc1::handle` through `OpNpc5::handle`
/// **Calls:** `ActivePlayer::clear_pending_action`, `player.set_interaction`
fn handle(op: u8, nid: Nid, active: &mut ActivePlayer) -> Result<(), ScriptError> {
    active.watch_op(Op::Npc { op, nid });
    if active.player.state.delayed {
        active.unset_map_flag();
        return Ok(());
    }

    let engine = engine();

    let npc_info = engine
        .get_npc(nid)
        .map(|n| (n.npc.state.delayed, n.npc.uid.id()));

    let Some((npc_delayed, npc_type_id)) = npc_info else {
        active.unset_map_flag();
        active.clear_pending_action()?;
        return Ok(());
    };

    if npc_delayed {
        active.unset_map_flag();
        active.clear_pending_action()?;
        return Ok(());
    }

    if !active.player.build_area.npcs.contains(nid) {
        active.unset_map_flag();
        active.clear_pending_action()?;
        return Ok(());
    }

    let Some(shown_type_id) = active.shown_npc(npc_type_id) else {
        active.unset_map_flag();
        active.clear_pending_action()?;
        return Ok(());
    };
    let npc_type = engine.npcs().get_by_id(shown_type_id);
    if let Some(nt) = &npc_type {
        if let Some(ops) = &nt.op {
            if ops.get((op - 1) as usize).is_none_or(|o| o.is_none()) {
                active.unset_map_flag();
                active.clear_pending_action()?;
                return Ok(());
            }
        } else {
            active.unset_map_flag();
            active.clear_pending_action()?;
            return Ok(());
        }
    }

    let Some(mode) = ServerTriggerType::ap_npc(op) else {
        return Ok(());
    };

    let target = InteractionTarget::Npc { nid };

    active.clear_pending_action()?;
    active.player.set_interaction(target, mode as u8, true);
    active.player.opcalled = true;

    Ok(())
}

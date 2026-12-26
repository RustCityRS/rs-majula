use crate::active_player::{ActivePlayer, EnginePlayer};
use crate::handlers::ClientGameHandler;
use crate::handlers::op_common::player_target_ok;
use crate::watch::Op;
use rs_entity::InteractionTarget;
use rs_protocol::network::game::client::opplayer1::OpPlayer1;
use rs_protocol::network::game::client::opplayer2::OpPlayer2;
use rs_protocol::network::game::client::opplayer3::OpPlayer3;
use rs_protocol::network::game::client::opplayer4::OpPlayer4;
#[cfg(since_254)]
use rs_protocol::network::game::client::opplayer5::OpPlayer5;
#[cfg(since_530)]
use rs_protocol::network::game::client::opplayer6::OpPlayer6;
#[cfg(since_530)]
use rs_protocol::network::game::client::opplayer7::OpPlayer7;
#[cfg(since_530)]
use rs_protocol::network::game::client::opplayer8::OpPlayer8;
#[cfg(since_647)]
use rs_protocol::network::game::client::opplayer9::OpPlayer9;
#[cfg(since_647)]
use rs_protocol::network::game::client::opplayer10::OpPlayer10;
use rs_util::Pid;
use rs_vm::ScriptError;
use rs_vm::trigger::ServerTriggerType;

/// Handles the `OpPlayer1` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 1.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpPlayer1 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(1, self.pid, active)
    }
}

/// Handles the `OpPlayer2` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 2.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpPlayer2 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(2, self.pid, active)
    }
}

/// Handles the `OpPlayer3` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 3.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpPlayer3 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(3, self.pid, active)
    }
}

/// Handles the `OpPlayer4` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 4.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
impl ClientGameHandler for OpPlayer4 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(4, self.pid, active)
    }
}

/// Handles the `OpPlayer5` client protocol message.
///
/// Delegates to the shared [`handle`] function with operation 5.
///
/// # Call Stack
///
/// **Called by:** `ActivePlayer::decode_and_handle` (via `ClientGameHandler` dispatch)
/// **Calls:** [`handle`]
#[cfg(since_254)]
impl ClientGameHandler for OpPlayer5 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(5, self.pid, active)
    }
}

#[cfg(since_530)]
impl ClientGameHandler for OpPlayer6 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(6, self.pid, active)
    }
}

#[cfg(since_530)]
impl ClientGameHandler for OpPlayer7 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(7, self.pid, active)
    }
}

#[cfg(since_530)]
impl ClientGameHandler for OpPlayer8 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(8, self.pid, active)
    }
}

#[cfg(since_647)]
impl ClientGameHandler for OpPlayer9 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(9, self.pid, active)
    }
}

#[cfg(since_647)]
impl ClientGameHandler for OpPlayer10 {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        handle(10, self.pid, active)
    }
}

/// Shared handler for player-on-player operations (ops 1-5, and from 647 6-10).
///
/// Processes a right-click menu operation on another player (e.g., trade, follow,
/// challenge). Validates the target player exists and is within the active player's
/// build area, then sets up an approach-style interaction (`ApPlayer1`-`ApPlayer10`)
/// that will trigger the corresponding script once the active player reaches the target.
///
/// # Arguments
///
/// * `op` - The operation number (1-10), corresponding to a right-click menu option.
/// * `pid` - The player ID (slot index) of the target player.
/// * `active` - The active player whose client sent this message.
///
/// # Returns
///
/// * `Ok(())` on success or if the player is delayed / target is invalid.
///
/// # Side Effects
///
/// * Clears pending action and unsets map flag on early exit conditions.
/// * Sets up an `InteractionTarget::Player` interaction with approach mode on the player.
/// * Sets `opcalled` to `true` on the player.
///
/// # Call Stack
///
/// **Called by:** `OpPlayer1::handle` through `OpPlayer10::handle`
/// **Calls:** `ActivePlayer::clear_pending_action`, `player.set_interaction`
fn handle(op: u8, pid: Pid, active: &mut ActivePlayer) -> Result<(), ScriptError> {
    active.watch_op(Op::Player { op, pid });
    if active.player.state.delayed {
        active.unset_map_flag();
        return Ok(());
    }

    if !player_target_ok(active, pid) {
        active.unset_map_flag();
        active.clear_pending_action()?;
        return Ok(());
    }

    let Some(mode) = ServerTriggerType::ap_player(op) else {
        return Ok(());
    };

    let target = InteractionTarget::Player { pid };

    active.clear_pending_action()?;
    active.player.set_interaction(target, mode as u8, true);
    active.player.opcalled = true;

    Ok(())
}

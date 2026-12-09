use crate::active_player::{ActivePlayer, EnginePlayer};
#[cfg(before_647)]
use crate::handlers::ClientGameHandler;
use crate::handlers::op_common::{
    HeldCheck, action_target, check_held, members_blocked, player_target_ok, use_component_ok,
};
use crate::watch::{Target, Using};
use rs_entity::InteractionTarget;
#[cfg(before_647)]
use rs_protocol::network::game::client::opplayeru::OpPlayerU;
use rs_ver::TypeId;
use rs_vm::trigger::ServerTriggerType;
use rs_vm::{ComId, ScriptError};

#[cfg(before_647)]
impl ClientGameHandler for OpPlayerU {
    fn handle(self, active: &mut ActivePlayer) -> Result<(), ScriptError> {
        #[cfg(before_530)]
        let com = self.com.into();
        #[cfg(since_530)]
        let com = self.com;
        handle(self.pid, com, self.slot, self.obj.g2(), active)
    }
}

pub(super) fn handle(
    pid: u16,
    com: ComId,
    slot: u16,
    obj: u16,
    active: &mut ActivePlayer,
) -> Result<(), ScriptError> {
    active.watch_use(Using::Item(TypeId::new(obj)), Target::Player(pid));
    if active.player.state.delayed {
        active.unset_map_flag();
        return Ok(());
    }

    if !use_component_ok(active, com, slot, action_target::PLAYER) {
        active.unset_map_flag();
        return Ok(());
    }

    if check_held(active, com, slot, TypeId::new(obj)) != HeldCheck::Ok {
        active.unset_map_flag();
        return Ok(());
    }

    if !player_target_ok(active, pid) {
        active.unset_map_flag();
        return Ok(());
    }

    // The clan charter asks the player at once, wherever they stand.
    #[cfg(all(since_647, before_742))]
    if crate::clan_founding::use_charter(active, pid, obj) {
        active.unset_map_flag();
        return Ok(());
    }

    active.clear_pending_action()?;

    if members_blocked(active, obj) {
        return Ok(());
    }

    active.player.last_use_item = Some(TypeId::new(obj));
    active.player.last_use_slot = Some(slot);
    active.player.last_use_com = Some(com);

    active.player.set_interaction(
        InteractionTarget::Player { pid },
        ServerTriggerType::ApPlayerU as u8,
        true,
    );
    active.player.interaction.target_subject_com = Some(obj.into());
    active.player.opcalled = true;

    Ok(())
}

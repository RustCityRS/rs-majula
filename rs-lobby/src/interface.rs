use crate::script::LobbySession;
use rs_engine::script_params;
use rs_pack::types::IfEvents;
use rs_protocol::network::game::server::{
    if_movesub::IfMovesub, if_opentop::IfOpentop, if_setanim::IfSetAnim, if_setcolour::IfSetColour,
    if_setevents::IfSetEvents, if_setgraphic::IfSetGraphic, if_sethide::IfSetHide,
    if_setmodel::IfSetModel, if_setnpchead::IfSetNpcHead, if_setobject::IfSetObject,
    if_setplayerhead::IfSetPlayerHead, if_setposition::IfSetPosition,
    if_setscrollpos::IfSetScrollPos, if_settext::IfSetText, run_client_script::RunClientScript,
};
use rs_ver::{ComId, TypeId};
use rs_vm::Result;
use rs_vm::engine::ScriptVars;
use rs_vm::session::ScriptInterface;
use rs_vm::state::ScriptArgument;

impl ScriptInterface for LobbySession<'_> {
    fn if_close(&mut self, _clear: bool) -> Result<()> {
        self.player.close_modals();
        Ok(())
    }

    fn if_close_others(&mut self, interface: TypeId) -> Result<()> {
        if self.player.open_modals().any(|modal| modal != interface) {
            self.player.close_modals();
        }
        Ok(())
    }

    fn if_openchat(&mut self, interface: TypeId) {
        let com = self.assets.layout.dialogue_slot(interface.g2());
        if com != 0 {
            self.player.open_modal(com.into(), interface, 0);
        }
    }

    fn if_openmain_side(&mut self, interface: TypeId, side: TypeId) {
        self.if_openmain(interface);
        self.if_openside(side);
    }

    fn if_openmain(&mut self, interface: TypeId) {
        if let Some(com) = self
            .assets
            .layout
            .main_slot(self.player.top.g2(), interface.g2())
        {
            self.player.open_modal(com.into(), interface, 0);
        }
    }

    fn if_openside(&mut self, interface: TypeId) {
        if let Some(com) = self.assets.layout.side_slot(self.player.top.g2()) {
            self.player.open_modal(com.into(), interface, 1);
        }
    }

    fn if_setanim(&mut self, com: ComId, seq: TypeId) {
        self.player.handle.write(IfSetAnim { com, seq });
    }

    fn if_setcolour(&mut self, com: ComId, colour: u16) {
        self.player.handle.write(IfSetColour { com, colour });
    }

    fn if_sethide(&mut self, com: ComId, hide: bool) {
        self.player.handle.write(IfSetHide { com, hide });
    }

    fn if_setmodel(&mut self, com: ComId, model: TypeId) {
        self.player.handle.write(IfSetModel { com, model });
    }

    fn if_setnpchead(&mut self, com: ComId, npc: TypeId) {
        self.player.handle.write(IfSetNpcHead { com, npc });
    }

    fn if_setobject(&mut self, com: ComId, obj: TypeId, scale: i32) {
        self.player.handle.write(IfSetObject { com, obj, scale });
    }

    fn if_setplayerhead(&mut self, com: ComId) {
        self.player.handle.write(IfSetPlayerHead { com });
    }

    fn if_setposition(&mut self, com: ComId, x: u16, y: u16) {
        self.player.handle.write(IfSetPosition { com, x, y });
    }

    fn if_setresumebuttons(&mut self, buttons: Option<Vec<ComId>>) {
        self.player.resume_buttons = buttons.unwrap_or_default();
    }

    fn if_settab(&mut self, interface: TypeId, tab: u8) {
        self.player.tabs.insert(tab, interface);
    }

    fn if_settabactive(&mut self, tab: u8) {
        self.sendvarc(self.assets.layout.switch_side.into(), tab.into());
    }

    fn if_settext(&mut self, com: ComId, text: &str) {
        self.player.handle.write(IfSetText { com, text });
    }

    fn if_setscrollpos(&mut self, com: ComId, y: u16) {
        self.player.handle.write(IfSetScrollPos { com, y });
    }

    fn if_openoverlay(&mut self, interface: TypeId) {
        let Some(com) = self.assets.layout.overlay_slot(self.player.top.g2()) else {
            return;
        };
        if interface.is_null() {
            self.player.close_sub(com.into());
        } else {
            self.player.open_sub(com.into(), interface, 1);
        }
    }

    fn if_addresumebutton(&mut self, button: ComId) {
        self.player.resume_buttons.push(button);
    }

    fn if_closesub(&mut self, com: ComId) {
        self.player.close_sub(com);
    }

    fn if_movesub(&mut self, from: ComId, to: ComId) {
        let (com, com2) = (from.raw(), to.raw());
        self.player.subs.moved(com, com2);
        self.player.handle.write(IfMovesub { com, com2 });
    }

    fn if_opensub(&mut self, interface: TypeId, parent: ComId) {
        let kind = self.player.subs.kind(parent.int());
        self.player.open_sub(parent, interface, kind);
    }

    fn if_opentop(&mut self, interface: TypeId, mode: u8) {
        self.player.top = interface;
        self.player.handle.write(IfOpentop {
            interface: interface.g2(),
            mode,
            #[cfg(since_742)]
            xtea_keys: [0; 4],
        });
    }

    fn if_setevents(&mut self, com: ComId, slot1: i32, slot2: i32, settings: IfEvents) {
        let com = com.raw();
        self.player.subs.set_events(com, slot1, slot2, settings.0);
        self.player.handle.write(IfSetEvents {
            com,
            slot1: slot1 as u16,
            slot2: slot2 as u16,
            settings: settings.0 as i32,
        });
    }

    fn if_setgraphic(&mut self, com: ComId, graphic: TypeId) {
        self.player.handle.write(IfSetGraphic { com, graphic });
    }

    fn runclientscript(&mut self, id: i32) {
        self.runclientscript_with_params(id, Vec::new());
    }

    fn runclientscript_with_params(&mut self, id: i32, args: Vec<ScriptArgument>) {
        self.player.handle.write(RunClientScript {
            script_id: id,
            params: script_params(args),
        });
    }
}

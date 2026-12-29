use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::{ComId, TypeId};

#[server_prot(IfSetGraphic, Buffered, Fixed)]
pub struct IfSetGraphic {
    pub com: ComId,
    pub graphic: TypeId,
    #[cfg(rev = "592")]
    pub verify: u16,
}

#[cfg(rev = "592")]
impl ServerProtMessage for IfSetGraphic {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.verify);
        buf.p4_alt3(self.com.raw());
        buf.p2_alt2(self.graphic.g2());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.verify) + size_of_val(&self.com) + size_of::<u16>()
    }
}

#[cfg(rev = "647")]
impl ServerProtMessage for IfSetGraphic {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt1(self.com.raw());
        buf.p2_alt2(self.graphic.g2());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<u16>()
    }
}

#[cfg(rev = "742")]
impl ServerProtMessage for IfSetGraphic {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt2(self.graphic.int());
        buf.p4(self.com.raw());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<i32>()
    }
}

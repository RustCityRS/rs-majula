use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::TypeId;

#[server_prot(IfOpenOverlay, Buffered, Fixed)]
pub struct IfOpenOverlay {
    pub interface: TypeId,
}

impl ServerProtMessage for IfOpenOverlay {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.interface.g2());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.interface)
    }
}

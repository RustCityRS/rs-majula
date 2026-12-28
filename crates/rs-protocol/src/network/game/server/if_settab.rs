use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::TypeId;

#[server_prot(IfSetTab, Buffered, Fixed)]
pub struct IfSetTab {
    pub interface: TypeId,
    pub tab: u8,
}

impl ServerProtMessage for IfSetTab {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.interface.g2());
        buf.p1(self.tab);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.interface) + size_of_val(&self.tab)
    }
}

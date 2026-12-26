use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(ClansettingsDelta, Buffered, VarShort)]
pub struct ClansettingsDelta {
    pub affined: bool,
    pub data: Vec<u8>,
}

impl ServerProtMessage for ClansettingsDelta {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.affined as u8);
        buf.pdata(&self.data, 0, self.data.len());
    }

    fn sizeof(&self) -> usize {
        1 + self.data.len()
    }
}

use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(CamRemoveroof, Buffered, Fixed)]
pub struct CamRemoveroof {
    pub coord: i32,
}

impl ServerProtMessage for CamRemoveroof {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt2(self.coord);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord)
    }
}

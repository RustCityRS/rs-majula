use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[cfg(rev = "592")]
#[server_prot(CamSmoothreset, Buffered, Fixed)]
pub struct CamSmoothreset {
    pub verify: u16,
}

#[cfg(rev = "592")]
impl ServerProtMessage for CamSmoothreset {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.verify);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.verify)
    }
}

#[cfg(since_647)]
#[server_prot(CamSmoothreset, Buffered, Fixed)]
pub struct CamSmoothreset;

#[cfg(since_647)]
impl ServerProtMessage for CamSmoothreset {
    fn encode(&self, _buf: &mut Packet) {}

    fn sizeof(&self) -> usize {
        0
    }
}

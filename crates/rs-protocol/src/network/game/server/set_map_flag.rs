use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(SetMapFlag, Buffered, Fixed)]
pub struct SetMapFlag {
    pub x: u8,
    pub z: u8,
}

impl ServerProtMessage for SetMapFlag {
    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.x);
        buf.p1_alt2(self.z);
    }

    #[cfg(rev = "647")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt3(self.x);
        buf.p1_alt3(self.z);
    }

    #[cfg(rev = "742")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt1(self.x);
        buf.p1(self.z);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z)
    }
}

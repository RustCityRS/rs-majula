use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(Setdraworder, Buffered, Fixed)]
pub struct Setdraworder {
    pub mode: u8,
    #[cfg(rev = "592")]
    pub verify: u16,
}

impl ServerProtMessage for Setdraworder {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "592")]
        {
            buf.p1_alt3(self.mode);
            buf.p2_alt3(self.verify);
        }
        #[cfg(since_647)]
        buf.p1_alt2(self.mode);
    }

    fn sizeof(&self) -> usize {
        let size = size_of_val(&self.mode);
        #[cfg(rev = "592")]
        let size = size + size_of_val(&self.verify);
        size
    }
}

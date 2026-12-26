use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(IfSetVideo, Buffered, Fixed)]
pub struct IfSetVideo {
    pub video: u16,
    pub com: i32,
}

impl ServerProtMessage for IfSetVideo {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        {
            buf.p2_alt1(self.video);
            buf.p4(self.com);
        }
        #[cfg(rev = "742")]
        {
            buf.p4_alt1(self.com);
            buf.p2(self.video);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.video) + size_of_val(&self.com)
    }
}

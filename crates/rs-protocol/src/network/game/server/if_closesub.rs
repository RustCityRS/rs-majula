use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(IfClosesub, Buffered, Fixed)]
pub struct IfClosesub {
    pub com: i32,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for IfClosesub {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.verify);
        buf.p4(self.com);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.verify);
        buf.p4(self.com);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.verify)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for IfClosesub {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        buf.p4_alt3(self.com);
        #[cfg(rev = "742")]
        buf.p4_alt2(self.com);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
    }
}

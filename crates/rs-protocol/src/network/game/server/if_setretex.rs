use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(IfSetRetex, Buffered, Fixed)]
pub struct IfSetRetex {
    pub com: i32,
    pub index: u8,
    pub src: u16,
    pub dst: u16,
}

impl ServerProtMessage for IfSetRetex {
    #[cfg(rev = "647")]
    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.com);
        buf.p1_alt3(self.index);
        buf.p2_alt2(self.src);
        buf.p2_alt2(self.dst);
    }

    #[cfg(rev = "742")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.src);
        buf.p1_alt3(self.index);
        buf.p2_alt3(self.dst);
        buf.p4_alt2(self.com);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.index)
            + size_of_val(&self.src)
            + size_of_val(&self.dst)
    }
}

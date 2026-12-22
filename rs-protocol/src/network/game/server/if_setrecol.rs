use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::ComId;

#[server_prot(IfSetRecol, Buffered, Fixed)]
pub struct IfSetRecol {
    pub com: ComId,
    pub src: u16,
    pub dst: u16,
    #[cfg(since_647)]
    pub slot: u8,
}

#[cfg(before_244)]
impl ServerProtMessage for IfSetRecol {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.com.raw());
        buf.p2(self.src);
        buf.p2(self.dst);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.src) + size_of_val(&self.dst)
    }
}

#[cfg(all(since_647, before_742))]
impl ServerProtMessage for IfSetRecol {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.slot);
        buf.p2(self.src);
        buf.p2(self.dst);
        buf.p4(self.com.raw());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.src)
            + size_of_val(&self.dst)
            + size_of_val(&self.slot)
    }
}

#[cfg(since_742)]
impl ServerProtMessage for IfSetRecol {
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.dst);
        buf.p4(self.com.raw());
        buf.p1(self.slot);
        buf.p2(self.src);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.src)
            + size_of_val(&self.dst)
            + size_of_val(&self.slot)
    }
}

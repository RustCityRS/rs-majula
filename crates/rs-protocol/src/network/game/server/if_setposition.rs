use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::ComId;

#[server_prot(IfSetPosition, Buffered, Fixed)]
pub struct IfSetPosition {
    pub com: ComId,
    pub x: u16,
    pub y: u16,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(before_530)]
impl ServerProtMessage for IfSetPosition {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.com.raw());
        buf.p2(self.x);
        buf.p2(self.y);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.x) + size_of_val(&self.y)
    }
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for IfSetPosition {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.verify);
        buf.p4_alt1(self.com.raw());
        buf.p2(self.x);
        buf.p2_alt2(self.y);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt3(self.y);
        buf.p4(self.com.raw());
        buf.p2_alt3(self.x);
        buf.p2_alt3(self.verify);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.x)
            + size_of_val(&self.y)
            + size_of_val(&self.verify)
    }
}

#[cfg(rev = "647")]
impl ServerProtMessage for IfSetPosition {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt3(self.com.raw());
        buf.p2_alt3(self.x);
        buf.p2_alt3(self.y);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.x) + size_of_val(&self.y)
    }
}

#[cfg(rev = "742")]
impl ServerProtMessage for IfSetPosition {
    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.com.raw());
        buf.p2_alt3(self.y);
        buf.p2_alt1(self.x);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.x) + size_of_val(&self.y)
    }
}

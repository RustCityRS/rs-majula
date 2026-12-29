use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::ComId;

#[server_prot(IfSetHide, Buffered, Fixed)]
pub struct IfSetHide {
    pub com: ComId,
    pub hide: bool,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(before_530)]
impl ServerProtMessage for IfSetHide {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.com.raw());
        buf.p1(self.hide as u8);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.hide)
    }
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for IfSetHide {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt2(self.hide as u8);
        buf.p2(self.verify);
        buf.p4_alt1(self.com.raw());
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt3(self.hide as u8);
        buf.p4_alt3(self.com.raw());
        buf.p2_alt2(self.verify);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.hide) + size_of_val(&self.verify)
    }
}

#[cfg(rev = "647")]
impl ServerProtMessage for IfSetHide {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt3(self.com.raw());
        buf.p1_alt2(self.hide as u8);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.hide)
    }
}

#[cfg(rev = "742")]
impl ServerProtMessage for IfSetHide {
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt1(self.hide as u8);
        buf.p4_alt2(self.com.raw());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.hide)
    }
}

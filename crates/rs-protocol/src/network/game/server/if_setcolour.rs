use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::ComId;

#[server_prot(IfSetColour, Buffered, Fixed)]
pub struct IfSetColour {
    pub com: ComId,
    pub colour: u16,
    #[cfg(rev = "530")]
    pub verify: u16,
}

#[cfg(before_530)]
impl ServerProtMessage for IfSetColour {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.com.raw());
        buf.p2(self.colour);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.colour)
    }
}

#[cfg(rev = "530")]
impl ServerProtMessage for IfSetColour {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt2(self.com.raw());
        buf.p2_alt2(self.verify);
        buf.p2_alt3(self.colour);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.colour) + size_of_val(&self.verify)
    }
}

#[cfg(rev = "647")]
impl ServerProtMessage for IfSetColour {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt2(self.com.raw());
        buf.p2_alt3(self.colour);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.colour)
    }
}

#[cfg(rev = "742")]
impl ServerProtMessage for IfSetColour {
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.colour);
        buf.p4_alt2(self.com.raw());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of_val(&self.colour)
    }
}

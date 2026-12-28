use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(IfSetEvents, Buffered, Fixed)]
pub struct IfSetEvents {
    pub com: i32,
    pub slot1: u16,
    pub slot2: u16,
    pub settings: i32,
    #[cfg(rev = "530")]
    pub verify: u16,
}

#[cfg(rev = "530")]
impl ServerProtMessage for IfSetEvents {
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.verify);
        buf.p2_alt1(self.slot2);
        buf.p4(self.com);
        buf.p2_alt2(self.slot1);
        buf.p4_alt2(self.settings);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.slot1)
            + size_of_val(&self.slot2)
            + size_of_val(&self.settings)
            + size_of_val(&self.verify)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for IfSetEvents {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        {
            buf.p2_alt2(self.slot1);
            buf.p4_alt3(self.settings);
            buf.p4_alt3(self.com);
            buf.p2_alt3(self.slot2);
        }
        #[cfg(rev = "742")]
        {
            buf.p2_alt3(self.slot1);
            buf.p2_alt1(self.slot2);
            buf.p4(self.com);
            buf.p4(self.settings);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.slot1)
            + size_of_val(&self.slot2)
            + size_of_val(&self.settings)
    }
}

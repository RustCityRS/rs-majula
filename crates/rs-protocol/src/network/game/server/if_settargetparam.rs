use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::TypeId;

#[server_prot(IfSetTargetParam, Buffered, Fixed)]
pub struct IfSetTargetParam {
    pub com: i32,
    pub slot1: u16,
    pub slot2: u16,
    pub inv: TypeId,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for IfSetTargetParam {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt3(self.inv.g2());
        buf.p4_alt1(self.com);
        buf.p2_alt2(self.verify);
        buf.p2_alt1(self.slot2);
        buf.p2_alt2(self.slot1);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.slot2);
        buf.p2_alt2(self.verify);
        buf.p4_alt1(self.com);
        buf.p2_alt1(self.inv.g2());
        buf.p2(self.slot1);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.slot1)
            + size_of_val(&self.slot2)
            + size_of::<u16>()
            + size_of_val(&self.verify)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for IfSetTargetParam {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        {
            buf.p2_alt1(self.slot1);
            buf.p2_alt3(self.inv.g2());
            buf.p2_alt2(self.slot2);
        }
        #[cfg(rev = "742")]
        {
            buf.p2_alt1(self.inv.g2());
            buf.p2_alt2(self.slot1);
            buf.p2_alt2(self.slot2);
        }
        buf.p4_alt3(self.com);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.slot1)
            + size_of_val(&self.slot2)
            + size_of::<u16>()
    }
}

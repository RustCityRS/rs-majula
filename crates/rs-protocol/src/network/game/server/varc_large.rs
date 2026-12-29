use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(VarcLarge, Immediate, Fixed)]
pub struct VarcLarge {
    pub id: u16,
    pub val: i32,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for VarcLarge {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt3(self.verify);
        buf.p4(self.val);
        buf.p2_alt2(self.id);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.verify);
        buf.p2_alt1(self.id);
        buf.p4_alt1(self.val);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.id) + size_of_val(&self.val) + size_of_val(&self.verify)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for VarcLarge {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        {
            buf.p4_alt1(self.val);
            buf.p2_alt3(self.id);
        }
        #[cfg(rev = "742")]
        {
            buf.p4(self.val);
            buf.p2_alt2(self.id);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.id) + size_of_val(&self.val)
    }
}

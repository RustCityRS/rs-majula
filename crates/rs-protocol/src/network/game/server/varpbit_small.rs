use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(VarpBitSmall, Immediate, Fixed)]
pub struct VarpBitSmall {
    pub id: u16,
    pub val: u8,
}

impl ServerProtMessage for VarpBitSmall {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "592")]
        {
            buf.p2(self.id);
            buf.p1(self.val);
        }
        #[cfg(any(rev = "530", rev = "647"))]
        {
            buf.p1_alt1(self.val);
            buf.p2_alt1(self.id);
        }
        #[cfg(rev = "742")]
        {
            buf.p2_alt3(self.id);
            buf.p1_alt2(self.val);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.id) + size_of_val(&self.val)
    }
}

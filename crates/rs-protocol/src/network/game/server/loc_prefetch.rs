use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::TypeId;

#[server_prot(LocPrefetch, Immediate, Fixed)]
#[derive(Debug, Clone)]
pub struct LocPrefetch {
    pub id: TypeId,
    pub shape: u8,
}

impl ServerProtMessage for LocPrefetch {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        buf.p2(self.id.g2());
        #[cfg(rev = "742")]
        buf.p4(self.id.int());
        buf.p1(self.shape);
    }

    fn sizeof(&self) -> usize {
        #[cfg(rev = "647")]
        let id = size_of::<u16>();
        #[cfg(rev = "742")]
        let id = size_of::<i32>();
        id + size_of_val(&self.shape)
    }
}

use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(JcoinsUpdate, Buffered, Fixed)]
pub struct JcoinsUpdate {
    pub balance: i32,
}

impl ServerProtMessage for JcoinsUpdate {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        buf.p4_alt1(self.balance);
        #[cfg(rev = "742")]
        buf.p4_alt2(self.balance);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.balance)
    }
}

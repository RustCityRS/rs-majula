use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_util::Pid;

#[server_prot(MessagePublic, Buffered, VarByte)]
pub struct MessagePublic<'a> {
    pub pid: Pid,
    pub chat: &'a [u8],
}

impl ServerProtMessage for MessagePublic<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.pid.raw());
        buf.pdata(self.chat, 0, self.chat.len());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.pid) + self.chat.len()
    }
}

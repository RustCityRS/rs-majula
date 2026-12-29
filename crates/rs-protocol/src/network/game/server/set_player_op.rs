use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::STRING_TERMINATOR;

#[server_prot(SetPlayerOp, Buffered, VarByte)]
pub struct SetPlayerOp<'a> {
    pub op: u8,
    pub value: &'a str,
    pub primary: u8,
}

#[cfg(before_530)]
impl ServerProtMessage for SetPlayerOp<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.op);
        buf.p1(self.primary);
        buf.pjstr(self.value, STRING_TERMINATOR);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.op) + size_of_val(&self.primary) + Packet::sizejstr(self.value)
    }
}

#[cfg(rev = "530")]
impl ServerProtMessage for SetPlayerOp<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt3(0xFFFF);
        buf.p1(self.primary);
        buf.p1(self.op);
        buf.pjstr(self.value, STRING_TERMINATOR);
    }

    fn sizeof(&self) -> usize {
        2 + size_of_val(&self.op) + size_of_val(&self.primary) + Packet::sizejstr(self.value)
    }
}

#[cfg(since_592)]
impl ServerProtMessage for SetPlayerOp<'_> {
    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt3(self.op);
        buf.p1_alt2(self.primary);
        buf.p2_alt2(0xFFFF);
        buf.pjstr(self.value, STRING_TERMINATOR);
    }

    #[cfg(rev = "647")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(0xFFFF);
        buf.p1_alt3(self.primary);
        buf.pjstr(self.value, STRING_TERMINATOR);
        buf.p1_alt3(self.op);
    }

    #[cfg(rev = "742")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(0xFFFF);
        buf.p1(self.primary);
        buf.p1_alt3(self.op);
        buf.pjstr(self.value, STRING_TERMINATOR);
    }

    fn sizeof(&self) -> usize {
        2 + size_of_val(&self.op) + size_of_val(&self.primary) + Packet::sizejstr(self.value)
    }
}

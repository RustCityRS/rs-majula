#[cfg(since_530)]
use crate::markup::markup;
use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::{ComId, STRING_TERMINATOR};

#[server_prot(IfSetText, Buffered, VarShort)]
pub struct IfSetText<'a> {
    pub com: ComId,
    pub text: &'a str,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(before_530)]
impl ServerProtMessage for IfSetText<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.com.raw());
        buf.pjstr(self.text, STRING_TERMINATOR);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + Packet::sizejstr(self.text)
    }
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for IfSetText<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt3(self.com.raw());
        buf.pjstr(&markup(self.text), STRING_TERMINATOR);
        buf.p2_alt2(self.verify);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + Packet::sizejstr(&markup(self.text)) + size_of_val(&self.verify)
    }
}

#[cfg(all(since_647, before_742))]
impl ServerProtMessage for IfSetText<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.com.raw());
        buf.pjstr(&markup(self.text), STRING_TERMINATOR);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + Packet::sizejstr(&markup(self.text))
    }
}

#[cfg(since_742)]
impl ServerProtMessage for IfSetText<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.com.raw());
        buf.pjstr(&markup(self.text), STRING_TERMINATOR);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + Packet::sizejstr(&markup(self.text))
    }
}

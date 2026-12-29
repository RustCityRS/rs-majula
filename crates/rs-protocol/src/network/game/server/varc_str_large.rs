use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::STRING_TERMINATOR;

/// Rev-647 CLIENT_SETVARCSTR_LARGE (119, var-short): a string client variable too long for
/// CLIENT_SETVARCSTR_SMALL's one-byte frame. The client reads its `g2_alt1` (the id: high byte,
/// then low byte + 128, which is rs-io's `p2_alt2`), then `gjstr` (MapAreaConfig's handler).
#[server_prot(VarcStrLarge, Buffered, VarShort)]
pub struct VarcStrLarge<'a> {
    pub id: u16,
    pub val: &'a str,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for VarcStrLarge<'_> {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.verify);
        buf.pjstr(self.val, STRING_TERMINATOR);
        buf.p2_alt3(self.id);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.id);
        buf.pjstr(self.val, STRING_TERMINATOR);
        buf.p2(self.verify);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.verify) + Packet::sizejstr(self.val) + size_of_val(&self.id)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for VarcStrLarge<'_> {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        buf.p2_alt2(self.id);
        #[cfg(rev = "742")]
        buf.p2_alt1(self.id);
        buf.pjstr(self.val, STRING_TERMINATOR);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.id) + Packet::sizejstr(self.val)
    }
}

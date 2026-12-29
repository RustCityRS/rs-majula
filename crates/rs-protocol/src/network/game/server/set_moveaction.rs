use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::STRING_TERMINATOR;
#[cfg(since_592)]
use rs_ver::TypeId;

#[server_prot(SetMoveaction, Buffered, VarByte)]
pub struct SetMoveaction {
    pub label: String,
    #[cfg(since_592)]
    pub cursor_id: TypeId,
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for SetMoveaction {
    fn encode(&self, buf: &mut Packet) {
        if !self.label.is_empty() {
            buf.pjstr(&self.label, STRING_TERMINATOR);
        }
        #[cfg(rev = "592")]
        buf.p2(self.cursor_id.g2());
    }

    fn sizeof(&self) -> usize {
        let size = if self.label.is_empty() {
            0
        } else {
            Packet::sizejstr(&self.label)
        };
        #[cfg(rev = "592")]
        let size = size + size_of::<u16>();
        size
    }
}

#[cfg(since_647)]
impl ServerProtMessage for SetMoveaction {
    fn encode(&self, buf: &mut Packet) {
        buf.pjstr2(&self.label, STRING_TERMINATOR);
        buf.p2(self.cursor_id.g2());
    }

    fn sizeof(&self) -> usize {
        Packet::sizejstr2(&self.label) + size_of::<u16>()
    }
}

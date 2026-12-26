use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

/// Controls the state of the client minimap.
///
/// `minimap_type` values: `0` normal, `1` disable click, `2` blacked out.
#[server_prot(MinimapToggle, Buffered, Fixed)]
pub struct MinimapToggle {
    pub minimap_type: u8,
}

impl ServerProtMessage for MinimapToggle {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.minimap_type);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.minimap_type)
    }
}

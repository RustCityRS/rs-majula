use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(CamSmoothreset, Buffered, Fixed)]
pub struct CamSmoothreset;

impl ServerProtMessage for CamSmoothreset {
    fn encode(&self, _buf: &mut Packet) {}

    fn sizeof(&self) -> usize {
        0
    }
}

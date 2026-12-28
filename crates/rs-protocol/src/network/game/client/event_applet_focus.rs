use crate::network::game::client::ClientProtMessage;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;

#[client_prot(Fixed(1), ClientEvent)]
pub struct EventAppletFocus {
    pub focused: bool,
}

impl ClientProtMessage for EventAppletFocus {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        EventAppletFocus {
            focused: buf.g1() == 1,
        }
    }
}

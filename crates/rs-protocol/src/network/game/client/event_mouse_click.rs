use crate::network::game::client::ClientProtMessage;
use crate::network::game::client::event_mouse_move::Cursor;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;

#[cfg_attr(before_530, client_prot(Fixed(4), ClientEvent))]
#[cfg_attr(since_530, client_prot(Fixed(6), ClientEvent))]
pub struct EventMouseClick {
    pub at: Cursor,
    pub right: bool,
    pub gap: u16,
}

#[cfg(before_530)]
impl ClientProtMessage for EventMouseClick {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let v = buf.g4s() as u32;
        EventMouseClick {
            at: Cursor::unpack(v & 0x7ffff),
            right: (v >> 19) & 1 == 1,
            gap: (v >> 20) as u16,
        }
    }
}

#[cfg(rev = "530")]
impl ClientProtMessage for EventMouseClick {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let info = buf.g2_alt3();
        let at = Cursor::unpack(buf.g4_alt3() as u32);
        EventMouseClick {
            at,
            right: info >> 15 == 1,
            gap: info & 0x7fff,
        }
    }
}

#[cfg(since_592)]
impl ClientProtMessage for EventMouseClick {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "592")]
        let (at, info) = (Cursor::unpack(buf.g4s() as u32), buf.g2_alt2());
        #[cfg(since_647)]
        let info = buf.g2();
        #[cfg(rev = "647")]
        let at = Cursor::unpack(buf.g4_alt2() as u32);
        #[cfg(rev = "742")]
        let at = Cursor::unpack(buf.g4s() as u32);
        EventMouseClick {
            at,
            right: info >> 15 == 1,
            gap: info & 0x7fff,
        }
    }
}

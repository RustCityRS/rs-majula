use crate::network::game::client::ClientProtMessage;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;

#[cfg_attr(rev = "225", client_prot(Fixed(6), ClientEvent))]
#[cfg_attr(since_254, client_prot(Fixed(4), ClientEvent))]
pub struct EventCameraPosition {
    pub pitch: u16,
    pub yaw: u16,
    #[cfg(rev = "225")]
    pub minimap_angle: u8,
    #[cfg(rev = "225")]
    pub minimap_zoom: u8,
}

#[cfg(before_530)]
impl ClientProtMessage for EventCameraPosition {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        EventCameraPosition {
            pitch: buf.g2(),
            yaw: buf.g2(),
            #[cfg(rev = "225")]
            minimap_angle: buf.g1(),
            #[cfg(rev = "225")]
            minimap_zoom: buf.g1(),
        }
    }
}

#[cfg(rev = "530")]
impl ClientProtMessage for EventCameraPosition {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let pitch = buf.g2_alt2();
        let yaw = buf.g2_alt1();
        EventCameraPosition { pitch, yaw }
    }
}

#[cfg(since_592)]
impl ClientProtMessage for EventCameraPosition {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "592")]
        let (yaw, pitch) = (buf.g2_alt2(), buf.g2_alt3());
        #[cfg(rev = "647")]
        let (yaw, pitch) = (buf.g2_alt2(), buf.g2_alt1());
        #[cfg(rev = "742")]
        let (pitch, yaw) = (buf.g2_alt2(), buf.g2_alt3());
        EventCameraPosition { yaw, pitch }
    }
}

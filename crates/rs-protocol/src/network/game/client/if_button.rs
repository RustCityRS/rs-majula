#[cfg(rev = "530")]
use crate::network::game::client::ClientProtEncode;
use crate::network::game::client::ClientProtMessage;
#[cfg(rev = "530")]
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
#[cfg(since_592)]
use rs_ver::TypeId;

#[cfg_attr(before_530, client_prot(Fixed(2), UserEvent))]
#[cfg_attr(since_530, client_prot(Fixed(4), UserEvent))]
#[derive(Debug)]
pub struct IfButton {
    #[cfg(before_530)]
    pub com: u16,
    #[cfg(since_530)]
    pub com: i32,
}

#[cfg(before_530)]
impl ClientProtMessage for IfButton {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        IfButton { com: buf.g2() }
    }
}

#[cfg(since_530)]
impl ClientProtMessage for IfButton {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        IfButton { com: buf.g4s() }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for IfButton {
    const PROT: ClientProt = ClientProt::IfButton;

    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.com);
    }
}

#[cfg(since_592)]
pub(super) fn decode_button(buf: &mut Packet) -> (i32, u16, TypeId) {
    #[cfg(rev = "592")]
    let (com, slot, obj) = (buf.g4s(), buf.g2_alt1(), buf.g2_alt1());
    #[cfg(rev = "647")]
    let (com, obj, slot) = (buf.g4s(), buf.g2_alt3(), buf.g2_alt1());
    #[cfg(rev = "742")]
    let (obj, slot, com) = (buf.g2(), buf.g2_alt3(), buf.g4_alt2());
    (com, slot, TypeId::from_g2(obj))
}

#[cfg(since_592)]
pub(super) fn encode_button(buf: &mut Packet, com: i32, slot: u16, obj: TypeId) {
    #[cfg(rev = "592")]
    {
        buf.p4(com);
        buf.p2_alt1(slot);
        buf.p2_alt1(obj.g2());
    }
    #[cfg(rev = "647")]
    {
        buf.p4(com);
        buf.p2_alt3(obj.g2());
        buf.p2_alt1(slot);
    }
    #[cfg(rev = "742")]
    {
        buf.p2(obj.g2());
        buf.p2_alt3(slot);
        buf.p4_alt2(com);
    }
}

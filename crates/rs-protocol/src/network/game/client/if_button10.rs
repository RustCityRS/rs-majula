#[cfg(since_592)]
use crate::network::game::client::if_button::{decode_button, encode_button};
use crate::network::game::client::{ClientProtEncode, ClientProtMessage};
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
#[cfg(since_592)]
use rs_ver::TypeId;

#[cfg_attr(rev = "530", client_prot(Fixed(6), UserEvent))]
#[cfg_attr(since_592, client_prot(Fixed(8), UserEvent))]
#[derive(Debug)]
pub struct IfButton10 {
    pub com: i32,
    pub slot: u16,
    #[cfg(since_592)]
    pub obj: TypeId,
}

#[cfg(rev = "530")]
impl ClientProtMessage for IfButton10 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let com = buf.g4s();
        let slot = buf.g2();
        IfButton10 { com, slot }
    }
}

#[cfg(since_592)]
impl ClientProtMessage for IfButton10 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let (com, slot, obj) = decode_button(buf);
        IfButton10 { com, slot, obj }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for IfButton10 {
    const PROT: ClientProt = ClientProt::IfButton10;

    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.com);
        buf.p2(self.slot);
    }
}

#[cfg(since_592)]
impl ClientProtEncode for IfButton10 {
    const PROT: ClientProt = ClientProt::IfButton10;

    fn encode(&self, buf: &mut Packet) {
        encode_button(buf, self.com, self.slot, self.obj);
    }
}

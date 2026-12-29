#[cfg(since_530)]
use crate::network::game::client::ClientProtEncode;
use crate::network::game::client::ClientProtMessage;
#[cfg(since_530)]
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_util::Nid;

#[cfg_attr(before_592, client_prot(Fixed(2), UserEvent))]
#[cfg_attr(since_592, client_prot(Fixed(3), UserEvent))]
#[derive(Debug)]
pub struct OpNpc5 {
    pub nid: Nid,
    #[cfg(since_592)]
    pub ctrl: bool,
}

#[cfg(before_530)]
impl ClientProtMessage for OpNpc5 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpNpc5 {
            nid: Nid::new(buf.g2()),
        }
    }
}

#[cfg(rev = "530")]
impl ClientProtMessage for OpNpc5 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpNpc5 {
            nid: Nid::new(buf.g2_alt1()),
        }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for OpNpc5 {
    const PROT: ClientProt = ClientProt::OpNpc5;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.nid.raw());
    }
}

#[cfg(since_592)]
impl ClientProtMessage for OpNpc5 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "592")]
        let (ctrl, nid) = (buf.g1_alt1() != 0, Nid::new(buf.g2_alt3()));
        #[cfg(rev = "647")]
        let (ctrl, nid) = (buf.g1_alt2() != 0, Nid::new(buf.g2_alt1()));
        #[cfg(rev = "742")]
        let (ctrl, nid) = (buf.g1() != 0, Nid::new(buf.g2_alt1()));
        OpNpc5 { nid, ctrl }
    }
}

#[cfg(since_592)]
impl ClientProtEncode for OpNpc5 {
    const PROT: ClientProt = ClientProt::OpNpc5;

    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "592")]
        {
            buf.p1_alt1(self.ctrl as u8);
            buf.p2_alt3(self.nid.raw());
        }
        #[cfg(rev = "647")]
        {
            buf.p1_alt2(self.ctrl as u8);
            buf.p2_alt1(self.nid.raw());
        }
        #[cfg(rev = "742")]
        {
            buf.p1(self.ctrl as u8);
            buf.p2_alt1(self.nid.raw());
        }
    }
}

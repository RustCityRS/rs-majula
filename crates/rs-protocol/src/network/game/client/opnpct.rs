use crate::network::game::client::ClientProtMessage;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
#[cfg(any(rev = "530", rev = "592", rev = "647", rev = "742"))]
use crate::network::game::{client::ClientProtEncode, client_prot::ClientProt};
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_util::Nid;
#[cfg(any(rev = "592", rev = "647", rev = "742"))]
use rs_ver::TypeId;

#[cfg(before_530)]
#[client_prot(Fixed(4), UserEvent)]
#[derive(Debug)]
pub struct OpNpcT {
    pub nid: Nid,
    pub com: u16,
}

#[cfg(before_530)]
impl ClientProtMessage for OpNpcT {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpNpcT {
            nid: Nid::new(buf.g2()),
            com: buf.g2(),
        }
    }
}

#[cfg(any(rev = "530", rev = "592", rev = "647", rev = "742"))]
#[cfg_attr(rev = "530", client_prot(Fixed(8), UserEvent))]
#[cfg_attr(
    any(rev = "592", rev = "647", rev = "742"),
    client_prot(Fixed(11), UserEvent)
)]
#[derive(Debug)]
pub struct OpNpcT {
    pub nid: Nid,
    #[cfg(any(rev = "592", rev = "647", rev = "742"))]
    pub obj: TypeId,
    pub slot: u16,
    pub com: i32,
    #[cfg(any(rev = "592", rev = "647", rev = "742"))]
    pub ctrl: bool,
}

#[cfg(rev = "530")]
impl ClientProtMessage for OpNpcT {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let com = buf.g4_alt1();
        let slot = buf.g2_alt2();
        let nid = Nid::new(buf.g2_alt3());
        OpNpcT { nid, slot, com }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for OpNpcT {
    const PROT: ClientProt = ClientProt::OpNpcT;

    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt1(self.com);
        buf.p2_alt2(self.slot);
        buf.p2_alt3(self.nid.raw());
    }
}

#[cfg(rev = "592")]
impl ClientProtMessage for OpNpcT {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let nid = Nid::new(buf.g2_alt2());
        let obj = TypeId::from_g2(buf.g2_alt3());
        let com = buf.g4s();
        let slot = buf.g2_alt3();
        let ctrl = buf.g1() != 0;
        OpNpcT {
            nid,
            obj,
            slot,
            com,
            ctrl,
        }
    }
}

#[cfg(rev = "592")]
impl ClientProtEncode for OpNpcT {
    const PROT: ClientProt = ClientProt::OpNpcT;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.nid.raw());
        buf.p2_alt3(self.obj.g2());
        buf.p4(self.com);
        buf.p2_alt3(self.slot);
        buf.p1(self.ctrl as u8);
    }
}

#[cfg(rev = "647")]
impl ClientProtMessage for OpNpcT {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let obj = TypeId::from_g2(buf.g2_alt2());
        let slot = buf.g2_alt2();
        let nid = Nid::new(buf.g2_alt1());
        let com = buf.g4_alt3();
        let ctrl = buf.g1_alt2() != 0;
        OpNpcT {
            nid,
            obj,
            slot,
            com,
            ctrl,
        }
    }
}

#[cfg(rev = "647")]
impl ClientProtEncode for OpNpcT {
    const PROT: ClientProt = ClientProt::OpNpcT;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.obj.g2());
        buf.p2_alt2(self.slot);
        buf.p2_alt1(self.nid.raw());
        buf.p4_alt3(self.com);
        buf.p1_alt2(self.ctrl as u8);
    }
}

#[cfg(rev = "742")]
impl ClientProtMessage for OpNpcT {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let ctrl = buf.g1_alt3() != 0;
        let nid = Nid::new(buf.g2());
        let com = buf.g4s();
        let obj = TypeId::from_g2(buf.g2_alt3());
        let slot = buf.g2_alt1();
        OpNpcT {
            nid,
            obj,
            slot,
            com,
            ctrl,
        }
    }
}

#[cfg(rev = "742")]
impl ClientProtEncode for OpNpcT {
    const PROT: ClientProt = ClientProt::OpNpcT;

    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt3(self.ctrl as u8);
        buf.p2(self.nid.raw());
        buf.p4(self.com);
        buf.p2_alt3(self.obj.g2());
        buf.p2_alt1(self.slot);
    }
}

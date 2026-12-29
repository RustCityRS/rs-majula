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
use rs_util::Pid;
#[cfg(since_592)]
use rs_ver::TypeId;

#[cfg(before_530)]
#[client_prot(Fixed(4), UserEvent)]
#[derive(Debug)]
pub struct OpPlayerT {
    pub pid: Pid,
    pub com: u16,
}

#[cfg(before_530)]
impl ClientProtMessage for OpPlayerT {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayerT {
            pid: Pid::new(buf.g2()),
            com: buf.g2(),
        }
    }
}

#[cfg(since_530)]
#[cfg_attr(rev = "530", client_prot(Fixed(8), UserEvent))]
#[cfg_attr(since_592, client_prot(Fixed(11), UserEvent))]
#[derive(Debug)]
pub struct OpPlayerT {
    pub pid: Pid,
    #[cfg(since_592)]
    pub obj: TypeId,
    pub slot: u16,
    pub com: i32,
    #[cfg(since_592)]
    pub ctrl: bool,
}

#[cfg(rev = "530")]
impl ClientProtMessage for OpPlayerT {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let slot = buf.g2_alt2();
        let com = buf.g4_alt1();
        let pid = Pid::new(buf.g2_alt3());
        OpPlayerT { pid, slot, com }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for OpPlayerT {
    const PROT: ClientProt = ClientProt::OpPlayerT;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.slot);
        buf.p4_alt1(self.com);
        buf.p2_alt3(self.pid.raw());
    }
}

#[cfg(since_592)]
impl ClientProtMessage for OpPlayerT {
    #[cfg(rev = "592")]
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let com = buf.g4_alt3();
        let pid = Pid::new(buf.g2_alt3());
        let obj = TypeId::from_g2(buf.g2());
        let slot = buf.g2();
        let ctrl = buf.g1_alt1() != 0;
        OpPlayerT {
            pid,
            obj,
            slot,
            com,
            ctrl,
        }
    }

    #[cfg(rev = "647")]
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let pid = Pid::new(buf.g2_alt2());
        let slot = buf.g2_alt1();
        let com = buf.g4s();
        let ctrl = buf.g1_alt3() != 0;
        let obj = TypeId::from_g2(buf.g2_alt1());
        OpPlayerT {
            pid,
            obj,
            slot,
            com,
            ctrl,
        }
    }

    #[cfg(rev = "742")]
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let obj = TypeId::from_g2(buf.g2_alt1());
        let ctrl = buf.g1_alt3() != 0;
        let pid = Pid::new(buf.g2_alt3());
        let com = buf.g4_alt2();
        let slot = buf.g2_alt1();
        OpPlayerT {
            pid,
            obj,
            slot,
            com,
            ctrl,
        }
    }
}

#[cfg(since_592)]
impl ClientProtEncode for OpPlayerT {
    const PROT: ClientProt = ClientProt::OpPlayerT;

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt3(self.com);
        buf.p2_alt3(self.pid.raw());
        buf.p2(self.obj.g2());
        buf.p2(self.slot);
        buf.p1_alt1(self.ctrl as u8);
    }

    #[cfg(rev = "647")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.pid.raw());
        buf.p2_alt1(self.slot);
        buf.p4(self.com);
        buf.p1_alt3(self.ctrl as u8);
        buf.p2_alt1(self.obj.g2());
    }

    #[cfg(rev = "742")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.obj.g2());
        buf.p1_alt3(self.ctrl as u8);
        buf.p2_alt3(self.pid.raw());
        buf.p4_alt2(self.com);
        buf.p2_alt1(self.slot);
    }
}

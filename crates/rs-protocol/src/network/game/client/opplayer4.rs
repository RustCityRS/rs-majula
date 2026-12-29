use crate::network::game::client::ClientProtMessage;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
#[cfg(any(rev = "530", rev = "592", rev = "647", rev = "742"))]
use crate::network::game::{client::ClientProtEncode, client_prot::ClientProt};
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_util::Pid;

#[cfg_attr(before_592, client_prot(Fixed(2), UserEvent))]
#[cfg_attr(
    any(rev = "592", rev = "647", rev = "742"),
    client_prot(Fixed(3), UserEvent)
)]
#[derive(Debug)]
pub struct OpPlayer4 {
    pub pid: Pid,
    #[cfg(any(rev = "592", rev = "647", rev = "742"))]
    pub ctrl: bool,
}

#[cfg(before_530)]
impl ClientProtMessage for OpPlayer4 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer4 {
            pid: Pid::new(buf.g2()),
        }
    }
}

#[cfg(rev = "530")]
impl ClientProtMessage for OpPlayer4 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer4 {
            pid: Pid::new(buf.g2_alt3()),
        }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for OpPlayer4 {
    const PROT: ClientProt = ClientProt::OpPlayer4;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt3(self.pid.raw());
    }
}

#[cfg(rev = "592")]
impl ClientProtMessage for OpPlayer4 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let ctrl = buf.g1_alt3() != 0;
        let pid = Pid::new(buf.g2_alt3());
        OpPlayer4 { pid, ctrl }
    }
}

#[cfg(rev = "592")]
impl ClientProtEncode for OpPlayer4 {
    const PROT: ClientProt = ClientProt::OpPlayer4;

    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt3(self.ctrl as u8);
        buf.p2_alt3(self.pid.raw());
    }
}

#[cfg(rev = "647")]
impl ClientProtMessage for OpPlayer4 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let pid = Pid::new(buf.g2_alt2());
        let ctrl = buf.g1() != 0;
        OpPlayer4 { pid, ctrl }
    }
}

#[cfg(rev = "647")]
impl ClientProtEncode for OpPlayer4 {
    const PROT: ClientProt = ClientProt::OpPlayer4;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.pid.raw());
        buf.p1(self.ctrl as u8);
    }
}

#[cfg(rev = "742")]
impl ClientProtMessage for OpPlayer4 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let (ctrl, pid) = (buf.g1() != 0, Pid::new(buf.g2_alt1()));
        OpPlayer4 { pid, ctrl }
    }
}

#[cfg(rev = "742")]
impl ClientProtEncode for OpPlayer4 {
    const PROT: ClientProt = ClientProt::OpPlayer4;

    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.ctrl as u8);
        buf.p2_alt1(self.pid.raw());
    }
}

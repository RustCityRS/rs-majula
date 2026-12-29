use crate::network::game::client::{ClientProtEncode, ClientProtMessage};
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_util::Pid;

#[cfg_attr(rev = "530", client_prot(Fixed(2), UserEvent))]
#[cfg_attr(since_592, client_prot(Fixed(3), UserEvent))]
#[derive(Debug)]
pub struct OpPlayer6 {
    pub pid: Pid,
    #[cfg(since_592)]
    pub ctrl: bool,
}

#[cfg(rev = "530")]
impl ClientProtMessage for OpPlayer6 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer6 {
            pid: Pid::new(buf.g2_alt1()),
        }
    }
}

#[cfg(since_592)]
impl ClientProtMessage for OpPlayer6 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "592")]
        let (ctrl, pid) = (buf.g1_alt3() != 0, Pid::new(buf.g2_alt2()));
        #[cfg(rev = "647")]
        let (ctrl, pid) = (buf.g1() != 0, Pid::new(buf.g2_alt2()));
        #[cfg(rev = "742")]
        let (ctrl, pid) = (buf.g1() != 0, Pid::new(buf.g2_alt1()));
        OpPlayer6 { pid, ctrl }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for OpPlayer6 {
    const PROT: ClientProt = ClientProt::OpPlayer6;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.pid.raw());
    }
}

#[cfg(rev = "592")]
impl ClientProtEncode for OpPlayer6 {
    const PROT: ClientProt = ClientProt::OpPlayer6;

    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt3(self.ctrl as u8);
        buf.p2_alt2(self.pid.raw());
    }
}

#[cfg(rev = "647")]
impl ClientProtEncode for OpPlayer6 {
    const PROT: ClientProt = ClientProt::OpPlayer6;

    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.ctrl as u8);
        buf.p2_alt2(self.pid.raw());
    }
}

#[cfg(rev = "742")]
impl ClientProtEncode for OpPlayer6 {
    const PROT: ClientProt = ClientProt::OpPlayer6;

    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.ctrl as u8);
        buf.p2_alt1(self.pid.raw());
    }
}

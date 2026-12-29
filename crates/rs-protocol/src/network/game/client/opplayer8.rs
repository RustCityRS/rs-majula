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
pub struct OpPlayer8 {
    pub pid: Pid,
    #[cfg(since_592)]
    pub ctrl: bool,
}

#[cfg(rev = "530")]
impl ClientProtMessage for OpPlayer8 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer8 {
            pid: Pid::new(buf.g2_alt2()),
        }
    }
}

#[cfg(since_592)]
impl ClientProtMessage for OpPlayer8 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "592")]
        let (ctrl, pid) = (buf.g1_alt1() != 0, Pid::new(buf.g2_alt1()));
        #[cfg(since_647)]
        let (ctrl, pid) = (buf.g1() != 0, Pid::new(buf.g2_alt1()));
        OpPlayer8 { pid, ctrl }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for OpPlayer8 {
    const PROT: ClientProt = ClientProt::OpPlayer8;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.pid.raw());
    }
}

#[cfg(since_592)]
impl ClientProtEncode for OpPlayer8 {
    const PROT: ClientProt = ClientProt::OpPlayer8;

    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "592")]
        buf.p1_alt1(self.ctrl as u8);
        #[cfg(since_647)]
        buf.p1(self.ctrl as u8);
        buf.p2_alt1(self.pid.raw());
    }
}

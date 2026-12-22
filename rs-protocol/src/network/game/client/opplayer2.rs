#[cfg(all(since_647, before_742))]
use crate::network::game::client::ClientProtEncode;
use crate::network::game::client::ClientProtMessage;
#[cfg(all(since_647, before_742))]
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_util::Pid;

#[cfg_attr(before_647, client_prot(Fixed(2), UserEvent))]
#[cfg_attr(since_647, client_prot(Fixed(3), UserEvent))]
pub struct OpPlayer2 {
    pub pid: Pid,
    #[cfg(since_647)]
    pub ctrl: bool,
}

#[cfg(before_647)]
impl ClientProtMessage for OpPlayer2 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer2 {
            pid: Pid::new(buf.g2()),
        }
    }
}

#[cfg(since_647)]
impl ClientProtMessage for OpPlayer2 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(before_742)]
        let (ctrl, pid) = (buf.g1_alt2() != 0, Pid::new(buf.g2()));
        #[cfg(since_742)]
        let (ctrl, pid) = (buf.g1() != 0, Pid::new(buf.g2_alt1()));
        OpPlayer2 { pid, ctrl }
    }
}

#[cfg(all(since_647, before_742))]
impl ClientProtEncode for OpPlayer2 {
    const PROT: ClientProt = ClientProt::OpPlayer2;

    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt2(self.ctrl as u8);
        buf.p2(self.pid.raw());
    }
}

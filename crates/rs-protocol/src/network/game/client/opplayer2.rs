#[cfg(all(since_592, before_742))]
use crate::network::game::client::ClientProtEncode;
use crate::network::game::client::ClientProtMessage;
#[cfg(all(since_592, before_742))]
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_util::Pid;

#[cfg_attr(before_592, client_prot(Fixed(2), UserEvent))]
#[cfg_attr(since_592, client_prot(Fixed(3), UserEvent))]
pub struct OpPlayer2 {
    pub pid: Pid,
    #[cfg(since_592)]
    pub ctrl: bool,
}

#[cfg(before_592)]
impl ClientProtMessage for OpPlayer2 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer2 {
            pid: Pid::new(buf.g2()),
        }
    }
}

#[cfg(since_592)]
impl ClientProtMessage for OpPlayer2 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "592")]
        let (pid, ctrl) = (Pid::new(buf.g2_alt2()), buf.g1() != 0);
        #[cfg(rev = "647")]
        let (ctrl, pid) = (buf.g1_alt2() != 0, Pid::new(buf.g2()));
        #[cfg(rev = "742")]
        let (ctrl, pid) = (buf.g1() != 0, Pid::new(buf.g2_alt1()));
        OpPlayer2 { pid, ctrl }
    }
}

#[cfg(rev = "592")]
impl ClientProtEncode for OpPlayer2 {
    const PROT: ClientProt = ClientProt::OpPlayer2;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.pid.raw());
        buf.p1(self.ctrl as u8);
    }
}

#[cfg(rev = "647")]
impl ClientProtEncode for OpPlayer2 {
    const PROT: ClientProt = ClientProt::OpPlayer2;

    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt2(self.ctrl as u8);
        buf.p2(self.pid.raw());
    }
}

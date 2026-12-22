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

#[cfg_attr(before_647, client_prot(Fixed(2), UserEvent))]
#[cfg_attr(since_647, client_prot(Fixed(3), UserEvent))]
pub struct OpPlayer1 {
    pub pid: Pid,
    #[cfg(since_647)]
    pub ctrl: bool,
}

#[cfg(before_530)]
impl ClientProtMessage for OpPlayer1 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer1 {
            pid: Pid::new(buf.g2()),
        }
    }
}

#[cfg(all(since_530, before_647))]
impl ClientProtMessage for OpPlayer1 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer1 {
            pid: Pid::new(buf.g2_alt3()),
        }
    }
}

#[cfg(since_647)]
impl ClientProtMessage for OpPlayer1 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(before_742)]
        let (ctrl, pid) = (buf.g1_alt1() != 0, Pid::new(buf.g2_alt2()));
        #[cfg(since_742)]
        let (ctrl, pid) = (buf.g1() != 0, Pid::new(buf.g2_alt1()));
        OpPlayer1 { pid, ctrl }
    }
}

#[cfg(all(since_530, before_647))]
impl ClientProtEncode for OpPlayer1 {
    const PROT: ClientProt = ClientProt::OpPlayer1;

    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt3(self.pid.raw());
    }
}

#[cfg(since_647)]
impl ClientProtEncode for OpPlayer1 {
    const PROT: ClientProt = ClientProt::OpPlayer1;

    fn encode(&self, buf: &mut Packet) {
        #[cfg(before_742)]
        {
            buf.p1_alt1(self.ctrl as u8);
            buf.p2_alt2(self.pid.raw());
        }
        #[cfg(since_742)]
        {
            buf.p1(self.ctrl as u8);
            buf.p2_alt1(self.pid.raw());
        }
    }
}

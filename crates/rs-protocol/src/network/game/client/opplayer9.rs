use crate::network::game::client::{ClientProtEncode, ClientProtMessage};
use crate::network::game::client_prot::ClientProt;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_util::Pid;

#[client_prot(Fixed(3), UserEvent)]
#[derive(Debug)]
pub struct OpPlayer9 {
    pub pid: Pid,
    pub ctrl: bool,
}

impl ClientProtMessage for OpPlayer9 {
    #[cfg(rev = "647")]
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let pid = Pid::new(buf.g2());
        let ctrl = buf.g1_alt1() != 0;
        OpPlayer9 { pid, ctrl }
    }

    #[cfg(rev = "742")]
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let ctrl = buf.g1() != 0;
        let pid = Pid::new(buf.g2_alt1());
        OpPlayer9 { pid, ctrl }
    }
}

#[cfg(rev = "647")]
impl ClientProtEncode for OpPlayer9 {
    const PROT: ClientProt = ClientProt::OpPlayer9;

    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.pid.raw());
        buf.p1_alt1(self.ctrl as u8);
    }
}

#[cfg(rev = "742")]
impl ClientProtEncode for OpPlayer9 {
    const PROT: ClientProt = ClientProt::OpPlayer9;

    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.ctrl as u8);
        buf.p2_alt1(self.pid.raw());
    }
}

use crate::network::game::client::ClientProtMessage;
use crate::network::game::client_prot_category::ClientProtCategory;
use crate::network::game::client_prot_frame::ClientProtFrame;
use crate::network::game::client_prot_message::ClientProtMessageInfo;
use rs_io::Packet;
use rs_protocol_macros::client_prot;
use rs_util::Pid;

#[cfg_attr(before_592, client_prot(Fixed(2), UserEvent))]
#[cfg_attr(since_592, client_prot(Fixed(3), UserEvent))]
pub struct OpPlayer5 {
    pub pid: Pid,
    #[cfg(since_592)]
    pub ctrl: bool,
}

#[cfg(before_530)]
impl ClientProtMessage for OpPlayer5 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer5 {
            pid: Pid::new(buf.g2()),
        }
    }
}

#[cfg(rev = "530")]
impl ClientProtMessage for OpPlayer5 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        OpPlayer5 {
            pid: Pid::new(buf.g2_alt1()),
        }
    }
}

#[cfg(since_592)]
impl ClientProtMessage for OpPlayer5 {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "592")]
        let (pid, ctrl) = (Pid::new(buf.g2_alt3()), buf.g1_alt3() != 0);
        #[cfg(rev = "647")]
        let (ctrl, pid) = (buf.g1_alt1() != 0, Pid::new(buf.g2_alt1()));
        #[cfg(rev = "742")]
        let (ctrl, pid) = (buf.g1() != 0, Pid::new(buf.g2_alt1()));
        OpPlayer5 { pid, ctrl }
    }
}

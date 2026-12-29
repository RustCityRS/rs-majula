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

#[cfg(before_530)]
#[client_prot(Fixed(2), UserEvent)]
#[derive(Debug)]
pub struct ResumePauseButton {
    pub com: u16,
}

#[cfg(before_530)]
impl ClientProtMessage for ResumePauseButton {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        ResumePauseButton { com: buf.g2() }
    }
}

#[cfg(since_530)]
#[client_prot(Fixed(6), UserEvent)]
#[derive(Debug)]
pub struct ResumePauseButton {
    pub com: i32,
    pub slot: u16,
}

#[cfg(rev = "530")]
impl ClientProtMessage for ResumePauseButton {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        let com = buf.g4_alt2();
        let slot = buf.g2_alt1();
        ResumePauseButton { com, slot }
    }
}

#[cfg(since_592)]
impl ClientProtMessage for ResumePauseButton {
    fn decode(buf: &mut Packet, _: usize) -> Self {
        #[cfg(rev = "647")]
        let slot = buf.g2_alt1();
        #[cfg(rev = "592")]
        let (slot, com) = (buf.g2_alt2(), buf.g4s());
        #[cfg(since_647)]
        let com = buf.g4_alt2();
        #[cfg(rev = "742")]
        let slot = buf.g2_alt3();
        ResumePauseButton { com, slot }
    }
}

#[cfg(rev = "530")]
impl ClientProtEncode for ResumePauseButton {
    const PROT: ClientProt = ClientProt::ResumePauseButton;

    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt2(self.com);
        buf.p2_alt1(self.slot);
    }
}

#[cfg(since_592)]
impl ClientProtEncode for ResumePauseButton {
    const PROT: ClientProt = ClientProt::ResumePauseButton;

    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        buf.p2_alt1(self.slot);
        #[cfg(rev = "592")]
        {
            buf.p2_alt2(self.slot);
            buf.p4(self.com);
        }
        #[cfg(since_647)]
        buf.p4_alt2(self.com);
        #[cfg(rev = "742")]
        buf.p2_alt3(self.slot);
    }
}

use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(VarcSmall, Immediate, Fixed)]
pub struct VarcSmall {
    pub id: u16,
    pub val: u8,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

impl VarcSmall {
    /// The client reads the value as unsigned in 530 and signed from 592.
    pub fn fits(val: i32) -> bool {
        #[cfg(rev = "530")]
        let fits = u8::try_from(val).is_ok();
        #[cfg(since_592)]
        let fits = i8::try_from(val).is_ok();
        fits
    }
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for VarcSmall {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.verify);
        buf.p1_alt2(self.val);
        buf.p2_alt3(self.id);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt3(self.verify);
        buf.p2(self.id);
        buf.p1_alt3(self.val);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.id) + size_of_val(&self.val) + size_of_val(&self.verify)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for VarcSmall {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        {
            buf.p1_alt2(self.val);
            buf.p2_alt1(self.id);
        }
        #[cfg(rev = "742")]
        {
            buf.p1_alt3(self.val);
            buf.p2_alt3(self.id);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.id) + size_of_val(&self.val)
    }
}

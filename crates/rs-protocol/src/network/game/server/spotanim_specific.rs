use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::TypeId;

#[server_prot(SpotanimSpecific, Buffered, Fixed)]
pub struct SpotanimSpecific {
    #[cfg(since_592)]
    pub packed: u8,
    #[cfg(since_647)]
    pub channel: u8,
    pub target: i32,
    pub spotanim: TypeId,
    pub height: u16,
    pub delay: u16,
}

#[cfg(before_647)]
impl ServerProtMessage for SpotanimSpecific {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "530")]
        {
            buf.p2(self.delay);
            buf.p2_alt1(self.height);
            buf.p4_alt2(self.target);
            buf.p2_alt3(self.spotanim.g2());
        }
        #[cfg(rev = "592")]
        {
            buf.p2_alt1(self.delay);
            buf.p2_alt2(self.spotanim.g2());
            buf.p4_alt3(self.target);
            buf.p2_alt2(self.height);
            buf.p1_alt1(self.packed);
        }
    }

    fn sizeof(&self) -> usize {
        let size = size_of_val(&self.target)
            + size_of_val(&self.spotanim)
            + size_of_val(&self.height)
            + size_of_val(&self.delay);
        #[cfg(rev = "592")]
        let size = size + size_of_val(&self.packed);
        size
    }
}

#[cfg(since_647)]
impl ServerProtMessage for SpotanimSpecific {
    #[cfg(rev = "647")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt3(self.packed);
        buf.p1_alt1(self.channel);
        buf.p4(self.target);
        buf.p2(self.spotanim.g2());
        buf.p2_alt1(self.height);
        buf.p2_alt3(self.delay);
    }

    #[cfg(rev = "742")]
    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.target);
        buf.p2(self.spotanim.g2());
        buf.p1_alt2(self.channel);
        buf.p1_alt2(self.packed);
        buf.p2(self.height);
        buf.p2_alt2(self.delay);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.packed)
            + size_of_val(&self.channel)
            + size_of_val(&self.target)
            + size_of::<u16>()
            + size_of_val(&self.height)
            + size_of_val(&self.delay)
    }
}

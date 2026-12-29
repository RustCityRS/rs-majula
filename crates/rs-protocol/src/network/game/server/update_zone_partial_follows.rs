use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[cfg(before_592)]
#[server_prot(UpdateZonePartialFollows, Immediate, Fixed)]
pub struct UpdateZonePartialFollows {
    pub x: u8,
    pub z: u8,
}

#[cfg(before_530)]
impl ServerProtMessage for UpdateZonePartialFollows {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.x);
        buf.p1(self.z);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z)
    }
}

#[cfg(rev = "530")]
impl ServerProtMessage for UpdateZonePartialFollows {
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt2(self.x);
        buf.p1(self.z);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z)
    }
}

#[cfg(since_592)]
#[server_prot(UpdateZonePartialFollows, Immediate, Fixed)]
pub struct UpdateZonePartialFollows {
    pub x: u8,
    pub z: u8,
    pub y: u8,
}

#[cfg(since_592)]
impl ServerProtMessage for UpdateZonePartialFollows {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "592")]
        {
            buf.p1_alt3(self.x);
            buf.p1(self.z);
            buf.p1_alt2(self.y);
        }
        #[cfg(rev = "647")]
        {
            buf.p1_alt2(self.y);
            buf.p1(self.x);
            buf.p1_alt3(self.z);
        }
        #[cfg(rev = "742")]
        {
            buf.p1_alt1(self.z);
            buf.p1_alt1(self.x);
            buf.p1(self.y);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z) + size_of_val(&self.y)
    }
}

use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(LocDel, Immediate, Fixed)]
#[derive(Debug, Clone)]
pub struct LocDel {
    pub coord: u8,
    pub shape_angle: u8,
}

#[cfg(before_530)]
impl ServerProtMessage for LocDel {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.coord);
        buf.p1(self.shape_angle);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord) + size_of_val(&self.shape_angle)
    }
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for LocDel {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt2(self.shape_angle);
        buf.p1(self.coord);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt1(self.shape_angle);
        buf.p1_alt3(self.coord);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord) + size_of_val(&self.shape_angle)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for LocDel {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        {
            buf.p1(self.shape_angle);
            buf.p1_alt3(self.coord);
        }
        #[cfg(rev = "742")]
        {
            buf.p1_alt2(self.coord);
            buf.p1_alt1(self.shape_angle);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord) + size_of_val(&self.shape_angle)
    }
}

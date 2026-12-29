use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::TypeId;

#[server_prot(LocAnimSpecific, Immediate, Fixed)]
pub struct LocAnimSpecific {
    pub seq: TypeId,
    pub shape_angle: u8,
    pub coord: i32,
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for LocAnimSpecific {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt3(self.shape_angle);
        buf.p2(self.seq.g2());
        buf.p4(self.coord);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt2(self.shape_angle);
        buf.p4_alt1(self.coord);
        buf.p2_alt1(self.seq.g2());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.seq) + size_of_val(&self.shape_angle) + size_of_val(&self.coord)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for LocAnimSpecific {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        {
            buf.p2_alt1(self.seq.g2());
            buf.p1_alt3(self.shape_angle);
            buf.p4(self.coord);
        }
        #[cfg(rev = "742")]
        {
            buf.p1_alt1(self.shape_angle);
            buf.p4(self.coord);
            buf.p4_alt3(self.seq.int());
        }
    }

    fn sizeof(&self) -> usize {
        #[cfg(rev = "647")]
        let seq = size_of::<u16>();
        #[cfg(rev = "742")]
        let seq = size_of::<i32>();
        seq + size_of_val(&self.shape_angle) + size_of_val(&self.coord)
    }
}

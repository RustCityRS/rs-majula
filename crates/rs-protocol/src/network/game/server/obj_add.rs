use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::TypeId;

#[server_prot(ObjAdd, Immediate, Fixed)]
#[derive(Debug, Clone)]
pub struct ObjAdd {
    pub coord: u8,
    pub id: TypeId,
    pub count: u16,
}

#[cfg(before_530)]
impl ServerProtMessage for ObjAdd {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.coord);
        buf.p2(self.id.g2());
        buf.p2(self.count);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord) + size_of::<u16>() + size_of_val(&self.count)
    }
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for ObjAdd {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.id.g2());
        buf.p1(self.coord);
        buf.p2_alt2(self.count);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.count);
        buf.p2_alt2(self.id.g2());
        buf.p1(self.coord);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord) + size_of_val(&self.id) + size_of_val(&self.count)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for ObjAdd {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "647")]
        {
            buf.p2_alt3(self.count);
            buf.p1(self.coord);
            buf.p2_alt3(self.id.g2());
        }
        #[cfg(rev = "742")]
        {
            buf.p2_alt1(self.count);
            buf.p2_alt1(self.id.g2());
            buf.p1_alt2(self.coord);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord) + size_of::<u16>() + size_of_val(&self.count)
    }
}

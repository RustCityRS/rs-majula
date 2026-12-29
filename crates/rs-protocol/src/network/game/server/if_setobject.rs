use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::{ComId, TypeId};

#[server_prot(IfSetObject, Buffered, Fixed)]
pub struct IfSetObject {
    pub com: ComId,
    pub obj: TypeId,
    #[cfg(before_530)]
    pub scale: u16,
    #[cfg(since_530)]
    pub scale: i32,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(before_530)]
impl ServerProtMessage for IfSetObject {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.com.raw());
        buf.p2(self.obj.g2());
        buf.p2(self.scale);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<u16>() + size_of_val(&self.scale)
    }
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for IfSetObject {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.scale);
        buf.p4_alt3(self.com.raw());
        buf.p2_alt3(self.obj.g2());
        buf.p2_alt1(self.verify);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.verify);
        buf.p2_alt2(self.obj.g2());
        buf.p4(self.scale);
        buf.p4_alt2(self.com.raw());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com)
            + size_of_val(&self.obj)
            + size_of_val(&self.scale)
            + size_of_val(&self.verify)
    }
}

#[cfg(rev = "647")]
impl ServerProtMessage for IfSetObject {
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt1(self.com.raw());
        buf.p4_alt3(self.scale);
        buf.p2(self.obj.g2());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<u16>() + size_of_val(&self.scale)
    }
}

#[cfg(rev = "742")]
impl ServerProtMessage for IfSetObject {
    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.scale);
        buf.p2_alt1(self.obj.g2());
        buf.p4_alt3(self.com.raw());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<u16>() + size_of_val(&self.scale)
    }
}

use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::{ComId, TypeId};

#[server_prot(IfSetNpcHead, Buffered, Fixed)]
pub struct IfSetNpcHead {
    pub com: ComId,
    pub npc: TypeId,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

#[cfg(before_530)]
impl ServerProtMessage for IfSetNpcHead {
    fn encode(&self, buf: &mut Packet) {
        buf.p2(self.com.raw());
        buf.p2(self.npc.g2());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<u16>()
    }
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for IfSetNpcHead {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt2(self.npc.g2());
        buf.p4_alt1(self.com.raw());
        buf.p2_alt1(self.verify);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p4_alt1(self.com.raw());
        buf.p2(self.verify);
        buf.p2_alt2(self.npc.g2());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<u16>() + size_of_val(&self.verify)
    }
}

#[cfg(rev = "647")]
impl ServerProtMessage for IfSetNpcHead {
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.npc.g2());
        buf.p4_alt2(self.com.raw());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<u16>()
    }
}

#[cfg(rev = "742")]
impl ServerProtMessage for IfSetNpcHead {
    fn encode(&self, buf: &mut Packet) {
        buf.p4(self.npc.int());
        buf.p4_alt2(self.com.raw());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.com) + size_of::<i32>()
    }
}

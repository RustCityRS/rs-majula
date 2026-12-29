use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_util::Nid;

#[cfg(all(since_530, before_647))]
#[server_prot(NpcAnimSpecific, Buffered, Fixed)]
pub struct NpcAnimSpecific {
    pub npc_uid: Nid,
    pub delay: u8,
    pub seq: u16,
}

#[cfg(all(since_530, before_647))]
impl ServerProtMessage for NpcAnimSpecific {
    #[cfg(rev = "530")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.npc_uid.raw());
        buf.p1_alt3(self.delay);
        buf.p2(self.seq);
    }

    #[cfg(rev = "592")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.npc_uid.raw());
        buf.p1_alt1(self.delay);
        buf.p2_alt1(self.seq);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.npc_uid) + size_of_val(&self.delay) + size_of_val(&self.seq)
    }
}

#[cfg(since_647)]
#[server_prot(NpcAnimSpecific, Buffered, Fixed)]
pub struct NpcAnimSpecific {
    pub anims: [i32; 4],
    pub delay: u8,
    pub npc_uid: Nid,
}

#[cfg(since_647)]
impl ServerProtMessage for NpcAnimSpecific {
    #[cfg(rev = "647")]
    fn encode(&self, buf: &mut Packet) {
        for a in &self.anims {
            buf.p2_alt1(*a as u16);
        }
        buf.p1_alt1(self.delay);
        buf.p2_alt1(self.npc_uid.raw());
    }

    #[cfg(rev = "742")]
    fn encode(&self, buf: &mut Packet) {
        for a in &self.anims {
            buf.p4_alt2(*a);
        }
        buf.p1_alt2(self.delay);
        buf.p2(self.npc_uid.raw());
    }

    fn sizeof(&self) -> usize {
        #[cfg(rev = "647")]
        let anims = size_of::<[u16; 4]>();
        #[cfg(rev = "742")]
        let anims = size_of_val(&self.anims);
        anims + size_of_val(&self.delay) + size_of_val(&self.npc_uid)
    }
}

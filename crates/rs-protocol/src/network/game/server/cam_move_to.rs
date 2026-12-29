use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(CamMoveTo, Buffered, Fixed)]
pub struct CamMoveTo {
    pub x: u8,
    pub z: u8,
    pub height: u16,
    pub rate: u8,
    pub rate2: u8,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

impl ServerProtMessage for CamMoveTo {
    #[cfg(before_647)]
    fn encode(&self, buf: &mut Packet) {
        #[cfg(all(since_530, before_647))]
        buf.p2(self.verify);
        buf.p1(self.x);
        buf.p1(self.z);
        buf.p2(self.height);
        buf.p1(self.rate);
        buf.p1(self.rate2);
    }

    #[cfg(rev = "647")]
    fn encode(&self, buf: &mut Packet) {
        // `MapAreaConfig`'s CAM_MOVETO branch, into `Class36.method269`.
        // Height in 1/128-tile units, scaled by the client as for CAM_LOOKAT.
        buf.p1_alt1(self.x);
        buf.p1_alt2(self.z);
        buf.p1_alt1(self.rate2);
        buf.p2(self.height);
        buf.p1_alt1(self.rate);
    }

    #[cfg(rev = "742")]
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt2(self.x);
        buf.p1_alt3(self.z);
        buf.p2_alt1(self.height);
        buf.p1(self.rate);
        buf.p1_alt3(self.rate2);
    }

    fn sizeof(&self) -> usize {
        let size = size_of_val(&self.x)
            + size_of_val(&self.z)
            + size_of_val(&self.height)
            + size_of_val(&self.rate)
            + size_of_val(&self.rate2);
        #[cfg(all(since_530, before_647))]
        let size = size + size_of_val(&self.verify);
        size
    }
}

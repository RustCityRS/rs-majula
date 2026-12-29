use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[server_prot(CamLookAt, Buffered, Fixed)]
pub struct CamLookAt {
    pub x: u8,
    pub z: u8,
    pub height: u16,
    pub rate: u8,
    pub rate2: u8,
    #[cfg(all(since_530, before_647))]
    pub verify: u16,
}

impl ServerProtMessage for CamLookAt {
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
        // `MapAreaConfig`'s CAM_LOOKAT branch, into `AClass13.method622`.
        // Height is in 1/128-tile units, as before 647; the client scales it
        // (`<< 2`) to its 512-unit tiles.
        buf.p1_alt2(self.x);
        buf.p2_alt3(self.height);
        buf.p1_alt3(self.z);
        buf.p1_alt2(self.rate);
        buf.p1_alt3(self.rate2);
    }

    #[cfg(rev = "742")]
    fn encode(&self, buf: &mut Packet) {
        buf.p2_alt1(self.height);
        buf.p1(self.x);
        buf.p1_alt2(self.rate2);
        buf.p1_alt1(self.rate);
        buf.p1_alt3(self.z);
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

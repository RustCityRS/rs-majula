use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

/// Plays a sound effect anchored to a tile within a zone.
///
/// `coord` is the packed zone-local tile offset (`x << 4 | z`). The wire byte
/// after the sound id packs `range` into bits 4-7 and `loops` into bits 0-2.
#[server_prot(SoundArea, Immediate, Fixed)]
#[derive(Debug, Clone)]
pub struct SoundArea {
    pub coord: u8,
    pub sound: u16,
    pub info: u8,
    pub delay: u8,
    #[cfg(since_592)]
    pub volume: u8,
    #[cfg(since_647)]
    pub speed: u16,
}

#[cfg(any(rev = "289", rev = "291"))]
impl ServerProtMessage for SoundArea {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.coord);
        buf.p2(self.sound);
        buf.p1(self.info);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord) + size_of_val(&self.sound) + size_of_val(&self.info)
    }
}

#[cfg(rev = "530")]
impl ServerProtMessage for SoundArea {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.coord);
        buf.p2(self.sound);
        buf.p1(self.info);
        buf.p1(self.delay);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.coord)
            + size_of_val(&self.sound)
            + size_of_val(&self.info)
            + size_of_val(&self.delay)
    }
}

#[cfg(since_592)]
impl ServerProtMessage for SoundArea {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.coord);
        buf.p2(self.sound);
        buf.p1(self.info);
        buf.p1(self.delay);
        buf.p1(self.volume);
        #[cfg(since_647)]
        buf.p2(self.speed);
    }

    fn sizeof(&self) -> usize {
        let size = size_of_val(&self.coord)
            + size_of_val(&self.sound)
            + size_of_val(&self.info)
            + size_of_val(&self.delay)
            + size_of_val(&self.volume);
        #[cfg(since_647)]
        let size = size + size_of_val(&self.speed);
        size
    }
}

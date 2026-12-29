use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::{ServerProtMessage, ServerProtMessageInfo};
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;
use rs_ver::TypeId;

#[server_prot(MapProjAnimHalfsq, Immediate, Fixed)]
#[derive(Debug, Clone)]
pub struct MapProjAnimHalfsq {
    pub coord: u8,
    #[cfg(since_647)]
    pub ground: bool,
    #[cfg(since_647)]
    pub wearpos: Option<u8>,
    pub dx: i8,
    pub dz: i8,
    #[cfg(since_647)]
    pub source: i16,
    pub target: i16,
    pub spotanim: TypeId,
    pub src_height: u8,
    pub dst_height: u8,
    pub start_delay: u16,
    pub end_delay: u16,
    pub peak: u8,
    #[cfg(before_647)]
    pub arc: u8,
    #[cfg(since_647)]
    pub arc: u16,
    #[cfg(rev = "742")]
    pub trailing: i16,
}

#[cfg(before_647)]
impl ServerProtMessage for MapProjAnimHalfsq {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.coord);
        #[cfg(rev = "592")]
        buf.p1(0);
        buf.p1(self.dx as u8);
        buf.p1(self.dz as u8);
        buf.p2(self.target as u16);
        buf.p2(self.spotanim.g2());
        buf.p1(self.src_height);
        buf.p1(self.dst_height);
        buf.p2(self.start_delay);
        buf.p2(self.end_delay);
        buf.p1(self.peak);
        buf.p1(self.arc);
    }

    fn sizeof(&self) -> usize {
        #[cfg(rev = "530")]
        let ground = 0;
        #[cfg(rev = "592")]
        let ground = size_of::<u8>();
        size_of_val(&self.coord)
            + ground
            + size_of_val(&self.dx)
            + size_of_val(&self.dz)
            + size_of_val(&self.target)
            + size_of_val(&self.spotanim)
            + size_of_val(&self.src_height)
            + size_of_val(&self.dst_height)
            + size_of_val(&self.start_delay)
            + size_of_val(&self.end_delay)
            + size_of_val(&self.peak)
            + size_of_val(&self.arc)
    }
}

#[cfg(before_647)]
#[server_prot(MapProjAnimHalfsqSrc, Immediate, Fixed)]
#[derive(Debug, Clone)]
pub struct MapProjAnimHalfsqSrc {
    pub coord: u8,
    pub dx: i8,
    pub dz: i8,
    pub source: i16,
    pub wearpos: u8,
    pub target: i16,
    pub spotanim: TypeId,
    pub src_height: u8,
    pub dst_height: u8,
    pub start_delay: u16,
    pub end_delay: u16,
    pub peak: u8,
    pub arc: u8,
}

#[cfg(before_647)]
impl ServerProtMessage for MapProjAnimHalfsqSrc {
    fn encode(&self, buf: &mut Packet) {
        let source = match self.source {
            0 => 0,
            source => {
                let index = source.unsigned_abs() - 1;
                let packed = (index | (self.wearpos as u16) << 11) + 1;
                if index > 0x7FF || (source > 0 && packed > 0x7FFF) {
                    0
                } else if source < 0 {
                    packed.wrapping_neg()
                } else {
                    packed
                }
            }
        };
        buf.p1(self.coord);
        #[cfg(rev = "592")]
        buf.p1(0);
        buf.p1(self.dx as u8);
        buf.p1(self.dz as u8);
        buf.p2(source);
        buf.p2(self.target as u16);
        buf.p2(self.spotanim.g2());
        buf.p1(self.src_height);
        buf.p1(self.dst_height);
        buf.p2(self.start_delay);
        buf.p2(self.end_delay);
        buf.p1(self.peak);
        buf.p1(self.arc);
    }

    fn sizeof(&self) -> usize {
        #[cfg(rev = "530")]
        let ground = 0;
        #[cfg(rev = "592")]
        let ground = size_of::<u8>();
        size_of_val(&self.coord)
            + ground
            + size_of_val(&self.dx)
            + size_of_val(&self.dz)
            + size_of_val(&self.source)
            + size_of_val(&self.target)
            + size_of_val(&self.spotanim)
            + size_of_val(&self.src_height)
            + size_of_val(&self.dst_height)
            + size_of_val(&self.start_delay)
            + size_of_val(&self.end_delay)
            + size_of_val(&self.peak)
            + size_of_val(&self.arc)
    }
}

#[cfg(since_647)]
impl ServerProtMessage for MapProjAnimHalfsq {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.coord);
        buf.p1(self.wearpos.map_or(0, |wearpos| wearpos << 2 | 0x2) | self.ground as u8);
        buf.p1(self.dx as u8);
        buf.p1(self.dz as u8);
        buf.p2(self.source as u16);
        buf.p2(self.target as u16);
        buf.p2(self.spotanim.g2());
        buf.p1(self.src_height);
        buf.p1(self.dst_height);
        buf.p2(self.start_delay);
        buf.p2(self.end_delay);
        buf.p1(self.peak);
        buf.p2(self.arc);
        #[cfg(rev = "742")]
        buf.p2(self.trailing as u16);
    }

    fn sizeof(&self) -> usize {
        let size = size_of_val(&self.coord)
            + 1 // ground, wearpos
            + size_of_val(&self.dx)
            + size_of_val(&self.dz)
            + size_of_val(&self.source)
            + size_of_val(&self.target)
            + size_of::<u16>()
            + size_of_val(&self.src_height)
            + size_of_val(&self.dst_height)
            + size_of_val(&self.start_delay)
            + size_of_val(&self.end_delay)
            + size_of_val(&self.peak)
            + size_of_val(&self.arc);
        #[cfg(rev = "742")]
        let size = size + size_of_val(&self.trailing);
        size
    }
}

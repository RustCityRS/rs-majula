use crate::network::game::server::ServerProtMessage;
use crate::network::game::server_prot::ServerProt;
use crate::network::game::server_prot_message::ServerProtMessageInfo;
use crate::network::game::server_prot_priority::ServerProtPriority;
use rs_io::{Packet, PacketFrame};
use rs_protocol_macros::server_prot;

#[cfg(before_592)]
#[server_prot(UpdateZonePartialEnclosed, Immediate, VarShort)]
pub struct UpdateZonePartialEnclosed<'a> {
    pub x: u8,
    pub z: u8,
    pub bytes: &'a [u8],
}

#[cfg(before_530)]
impl ServerProtMessage for UpdateZonePartialEnclosed<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p1(self.x);
        buf.p1(self.z);
        buf.pdata(self.bytes, 0, self.bytes.len());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z) + self.bytes.len()
    }
}

#[cfg(rev = "530")]
impl ServerProtMessage for UpdateZonePartialEnclosed<'_> {
    fn encode(&self, buf: &mut Packet) {
        buf.p1_alt1(self.z);
        buf.p1_alt3(self.x);
        buf.pdata(self.bytes, 0, self.bytes.len());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z) + self.bytes.len()
    }
}

#[cfg(since_592)]
#[server_prot(UpdateZonePartialEnclosed, Immediate, VarShort)]
pub struct UpdateZonePartialEnclosed<'a> {
    pub x: u8,
    pub z: u8,
    pub y: u8,
    pub bytes: &'a [u8],
}

#[cfg(since_592)]
impl ServerProtMessage for UpdateZonePartialEnclosed<'_> {
    fn encode(&self, buf: &mut Packet) {
        #[cfg(rev = "592")]
        {
            buf.p1_alt3(self.x);
            buf.p1(self.z);
            buf.p1_alt2(self.y);
        }
        #[cfg(rev = "647")]
        {
            buf.p1(self.x);
            buf.p1_alt2(self.y);
            buf.p1(self.z);
        }
        #[cfg(rev = "742")]
        {
            buf.p1(self.y);
            buf.p1_alt1(self.x);
            buf.p1_alt3(self.z);
        }
        buf.pdata(self.bytes, 0, self.bytes.len());
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z) + size_of_val(&self.y) + self.bytes.len()
    }
}

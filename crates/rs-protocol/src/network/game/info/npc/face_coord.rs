use crate::network::game::info_prot_message::InfoMessage;
use rs_io::Packet;

#[derive(Clone, Copy, Default)]
pub struct NpcInfoFaceCoord {
    pub x: u16,
    pub z: u16,
}

#[cfg(before_530)]
impl InfoMessage for NpcInfoFaceCoord {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2(self.x);
        buf.p2(self.z);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z)
    }
}

#[cfg(rev = "530")]
impl InfoMessage for NpcInfoFaceCoord {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2_alt2(self.x);
        buf.p2(self.z);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z)
    }
}

#[cfg(since_592)]
impl InfoMessage for NpcInfoFaceCoord {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        #[cfg(rev = "592")]
        {
            buf.p2_alt2(self.x);
            buf.p2_alt1(self.z);
        }
        #[cfg(rev = "647")]
        {
            buf.p2(self.x);
            buf.p2_alt1(self.z);
        }
        #[cfg(rev = "742")]
        {
            buf.p2_alt1(self.x);
            buf.p2_alt2(self.z);
        }
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.x) + size_of_val(&self.z)
    }
}

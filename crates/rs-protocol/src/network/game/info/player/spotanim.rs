use crate::network::game::info_prot_message::InfoMessage;
use rs_io::Packet;
use rs_ver::TypeId;

/// Type 0 and label 15: the spotanim isn't attached to a model point.
#[cfg(since_592)]
const UNATTACHED: u8 = 15 << 3;

pub struct PlayerInfoSpotAnim {
    pub spotanim: TypeId,
    pub height: u16,
    pub delay: u16,
}

#[cfg(before_530)]
impl InfoMessage for PlayerInfoSpotAnim {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2(self.spotanim.g2());
        buf.p4(((self.height as i32) << 16) | self.delay as i32);
    }

    fn sizeof(&self) -> usize {
        size_of::<u16>() + size_of_val(&self.height) + size_of_val(&self.delay)
    }
}

#[cfg(rev = "530")]
impl InfoMessage for PlayerInfoSpotAnim {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2_alt1(self.spotanim.g2());
        buf.p4_alt3(((self.height as i32) << 16) | self.delay as i32);
    }

    fn sizeof(&self) -> usize {
        size_of::<u16>() + size_of_val(&self.height) + size_of_val(&self.delay)
    }
}

#[cfg(all(since_592, before_742))]
impl InfoMessage for PlayerInfoSpotAnim {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        #[cfg(rev = "592")]
        {
            buf.p2_alt1(self.spotanim.g2());
            buf.p4(((self.height as i32) << 16) | self.delay as i32);
        }
        #[cfg(rev = "647")]
        {
            buf.p2_alt2(self.spotanim.g2());
            buf.p4_alt3(((self.height as i32) << 16) | self.delay as i32);
        }
        buf.p1_alt3(UNATTACHED);
    }

    fn sizeof(&self) -> usize {
        size_of::<u16>() + size_of_val(&self.height) + size_of_val(&self.delay) + 1
    }
}

#[cfg(rev = "742")]
impl InfoMessage for PlayerInfoSpotAnim {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2_alt3(self.spotanim.g2());
        buf.p4(((self.height as i32) << 16) | self.delay as i32);
        buf.p1_alt2(UNATTACHED);
    }

    fn sizeof(&self) -> usize {
        size_of::<u16>() + size_of_val(&self.height) + size_of_val(&self.delay) + 1
    }
}

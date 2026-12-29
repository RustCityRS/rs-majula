use crate::network::game::info_prot_message::InfoMessage;
use rs_io::Packet;

pub struct PlayerInfoFaceEntity {
    pub entity: u16,
}

#[cfg(before_530)]
impl InfoMessage for PlayerInfoFaceEntity {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2(self.entity);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.entity)
    }
}

#[cfg(rev = "530")]
impl InfoMessage for PlayerInfoFaceEntity {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2_alt2(self.entity);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.entity)
    }
}

#[cfg(since_592)]
impl InfoMessage for PlayerInfoFaceEntity {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        #[cfg(all(since_592, before_742))]
        buf.p2_alt3(self.entity);
        #[cfg(rev = "742")]
        buf.p2(self.entity);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.entity)
    }
}

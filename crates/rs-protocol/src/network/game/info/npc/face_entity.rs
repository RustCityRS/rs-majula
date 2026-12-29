use crate::network::game::info_prot_message::InfoMessage;
use rs_io::Packet;

pub struct NpcInfoFaceEntity {
    pub entity: u16,
}

#[cfg(before_530)]
impl InfoMessage for NpcInfoFaceEntity {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2(self.entity);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.entity)
    }
}

#[cfg(all(since_530, before_647))]
impl InfoMessage for NpcInfoFaceEntity {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p2_alt2(self.entity);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.entity)
    }
}

#[cfg(since_647)]
impl InfoMessage for NpcInfoFaceEntity {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        #[cfg(rev = "647")]
        buf.p2_alt1(self.entity);
        #[cfg(rev = "742")]
        buf.p2(self.entity);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.entity)
    }
}

#[cfg(since_647)]
use crate::network::game::info::hit::Hit;
#[cfg(rev = "742")]
use crate::network::game::info::hit::{HEALTH_BAR_SIZE, encode_health_bar};
use crate::network::game::info_prot_message::InfoMessage;
use rs_io::Packet;

/// The most a two-byte smart carries: a larger hit is written as this.
#[cfg(all(since_530, before_647))]
pub(crate) const SMART_MAX: u16 = 32767;

#[cfg(before_530)]
pub struct PlayerInfoDamage {
    pub damage: u8,
    pub damage_type: u8,
    pub current: u8,
    pub base: u8,
}

#[cfg(before_530)]
impl InfoMessage for PlayerInfoDamage {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p1(self.damage);
        buf.p1(self.damage_type);
        buf.p1(self.current);
        buf.p1(self.base);
    }

    fn sizeof(&self) -> usize {
        size_of_val(&self.damage)
            + size_of_val(&self.damage_type)
            + size_of_val(&self.current)
            + size_of_val(&self.base)
    }
}

#[cfg(all(since_530, before_647))]
pub struct PlayerInfoDamage {
    pub damage: u16,
    pub damage_type: u8,
    pub health: u8,
}

#[cfg(all(since_530, before_647))]
impl InfoMessage for PlayerInfoDamage {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.psmart1or2(self.damage.min(SMART_MAX) as i32);
        buf.p1_alt1(self.damage_type);
        #[cfg(rev = "530")]
        buf.p1_alt3(self.health);
        #[cfg(rev = "592")]
        buf.p1_alt1(self.health);
    }

    fn sizeof(&self) -> usize {
        sizeof_smart(self.damage) + size_of_val(&self.damage_type) + size_of_val(&self.health)
    }
}

#[cfg(all(since_530, before_647))]
pub struct PlayerInfoDamage2 {
    pub damage: u16,
    pub damage_type: u8,
}

#[cfg(all(since_530, before_647))]
impl InfoMessage for PlayerInfoDamage2 {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.psmart1or2(self.damage.min(SMART_MAX) as i32);
        buf.p1_alt3(self.damage_type);
    }

    fn sizeof(&self) -> usize {
        sizeof_smart(self.damage) + size_of_val(&self.damage_type)
    }
}

#[cfg(all(since_530, before_647))]
pub(crate) const fn sizeof_smart(value: u16) -> usize {
    if value < 128 { 1 } else { 2 }
}

#[cfg(since_647)]
pub struct PlayerInfoDamage<'a> {
    pub hits: &'a [Hit],
    pub bright: u8,
}

#[cfg(rev = "647")]
impl InfoMessage for PlayerInfoDamage<'_> {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p1(self.hits.len() as u8);
        for (i, hit) in self.hits.iter().enumerate() {
            hit.encode(buf, self.bright >> i & 1 != 0);
        }
    }

    fn sizeof(&self) -> usize {
        1 + self
            .hits
            .iter()
            .enumerate()
            .map(|(i, hit)| hit.sizeof(self.bright >> i & 1 != 0))
            .sum::<usize>()
    }
}

#[cfg(rev = "742")]
impl InfoMessage for PlayerInfoDamage<'_> {
    fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(&self, buf: &mut Packet<T>) {
        buf.p1_alt1(self.hits.len() as u8);
        for (i, hit) in self.hits.iter().enumerate() {
            hit.encode(buf, self.bright >> i & 1 != 0, Packet::p1_alt3);
        }
        buf.p1_alt1(self.hits.len().min(1) as u8);
        if let Some(last) = self.hits.last() {
            encode_health_bar(buf, last.health, Packet::p1);
        }
    }

    fn sizeof(&self) -> usize {
        2 + self
            .hits
            .iter()
            .enumerate()
            .map(|(i, hit)| hit.sizeof(self.bright >> i & 1 != 0))
            .sum::<usize>()
            + self.hits.len().min(1) * HEALTH_BAR_SIZE
    }
}

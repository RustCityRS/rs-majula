use rs_io::Packet;

/// The first smart of a hit that carries a second mark (`Class244`).
const HIT_DOUBLE: i32 = 32767;

/// The first smart of a hit with no splat, only its health bar (`Class244`).
const HIT_NONE: i32 = 32766;

/// Hitmark config 5, the blue splat with the shield icon: damage soaked
/// (2011 wiki, Hitsplat, 2011-04-13; void-634 `HitSplat.Mark.Absorb`).
const HITMARK_SOAK: i32 = 5;

/// Hitmark config 9, the heal, which 2011 never darkens ("this splat has no
/// dark version": 2011 wiki, Hitsplat, 2011-04-13; void-634 `HitSplat`).
const HITMARK_HEAL: i32 = 9;

/// Cache 786's hitmarks 14-27 are 0-13 on darker backgrounds: what a player
/// sees of a hit they neither dealt nor took (2011 wiki, Hitsplat: "Darker
/// splats appear when someone takes damage not dealt or received by you";
/// "Damage absorbed by other players has a darker splat"; void-634
/// `HitSplat` adds 14).
const HITMARK_DARKER: i32 = 14;

/// A hit shown at once.
const NO_DELAY: i32 = 0;

/// Config headbar_0, the health bar every entity shows.
#[cfg(rev = "742")]
const HEADBAR_HEALTH: i32 = 0;

/// A bar set to its fill at once: no end fill follows.
#[cfg(rev = "742")]
const HEADBAR_NOW: i32 = 0;

/// The most a two-byte smart carries: a larger damage or soak is written as this.
const SMART_MAX: u16 = 32767;

/// The most a hit takes: a soaked hit's five smarts, its delay and its health bar.
const MAX_SIZE: usize = 12;

#[derive(Clone, Copy, Default)]
pub struct Hit {
    pub hitmark: u8,
    pub damage: u16,
    pub soak: u16,
    pub health: u8,
}

impl Hit {
    /// The hit as the client reads it (`Class244`): a soaked hit is one entry
    /// with two marks, which the client paints side by side (32767, the hit's
    /// mark and damage, the soak mark and the amount soaked; void-634
    /// `HitSplat.write`). `bright` is the view of its receiver and dealer;
    /// anyone else sees it darker, and sees no splat for a hit of nothing
    /// (32766), only the health bar. Both views are the same length (cache
    /// 786's hitmarks all darken to a one-byte smart). From 742 a hit of
    /// nothing carries a byte, which `none` writes, and the health bar
    /// follows the hits instead (`encode_health_bar`), so a bystander's
    /// view of it is a byte longer than the bright one.
    pub fn encode<T: AsRef<[u8]> + AsMut<[u8]>>(
        &self,
        buf: &mut Packet<T>,
        bright: bool,
        #[cfg(rev = "742")] none: impl FnOnce(&mut Packet<T>, u8),
    ) {
        if !bright && self.damage == 0 && self.soak == 0 {
            buf.psmart1or2(HIT_NONE);
            #[cfg(rev = "742")]
            none(buf, 0);
        } else {
            let darker = |mark: i32| {
                if bright || mark == HITMARK_HEAL {
                    mark
                } else {
                    mark + HITMARK_DARKER
                }
            };
            if self.soak > 0 {
                buf.psmart1or2(HIT_DOUBLE);
            }
            buf.psmart1or2(darker(self.hitmark as i32));
            buf.psmart1or2(self.damage.min(SMART_MAX) as i32);
            if self.soak > 0 {
                buf.psmart1or2(darker(HITMARK_SOAK));
                buf.psmart1or2(self.soak.min(SMART_MAX) as i32);
            }
        }
        buf.psmart1or2(NO_DELAY);
        #[cfg(rev = "647")]
        buf.p1(self.health);
    }

    pub fn sizeof(&self, bright: bool) -> usize {
        let mut buf = Packet::from([0u8; MAX_SIZE]);
        #[cfg(rev = "647")]
        self.encode(&mut buf, bright);
        #[cfg(rev = "742")]
        self.encode(&mut buf, bright, Packet::p1);
        buf.pos
    }
}

/// The health bar after a tick's hits: the default bar set at once, with no
/// delay, to `health`, which `fill` writes.
#[cfg(rev = "742")]
pub fn encode_health_bar<T: AsRef<[u8]> + AsMut<[u8]>>(
    buf: &mut Packet<T>,
    health: u8,
    fill: impl FnOnce(&mut Packet<T>, u8),
) {
    buf.psmart1or2(HEADBAR_HEALTH);
    buf.psmart1or2(HEADBAR_NOW);
    buf.psmart1or2(NO_DELAY);
    fill(buf, health);
}

/// The bytes the health bar takes.
#[cfg(rev = "742")]
pub const HEALTH_BAR_SIZE: usize = 4;

#[cfg(test)]
mod tests {
    use super::*;

    /// The hit's smarts, without the health byte before 742; from 742 a hit
    /// of nothing's byte reads as one.
    fn smarts(hit: &Hit, bright: bool) -> Vec<i32> {
        let mut buf = Packet::from([0u8; MAX_SIZE]);
        #[cfg(rev = "647")]
        hit.encode(&mut buf, bright);
        #[cfg(rev = "742")]
        hit.encode(&mut buf, bright, Packet::p1);
        let len = buf.pos - cfg!(rev = "647") as usize;
        buf.pos = 0;
        let mut out = Vec::new();
        while buf.pos < len {
            out.push(buf.gsmart1or2());
        }
        out
    }

    #[test]
    fn a_hit_past_a_smart_is_written_as_the_most_a_smart_carries() {
        let hit = Hit {
            hitmark: 3,
            damage: u16::MAX,
            soak: 40000,
            health: 255,
        };
        assert_eq!(smarts(&hit, true), [32767, 3, 32767, 5, 32767, 0]);
    }

    #[test]
    #[cfg(rev = "647")]
    fn both_views_are_one_length() {
        for hitmark in 0..=27 {
            for damage in [0, 1, 127, 128, u16::MAX] {
                for soak in [0, 1, 127, 128, u16::MAX] {
                    let hit = Hit {
                        hitmark,
                        damage,
                        soak,
                        health: 0,
                    };
                    assert_eq!(hit.sizeof(false), hit.sizeof(true));
                }
            }
        }
    }

    #[test]
    fn a_bystander_sees_no_splat_for_a_hit_of_nothing() {
        let hit = Hit {
            hitmark: 8,
            ..Hit::default()
        };
        #[cfg(rev = "647")]
        assert_eq!(smarts(&hit, false), [HIT_NONE, 0]);
        #[cfg(rev = "742")]
        assert_eq!(smarts(&hit, false), [HIT_NONE, 0, 0]);
        assert_eq!(smarts(&hit, true), [8, 0, 0]);
    }

    /// The engine keeps a bystander's view and checks room with it, so no
    /// bright view may be longer.
    #[test]
    #[cfg(rev = "742")]
    fn a_bright_view_is_never_longer_than_a_bystanders() {
        for hitmark in 0..=27 {
            for damage in [0, 1, 127, 128, u16::MAX] {
                for soak in [0, 1, 127, 128, u16::MAX] {
                    let hit = Hit {
                        hitmark,
                        damage,
                        soak,
                        health: 0,
                    };
                    let extra = (damage == 0 && soak == 0) as usize;
                    assert_eq!(hit.sizeof(false), hit.sizeof(true) + extra);
                }
            }
        }
    }

    #[test]
    #[cfg(rev = "742")]
    fn the_health_bar_is_the_default_bar_set_at_once() {
        let mut buf = Packet::from([0u8; HEALTH_BAR_SIZE]);
        encode_health_bar(&mut buf, 200, Packet::p1_alt1);
        assert_eq!(buf.pos, HEALTH_BAR_SIZE);
        assert_eq!(buf.data, [0, 0, 0, 200u8.wrapping_add(128)]);
    }
}

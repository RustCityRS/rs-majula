use std::fmt;
use std::ops::{Add, AddAssign, Sub};

/// An absolute engine tick. The difference between two clocks is a tick count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Clock(u32);

impl Clock {
    pub const ZERO: Self = Self(0);
    pub const MAX: Self = Self(u32::MAX);

    pub const fn new(tick: u32) -> Self {
        Self(tick)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    pub const fn int(self) -> i32 {
        self.0 as i32
    }

    pub const fn is_multiple_of(self, interval: u32) -> bool {
        self.0.is_multiple_of(interval)
    }

    pub const fn saturating_add(self, ticks: u32) -> Self {
        Self(self.0.saturating_add(ticks))
    }

    pub const fn saturating_add_signed(self, ticks: i32) -> Self {
        Self(self.0.saturating_add_signed(ticks))
    }

    pub const fn saturating_sub_ticks(self, ticks: u32) -> Self {
        Self(self.0.saturating_sub(ticks))
    }

    pub const fn saturating_sub(self, earlier: Self) -> u32 {
        self.0.saturating_sub(earlier.0)
    }

    pub const fn wrapping_sub(self, earlier: Self) -> u32 {
        self.0.wrapping_sub(earlier.0)
    }
}

impl Add<u32> for Clock {
    type Output = Self;

    fn add(self, ticks: u32) -> Self {
        Self(self.0 + ticks)
    }
}

impl AddAssign<u32> for Clock {
    fn add_assign(&mut self, ticks: u32) {
        self.0 += ticks;
    }
}

impl Sub<u32> for Clock {
    type Output = Self;

    fn sub(self, ticks: u32) -> Self {
        Self(self.0 - ticks)
    }
}

impl Sub for Clock {
    type Output = u32;

    fn sub(self, earlier: Self) -> u32 {
        self.0 - earlier.0
    }
}

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::Clock;

    #[test]
    fn advancing_a_clock_preserves_elapsed_ticks() {
        let start = Clock::new(41);
        let mut now = start + 3;
        now += 1;
        assert_eq!(now - start, 4);
        assert_eq!(now - 4, start);
        assert!(now.is_multiple_of(5));
    }

    #[test]
    fn tick_boundaries_preserve_saturation_and_wrapping() {
        assert_eq!(Clock::MAX.saturating_add(1), Clock::MAX);
        assert_eq!(Clock::ZERO.saturating_add_signed(-1), Clock::ZERO);
        assert_eq!(Clock::ZERO.saturating_sub_ticks(1), Clock::ZERO);
        assert_eq!(Clock::ZERO.saturating_sub(Clock::MAX), 0);
        assert_eq!(Clock::ZERO.wrapping_sub(Clock::MAX), 1);
        assert_eq!(Clock::MAX.int(), -1);
    }
}

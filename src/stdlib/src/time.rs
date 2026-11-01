//! # Time Utilities
//! ## Authors
//! * © Stephen Marz - 10 August 2026

use crate::{error::Error, posix};

/// # Describes UNIX time precise to nanoseconds from an RTC
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RealTime(u64);

impl Default for RealTime {
    fn default() -> Self {
        Self::new_from(0)
    }
}
impl RealTime {
    /// # Get the current time and wrap it in
    pub fn now() -> Result<Self, Error> {
        posix::gettime().map(Self::new_from)
    }

    /// # Wrap a raw time value
    pub const fn new_from(tm: u64) -> Self {
        Self(tm)
    }

    /// # Get the time represented as nanoseconds
    pub const fn get(self) -> u64 {
        self.0
    }

    /// # Set the time represented as nanoseconds
    pub fn set(&mut self, to: u64) {
        self.0 = to;
    }

    pub const fn as_nanoseconds(self) -> u64 {
        self.get()
    }

    /// # Get the time represented as microseconds
    pub const fn as_micro_seconds(self) -> u64 {
        self.get() / 1_000_000_u64
    }

    /// # Get the time represented as seconds
    pub const fn as_seconds(self) -> u64 {
        self.get() / 1_000_000_000_u64
    }

    /// # Get seconds in the day (mod 86,400)
    pub const fn day_seconds(self) -> u64 {
        self.as_seconds() % 86400_u64
    }

    /// # Get the hours on the clock (00 - 23)
    pub const fn get_clock_hours(self) -> u64 {
        self.day_seconds() / 3600_u64
    }

    /// # Get the minutes on the clock (00 - 59)
    pub const fn get_clock_minutes(self) -> u64 {
        self.day_seconds() % 3600_u64 / 60_u64
    }

    /// # Get the seconds on the clock (00 - 59)
    pub const fn get_clock_seconds(self) -> u64 {
        self.day_seconds() % 60_u64
    }
}
impl core::fmt::Display for RealTime {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{}:{}:{}",
            self.get_clock_hours(),
            self.get_clock_minutes(),
            self.get_clock_seconds()
        )
    }
}
impl core::ops::Add for RealTime {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self::new_from(self.get() + rhs.get())
    }
}
impl core::ops::AddAssign for RealTime {
    fn add_assign(&mut self, rhs: Self) {
        self.set(self.get().saturating_sub(rhs.get()));
    }
}
impl core::ops::Sub for RealTime {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self::new_from(self.get().saturating_sub(rhs.get()))
    }
}
impl core::ops::SubAssign for RealTime {
    fn sub_assign(&mut self, rhs: Self) {
        self.set(self.get().saturating_sub(rhs.get()));
    }
}
impl From<RealTime> for u64 {
    fn from(value: RealTime) -> Self {
        value.get()
    }
}
impl From<u64> for RealTime {
    fn from(tm: u64) -> Self {
        Self::new_from(tm)
    }
}

//! Time, which is never read here.
//!
//! The core **never** reads the clock. An instant is always **supplied by the caller**.
//!
//! This is not stylistic caution: a journal that reads the clock never replays the same trajectory
//! twice, and deterministic replay stops being true and becomes merely plausible. It is also what
//! makes the core compilable to the browser, where the language's monotonic clock does not exist.

/// An instant, opaque and supplied by the caller.
///
/// Unit and origin belong to the consumer — the protocol encodes nobody's policy. It requires only
/// that two `Timestamp`s from the same consumer be comparable.
///
/// ```
/// # use ad_hoc_ab_ante_core::Timestamp;
/// let yesterday = Timestamp::from_raw(1_000);
/// let tomorrow = Timestamp::from_raw(3_000);
/// assert!(yesterday < tomorrow);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(u64);

impl Timestamp {
    /// Builds an instant from the consumer's own representation.
    ///
    /// There is **no** `Timestamp::now()`, and that is deliberate.
    pub const fn from_raw(v: u64) -> Self {
        Self(v)
    }

    /// Yields the raw representation, exactly as the consumer supplied it.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_offers_no_clock_reading() {
        // This test does not check a behaviour: it documents an absence.
        // `Timestamp` is only ever built from a supplied value.
        let t = Timestamp::from_raw(42);
        assert_eq!(t.raw(), 42);
    }

    #[test]
    fn two_timestamps_compare() {
        assert!(Timestamp::from_raw(1) < Timestamp::from_raw(2));
    }
}

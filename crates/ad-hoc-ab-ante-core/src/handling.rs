//! The handling: **three instructions, and no number**.
//!
//! ⛔ **This module carried a degree of agreement, `Agreement`, within `0..=4`.** It was removed
//! (A176). The reason fits in one sentence from the owner: *"I do not want a numeric measure if we
//! are not able to measure."*
//!
//! The crate computed that degree nowhere. It **received** it from a caller, bounded it, and
//! carried it. A port reading `agreement: Agreement` could believe the protocol knew something
//! about the quantity of agreement — when it knew nothing of the sort.
//!
//! > **A numeric field is a promise to measure. Carrying one without knowing how to measure is
//! > promising on somebody else's behalf.**
//!
//! ⛳ What remains is what the crate really knew how to say: **what there is to do**. A field name
//! describes what the consumer does with it, never what produced it.

/// What the consumer must do, never what produced it.
///
/// ## What it does not implement, and why
///
/// **Neither `Display` nor `ToString`**: a handling cannot land on a surface through
/// interpolation — it must be extracted field by field, deliberately. A consumer whose law
/// requires that no instruction reach a surface holds that law by the type, not by the discipline
/// of whoever writes the code.
///
/// **No ordering**: neither `PartialOrd` nor `Ord`. The protocol carries the handling, **never a
/// rank**. ⛳ This guarantee already held when a number existed; it holds all the more now that
/// there is none: *nothing here is ranked, because nothing here is counted*.
///
/// ⚠️ **`Debug` is kept.** The guarantee covers ordinary interpolation, not debug formatting. A
/// consumer needing the whole wall must hold it at home: **the protocol carries it only halfway**,
/// and it is better said than left to be believed.
///
/// ```
/// # use ad_hoc_ab_ante_core::Handling;
/// let h = Handling { side_by_side: true, ..Default::default() };
/// assert!(h.side_by_side);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Handling {
    /// Present both versions, **do not arbitrate**. The field name *is* the rule.
    pub side_by_side: bool,
    /// May be folded with what is already there.
    pub fold: bool,
    /// Invite the author to rejoin the current line.
    pub rejoin: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_by_side_carries_the_rule_in_its_name() {
        let h = Handling {
            side_by_side: true,
            ..Default::default()
        };
        assert!(h.side_by_side);
        assert!(!h.fold);
        assert!(!h.rejoin);
    }

    #[test]
    fn two_handlings_compare_for_equality_only() {
        assert_eq!(Handling::default(), Handling::default());
        // And nothing else: no <, no >, no sorting. See tests/refusals/.
    }

    #[test]
    fn the_three_instructions_are_independent() {
        // ⛳ None implies another: "side by side" does not forbid folding later, and "rejoin" is
        //    not the opposite of "side by side". A port inferring a hierarchy here would invent
        //    an ordering the protocol does not carry.
        let h = Handling {
            side_by_side: true,
            fold: true,
            rejoin: true,
        };
        assert!(h.side_by_side && h.fold && h.rejoin);
    }
}

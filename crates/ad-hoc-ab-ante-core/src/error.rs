//! Refusals.
//!
//! **Every refusal names the cause and the gesture.** A refusal that does not say where it comes
//! from sends the reader looking for the fault inside the request.

use core::fmt;

/// What was refused, and why.
///
/// `gesture` names what the caller was attempting; `cause` names what stood against it. Both are
/// mandatory: a bare error code forces the reader to guess which of the two they are holding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The attempted gesture, in clear — `"record"`, `"Retention::bounded"`,
    /// `"Crystallization::from"`.
    pub gesture: &'static str,
    /// What stood against it.
    pub cause: Cause,
}

impl Refusal {
    /// Builds a refusal. Both halves are required; there is no shortcut.
    pub fn new(gesture: &'static str, cause: Cause) -> Self {
        Self { gesture, cause }
    }
}

/// The cause of a refusal.
///
/// Closed on purpose: a consumer must be able to handle them all, and a cause that cannot be
/// enumerated cannot be handled exhaustively.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// The authority is remote and the resolution served is stale.
    ///
    /// *A stale read is corrected by the next one; a stale write stays where it fell.*
    StaleResolution,
    /// Lasting retention was asked for without a standing observation consent.
    ConsentMissing,
    /// A contribution was crystallized without consent to publish.
    PublishNotConsented,
    /// Lasting retention exceeds the bound the consent carries.
    BoundExceeded,
    /// The rank aimed at does not exist in this journal.
    UnknownRank(u64),
    /// The entry aimed at has already been compensated; compensating twice makes no sense.
    AlreadyCompensated(u64),
    /// The chain is broken: removal, reordering or tampering.
    ///
    /// ⛔ A doc line for `ForeignSpace` — removed in A177 — stayed attached here, and described a
    /// cause this variant never had. *A doc that outlives its subject is read as its subject.*
    BrokenChain {
        /// The rank where the break is observed.
        rank: u64,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` refused: ", self.gesture)?;
        match &self.cause {
            Cause::StaleResolution => f.write_str(
                "the authority is remote and the resolution served is stale. Writing under it \
                 would file the work under a resolution that may have changed meanwhile.",
            ),
            Cause::ConsentMissing => f.write_str(
                "lasting retention requires a standing observation consent. It is keeping, not \
                 looking, that creates the object of the consent.",
            ),
            Cause::PublishNotConsented => f.write_str(
                "turning a situated contribution into a collective one requires consent to \
                 publish, and its default is NO.",
            ),
            Cause::BoundExceeded => {
                f.write_str("the duration asked for exceeds the bound the consent carries.")
            }
            Cause::UnknownRank(r) => write!(f, "rank {r} does not exist in this journal."),
            Cause::AlreadyCompensated(r) => write!(
                f,
                "the entry at rank {r} has already been compensated; one does not undo twice.",
            ),
            Cause::BrokenChain { rank } => write!(
                f,
                "the chain is broken at rank {rank}: removal, reordering or tampering.",
            ),
        }
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_always_names_the_gesture_and_the_cause() {
        let r = Refusal::new("record", Cause::StaleResolution);
        let said = r.to_string();
        assert!(
            said.contains("`record`"),
            "the gesture must be named: {said}"
        );
        assert!(said.contains("stale"), "the cause must be named: {said}");
    }
}

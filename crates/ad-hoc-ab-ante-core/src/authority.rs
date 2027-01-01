//! Who orders — and what a write is entitled to do.
//!
//! Three consumers, two regimes that look incompatible: one requires that nothing be written
//! offline, another holds whole evenings without a network. The contradiction dissolves as soon as
//! one names **who orders**.

use crate::error::{Cause, Refusal};
use crate::observation::ObservationLevel;

/// The authority that orders a journal's writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    /// A **remote** authority orders. Writing under a stale resolution is refused.
    RemoteCore,
    /// A sequencer on the **local network**, with no outbound call.
    LocalHost,
    /// **No server**: the authority is in the process.
    InProcess,
}

/// What a session resolves to, and whether that resolution is still fresh.
///
/// Freshness is a **dynamic** property: no type can guarantee it at compile time. What the type
/// does guarantee is that one **cannot write without having asked for it**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution {
    fresh: bool,
}

impl Resolution {
    /// A fresh resolution: the authority answered.
    pub const fn fresh() -> Self {
        Self { fresh: true }
    }

    /// A stale resolution: the authority did not answer, and what was held is served.
    ///
    /// *A stale read is corrected by the next one; a stale write stays where it fell.*
    pub const fn stale() -> Self {
        Self { fresh: false }
    }

    /// True if the resolution is fresh.
    pub const fn is_fresh(&self) -> bool {
        self.fresh
    }
}

/// The right to write **one** entry.
///
/// It has no public constructor: the only way to obtain one is [`Authority::ticket`]. It is
/// **consumed** by the write — one ticket, one entry.
#[derive(Debug)]
pub struct WriteTicket {
    _private: (),
}

impl Authority {
    /// Asks for the right to write.
    ///
    /// Under [`Authority::RemoteCore`], a stale resolution is **refused** with a reason that names
    /// both the failure and the gesture. Under the other two the authority is at hand — the ticket
    /// is issued.
    ///
    /// ```
    /// # use ad_hoc_ab_ante_core::{Authority, Resolution};
    /// assert!(Authority::RemoteCore.ticket(&Resolution::stale()).is_err());
    /// assert!(Authority::InProcess.ticket(&Resolution::stale()).is_ok());
    /// ```
    pub fn ticket(&self, r: &Resolution) -> Result<WriteTicket, Refusal> {
        match (self, r.is_fresh()) {
            (Authority::RemoteCore, false) => Err(Refusal::new("record", Cause::StaleResolution)),
            _ => Ok(WriteTicket { _private: () }),
        }
    }
}

/// The right to look, at the level the authority grants.
///
/// It has no public constructor: the only way to obtain one is [`Authority::observe`]. It is
/// **consumed** by the construction of an observant — one ticket, one observant.
///
/// ⛳ It keeps **who** granted it. `observe` never refuses — looking is a read, and *a stale read is
/// corrected by the next one* — but it **reads** the authority that minted it and carries it,
/// without arbitrating: a consumer can see that a `Shadow` look comes from a remote authority and
/// draw its own rule from that. *A parameter nothing reads is a promise of control* (A176); this
/// one is read.
///
/// > Every ticket is a witness of provenance. Who holds the `Authority`, the protocol does not
/// > know, and never will — that is the consumer's business (A178).
#[derive(Debug)]
pub struct ObserveTicket {
    level: ObservationLevel,
    granted_by: Authority,
    _private: (),
}

impl ObserveTicket {
    /// How far this ticket allows one to look.
    pub const fn level(&self) -> ObservationLevel {
        self.level
    }

    /// The authority that minted it.
    pub const fn granted_by(&self) -> Authority {
        self.granted_by
    }
}

impl Authority {
    /// Grants a look, at a level.
    ///
    /// **Always issued**, under all three authorities and whatever the resolution: looking is a
    /// read, and a stale read is corrected by the next one. What the authority decides is the
    /// **level**; what the ticket keeps is **who** granted it. The only irreversible part of a look
    /// — what it **keeps** — is guarded elsewhere, by consent (`Retention::bounded`), and that is
    /// no accident: *a guard forbidding more than its motive requires ends up lifted wholesale,
    /// motive included* (A57).
    ///
    /// ```
    /// # use ad_hoc_ab_ante_core::{Authority, ObservationLevel};
    /// let ticket = Authority::RemoteCore.observe(ObservationLevel::Shadow);
    /// assert_eq!(ticket.level(), ObservationLevel::Shadow);
    /// assert_eq!(ticket.granted_by(), Authority::RemoteCore);
    /// ```
    pub const fn observe(&self, level: ObservationLevel) -> ObserveTicket {
        ObserveTicket {
            level,
            granted_by: *self,
            _private: (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_and_stale_is_refused_by_naming_the_failure() {
        let e = Authority::RemoteCore
            .ticket(&Resolution::stale())
            .unwrap_err();
        let said = e.to_string();
        assert!(said.contains("`record`"), "{said}");
        assert!(said.contains("stale"), "{said}");
    }

    #[test]
    fn remote_and_fresh_passes() {
        assert!(Authority::RemoteCore.ticket(&Resolution::fresh()).is_ok());
    }

    #[test]
    fn local_authorities_pass_even_when_stale() {
        // The salon without internet and the solo application: the authority is at hand, it is
        // simply local. This is not an exception to the freeze, it is another authority.
        assert!(Authority::LocalHost.ticket(&Resolution::stale()).is_ok());
        assert!(Authority::InProcess.ticket(&Resolution::stale()).is_ok());
    }
}

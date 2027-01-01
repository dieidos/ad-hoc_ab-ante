//! # ad hoc & ab ante — the core
//!
//! A **situated** contribution (*ad hoc*) and a **prepared** solicitation (*ab ante*) are the two
//! faces of one exchange, and each becomes the condition of the next.
//!
//! This crate does no input-output, no persistence, no network, no time. It orders, it replays, it
//! reconciles, and it refuses what must not be expressible.
//!
//! ## Three things it never does
//!
//! - **It never reads the clock.** Time enters by argument ([`Timestamp`]). That is what makes
//!   deterministic replay *true* rather than plausible.
//! - **It knows no store.** [`Journal::record`] *yields* the entry to persist; the consumer decides
//!   where the bytes land.
//! - **It knows no transport.**
//!
//! ## What it makes inexpressible
//!
//! These are not documented rules, they are programs that do not compile: writing without an
//! authority ticket, reaching a recipient without an observation token, addressed matter without
//! expiry, reason or expected reply, lasting retention without consent, a handling one would
//! display or rank, observing without a ticket, crossing without a crystallization, resolving a
//! disagreement.
//!
//! The specification is authoritative: see the `spec/` folder. When it and this code diverge,
//! **this code is the one at fault**.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]

pub mod error;

mod authority;
mod chain;
mod contribution;
mod crystallize;
mod entry;
mod handling;
mod journal;
mod observation;
mod reconcile;
mod reduce;
mod solicitation;
mod space;
mod store;
mod time;

pub use authority::{Authority, ObserveTicket, Resolution, WriteTicket};
pub use chain::{verify_chain, AsChainBytes, Digest};
pub use contribution::{Contribution, Criterion, Enumerable, Evidence, Expected, Proof};
pub use crystallize::Crystallization;
pub use entry::{Actor, Body, Entry, EntryId, Provenance, Rank, Seed};
pub use error::{Cause, Refusal};
pub use handling::Handling;
pub use journal::{Journal, Waypoint};
pub use observation::{
    BoundedDuration, Consent, ConsentKind, ConsentState, Noticed, Observant, ObservationLevel,
    Retention,
};
pub use reconcile::{reconcile, SideBySide, Statement};
pub use reduce::{Reducer, Utterance};
pub use solicitation::{Audience, Expiry, Lapse, Reason, Recipient, RoleName};
pub use space::Space;
pub use store::{control_arm_trial, PurgeFailure, PurgeKey, PurgeSubject, Purgeable, Store};
pub use time::Timestamp;

/// **The ad hoc half** (A199): what is situated — the journal, the provenance, the chain, the statement, the
/// reconciliation. Whoever writes through it knows it is theirs, attributed only under consent.
pub mod ad_hoc {
    pub use crate::authority::WriteTicket;
    pub use crate::chain::{verify_chain, AsChainBytes, Digest};
    pub use crate::contribution::{Contribution, Criterion, Enumerable, Evidence, Proof};
    pub use crate::entry::{Actor, Body, Entry, EntryId, Provenance, Rank, Seed};
    pub use crate::handling::Handling;
    pub use crate::journal::{Journal, Waypoint};
    pub use crate::reconcile::{reconcile, SideBySide, Statement};
    pub use crate::reduce::{Reducer, Utterance};
    pub use crate::store::{
        control_arm_trial, PurgeFailure, PurgeKey, PurgeSubject, Purgeable, Store,
    };
}

/// **The ab ante half** (A199): what is prepared — the observation, the notice, the addressed audience, the
/// recipient, the reason, the expected reply, the expiry. A decision is never addressed (A54).
pub mod ab_ante {
    pub use crate::authority::ObserveTicket;
    pub use crate::contribution::Expected;
    pub use crate::observation::{
        BoundedDuration, Noticed, Observant, ObservationLevel, Retention,
    };
    pub use crate::solicitation::{Audience, Expiry, Lapse, Reason, Recipient, RoleName};
}

// The hinge stays at the root, between the two halves (A199): `Crystallization` and the `Consent` it requires, with
// the `Authority` that grants the tickets, the `Space`, the `Timestamp` and the refusals. Every name above is also
// re-exported at the root, as it always was: the halves name what each one is, they break no path.

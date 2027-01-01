//! The zone of ad hoc & ab ante (A222) — `spec/14-meeting.md`, `spec/15-agreement.md`.
//!
//! **The agreement is the zone**: it says why its members are there, what may pass between them, until when, and what
//! will be left. This crate gives the bytes of it and the judgement every member makes alone from those bytes.
//!
//! It reads **no clock** (`now` is given), **draws nothing** (keys and random values are given), opens no socket and
//! keeps nothing: the consumer stores.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod agreement;
mod gesture;
mod kept;
mod meeting;
mod text;
mod zone;

pub use agreement::{
    Agreement, Clear, ClosedBy, Ends, Host, Keep, Kind, Nature, Pass, Place, Reads, AGREEMENT_MAX,
    PLACES_MAX, RENEWAL_MAX,
};
pub use gesture::{
    Act, Gesture, Hand, Right, SignedGesture, ACTS_FOR_MAX, ADDRESS_MAX, GESTURE_MAX,
};
pub use kept::{connection_of, Kept, Return, ToKeep, BESIDE_MAX, KEPT_FOR, KEPT_SPEC, RETURN_MAX};
pub use meeting::{
    open_matter, seal_matter, Door, Draw, Guest, GuestNext, Heard, HostNext, Invitation, Offer,
    Seated, Side, Yes, FAILURES_MAX, HANDED_MAX, HEARD_MAX, MATTER, MEETING_SPEC, WAITING_MAX,
};
pub use zone::{Closed, Seat, Zone, GESTURES_MAX, GESTURES_OF_KEY_MAX, REVISIONS_MAX};

/// The wire identifier of the agreement and of its gestures (`"spec"`).
pub const ZONE_SPEC: &str = "ad-hoc-ab-ante-zone/1";

/// Why something of a zone is refused, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneRefusal {
    /// The bytes do not have the shape: the field named is missing, extra, of the wrong type, unknown, or contradicts
    /// another one.
    Malformed(&'static str),
    /// A gesture whose signature does not hold.
    Unsigned,
    /// It belongs to another zone.
    OtherZone,
    /// It bears on terms this device does not know: ask for them.
    UnknownTerms,
    /// One's own hand already accepted another text under this revision number, or a later revision.
    AlreadyAccepted,
    /// It would leave out somebody present, who entered since the terms it follows.
    LeavesOut,
    /// A key signed two texts under one number. Nothing more is believed from it.
    TwoTexts,
    /// The successor may not host yet: the host is still present, or it is not the successor.
    NotYet,
    /// Whoever shows no genuine key learns this, and nothing more.
    Refused,
    /// The invitation's deadline has passed, or three meetings failed.
    InvitationEnded,
    /// No place is left, or too many wait.
    SessionFull,
    /// This invitation already served on this device, or already opened a door here: a new one is needed.
    Spent,
    /// The digits differ, or a commitment does not hold: the meeting is over.
    NotRecognised,
    /// Both persons did not say yes yet.
    NotConfirmed,
    /// Neither side speaks what the other does.
    NoCommonBinding,
    /// This device holds no more revisions, gestures or live envelopes for this zone.
    Full,
    /// This envelope was already opened here: it is not read twice.
    Double,
    /// This envelope took too long to come: its deadline is before the latest hour seen here.
    TooOld,
    /// No agreement stands: nothing may pass.
    NotStanding,
    /// The zone is closed: nothing may pass.
    Closed,
    /// The right of the `sender` or of a `recipient` does not hold, or it is no member.
    Lapsed(&'static str),
    /// The agreement does not let it pass: `passes`, `recipient` or `solicitation` says where it stops.
    NotAllowed(&'static str),
}

impl core::fmt::Display for ZoneRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ZoneRefusal::Malformed(what) => write!(f, "zone refused: malformed {what}"),
            ZoneRefusal::Unsigned => f.write_str("gesture refused: its signature does not hold"),
            ZoneRefusal::OtherZone => f.write_str("refused: it belongs to another zone"),
            ZoneRefusal::UnknownTerms => f.write_str("refused: its terms are not known here"),
            ZoneRefusal::AlreadyAccepted => {
                f.write_str("not signed: another text, or a later revision, was accepted")
            }
            ZoneRefusal::LeavesOut => f.write_str("not signed: it would leave a member out"),
            ZoneRefusal::TwoTexts => f.write_str("key stopped: two texts under one number"),
            ZoneRefusal::NotYet => f.write_str("takeover refused: the host is still there"),
            ZoneRefusal::Refused => f.write_str("refused"),
            ZoneRefusal::InvitationEnded => f.write_str("refused: the invitation has ended"),
            ZoneRefusal::SessionFull => f.write_str("refused: no place is left"),
            ZoneRefusal::Spent => f.write_str("refused: this invitation already served here"),
            ZoneRefusal::NotRecognised => f.write_str("the meeting is over: not recognised"),
            ZoneRefusal::NotConfirmed => f.write_str("not yet: both sides did not confirm"),
            ZoneRefusal::NoCommonBinding => f.write_str("refused: no binding in common"),
            ZoneRefusal::Full => f.write_str("refused: too many revisions, gestures or envelopes"),
            ZoneRefusal::Double => f.write_str("refused: it was already opened here"),
            ZoneRefusal::TooOld => f.write_str("refused: it took too long to come"),
            ZoneRefusal::NotStanding => f.write_str("not sent: no agreement stands"),
            ZoneRefusal::Closed => f.write_str("not sent: the zone is closed"),
            ZoneRefusal::Lapsed(who) => write!(f, "not sent: the right of the {who} has lapsed"),
            ZoneRefusal::NotAllowed(where_) => write!(f, "not sent: not allowed ({where_})"),
        }
    }
}

impl std::error::Error for ZoneRefusal {}

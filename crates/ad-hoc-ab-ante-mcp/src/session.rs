//! Elicitation, and what it guards.
//!
//! **Mutating requires it; reading does not; attaching does.**
//!
//! This is not a stricter server by choice: *one does not read a collective space one does not yet
//! belong to.* A fresh session must attach before "read" has an object.
//!
//! > A prerequisite one cannot satisfy **stops**; a gesture one cannot perform **waits**.

use crate::transport::Tool;

/// A session's identifier, as the host gives it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionId(pub String);

/// What the client can do, observed **at connection time**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// The client can solicit the human.
    pub elicitation: bool,
}

/// A session already attached to a space, or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attachment {
    /// Already attached: there is something to read.
    Attached,
    /// Fresh: one must attach first, and that requires elicitation.
    Fresh,
}

/// What the binding refuses, and why.
///
/// It refuses **closed**: if an authorisation is not verifiable, it refuses — it does not write
/// elsewhere, does not degrade, does not silently retry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionRefusal {
    /// The gesture mutates and the client cannot solicit the human.
    MutationWithoutElicitation {
        /// The attempted gesture.
        gesture: Tool,
    },
    /// The session is fresh and the client cannot solicit the human.
    ///
    /// **Fails at connection time**, not at the first useful gesture.
    AttachmentImpossible,
}

impl core::fmt::Display for SessionRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SessionRefusal::MutationWithoutElicitation { gesture } => write!(
                f,
                "`{gesture:?}` refused: this gesture mutates and asks for consent, yet this \
                 client cannot solicit the human. Reading, for its part, stays open.",
            ),
            SessionRefusal::AttachmentImpossible => f.write_str(
                "attachment refused: this session is fresh and this client cannot solicit \
                 the human. One does not read a collective space one does not yet \
                 belong to — a prerequisite one cannot satisfy stops.",
            ),
        }
    }
}

impl std::error::Error for SessionRefusal {}

/// A session, and what it allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    id: SessionId,
    caps: Capabilities,
    attachment: Attachment,
}

impl Session {
    /// Opens a session.
    ///
    /// **Refuses at connection time** if the session is fresh and the client cannot elicit: a
    /// refusal at connection beats a refusal at the first useful gesture.
    pub fn open(
        id: SessionId,
        caps: Capabilities,
        attachment: Attachment,
    ) -> Result<Self, SessionRefusal> {
        if attachment == Attachment::Fresh && !caps.elicitation {
            return Err(SessionRefusal::AttachmentImpossible);
        }
        Ok(Self {
            id,
            caps,
            attachment,
        })
    }

    /// The identifier.
    pub const fn id(&self) -> &SessionId {
        &self.id
    }

    /// Checks that a gesture is allowed.
    ///
    /// Reading always passes; the three mutating gestures require elicitation.
    pub fn allows(&self, tool: Tool) -> Result<(), SessionRefusal> {
        if tool.mutates() && !self.caps.elicitation {
            return Err(SessionRefusal::MutationWithoutElicitation { gesture: tool });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn without_elicitation() -> Capabilities {
        Capabilities { elicitation: false }
    }
    fn with_elicitation() -> Capabilities {
        Capabilities { elicitation: true }
    }

    #[test]
    fn reading_does_not_require_elicitation() {
        let s = Session::open(
            SessionId("s".into()),
            without_elicitation(),
            Attachment::Attached,
        )
        .expect("an already attached session opens without elicitation");
        s.allows(Tool::Read).expect("reading stays open");
    }

    #[test]
    fn mutating_requires_it() {
        let s = Session::open(
            SessionId("s".into()),
            without_elicitation(),
            Attachment::Attached,
        )
        .unwrap();
        for geste in [Tool::Write, Tool::Decide, Tool::Deliberate] {
            let e = s.allows(geste).unwrap_err();
            assert!(
                matches!(e, SessionRefusal::MutationWithoutElicitation { .. }),
                "{e}"
            );
        }
    }

    #[test]
    fn attaching_requires_it_and_the_failure_is_at_connection() {
        let e = Session::open(
            SessionId("s".into()),
            without_elicitation(),
            Attachment::Fresh,
        )
        .unwrap_err();
        assert_eq!(e, SessionRefusal::AttachmentImpossible);
        assert!(e.to_string().contains("does not yet belong"), "{e}");
    }

    #[test]
    fn with_elicitation_everything_passes() {
        let s =
            Session::open(SessionId("s".into()), with_elicitation(), Attachment::Fresh).unwrap();
        for geste in [Tool::Read, Tool::Write, Tool::Decide, Tool::Deliberate] {
            s.allows(geste).unwrap();
        }
    }

    #[test]
    fn the_refusal_names_the_gesture_and_says_reading_stays_open() {
        let s = Session::open(
            SessionId("s".into()),
            without_elicitation(),
            Attachment::Attached,
        )
        .unwrap();
        let said = s.allows(Tool::Write).unwrap_err().to_string();
        assert!(said.contains("Write"), "{said}");
        assert!(said.contains("Reading, for its part, stays open"), "{said}");
    }
}

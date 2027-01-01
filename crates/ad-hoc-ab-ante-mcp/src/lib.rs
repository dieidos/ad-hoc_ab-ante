//! # The binding to an MCP server
//!
//! This crate is **a** binding, not the definition of the protocol: the core is used without it.
//!
//! It adds **no verb**, **no key**, and it stores nothing. What crosses fits in four fields —
//! session, author, content, space — and not one more.
//!
//! ## Three things it holds by the type
//!
//! - **Projection is *lossy*, and says so.** Seed, rank, digest, provenance and waypoints stay in
//!   the local journal; only the sentence and its space cross.
//! - **Mutating requires elicitation; reading does not; attaching does.** A fresh session must
//!   attach before "read" has an object.
//! - **Reading is the source of truth, and there is no second route.** An acceleration route was
//!   removed (A177): *what nothing traverses is not connected, it is filed away.*
//!
//! ## What it does not do
//!
//! No transport, no executor, no background task. The consumer wraps its own client: the three
//! products already have one, and forcing ours on them would break the browser target as surely as
//! the mobile one.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]

mod projection;
mod rule_status;
mod session;
mod transport;

pub use projection::{project, Outgoing, ProjectionRefusal};
pub use rule_status::{
    read_rule_status, RuleReading, RuleStatus, StatusDisagreement, StatusEmission,
};
pub use session::{Attachment, Capabilities, Session, SessionId, SessionRefusal};
pub use transport::{AsyncTransport, Tool, Transport};

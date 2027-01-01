//! The transport — which this crate **does not own**.
//!
//! The consumer wraps its own client as it sees fit. [`Transport`] is **synchronous** and
//! [`AsyncTransport`] is awaited (A196); neither imposes an executor, no `Send + Sync` bound propagates
//! back to the stores, and the browser target stays simple.

use crate::projection::Outgoing;

/// The four public tools — and nothing else.
///
/// *Any other route is an accelerator, never a source.*
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    /// Read the shared board. **Source of truth and fallback.**
    Read,
    /// Write a contribution.
    Write,
    /// Ask for a verdict.
    Decide,
    /// Conduct a deliberation.
    Deliberate,
}

impl Tool {
    /// True if this gesture **mutates** — and therefore requires the elicitation capability.
    ///
    /// Reading is not one of them: *a stale read is corrected by the next one; a stale write stays
    /// where it fell. And a suspended read denies a diagnosis at the very moment one is looking for
    /// why the line was cut.*
    pub const fn mutates(self) -> bool {
        matches!(self, Tool::Write | Tool::Decide | Tool::Deliberate)
    }
}

/// What the consumer plugs in place of an HTTP client.
pub trait Transport {
    /// The consumer's own client error — never mixed with protocol refusals.
    type Error;

    /// Calls a tool.
    fn call(&self, tool: Tool, payload: &Outgoing) -> Result<String, Self::Error>;
}

/// The same transport, **awaited** (A196) — for a consumer whose client is asynchronous: a phone, a post, a
/// browser's `fetch`. It imposes no executor and no `Send` bound: the consumer's future is its own, and the
/// synchronous [`Transport`] stays for whoever has no event loop.
pub trait AsyncTransport {
    /// The consumer's own client error — never mixed with protocol refusals.
    type Error;

    /// Calls a tool, and is awaited.
    fn call(
        &self,
        tool: Tool,
        payload: &Outgoing,
    ) -> impl core::future::Future<Output = Result<String, Self::Error>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    // A196 — the awaited transport is driven by any executor; here, by hand, since the crate carries none.
    #[test]
    fn the_awaited_transport_answers_what_the_tool_was_asked() {
        use core::future::Future;
        use core::pin::pin;
        use core::task::{Context, Poll, Waker};
        use std::sync::Arc;
        use std::task::Wake;

        struct Echo;
        impl AsyncTransport for Echo {
            type Error = ();
            async fn call(&self, tool: Tool, payload: &Outgoing) -> Result<String, ()> {
                Ok(format!("{tool:?}:{}", payload.content))
            }
        }
        struct Nobody;
        impl Wake for Nobody {
            fn wake(self: Arc<Self>) {}
        }
        let waker = Waker::from(Arc::new(Nobody));
        let out = Outgoing {
            session_id: "s".into(),
            author: "a".into(),
            content: "one".into(),
            space: "test.thing".into(),
        };
        let mut fut = pin!(Echo.call(Tool::Write, &out));
        assert_eq!(
            fut.as_mut().poll(&mut Context::from_waker(&waker)),
            Poll::Ready(Ok("Write:one".to_string()))
        );
    }

    #[test]
    fn reading_does_not_mutate_the_other_three_do() {
        assert!(!Tool::Read.mutates());
        assert!(Tool::Write.mutates());
        assert!(Tool::Decide.mutates());
        assert!(Tool::Deliberate.mutates());
    }
}

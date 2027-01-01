//! A decision has no path to a recipient.
//! `Audience::Addressed` is `#[non_exhaustive]`: outside the crate, it does not build.
use ad_hoc_ab_ante_core::{
    Actor, Audience, Enumerable, Expected, Expiry, Lapse, Reason, Recipient, Timestamp,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaited { Opinion }
impl Enumerable for Awaited { fn all() -> &'static [Self] { &[Awaited::Opinion] } }
impl Expected for Awaited {}

fn main() {
    let _a: Audience<Awaited> = Audience::Addressed {
        recipient: Recipient::Person(Actor("quelqu-un".into())),
        expiry: Expiry { deadline: Timestamp::from_raw(1), lapse: Lapse::Remind },
        reason: Reason("parce que".into()),
        expected: Awaited::Opinion,
    };
}

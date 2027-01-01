//! Nothing crosses without the consented crystallization, nor without a session entitled to write.
//! The old form — a session as a string and a space as a string — **no longer compiles**: it is not
//! forbidden, it is inexpressible (A178).
use ad_hoc_ab_ante_core::{Actor, Authority, Journal, Provenance, Resolution, Seed, Space, Utterance};
use ad_hoc_ab_ante_mcp::project;

struct InClear;
impl Utterance<String> for InClear {
    fn say(&self, p: &String) -> String {
        p.clone()
    }
}

fn main() {
    let mut j: Journal<String> = Journal::new(Space::parse("test.thing"));
    let e = j.record(
        Authority::InProcess.ticket(&Resolution::fresh()).unwrap(),
        Actor("moi".into()),
        None,
        Provenance::ByHand,
        Seed(1),
        "a sentence".into(),
    );
    let _ = project("s", "test.thing", &e, &InClear);
}

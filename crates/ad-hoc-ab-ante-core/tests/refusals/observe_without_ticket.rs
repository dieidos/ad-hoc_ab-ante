//! An observant is not made by hand: a look ticket is needed, and only an authority strikes one.
//! The fields are private: outside the crate, `Observant { .. }` does not build.
use ad_hoc_ab_ante_core::{Authority, Observant, ObservationLevel, Retention};

fn main() {
    let _o = Observant {
        level: ObservationLevel::Shadow,
        retention: Retention::None,
        granted_by: Authority::InProcess,
    };
}

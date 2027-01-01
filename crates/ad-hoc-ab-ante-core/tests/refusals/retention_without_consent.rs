//! A lasting retention is not written by hand: its content is private.
use ad_hoc_ab_ante_core::{BoundedDuration, Retention};

fn main() {
    let _r = Retention::For(BoundedDuration(30));
}

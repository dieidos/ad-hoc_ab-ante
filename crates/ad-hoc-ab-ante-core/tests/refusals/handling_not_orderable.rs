//! The protocol carries the regime, never a rank.
use ad_hoc_ab_ante_core::Handling;

fn main() {
    let a = Handling::default();
    let b = Handling {
        side_by_side: true,
        ..Default::default()
    };
    let _ = a < b;
}

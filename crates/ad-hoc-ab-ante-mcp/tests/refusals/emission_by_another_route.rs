//! Making a status emission **without going through `new`**.
//!
//! The field is private: there exists no second route to `ab-ante.rule:*`. That is what turns a
//! writing discipline into a property — *an instruction is circumvented by writing beside it; a
//! route is not.*

use ad_hoc_ab_ante_mcp::{Outgoing, StatusEmission};

fn main() {
    let _ = StatusEmission(Outgoing {
        session_id: "s".into(),
        author: "moi".into(),
        content: "une règle que je n'ai pas établie".into(),
        space: "ab-ante.rule:reinforced".into(),
    });
}

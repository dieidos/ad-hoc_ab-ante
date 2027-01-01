//! The browser module's own source, taken as it is, without what ties it to JavaScript: its attributes and its error.
//! One source, two targets: nothing is written twice, and a change over there is a change here.

use std::{env, fs, path::Path};

fn main() {
    let out = env::var("OUT_DIR").expect("cargo gives it");
    for name in ["zone.rs", "envelope.rs"] {
        let from = Path::new("../ad-hoc-ab-ante-wasm/src").join(name);
        println!("cargo:rerun-if-changed={}", from.display());
        let text = fs::read_to_string(&from).expect("the browser module's source");
        let mut kept = String::new();
        for line in text.lines() {
            let bare = line.trim_start();
            if bare.starts_with("//!") || bare.starts_with("#[wasm_bindgen") {
                continue;
            }
            if bare == "use wasm_bindgen::prelude::*;" {
                kept.push_str("use crate::JsError;\n");
                continue;
            }
            kept.push_str(line);
            kept.push('\n');
        }
        let code = kept.lines().filter(|l| !l.trim_start().starts_with("//"));
        assert!(
            !code.into_iter().any(|l| l.contains("wasm_bindgen")),
            "{name}: something of JavaScript stays"
        );
        fs::write(Path::new(&out).join(name), kept).expect("written");
    }
}

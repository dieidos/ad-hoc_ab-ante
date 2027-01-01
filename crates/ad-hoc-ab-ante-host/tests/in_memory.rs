//! The rules of chapter 18, over [`MemoryStore`].

#[macro_use]
mod rules;

use ad_hoc_ab_ante_host::{MemoryStore, Store};
use std::sync::Arc;

fn new_store() -> Arc<dyn Store> {
    Arc::new(MemoryStore::new())
}

every_rule!();

//! What a [`crate::Host`] keeps, and the transaction it keeps it in.

use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

/// The store, or the application, did not answer: nothing was recorded, and nothing leaves (H8, H13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unavailable;

impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the store or the application did not answer")
    }
}

impl std::error::Error for Unavailable {}

/// What a transaction reads and writes: keys are texts, values are JSON values.
pub trait Kept {
    /// The value under this key.
    fn get(&self, table: &str, key: &str) -> Result<Option<Value>, Unavailable>;
    /// Writes the value under this key, in place of the former one.
    fn put(&mut self, table: &str, key: &str, value: &Value) -> Result<(), Unavailable>;
    /// Erases this key, there or not.
    fn erase(&mut self, table: &str, key: &str) -> Result<(), Unavailable>;
    /// The keys that begin with `start`, ascending, and their values.
    fn all(&self, table: &str, start: &str) -> Result<Vec<(String, Value)>, Unavailable>;
}

/// Where a host keeps what it knows.
pub trait Store: Send + Sync {
    /// Runs `work` in a transaction nobody else enters meanwhile. When `work` gives `true`, everything it wrote is kept;
    /// otherwise, nothing. An error says that nothing was kept.
    fn open(&self, work: &mut dyn FnMut(&mut dyn Kept) -> bool) -> Result<(), Unavailable>;
}

/// Keeps nothing across a stop.
#[derive(Default)]
pub struct MemoryStore(Mutex<Rows>);

#[derive(Default, Clone)]
struct Rows(BTreeMap<(String, String), String>);

impl MemoryStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Store for MemoryStore {
    fn open(&self, work: &mut dyn FnMut(&mut dyn Kept) -> bool) -> Result<(), Unavailable> {
        // The work is done on a copy, so a panic in it leaves what was kept as it was.
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut rows = kept.clone();
        if work(&mut rows) {
            *kept = rows;
        }
        Ok(())
    }
}

impl Kept for Rows {
    fn get(&self, table: &str, key: &str) -> Result<Option<Value>, Unavailable> {
        let found = self.0.get(&(table.to_owned(), key.to_owned()));
        found.map(|v| read(v)).transpose()
    }

    fn put(&mut self, table: &str, key: &str, value: &Value) -> Result<(), Unavailable> {
        self.0
            .insert((table.to_owned(), key.to_owned()), value.to_string());
        Ok(())
    }

    fn erase(&mut self, table: &str, key: &str) -> Result<(), Unavailable> {
        self.0.remove(&(table.to_owned(), key.to_owned()));
        Ok(())
    }

    fn all(&self, table: &str, start: &str) -> Result<Vec<(String, Value)>, Unavailable> {
        self.0
            .range((table.to_owned(), start.to_owned())..)
            .take_while(|((t, k), _)| t == table && k.starts_with(start))
            .map(|((_, k), v)| Ok((k.clone(), read(v)?)))
            .collect()
    }
}

fn read(text: &str) -> Result<Value, Unavailable> {
    serde_json::from_str(text).map_err(|_| Unavailable)
}

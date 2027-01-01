//! A store in one file, for the host of the ad hoc & ab ante protocol (`ad-hoc-ab-ante-host`).
//!
//! Apart from it, because it compiles SQLite: that needs a C compiler, and a newer Rust than the rest of the protocol.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use ad_hoc_ab_ante_host::{Kept, Store, Unavailable};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::Value;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

fn silent<E>(_: E) -> Unavailable {
    Unavailable
}

/// One file. What it holds survives a stop, and with it the tickets. What is erased is overwritten in it. Make the
/// file's folder readable by its owner alone: this does not do it.
///
/// The file is the one the Python and TypeScript hosts write: what one kept, another goes on with, once the first has
/// stopped.
pub struct SqliteStore(Mutex<Connection>);

impl SqliteStore {
    /// Opens the file, or makes it. `wait` is how long to wait for another program that writes in it.
    pub fn open_file(path: impl AsRef<Path>, wait: Duration) -> Result<Self, Unavailable> {
        let db = Connection::open(path).map_err(silent)?;
        db.busy_timeout(wait).map_err(silent)?;
        db.execute_batch(
            "PRAGMA secure_delete = ON;
             CREATE TABLE IF NOT EXISTS kept (t TEXT, k TEXT, v TEXT NOT NULL, PRIMARY KEY (t, k));",
        ).map_err(silent)?;
        Ok(Self(Mutex::new(db)))
    }
}

impl Store for SqliteStore {
    fn open(&self, work: &mut dyn FnMut(&mut dyn Kept) -> bool) -> Result<(), Unavailable> {
        let mut db = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Dropped before `commit`, or when `commit` is refused, a transaction is undone.
        let mut rows = Rows(
            db.transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(silent)?,
        );
        if work(&mut rows) {
            rows.0.commit().map_err(silent)?;
        }
        Ok(())
    }
}

struct Rows<'a>(Transaction<'a>);

impl Kept for Rows<'_> {
    fn get(&self, table: &str, key: &str) -> Result<Option<Value>, Unavailable> {
        let mut asked = self
            .0
            .prepare_cached("SELECT v FROM kept WHERE t = ? AND k = ?")
            .map_err(silent)?;
        let found: Option<String> = asked
            .query_row(params![table, key], |row| row.get(0))
            .optional()
            .map_err(silent)?;
        found.map(|v| read(&v)).transpose()
    }

    fn put(&mut self, table: &str, key: &str, value: &Value) -> Result<(), Unavailable> {
        self.0
            .prepare_cached("INSERT OR REPLACE INTO kept VALUES (?, ?, ?)")
            .map_err(silent)?
            .execute(params![table, key, value.to_string()])
            .map_err(silent)?;
        Ok(())
    }

    fn erase(&mut self, table: &str, key: &str) -> Result<(), Unavailable> {
        self.0
            .prepare_cached("DELETE FROM kept WHERE t = ? AND k = ?")
            .map_err(silent)?
            .execute(params![table, key])
            .map_err(silent)?;
        Ok(())
    }

    fn all(&self, table: &str, start: &str) -> Result<Vec<(String, Value)>, Unavailable> {
        let mut asked = self
            .0
            .prepare_cached("SELECT k, v FROM kept WHERE t = ? AND k >= ? AND k < ? ORDER BY k")
            .map_err(silent)?;
        let rows = asked
            .query_map(params![table, start, format!("{start}\u{10ffff}")], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(silent)?;
        rows.map(|row| {
            let (key, value) = row.map_err(silent)?;
            Ok((key, read(&value)?))
        })
        .collect()
    }
}

fn read(text: &str) -> Result<Value, Unavailable> {
    serde_json::from_str(text).map_err(silent)
}

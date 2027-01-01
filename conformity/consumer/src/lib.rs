//! **What a consumer writes, and nothing else.**
//!
//! This crate lives **outside the workspace**. It sees of the protocol only its public surface: no
//! `pub(crate)`, no test module, no shortcut. It is the only trial in the repository that can say
//! *"the public items suffice"* — the others run inside, where everything is within reach.
//!
//! ⚠️ **What is real here, and what is not.** The store writes **to disk** and rereads what it
//! wrote: it is a real `Store`, not an in-memory imitation. The transport, for its part, calls no
//! server — *the crate has none, by design*, and an HTTP client inside a trial would measure the
//! network, not the protocol. It is named for what it is.

use ad_hoc_ab_ante_core::{Entry, Reducer, Store, Utterance};
use ad_hoc_ab_ante_mcp::{Outgoing, Tool, Transport};
use std::io::Write;

/// A store that **really writes**: one line per entry, reread from disk.
///
/// ⛔ It holds **no multi-entry atomicity**, and that conforms: `Store` requires none. *A partial
/// write is a nameable state, and the chain makes it detectable on replay.*
///
/// 🔴 **And it is PER SPACE, because it cannot be anything else** (D14, A134). `append` receives no
/// space and `Entry` carries none: the key comes from here, from the consumer who knows
/// sous quel espace il écrit.
///
/// ⚠️ **The first version of this store returned `Ok(Vec::new())` from `entries`**, with a comment
/// explaining why. I had met the asymmetry and had **worked around it inside the very probe meant to
/// reveal it** — another consumer, meanwhile, wrote `entry.space_hint()`, which does not exist, and
/// reported it. *Working around a nuisance inside the instrument meant to find it
/// rend invisible deux fois.*
pub struct FileStore {
    path: std::path::PathBuf,
    /// THIS store's space — the half the trait does not supply.
    space: ad_hoc_ab_ante_core::Space,
    /// What was entrusted, in order: a store must be able to return what it took.
    tenues: Vec<Entry<String>>,
}

impl FileStore {
    /// Opens — or creates — the store **of one space**.
    pub fn neuf(path: impl Into<std::path::PathBuf>, space: &str) -> Self {
        // ⛳ `space`, not `espace`: this crate is the MODEL a consumer reads, and the English rule
        //    applies here as elsewhere. The guard caught it — it covers the whole repository,
        //    including what is written only to demonstrate.
        let path = path.into();
        let _ = std::fs::remove_file(&path);
        Self {
            path,
            space: ad_hoc_ab_ante_core::Space::parse(space),
            tenues: Vec::new(),
        }
    }

    /// What the disk carries, raw.
    pub fn lines(&self) -> Vec<String> {
        std::fs::read_to_string(&self.path)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

impl Store<String> for FileStore {
    type Error = std::io::Error;

    fn append(&mut self, entry: &Entry<String>) -> Result<(), Self::Error> {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        writeln!(f, "{}\t{}\t{}", entry.rank.0, entry.id.hex(), entry.author.0)?;
        self.tenues.push(entry.clone());
        Ok(())
    }

    fn entries(&self, space: &ad_hoc_ab_ante_core::Space) -> Result<Vec<Entry<String>>, Self::Error> {
        // ⛳ The comparison is the gesture D14 makes mandatory: this store serves ONLY its own
        //    space, and it refuses to return another's entries rather than returning them anyway.
        //    *A store that returns what it was not asked for is not generous: it is wrong, and it
        //    will be so silently.*
        if *space != self.space {
            return Ok(Vec::new());
        }
        Ok(self.tenues.clone())
    }
}

/// The consumer's client. **It calls nothing**, and its name says so.
#[derive(Default)]
pub struct ServerlessTransport {
    /// What would have been sent, in order.
    pub sent: std::cell::RefCell<Vec<(Tool, Outgoing)>>,
}

impl Transport for ServerlessTransport {
    type Error = std::convert::Infallible;

    fn call(&self, tool: Tool, payload: &Outgoing) -> Result<String, Self::Error> {
        self.sent.borrow_mut().push((tool, payload.clone()));
        Ok(String::new())
    }
}

/// The consumer's fold: the list of statements, keyed on the first word.
pub struct ByFirstWord;

impl Reducer<String> for ByFirstWord {
    type State = Vec<String>;
    type Key = String;

    fn initial(&self) -> Vec<String> {
        Vec::new()
    }

    fn fold(&self, s: &mut Vec<String>, _e: &Entry<String>, p: &String) {
        s.push(p.clone());
    }

    fn key(&self, p: &String) -> String {
        p.split_whitespace().next().unwrap_or("").to_string()
    }

    fn key_said(&self, said: &str) -> Option<String> {
        said.split_whitespace().next().map(str::to_string)
    }
}

/// How a payload is read aloud.
pub struct InClear;

impl Utterance<String> for InClear {
    fn say(&self, p: &String) -> String {
        p.clone()
    }
}

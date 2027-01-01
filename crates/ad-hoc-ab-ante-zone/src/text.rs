//! One content, one text: the small strict reader and writer every document of a zone shares.

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::ZoneRefusal;

/// The last integer every language of the ports holds exactly.
pub(crate) const INTEGER_MAX: u64 = (1 << 53) - 1;

pub(crate) const fn malformed(what: &'static str) -> ZoneRefusal {
    ZoneRefusal::Malformed(what)
}

pub(crate) fn js(s: &str) -> String {
    Value::from(s).to_string()
}

pub(crate) fn opt(s: &Option<String>) -> String {
    s.as_deref().map_or("null".to_string(), js)
}

/// `[a,b]`, each value written by `one`.
pub(crate) fn list<T>(values: &[T], one: impl Fn(&T) -> String) -> String {
    let all: Vec<String> = values.iter().map(one).collect();
    format!("[{}]", all.join(","))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Lowercase hexadecimal of `N` bytes, the one spelling.
pub(crate) fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let lower = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if text.len() != N * 2 || !text.bytes().all(lower) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// SHA-256 of a label found nowhere else, a line feed, and a text.
pub(crate) fn fingerprint(label: &str, text: &str) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(label.as_bytes());
    hash.update(b"\n");
    hash.update(text.as_bytes());
    hash.finalize().into()
}

/// A role or a code: an ASCII letter or digit, then visible ASCII, 64 characters at most.
pub(crate) fn is_name(s: &str) -> bool {
    s.len() <= 64
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes().all(|b| b.is_ascii_graphic())
}

/// A character that shows nothing, or turns around what is shown. The two joiners (U+200C, U+200D) stay: Persian and
/// many emoji are written with them.
fn hides(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}

/// A text a person reads: 1 to `longest` bytes, no control character, and nothing that hides.
pub(crate) fn is_free(s: &str, longest: usize) -> bool {
    (1..=longest).contains(&s.len()) && !s.chars().any(|c| c.is_control() || hides(c))
}

/// A set on the wire is strictly ascending by code point: one set, one text.
pub(crate) fn ascending<T: Ord>(values: &[T]) -> bool {
    values.windows(2).all(|two| two[0] < two[1])
}

/// The JSON value of a text within its bound, the bound looked at before anything is parsed.
pub(crate) fn parsed(text: &str, longest: usize) -> Result<Value, ZoneRefusal> {
    if text.len() > longest {
        return Err(malformed("size"));
    }
    serde_json::from_str(text).map_err(|_| malformed("wire"))
}

/// An object holding exactly the keys wanted.
pub(crate) struct Obj<'a>(&'a Map<String, Value>);

impl<'a> Obj<'a> {
    pub(crate) fn of(
        v: &'a Value,
        wanted: &[&str],
        what: &'static str,
    ) -> Result<Obj<'a>, ZoneRefusal> {
        v.as_object()
            .filter(|o| o.len() == wanted.len() && wanted.iter().all(|k| o.contains_key(*k)))
            .map(Obj)
            .ok_or(malformed(what))
    }

    pub(crate) fn get(&self, k: &str) -> &'a Value {
        &self.0[k]
    }

    pub(crate) fn word(&self, k: &'static str) -> Result<&'a str, ZoneRefusal> {
        self.0[k].as_str().ok_or(malformed(k))
    }

    pub(crate) fn name(&self, k: &'static str) -> Result<String, ZoneRefusal> {
        self.word(k)
            .ok()
            .filter(|s| is_name(s))
            .map(str::to_string)
            .ok_or(malformed(k))
    }

    pub(crate) fn free(&self, k: &'static str, longest: usize) -> Result<String, ZoneRefusal> {
        self.word(k)
            .ok()
            .filter(|s| is_free(s, longest))
            .map(str::to_string)
            .ok_or(malformed(k))
    }

    /// `null`, or what `read` gives.
    pub(crate) fn or_null<T>(
        &self,
        k: &'static str,
        read: impl Fn(&Self) -> Result<T, ZoneRefusal>,
    ) -> Result<Option<T>, ZoneRefusal> {
        if self.0[k].is_null() {
            Ok(None)
        } else {
            read(self).map(Some)
        }
    }

    pub(crate) fn number(&self, k: &'static str, most: u64) -> Result<u64, ZoneRefusal> {
        self.0[k]
            .as_u64()
            .filter(|n| *n <= most)
            .ok_or(malformed(k))
    }

    pub(crate) fn hex<const N: usize>(&self, k: &'static str) -> Result<[u8; N], ZoneRefusal> {
        self.word(k).ok().and_then(unhex).ok_or(malformed(k))
    }

    pub(crate) fn list<T>(
        &self,
        k: &'static str,
        one: impl Fn(&'a Value) -> Result<T, ZoneRefusal>,
    ) -> Result<Vec<T>, ZoneRefusal> {
        self.0[k]
            .as_array()
            .ok_or(malformed(k))?
            .iter()
            .map(one)
            .collect()
    }

    /// A set of texts, each accepted by `held`, strictly ascending.
    pub(crate) fn set(
        &self,
        k: &'static str,
        held: impl Fn(&str) -> bool,
    ) -> Result<Vec<String>, ZoneRefusal> {
        let all = self.list(k, |v| {
            v.as_str()
                .filter(|s| held(s))
                .map(str::to_string)
                .ok_or(malformed(k))
        })?;
        ascending(&all).then_some(all).ok_or(malformed(k))
    }
}

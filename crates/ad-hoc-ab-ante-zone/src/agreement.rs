//! The agreement (chapter 15): what several participants settle together, beforehand.

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_envelope::{exchange_key_holds, signing_key_holds};
use ad_hoc_ab_ante_http::Link;
use serde_json::Value;

use crate::text::{
    ascending, fingerprint, hex, is_free, is_name, js, list, malformed, opt, parsed, Obj,
    INTEGER_MAX,
};
use crate::{ZoneRefusal, ZONE_SPEC};

/// The longest agreement, in UTF-8 bytes.
pub const AGREEMENT_MAX: usize = 32_000;
/// The longest a right holds without being renewed: 31 days, in seconds.
pub const RENEWAL_MAX: u64 = 2_678_400;
/// The most places one role has.
pub const PLACES_MAX: u64 = 64;
/// The longest text a person reads in an agreement, in UTF-8 bytes.
const TEXT_MAX: usize = 256;
/// The most entries of any list of an agreement.
const LIST_MAX: usize = 64;

/// A closed list of words, written and read by the same table.
macro_rules! words {
    ($name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        impl $name {
            /// The word on the wire.
            pub const fn word(self) -> &'static str {
                match self { $($name::$variant => $word),+ }
            }

            /// The value of a word of the wire, or nothing when the word is not in the list.
            pub fn of_word(word: &str) -> Option<Self> {
                match word { $($word => Some($name::$variant),)+ _ => None }
            }
        }
    };
}

/// **Who agrees** in a place. A person's own device computes and sends for them: that is still a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Nature {
    /// A person says yes.
    Person,
    /// A program accepts and renews by itself, within its mandate.
    Program,
    /// Either.
    Any,
}

words!(Nature { Person = "person", Program = "program", Any = "any" });

/// A kind of message of the HTTP binding (chapter 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// It knocks and carries nothing.
    Notice,
    /// A question, addressed.
    Solicitation,
    /// What crossed to the collective.
    Statement,
    /// An answer.
    Reply,
    /// What was observed.
    Observation,
    /// A raised hand.
    Ask,
}

words!(Kind { Notice = "notice", Solicitation = "solicitation", Statement = "statement", Reply = "reply", Observation = "observation", Ask = "ask" });

/// Who may close the zone alone, before its deadline. **There is no default**: the agreement says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClosedBy {
    /// Any member.
    Any,
    /// The host only, and the successor once it took over.
    Host,
    /// More than half of the members.
    Majority,
}

words!(ClosedBy { Any = "any", Host = "host", Majority = "majority" });

/// What the host can read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Clear {
    /// Nothing: the matter is sealed between the others.
    Nothing,
    /// The codes, never the sentences.
    Codes,
    /// Everything.
    Everything,
}

words!(Clear { Nothing = "nothing", Codes = "codes", Everything = "everything" });

/// Who hosts: its keys for this zone, its role, and the role that may take over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    /// Its Ed25519 public key, for this zone only.
    pub key: [u8; 32],
    /// Its X25519 public key, for this zone only.
    pub exchange: [u8; 32],
    /// Its role, which has a single place.
    pub role: String,
    /// The role that takes over if the host vanishes: a single place too, or none.
    pub successor: Option<String>,
}

/// A role: how many hold it, who may, and whether the zone needs it. **No key**: keys enter with the acceptances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The role's name.
    pub role: String,
    /// How many may hold it, 1 to [`PLACES_MAX`].
    pub places: u64,
    /// Who agrees in it.
    pub nature: Nature,
    /// Whether the agreement stands without it.
    pub needed: bool,
}

/// One thing that may pass. **What is not listed does not pass.** It opens a possibility: it never replaces the yes of
/// the person concerned for one content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pass {
    /// The role that sends.
    pub from: String,
    /// The roles that receive.
    pub to: Vec<String>,
    /// The kind of message.
    pub kind: Kind,
    /// The spaces it may bear on.
    pub spaces: Vec<String>,
    /// The codes it may carry.
    pub codes: Vec<String>,
    /// How it may use an earlier message; empty, it mentions nothing.
    pub mentions: Vec<Link>,
}

/// What a late arrival sees. The past also needs a new yes from each of its authors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reads {
    /// What comes after them.
    After,
    /// The state as it is when they arrive.
    State,
    /// What was said from this instant.
    Since(Timestamp),
}

/// How the zone ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ends {
    /// The safety deadline, always there.
    pub deadline: Timestamp,
    /// The event that closes it sooner, in words a person reads.
    pub event: Option<String>,
    /// Who may close it sooner.
    pub closed_by: ClosedBy,
}

/// Something that stays after the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keep {
    /// What stays.
    pub what: String,
    /// The role that holds it.
    pub by: String,
    /// For what use.
    pub purpose: String,
    /// Until when. **`None` means no end date**, and the person sees it said so before their yes.
    pub until: Option<Timestamp>,
}

/// One revision of the terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agreement {
    /// The zone's identifier: 16 random bytes that never serve again.
    pub zone: [u8; 16],
    /// 1 for the first; then a greater number each time, not always the next one: when two revisions cross, a third
    /// settles them.
    pub revision: u64,
    /// The fingerprint of the revision this one follows; none for the first.
    pub follows: Option<[u8; 32]>,
    /// One sentence a person can read aloud.
    pub purpose: String,
    /// Who hosts.
    pub host: Host,
    /// The roles, ascending.
    pub members: Vec<Place>,
    /// The spaces used here.
    pub spaces: Vec<String>,
    /// What may pass. The rank of an entry names a right: `send:0`, `receive:0`.
    pub passes: Vec<Pass>,
    /// Who else may receive it; empty, nobody.
    pub onward: Vec<String>,
    /// What a late arrival sees.
    pub reads: Reads,
    /// How long a right holds without being renewed, in seconds.
    pub renewal: u64,
    /// How it ends.
    pub ends: Ends,
    /// The roles whose departure ends the zone.
    pub ends_without: Vec<String>,
    /// What stays; empty, nothing.
    pub keeps: Vec<Keep>,
    /// What the host can read.
    pub clear: Clear,
    /// Whether a later meeting may cite this agreement. Unwritten when it may not.
    pub again: bool,
    /// The fingerprint of the last agreement of a zone that is over, in a first revision only. Unwritten when there is none.
    /// **It proves nothing about who invites** ([`Agreement::is_cited_by`]).
    pub cites: Option<[u8; 32]>,
}

fn within(new: &[String], old: &[String]) -> bool {
    new.iter().all(|x| old.contains(x))
}

impl Pass {
    /// Whether this entry lets nothing pass that `other` does not, whoever sends.
    pub(crate) fn within(&self, other: &Pass) -> bool {
        self.kind == other.kind
            && within(&self.to, &other.to)
            && within(&self.spaces, &other.spaces)
            && within(&self.codes, &other.codes)
            && self.mentions.iter().all(|l| other.mentions.contains(l))
    }
}

fn seconds(t: &Timestamp) -> u64 {
    t.raw()
}

fn wordlist<T>(
    o: &Obj<'_>,
    k: &'static str,
    of: impl Fn(&str) -> Option<T>,
) -> Result<Vec<T>, ZoneRefusal> {
    o.list(k, |v| v.as_str().and_then(&of).ok_or(malformed(k)))
}

impl Agreement {
    /// The agreement on the wire: one JSON object, its keys in a fixed order. It refuses what its reader refuses, by
    /// the same name, and writes nothing.
    pub fn to_wire(&self) -> Result<String, ZoneRefusal> {
        let text = self.written();
        Agreement::from_wire(&text)?;
        Ok(text)
    }

    /// The fingerprint two people compare: SHA-256 of `ad-hoc-ab-ante agreement v1`, a line feed, and the text.
    pub fn fingerprint(&self) -> Result<[u8; 32], ZoneRefusal> {
        Ok(fingerprint("ad-hoc-ab-ante agreement v1", &self.to_wire()?))
    }

    /// The place of a role.
    pub fn place(&self, role: &str) -> Option<&Place> {
        self.members.iter().find(|p| p.role == role)
    }

    fn written(&self) -> String {
        let names = |all: &[String]| list(all, |s| js(s));
        let members = list(&self.members, |p| {
            format!(
                r#"{{"role":{},"places":{},"nature":"{}","needed":{}}}"#,
                js(&p.role),
                p.places,
                p.nature.word(),
                p.needed
            )
        });
        let passes = list(&self.passes, |p| {
            format!(
                r#"{{"from":{},"to":{},"kind":"{}","spaces":{},"codes":{},"mentions":{}}}"#,
                js(&p.from),
                names(&p.to),
                p.kind.word(),
                names(&p.spaces),
                names(&p.codes),
                list(&p.mentions, |l| js(l.word()))
            )
        });
        let keeps = list(&self.keeps, |k| {
            format!(
                r#"{{"what":{},"by":{},"use":{},"until":{}}}"#,
                js(&k.what),
                js(&k.by),
                js(&k.purpose),
                k.until
                    .as_ref()
                    .map_or("null".to_string(), |t| seconds(t).to_string())
            )
        });
        let reads = match &self.reads {
            Reads::After => r#""after""#.to_string(),
            Reads::State => r#""state""#.to_string(),
            Reads::Since(t) => format!(r#"{{"since":{}}}"#, seconds(t)),
        };
        format!(
            r#"{{"spec":"{ZONE_SPEC}","zone":"{}","revision":{},"follows":{},"purpose":{},"host":{{"key":"{}","exchange":"{}","role":{},"successor":{}}},"members":{members},"spaces":{},"passes":{passes},"onward":{},"reads":{reads},"renewal":{},"ends":{{"deadline":{},"event":{},"closed_by":"{}"}},"ends_without":{},"keeps":{keeps},"clear":"{}"{}{}}}"#,
            hex(&self.zone),
            self.revision,
            self.follows
                .map_or("null".to_string(), |f| format!(r#""{}""#, hex(&f))),
            js(&self.purpose),
            hex(&self.host.key),
            hex(&self.host.exchange),
            js(&self.host.role),
            opt(&self.host.successor),
            names(&self.spaces),
            names(&self.onward),
            self.renewal,
            seconds(&self.ends.deadline),
            opt(&self.ends.event),
            self.ends.closed_by.word(),
            names(&self.ends_without),
            self.clear.word(),
            if self.again { r#","again":true"# } else { "" },
            self.cites
                .map_or(String::new(), |f| format!(r#","cites":"{}""#, hex(&f))),
        )
    }

    /// Reads an agreement, strictly: a field left out, a word unknown, a list out of order, a role nobody holds is
    /// refused by its name. One agreement has one text.
    pub fn from_wire(text: &str) -> Result<Agreement, ZoneRefusal> {
        let read = Agreement::of_value(&parsed(text, AGREEMENT_MAX)?)?;
        if read.written() == text {
            Ok(read)
        } else {
            Err(malformed("wire form"))
        }
    }

    pub(crate) fn of_value(v: &Value) -> Result<Agreement, ZoneRefusal> {
        const KEYS: [&str; 16] = [
            "spec",
            "zone",
            "revision",
            "follows",
            "purpose",
            "host",
            "members",
            "spaces",
            "passes",
            "onward",
            "reads",
            "renewal",
            "ends",
            "ends_without",
            "keeps",
            "clear",
        ];
        // The two keys written only when they serve: an agreement without them keeps its bytes.
        let written = |k: &&str| v.get(*k).is_some();
        let keys: Vec<&str> = KEYS
            .into_iter()
            .chain(["again", "cites"].into_iter().filter(written))
            .collect();
        let o = Obj::of(v, &keys, "wire keys")?;
        let (again, cites) = (keys.contains(&"again"), keys.contains(&"cites"));
        if again && o.get("again").as_bool() != Some(true) {
            return Err(malformed("again"));
        }
        if o.word("spec")? != ZONE_SPEC {
            return Err(malformed("spec"));
        }
        let free = |s: &str| is_free(s, TEXT_MAX);
        let h = Obj::of(
            o.get("host"),
            &["key", "exchange", "role", "successor"],
            "host",
        )?;
        let host = Host {
            key: h.hex("key")?,
            exchange: h.hex("exchange")?,
            role: h.name("role")?,
            successor: h.or_null("successor", |h| h.name("successor"))?,
        };
        let members = o.list("members", |v| {
            let p = Obj::of(v, &["role", "places", "nature", "needed"], "members")?;
            Ok(Place {
                role: p.name("role")?,
                places: p.number("places", PLACES_MAX)?,
                nature: Nature::of_word(p.word("nature")?).ok_or(malformed("nature"))?,
                needed: p.get("needed").as_bool().ok_or(malformed("needed"))?,
            })
        })?;
        let passes = o.list("passes", |v| {
            let p = Obj::of(
                v,
                &["from", "to", "kind", "spaces", "codes", "mentions"],
                "passes",
            )?;
            Ok(Pass {
                from: p.name("from")?,
                to: p.set("to", is_name)?,
                kind: Kind::of_word(p.word("kind")?).ok_or(malformed("kind"))?,
                spaces: p.set("spaces", free)?,
                codes: p.set("codes", is_name)?,
                mentions: wordlist(&p, "mentions", Link::of_word)?,
            })
        })?;
        let reads = match o.get("reads") {
            Value::String(w) if w == "after" => Reads::After,
            Value::String(w) if w == "state" => Reads::State,
            other => Reads::Since(Timestamp::from_raw(
                Obj::of(other, &["since"], "reads")?.number("since", INTEGER_MAX)?,
            )),
        };
        let e = Obj::of(o.get("ends"), &["deadline", "event", "closed_by"], "ends")?;
        let keeps = o.list("keeps", |v| {
            let k = Obj::of(v, &["what", "by", "use", "until"], "keeps")?;
            Ok(Keep {
                what: k.free("what", TEXT_MAX)?,
                by: k.name("by")?,
                purpose: k.free("use", TEXT_MAX)?,
                until: k
                    .or_null("until", |k| k.number("until", INTEGER_MAX))?
                    .map(Timestamp::from_raw),
            })
        })?;
        let read = Agreement {
            zone: o.hex("zone")?,
            revision: o.number("revision", INTEGER_MAX)?,
            follows: o.or_null("follows", |o| o.hex("follows"))?,
            purpose: o.free("purpose", TEXT_MAX)?,
            host,
            members,
            spaces: o.set("spaces", free)?,
            passes,
            onward: o.set("onward", free)?,
            reads,
            renewal: o.number("renewal", RENEWAL_MAX)?,
            ends: Ends {
                deadline: Timestamp::from_raw(e.number("deadline", INTEGER_MAX)?),
                event: e.or_null("event", |e| e.free("event", TEXT_MAX))?,
                closed_by: ClosedBy::of_word(e.word("closed_by")?).ok_or(malformed("closed_by"))?,
            },
            ends_without: o.set("ends_without", is_name)?,
            keeps,
            clear: Clear::of_word(o.word("clear")?).ok_or(malformed("clear"))?,
            again,
            cites: cites.then(|| o.hex("cites")).transpose()?,
        };
        read.coherent()?;
        Ok(read)
    }

    /// What no field says alone: the terms must not contradict themselves.
    fn coherent(&self) -> Result<(), ZoneRefusal> {
        let hold = |held: bool, what| if held { Ok(()) } else { Err(malformed(what)) };
        let known = |role: &String| self.place(role).is_some();
        let single = |role: &String| self.place(role).is_some_and(|p| p.places == 1);
        hold(
            self.revision >= 1 && (self.revision == 1) == self.follows.is_none(),
            "revision",
        )?;
        hold(self.cites.is_none() || self.revision == 1, "cites")?;
        hold(signing_key_holds(&self.host.key), "key")?;
        hold(exchange_key_holds(&self.host.exchange), "exchange")?;
        let roles: Vec<&String> = self.members.iter().map(|p| &p.role).collect();
        hold(
            (1..=LIST_MAX).contains(&roles.len())
                && ascending(&roles)
                && self.members.iter().all(|p| p.places >= 1),
            "members",
        )?;
        hold(single(&self.host.role), "role")?;
        hold(
            self.host
                .successor
                .as_ref()
                .map_or(true, |s| single(s) && *s != self.host.role),
            "successor",
        )?;
        hold(self.spaces.len() <= LIST_MAX, "spaces")?;
        hold(self.onward.len() <= LIST_MAX, "onward")?;
        hold(self.renewal >= 1, "renewal")?;
        hold(self.passes.len() <= LIST_MAX, "passes")?;
        for (rank, p) in self.passes.iter().enumerate() {
            hold(
                known(&p.from)
                    && !p.to.is_empty()
                    && p.to.iter().all(known)
                    && !p.spaces.is_empty()
                    && p.spaces.iter().all(|s| self.spaces.contains(s))
                    && p.codes.len() <= LIST_MAX
                    && p.mentions.windows(2).all(|t| t[0].word() < t[1].word())
                    && !self.passes[..rank].contains(p),
                "passes",
            )?;
        }
        hold(self.ends_without.iter().all(known), "ends_without")?;
        hold(
            self.keeps.len() <= LIST_MAX
                && self
                    .keeps
                    .iter()
                    .enumerate()
                    .all(|(i, k)| known(&k.by) && !self.keeps[..i].contains(k)),
            "keeps",
        )
    }

    /// Whether `next`, the first agreement of another zone, cites this one, and this one allowed it: the same fingerprint, another
    /// zone, other keys at the host.
    ///
    /// ⛔ **It proves nothing about who invites**: whoever saw this agreement, or the invitation that carried it, can cite it
    /// with keys of their own. Never show it as the same person come back: the six digits are compared again.
    pub fn is_cited_by(&self, next: &Agreement) -> bool {
        self.again
            && next.cites.is_some()
            && next.cites == self.fingerprint().ok()
            && next.zone != self.zone
            && next.host.key != self.host.key
            && next.host.exchange != self.host.exchange
    }

    /// The fields in which this revision allows **more** than the former one, or something else. Empty, it narrows or
    /// repeats: the other side can show the difference alone. Nobody claims a narrowing; whoever reads computes it.
    pub fn widens(&self, former: &Agreement) -> Vec<&'static str> {
        let sooner = |new: Option<Timestamp>, old: Option<Timestamp>| match (new, old) {
            (_, None) => true,
            (None, Some(_)) => false,
            (Some(n), Some(o)) => seconds(&n) <= seconds(&o),
        };
        let members = self.members.iter().all(|n| {
            former.place(&n.role).is_some_and(|o| {
                n.places <= o.places
                    && (n.nature == o.nature || o.nature == Nature::Any)
                    && (n.needed || !o.needed)
            })
        }) && former
            .members
            .iter()
            .all(|o| !o.needed || self.place(&o.role).is_some());
        let passes = self.passes.iter().all(|n| {
            former
                .passes
                .iter()
                .any(|o| n.from == o.from && n.within(o))
        });
        let reads = match (&self.reads, &former.reads) {
            (Reads::After, _) => true,
            (Reads::Since(n), Reads::Since(o)) => seconds(n) >= seconds(o),
            (new, old) => new == old,
        };
        let keeps = self.keeps.iter().all(|n| {
            former.keeps.iter().any(|o| {
                n.what == o.what
                    && n.by == o.by
                    && n.purpose == o.purpose
                    && sooner(n.until, o.until)
            })
        });
        let follows = self.zone == former.zone
            && self.revision > former.revision
            && self.follows.is_some()
            && self.follows == former.fingerprint().ok();
        [
            ("follows", follows),
            ("purpose", self.purpose == former.purpose),
            ("host", self.host == former.host),
            ("members", members),
            ("spaces", within(&self.spaces, &former.spaces)),
            ("passes", passes),
            ("onward", within(&self.onward, &former.onward)),
            ("reads", reads),
            ("renewal", self.renewal <= former.renewal),
            (
                "ends",
                seconds(&self.ends.deadline) <= seconds(&former.ends.deadline)
                    && (former.ends.event.is_none() || self.ends.event == former.ends.event)
                    && self.ends.closed_by == former.ends.closed_by,
            ),
            (
                "ends_without",
                within(&former.ends_without, &self.ends_without),
            ),
            ("keeps", keeps),
            ("clear", self.clear <= former.clear),
            ("again", !self.again || former.again),
        ]
        .into_iter()
        .filter(|(_, held)| !held)
        .map(|(field, _)| field)
        .collect()
    }
}

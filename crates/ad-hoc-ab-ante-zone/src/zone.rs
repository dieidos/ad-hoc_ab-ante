//! The judgement (chapter 15): who is a member, what each may still do, which terms are in force. Every member makes
//! it alone, from the signatures it received, and never from the host's word.

use std::collections::{BTreeMap, BTreeSet};

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_http::{Message, SolicitationMsg};
use serde_json::Value;

use crate::text::{hex, js, list, malformed, parsed, Obj, INTEGER_MAX};
use crate::{
    open_matter, seal_matter, Act, Agreement, ClosedBy, Draw, Gesture, Hand, Kind, Nature, Pass,
    Right, Side, SignedGesture, ZoneRefusal, ADDRESS_MAX,
};

type Key = [u8; 32];

/// The most revisions of one zone a device holds.
pub const REVISIONS_MAX: usize = 256;
/// The most gestures of one zone a device holds. A member still leaves, or closes, beyond it.
pub const GESTURES_MAX: usize = 4_096;
/// The most gestures one key may have held here, the last eight kept for leaving and closing. Renewals followed by
/// another do not count.
pub const GESTURES_OF_KEY_MAX: usize = 256;
const LEAVING: usize = 8;
/// The most gestures held from keys that have no place, all together, and from one of them.
const STRANGERS_MAX: usize = 256;
const STRANGER_MAX: usize = 16;
/// The most revisions held that no member proposed or accepted.
const UNSUPPORTED_MAX: usize = 16;
/// The renewals forgotten whose fingerprint stays, for one key.
const FORGOTTEN_MAX: usize = 64;
/// The longest stored state, in UTF-8 bytes: the limits above stay under it.
const STATE_MAX: usize = 128 << 20;

/// A place held: what one member may still do, as this device judges it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    /// The member's signing key.
    pub key: Key,
    /// Its exchange key.
    pub exchange: Key,
    /// Its role.
    pub role: String,
    /// Who agrees in it.
    pub nature: Nature,
    /// Whom it acts for, **as it says**: no proof.
    pub acts_for: Option<String>,
    /// Until when its rights hold, unless they are renewed.
    pub until: Timestamp,
    /// What it still may do. A member may be present and have no right.
    pub rights: Vec<Right>,
    /// Whether it left.
    pub left: bool,
    /// Whether its key signed two texts under one number: nothing more is believed from it.
    pub stopped: bool,
    number: u64,
    order: (u8, u64, u64),
}

impl Seat {
    /// Present: it did not leave, and its rights were renewed in time. **Presence is not rights**: a host whose role
    /// sends nothing is present with an empty list.
    pub fn present(&self, now: Timestamp) -> bool {
        !self.left && !self.stopped && now < self.until
    }
}

/// What one member says to another.
enum Said {
    Gesture,
    Terms,
    Message(Box<Message>),
}

/// Why a zone is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    /// Its deadline has passed.
    Deadline,
    /// Whoever the agreement entitles closed it.
    Members,
    /// A role it cannot go on without left.
    Role,
}

#[derive(Debug, Clone)]
struct Stood {
    at: Timestamp,
    left_out: Vec<Key>,
}

#[derive(Debug, Clone)]
struct Taken {
    key: Key,
    at: Timestamp,
    address: String,
}

#[derive(Debug, Clone)]
struct Terms {
    agreement: Agreement,
    fingerprint: Key,
    stood: Option<Stood>,
    taken: Option<Taken>,
}

#[derive(Debug, Clone)]
struct Kept {
    signed: SignedGesture,
    at: Timestamp,
}

/// A zone as one device knows it. **Store [`Zone::state`] after each change**: when a gesture was first received, and
/// that a revision once stood, cannot be found again from the signatures.
#[derive(Debug, Clone)]
pub struct Zone {
    own: Key,
    terms: Vec<Terms>,
    gestures: Vec<Kept>,
    /// The renewals no longer held.
    seen: BTreeMap<(Key, u64), Key>,
    stopped: BTreeSet<Key>,
    closed: bool,
}

impl Zone {
    /// The zone of a first agreement, as the device of `own` judges it: the public key of its own hand. Nothing stands
    /// yet. While nothing does, **no later revision stands here without this key's yes**.
    pub fn new(first: Agreement, own: [u8; 32]) -> Result<Zone, ZoneRefusal> {
        let fingerprint = first.fingerprint()?;
        if first.revision != 1 {
            return Err(malformed("revision"));
        }
        Ok(Zone {
            own,
            terms: vec![Terms {
                agreement: first,
                fingerprint,
                stood: None,
                taken: None,
            }],
            gestures: Vec::new(),
            seen: BTreeMap::new(),
            stopped: BTreeSet::new(),
            closed: false,
        })
    }

    /// Learns a revision. One whose `follows` is unknown is refused ([`ZoneRefusal::UnknownTerms`]): it waits for the
    /// former one. It changes nothing by itself: the gestures do, and [`Zone::settle`] when they were there first.
    ///
    /// Few are held that no member proposed or accepted: when [`ZoneRefusal::Full`] says so, receive the gesture first.
    pub fn learn(&mut self, agreement: Agreement) -> Result<(), ZoneRefusal> {
        let fingerprint = agreement.fingerprint()?;
        if agreement.zone != self.terms[0].agreement.zone {
            return Err(ZoneRefusal::OtherZone);
        }
        if self.rank(&fingerprint).is_some() {
            return Ok(());
        }
        let former = agreement
            .follows
            .and_then(|f| self.rank(&f))
            .ok_or(ZoneRefusal::UnknownTerms)?;
        if agreement.revision <= self.terms[former].agreement.revision {
            return Err(malformed("revision"));
        }
        let trusted = self.trusted();
        let unsupported = self
            .terms
            .iter()
            .skip(1)
            .filter(|t| t.stood.is_none() && !self.supported(&t.fingerprint, &trusted))
            .count();
        if self.terms.len() >= REVISIONS_MAX
            || (unsupported >= UNSUPPORTED_MAX && !self.supported(&fingerprint, &trusted))
        {
            return Err(ZoneRefusal::Full);
        }
        self.terms.push(Terms {
            agreement,
            fingerprint,
            stood: None,
            taken: None,
        });
        Ok(())
    }

    /// Takes a gesture, first received at `now`. The order in which gestures come changes nothing to the seats and rights
    /// of one revision; it can change which revision stood.
    /// `Ok(false)`: it was already there, and the instant of its first reception stays.
    ///
    /// Two texts under one number, or two different agreements accepted under one revision number, are
    /// [`ZoneRefusal::TwoTexts`]: the key is stopped for the whole zone, for good. ⛔ That
    /// refusal **changes the state**: store it as after any gesture.
    ///
    /// Each key has its own room, and those without a place share a small one: nobody fills somebody else's
    /// ([`ZoneRefusal::Full`]). An acceptance the host already admitted always finds its place: hand the admission first.
    pub fn receive(&mut self, signed: SignedGesture, now: Timestamp) -> Result<bool, ZoneRefusal> {
        let gesture = signed.gesture().clone();
        if gesture.zone != self.terms[0].agreement.zone {
            return Err(ZoneRefusal::OtherZone);
        }
        let name = (gesture.key, gesture.number);
        let print = gesture.fingerprint();
        let held = self
            .of(gesture.key)
            .find(|(_, g)| g.number == gesture.number)
            .map(|(_, g)| g.fingerprint());
        match held.or_else(|| self.seen.get(&name).copied()) {
            Some(known) if known == print => return Ok(false),
            Some(_) => return Err(self.stop(gesture.key, now)),
            None => {}
        }
        // Otherwise a member could take back its own seat, long after others counted on it.
        let accepts = |g: &Gesture| matches!(g.act, Act::Accept { .. });
        let another = |g: &Gesture| {
            accepts(g) && g.revision == gesture.revision && g.agreement != gesture.agreement
        };
        if accepts(&gesture) && self.of(gesture.key).any(|(_, g)| another(g)) {
            return Err(self.stop(gesture.key, now));
        }
        if !self.has_room(&gesture, print) {
            return Err(ZoneRefusal::Full);
        }
        if let Act::TakeOver { address } = &gesture.act {
            self.take_over(&gesture, address, now)?;
        }
        self.gestures.push(Kept { signed, at: now });
        self.forget_renewed();
        self.settle(now);
        Ok(true)
    }

    fn stop(&mut self, key: Key, now: Timestamp) -> ZoneRefusal {
        self.stopped.insert(key);
        self.settle(now);
        ZoneRefusal::TwoTexts
    }

    /// Whether this key left between two of its gestures.
    fn departed(&self, key: Key, after: u64, before: u64) -> bool {
        self.of(key).any(|(_, g)| {
            matches!(&g.act, Act::Withdraw { rights } if rights.is_empty())
                && g.number > after
                && g.number < before
        })
    }

    /// The keys that have a place: this device's, the first host's, and every seat under the first terms or under some
    /// that stood.
    fn trusted(&self) -> BTreeSet<Key> {
        let mut keys = BTreeSet::from([self.own, self.terms[0].agreement.host.key]);
        for (n, (terms, seats)) in self.terms.iter().zip(self.seats()).enumerate() {
            if n == 0 || terms.stood.is_some() {
                keys.extend(seats.iter().map(|s| s.key));
            }
        }
        keys
    }

    /// Whether a key that has a place proposed or accepted this text.
    fn supported(&self, fingerprint: &Key, trusted: &BTreeSet<Key>) -> bool {
        self.gestures.iter().map(|k| k.signed.gesture()).any(|g| {
            g.agreement == *fingerprint
                && matches!(g.act, Act::Propose | Act::Accept { .. })
                && trusted.contains(&g.key)
        })
    }

    fn has_room(&self, g: &Gesture, print: Key) -> bool {
        let parting = matches!(g.act, Act::Withdraw { .. } | Act::Close);
        let of_key = self.of(g.key).count();
        if of_key >= GESTURES_OF_KEY_MAX - if parting { 0 } else { LEAVING } {
            return false;
        }
        // So few that no limit is near: the places need not be counted.
        if self.gestures.len() < STRANGER_MAX {
            return true;
        }
        let trusted = self.trusted();
        let admitted = matches!(g.act, Act::Accept { .. })
            && self.gestures.iter().map(|k| k.signed.gesture()).any(|a| {
                trusted.contains(&a.key)
                    && matches!(a.act, Act::Admit { accept } if accept == print)
            });
        if admitted || trusted.contains(&g.key) {
            return parting || self.gestures.len() < GESTURES_MAX;
        }
        let strangers = self
            .gestures
            .iter()
            .filter(|k| !trusted.contains(&k.signed.gesture().key))
            .count();
        of_key < STRANGER_MAX && strangers < STRANGERS_MAX && self.gestures.len() < GESTURES_MAX
    }

    /// A renewal followed by another that gives no more, on the same terms, adds nothing to the judgement: its text
    /// goes, and its fingerprint stays for a while. Coming back later, it would go again.
    fn forget_renewed(&mut self) {
        let Some(last) = self.gestures.last().map(|k| k.signed.gesture().clone()) else {
            return;
        };
        let renewal = |g: &Gesture| match &g.act {
            Act::Renew { rights, .. } => Some(rights.clone()),
            _ => None,
        };
        if renewal(&last).is_none() {
            return;
        }
        let same: Vec<(u64, Vec<Right>)> = self
            .gestures
            .iter()
            .map(|k| k.signed.gesture())
            .filter(|g| g.key == last.key && g.agreement == last.agreement)
            .filter_map(|g| renewal(g).map(|r| (g.number, r)))
            .collect();
        let mut gone = Vec::new();
        self.gestures.retain(|k| {
            let g = k.signed.gesture();
            let Some(rights) = renewal(g) else {
                return true;
            };
            let useless = g.key == last.key
                && g.agreement == last.agreement
                && same
                    .iter()
                    .any(|(n, r)| *n > g.number && r.iter().all(|x| rights.contains(x)));
            if useless {
                gone.push(((g.key, g.number), g.fingerprint()));
            }
            !useless
        });
        self.seen.extend(gone);
        let of_key = || self.seen.range((last.key, 0)..=(last.key, u64::MAX));
        let over = of_key().count().saturating_sub(FORGOTTEN_MAX);
        let oldest: Vec<_> = of_key().take(over).map(|(name, _)| *name).collect();
        for name in oldest {
            self.seen.remove(&name);
        }
    }

    fn rank(&self, fingerprint: &Key) -> Option<usize> {
        self.terms
            .iter()
            .position(|t| t.fingerprint == *fingerprint)
    }

    fn of(&self, key: Key) -> impl Iterator<Item = (&Kept, &Gesture)> + '_ {
        self.gestures
            .iter()
            .map(|k| (k, k.signed.gesture()))
            .filter(move |(_, g)| g.key == key)
    }

    /// The seats under each revision known, former revisions first: a seat may be carried from the one followed.
    fn seats(&self) -> Vec<Vec<Seat>> {
        let keys: BTreeSet<Key> = self
            .gestures
            .iter()
            .map(|k| k.signed.gesture())
            .filter(|g| matches!(g.act, Act::Accept { .. }))
            .map(|g| g.key)
            .collect();
        let mut all: Vec<Vec<Seat>> = Vec::with_capacity(self.terms.len());
        for terms in &self.terms {
            let former = terms
                .agreement
                .follows
                .and_then(|f| self.rank(&f))
                .and_then(|n| all.get(n));
            let mut seats: Vec<Seat> = keys
                .iter()
                .filter_map(|key| self.seat(terms, *key, former))
                .collect();
            seats.sort_by_key(|s| s.order);
            let mut taken: BTreeMap<String, u64> = BTreeMap::new();
            seats.retain(|s| {
                if s.left {
                    return true;
                }
                let places = terms.agreement.place(&s.role).map_or(0, |p| p.places);
                let held = taken.entry(s.role.clone()).or_default();
                *held += 1;
                *held <= places
            });
            all.push(seats);
        }
        all
    }

    fn seat(&self, terms: &Terms, key: Key, former: Option<&Vec<Seat>>) -> Option<Seat> {
        let revision = terms.agreement.revision;
        let (kept, accept, order) = self
            .of(key)
            .filter(|(_, g)| matches!(g.act, Act::Accept { .. }))
            .filter(|(_, g)| g.revision == revision && g.agreement == terms.fingerprint)
            .filter_map(|(k, g)| self.order(terms, g, former).map(|order| (k, g, order)))
            .max_by_key(|(_, g, _)| g.number)?;
        let Act::Accept {
            exchange,
            role,
            nature,
            acts_for,
            until,
        } = &accept.act
        else {
            return None;
        };
        let mut rights = Right::of_role(&terms.agreement, role);
        let mut last = (accept.number, *until, kept.at);
        for (k, g) in self.of(key) {
            if g.agreement != terms.fingerprint || g.number <= accept.number {
                continue;
            }
            match &g.act {
                Act::Renew {
                    until,
                    rights: named,
                } => {
                    rights.retain(|r| named.contains(r));
                    if g.number > last.0 {
                        last = (g.number, *until, k.at);
                    }
                }
                Act::Withdraw { rights: remain } => rights.retain(|r| remain.contains(r)),
                _ => {}
            }
        }
        let period = last.2.raw().saturating_add(terms.agreement.renewal);
        Some(Seat {
            key,
            exchange: *exchange,
            role: role.clone(),
            nature: *nature,
            acts_for: acts_for.clone(),
            until: Timestamp::from_raw(last.1.raw().min(period)),
            rights,
            left: self.departed(key, accept.number, u64::MAX),
            stopped: self.stopped.contains(&key),
            number: accept.number,
            order,
        })
    }

    /// The order of a seat among the others, or nothing when the acceptance gives none: the host's own, one carried
    /// from the revision followed, or one admitted.
    fn order(
        &self,
        terms: &Terms,
        accept: &Gesture,
        former: Option<&Vec<Seat>>,
    ) -> Option<(u8, u64, u64)> {
        let Act::Accept {
            exchange,
            role,
            nature,
            ..
        } = &accept.act
        else {
            return None;
        };
        let host = &terms.agreement.host;
        let place = terms.agreement.place(role)?;
        if place.nature != Nature::Any && place.nature != *nature {
            return None;
        }
        if accept.key == host.key || *role == host.role {
            let own = accept.key == host.key && *role == host.role && *exchange == host.exchange;
            return own.then_some((0, 0, 0));
        }
        let carried = former.and_then(|seats| {
            seats.iter().position(|s| {
                s.key == accept.key
                    && s.role == *role
                    && s.exchange == *exchange
                    && s.number < accept.number
                    && !self.departed(s.key, s.number, accept.number)
            })
        });
        if let Some(rank) = carried {
            return Some((1, rank as u64, 0));
        }
        let print = accept.fingerprint();
        self.gestures
            .iter()
            .filter_map(|k| {
                let g = k.signed.gesture();
                let names = matches!(&g.act, Act::Admit { accept } if *accept == print)
                    && g.agreement == terms.fingerprint;
                let epoch = match &terms.taken {
                    Some(t) if g.key == t.key && k.at >= t.at => 1,
                    Some(t) if g.key == host.key && k.at < t.at => 0,
                    None if g.key == host.key => 0,
                    _ => return None,
                };
                names.then_some((2, epoch, g.number))
            })
            .min()
    }

    /// The fields in which `next` allows more than **the terms in force here**, or something else: what the person is
    /// shown. Never measured from the revision `next` follows: two revisions that crossed would make a widening look
    /// like a narrowing.
    pub fn widens(&self, next: &Agreement) -> Vec<&'static str> {
        let force = self.force();
        let n = force.unwrap_or(0);
        let mut fields = next.widens(&self.terms[n].agreement);
        let placed = |t: &Terms| t.agreement == *next && self.may_replace(t, n);
        if force.is_some() && self.terms.iter().any(placed) {
            fields.retain(|f| *f != "follows");
        }
        fields
    }

    /// The rights that accepting `next` in this role would **give back** to this device's own key, which gave them up under
    /// the terms in force here: rights belong to one revision, so a yes to the next one takes them all again. They are
    /// shown beside [`Zone::widens`]; a withdrawal on `next` gives them up again.
    pub fn regained(&self, next: &Agreement, role: &str) -> Vec<Right> {
        let terms = &self.terms[self.force().unwrap_or(0)].agreement;
        let Some(seat) = self.members().into_iter().find(|s| s.key == self.own) else {
            return Vec::new();
        };
        let entry = |a: &Agreement, r: &Right| {
            let (sends, n) = match r {
                Right::Send(n) => (true, *n),
                Right::Receive(n) => (false, *n),
            };
            let n = usize::try_from(n).ok()?;
            a.passes.get(n).cloned().map(|p| (sends, p))
        };
        let (kept, given): (Vec<Right>, Vec<Right>) = Right::of_role(terms, &seat.role)
            .into_iter()
            .partition(|r| seat.rights.contains(r));
        let among = |rights: &[Right], fits: &dyn Fn(bool, &Pass) -> bool| {
            rights
                .iter()
                .filter_map(|r| entry(terms, r))
                .any(|(sends, p)| fits(sends, &p))
        };
        Right::of_role(next, role)
            .into_iter()
            .filter(|r| {
                entry(next, r).is_some_and(|(sends, p)| {
                    let still = among(&kept, &|s, old| s == sends && p.within(old));
                    let was = among(&given, &|s, old| {
                        s == sends
                            && p.kind == old.kind
                            && p.spaces.iter().any(|x| old.spaces.contains(x))
                    });
                    was && !still
                })
            })
            .collect()
    }

    pub(crate) fn may_accept(
        &self,
        next: &Agreement,
        own: &Key,
        now: Timestamp,
    ) -> Result<(), ZoneRefusal> {
        let rank = self
            .rank(&next.fingerprint()?)
            .ok_or(ZoneRefusal::UnknownTerms)?;
        let Some(force) = self.force() else {
            return Ok(());
        };
        if rank == force {
            return Ok(());
        }
        let terms = &self.terms[rank];
        if !self.may_replace(terms, force) {
            return Err(ZoneRefusal::UnknownTerms);
        }
        if next.follows == Some(self.terms[force].fingerprint) {
            return Ok(());
        }
        let all = self.seats();
        let followed = next.follows.and_then(|f| self.rank(&f));
        let holds = |n: Option<usize>, key: &Key| {
            n.is_some_and(|n| all[n].iter().any(|s| s.key == *key && !s.left))
        };
        let accepted = |key: Key| {
            self.of(key).any(|(_, g)| {
                g.agreement == terms.fingerprint && matches!(g.act, Act::Accept { .. })
            })
        };
        let forgotten = all[force]
            .iter()
            .filter(|s| s.key != *own)
            .any(|s| s.present(now) && !holds(followed, &s.key) && !accepted(s.key));
        if forgotten {
            Err(ZoneRefusal::LeavesOut)
        } else {
            Ok(())
        }
    }

    fn force(&self) -> Option<usize> {
        (0..self.terms.len())
            .filter(|n| self.terms[*n].stood.is_some())
            .max_by_key(|n| self.terms[*n].agreement.revision)
    }

    /// Whether `next` comes after `n` in the same line, directly or through a common ancestor.
    fn may_replace(&self, next: &Terms, n: usize) -> bool {
        if next.agreement.revision <= self.terms[n].agreement.revision {
            return false;
        }
        let mut line = Some(self.terms[n].fingerprint);
        while let Some(f) = line {
            if next.agreement.follows == Some(f) {
                return true;
            }
            line = self.rank(&f).and_then(|n| self.terms[n].agreement.follows);
        }
        false
    }

    /// Writes down what must not depend on the hour it is looked at: a revision that stood, a zone that closed.
    /// [`Zone::receive`] calls it; call it too when only the time has passed.
    pub fn settle(&mut self, now: Timestamp) {
        if self.closed {
            return;
        }
        let all = self.seats();
        loop {
            let force = self.force();
            let next = (0..self.terms.len()).find(|n| {
                let terms = &self.terms[*n];
                let seats = &all[*n];
                let holds = |key: &Key| seats.iter().any(|s| s.key == *key && s.present(now));
                // While nothing stands, a later revision answers to the one it follows, and to this device's own yes:
                // otherwise one member alone could write terms of its own and fill them with its own keys.
                let former = force.or_else(|| terms.agreement.follows.and_then(|f| self.rank(&f)));
                let own = force.is_some() || terms.agreement.revision == 1 || holds(&self.own);
                terms.stood.is_none()
                    && own
                    && force.map_or(true, |f| self.may_replace(terms, f))
                    && terms.agreement.members.iter().all(|p| {
                        !p.needed || seats.iter().any(|s| s.role == p.role && s.present(now))
                    })
                    && former.map_or(true, |f| {
                        all[f].iter().all(|s| !s.present(now) || holds(&s.key))
                    })
            });
            let Some(next) = next else { break };
            let left_out = force.map_or(Vec::new(), |f| {
                all[f]
                    .iter()
                    .filter(|s| !s.left && !all[next].iter().any(|n| n.key == s.key && !n.left))
                    .map(|s| s.key)
                    .collect()
            });
            self.terms[next].stood = Some(Stood { at: now, left_out });
        }
        self.closed = self
            .force()
            .is_some_and(|f| self.closing(&self.terms[f], &all[f]));
    }

    fn closing(&self, terms: &Terms, seats: &[Seat]) -> bool {
        let host = terms
            .taken
            .as_ref()
            .map_or(terms.agreement.host.key, |t| t.key);
        // Said before leaving, it still counts, whichever of the two arrived first.
        let closes = |s: &Seat| {
            !s.stopped
                && self.of(s.key).any(|(_, g)| {
                    matches!(g.act, Act::Close) && !self.departed(s.key, s.number, g.number)
                })
        };
        let members: Vec<&Seat> = seats.iter().filter(|s| !s.left).collect();
        let closers = members.iter().filter(|s| closes(s)).count();
        let agreed = match terms.agreement.ends.closed_by {
            ClosedBy::Any => seats.iter().any(closes),
            ClosedBy::Host => {
                !self.stopped.contains(&host)
                    && self.of(host).any(|(_, g)| matches!(g.act, Act::Close))
            }
            ClosedBy::Majority => closers * 2 > members.len(),
        };
        agreed || gone(terms, seats)
    }

    fn take_over(
        &mut self,
        gesture: &Gesture,
        address: &str,
        now: Timestamp,
    ) -> Result<(), ZoneRefusal> {
        let force = self.force().ok_or(ZoneRefusal::NotStanding)?;
        let all = self.seats();
        let terms = &self.terms[force];
        let successor = terms.agreement.host.successor.as_ref();
        let entitled = gesture.agreement == terms.fingerprint
            && all[force]
                .iter()
                .any(|s| s.key == gesture.key && Some(&s.role) == successor && s.present(now));
        let hosted = all[force]
            .iter()
            .any(|s| s.key == terms.agreement.host.key && s.present(now));
        if !entitled || hosted || terms.taken.is_some() {
            return Err(ZoneRefusal::NotYet);
        }
        self.terms[force].taken = Some(Taken {
            key: gesture.key,
            at: now,
            address: address.to_string(),
        });
        Ok(())
    }

    /// The terms in force, if any revision stood.
    pub fn in_force(&self) -> Option<&Agreement> {
        self.force().map(|n| &self.terms[n].agreement)
    }

    pub(crate) fn own(&self) -> Key {
        self.own
    }

    /// The seats under the terms in force, or under the first ones while nothing stands.
    pub fn members(&self) -> Vec<Seat> {
        self.seats().swap_remove(self.force().unwrap_or(0))
    }

    /// The keys that were still members when the terms in force replaced the former ones without them: **the person is
    /// shown who was left out**.
    pub fn left_out(&self) -> Vec<[u8; 32]> {
        self.force()
            .and_then(|n| self.terms[n].stood.as_ref())
            .map(|s| s.left_out.clone())
            .unwrap_or_default()
    }

    /// Who hosts now, and the address when it is a successor that took over.
    pub fn host(&self) -> ([u8; 32], Option<&str>) {
        let terms = &self.terms[self.force().unwrap_or(0)];
        match &terms.taken {
            Some(t) => (t.key, Some(&t.address)),
            None => (terms.agreement.host.key, None),
        }
    }

    /// Whether the zone is closed, and why.
    pub fn closed(&self, now: Timestamp) -> Option<Closed> {
        let force = self.force();
        let terms = &self.terms[force.unwrap_or(0)];
        if self.closed {
            let role = gone(terms, &self.members());
            return Some(if role { Closed::Role } else { Closed::Members });
        }
        (now >= terms.agreement.ends.deadline).then_some(Closed::Deadline)
    }

    /// Whether **the agreement allows** `sender` to send this exact message to these members, now. Asked just before
    /// sending, and again by whoever receives.
    ///
    /// ⛔ It is one of three answers. The person's yes to this content and these recipients, and the address it goes to,
    /// stay the application's. So does a mention: whoever receives it must have received the message it names.
    ///
    /// A reply has no space of its own: `answered` is the question it answers, and its space is the one judged. ⛔ The
    /// application gives a question it received **in this zone**, and from nowhere else.
    pub fn allowed(
        &self,
        sender: &[u8; 32],
        message: &Message,
        answered: Option<&SolicitationMsg>,
        recipients: &[[u8; 32]],
        now: Timestamp,
    ) -> Result<(), ZoneRefusal> {
        let force = self.force().ok_or(ZoneRefusal::NotStanding)?;
        if self.closed(now).is_some() {
            return Err(ZoneRefusal::Closed);
        }
        let seats = self.members();
        let member = |key: &Key| seats.iter().find(|s| s.key == *key && s.present(now));
        let from = member(sender).ok_or(ZoneRefusal::Lapsed("sender"))?;
        let to = recipients
            .iter()
            .map(|r| member(r).ok_or(ZoneRefusal::Lapsed("recipient")))
            .collect::<Result<Vec<_>, _>>()?;
        if to.is_empty() {
            return Err(ZoneRefusal::NotAllowed("recipient"));
        }
        let (kind, space, codes): (Kind, &String, Vec<&String>) = match message {
            Message::Notice(m) => (Kind::Notice, &m.space, Vec::new()),
            Message::Solicitation(m) => (Kind::Solicitation, &m.space, m.codes.keys().collect()),
            Message::Statement(m) => (Kind::Statement, &m.space, Vec::new()),
            Message::Observation(m) => (Kind::Observation, &m.space, m.codes.keys().collect()),
            Message::Ask(m) => (Kind::Ask, &m.space, m.codes.keys().collect()),
            Message::Reply(m) => {
                let asked = answered
                    .filter(|a| a.id == m.solicitation)
                    .ok_or(ZoneRefusal::NotAllowed("solicitation"))?;
                (Kind::Reply, &asked.space, m.codes.keys().collect())
            }
        };
        let mentions = message.thread().map_or(&[][..], |t| &t.builds_on);
        let mut fits = false;
        for (p, n) in self.terms[force].agreement.passes.iter().zip(0u64..) {
            if p.from != from.role
                || p.kind != kind
                || !p.spaces.contains(space)
                || !codes.iter().all(|c| p.codes.contains(c))
                || !mentions.iter().all(|m| p.mentions.contains(&m.link))
                || !from.rights.contains(&Right::Send(n))
            {
                continue;
            }
            fits = true;
            if to.iter().all(|s| s.rights.contains(&Right::Receive(n))) {
                return Ok(());
            }
        }
        Err(ZoneRefusal::NotAllowed(if fits {
            "recipient"
        } else {
            "passes"
        }))
    }

    /// Seals for **one** other member a gesture of this zone, terms of this zone, or a message of the protocol, each as
    /// written on the wire; any other text is `Malformed("text")`. Its exchange key is the one of the seat judged here, never one an
    /// application was handed. ⛔ One `draw` for each recipient.
    ///
    /// - A signed gesture of this zone goes to any seat that did not leave, even lapsed, and even once the zone is closed:
    ///   otherwise two members that both lapsed could never renew, nor the last departure be told. A lapsed member may so
    ///   learn who has entered since.
    /// - Terms and messages need an agreement that stands, a zone still open, and both present. [`Zone::allowed`] judges a
    ///   message too; `answered` is what it takes for a reply.
    ///
    /// ⛔ **Whose key it is, one believes the host.** It admits the members and presents them: it cannot sign with the key
    /// of another, but it can present one of its own under another's name. Two guests who will not believe it meet directly.
    #[allow(clippy::too_many_arguments)]
    pub fn seal_to(
        &mut self,
        hand: &Hand,
        to: &[u8; 32],
        text: &str,
        answered: Option<&SolicitationMsg>,
        deadline: Timestamp,
        draw: Draw,
        now: Timestamp,
    ) -> Result<String, ZoneRefusal> {
        self.held_by(hand)?;
        self.settle(now);
        let seat = self.other(to, "recipient")?;
        let what = self.read(text)?;
        if !matches!(what, Said::Gesture) {
            if self.force().is_none() {
                return Err(ZoneRefusal::NotStanding);
            }
            if self.closed(now).is_some() {
                return Err(ZoneRefusal::Closed);
            }
            let here = |s: &Seat| s.key == self.own && s.present(now);
            if !self.members().iter().any(here) {
                return Err(ZoneRefusal::Lapsed("sender"));
            }
            if !seat.present(now) {
                return Err(ZoneRefusal::Lapsed("recipient"));
            }
        }
        if let Said::Message(message) = what {
            self.allowed(&self.own, &message, answered, &[*to], now)?;
        }
        seal_matter(text, self.side(to), &seat.exchange, hand, deadline, draw)
    }

    /// Opens what one other member sealed with [`Zone::seal_to`]: one of the same three, or a refusal. A member that lapsed is still read, for its renewal may
    /// be inside; one that left, or whose key is stopped, is not.
    ///
    /// ⛔ It judges who wrote, not what: ask [`Zone::allowed`] before using a message. ⛔ It remembers nothing: a relay can
    /// send the same envelope twice. Ask [`crate::Heard::first`] right after. What was lost or came in another order shows
    /// only in what the messages say.
    pub fn open_from(
        &self,
        hand: &Hand,
        exchange_secret: &[u8; 32],
        sender: &[u8; 32],
        envelope: &str,
        now: Timestamp,
    ) -> Result<String, ZoneRefusal> {
        self.held_by(hand)?;
        self.other(sender, "sender")?;
        let side = self.side(&self.own);
        let text = open_matter(envelope, side, exchange_secret, sender, now)?;
        self.read(&text)?;
        Ok(text)
    }

    /// The three things members say to each other, each read strictly. A text that is none of them passes in neither
    /// direction: a fault of writing would otherwise go round the agreement.
    fn read(&self, text: &str) -> Result<Said, ZoneRefusal> {
        let zone = self.terms[0].agreement.zone;
        if let Ok(message) = Message::from_wire(text) {
            return Ok(Said::Message(Box::new(message)));
        }
        let (of, said) = if let Ok(signed) = SignedGesture::from_wire(text) {
            (signed.gesture().zone, Said::Gesture)
        } else if let Ok(terms) = Agreement::from_wire(text) {
            (terms.zone, Said::Terms)
        } else {
            return Err(malformed("text"));
        };
        if of == zone {
            Ok(said)
        } else {
            Err(ZoneRefusal::OtherZone)
        }
    }

    /// This view is the one of this hand, on terms it accepted.
    pub(crate) fn held_by(&self, hand: &Hand) -> Result<(), ZoneRefusal> {
        let known: Vec<Key> = self.terms.iter().map(|t| t.fingerprint).collect();
        if hand.public() != self.own || !hand.accepted_one_of(&self.terms[0].agreement.zone, &known)
        {
            return Err(ZoneRefusal::OtherZone);
        }
        Ok(())
    }

    fn other(&self, key: &Key, who: &'static str) -> Result<Seat, ZoneRefusal> {
        self.members()
            .into_iter()
            .find(|s| s.key == *key && *key != self.own && !s.left && !s.stopped)
            .ok_or(ZoneRefusal::Lapsed(who))
    }

    /// The side a key is on, for the whole life of the zone: whoever takes over later changes nothing to it.
    fn side(&self, key: &Key) -> Side {
        if *key == self.terms[0].agreement.host.key {
            Side::Host
        } else {
            Side::Guest
        }
    }

    /// Every gesture held, to hand to a member that missed some.
    ///
    /// After [`ZoneRefusal::TwoTexts`], pass the refused gesture on as well: it is not held here, and a device that has
    /// seen only one of the two texts goes on counting that key.
    pub fn gestures(&self) -> impl Iterator<Item = &SignedGesture> {
        self.gestures.iter().map(|k| &k.signed)
    }

    /// Every revision known, the first one first.
    pub fn revisions(&self) -> impl Iterator<Item = &Agreement> {
        self.terms.iter().map(|t| &t.agreement)
    }

    /// What to store.
    pub fn state(&self) -> Result<String, ZoneRefusal> {
        let keys = |all: &[Key]| list(all, |k| js(&hex(k)));
        let mut terms = Vec::new();
        for t in &self.terms {
            let stood = t.stood.as_ref().map_or("null".to_string(), |s| {
                format!(
                    r#"{{"at":{},"left_out":{}}}"#,
                    s.at.raw(),
                    keys(&s.left_out)
                )
            });
            let taken = t.taken.as_ref().map_or("null".to_string(), |t| {
                format!(
                    r#"{{"key":"{}","at":{},"address":{}}}"#,
                    hex(&t.key),
                    t.at.raw(),
                    js(&t.address)
                )
            });
            terms.push(format!(
                r#"{{"agreement":{},"stood":{stood},"taken":{taken}}}"#,
                t.agreement.to_wire()?
            ));
        }
        let gestures = list(&self.gestures, |k| {
            format!(r#"{{"at":{},"signed":{}}}"#, k.at.raw(), k.signed.to_wire())
        });
        let seen: Vec<_> = self.seen.iter().collect();
        let stopped: Vec<Key> = self.stopped.iter().copied().collect();
        let text = format!(
            r#"{{"own":"{}","terms":[{}],"gestures":{gestures},"seen":{},"stopped":{},"closed":{}}}"#,
            hex(&self.own),
            terms.join(","),
            list(&seen, |((key, number), print)| format!(
                r#"{{"key":"{}","number":{number},"gesture":"{}"}}"#,
                hex(key),
                hex(*print)
            )),
            keys(&stopped),
            self.closed
        );
        if text.len() > STATE_MAX {
            return Err(ZoneRefusal::Full);
        }
        Ok(text)
    }

    /// The zone as it was stored. The signatures are verified again.
    pub fn restored(state: &str) -> Result<Zone, ZoneRefusal> {
        let v = parsed(state, STATE_MAX)?;
        let o = Obj::of(
            &v,
            &["own", "terms", "gestures", "seen", "stopped", "closed"],
            "wire keys",
        )?;
        let at = |o: &Obj<'_>| o.number("at", INTEGER_MAX).map(Timestamp::from_raw);
        let key = |v: &Value| {
            v.as_str()
                .and_then(crate::text::unhex::<32>)
                .ok_or(malformed("key"))
        };
        let terms = o.list("terms", |v| {
            let t = Obj::of(v, &["agreement", "stood", "taken"], "terms")?;
            let agreement = Agreement::of_value(t.get("agreement"))?;
            Ok(Terms {
                fingerprint: agreement.fingerprint()?,
                agreement,
                stood: t.or_null("stood", |t| {
                    let s = Obj::of(t.get("stood"), &["at", "left_out"], "stood")?;
                    Ok(Stood {
                        at: at(&s)?,
                        left_out: s.list("left_out", key)?,
                    })
                })?,
                taken: t.or_null("taken", |t| {
                    let s = Obj::of(t.get("taken"), &["key", "at", "address"], "taken")?;
                    Ok(Taken {
                        key: s.hex("key")?,
                        at: at(&s)?,
                        address: s.free("address", ADDRESS_MAX)?,
                    })
                })?,
            })
        })?;
        if terms.is_empty() {
            return Err(malformed("terms"));
        }
        let zone = Zone {
            own: o.hex("own")?,
            terms,
            gestures: o.list("gestures", |v| {
                let k = Obj::of(v, &["at", "signed"], "gestures")?;
                Ok(Kept {
                    at: at(&k)?,
                    signed: SignedGesture::of_value(k.get("signed"))?,
                })
            })?,
            seen: o
                .list("seen", |v| {
                    let s = Obj::of(v, &["key", "number", "gesture"], "seen")?;
                    Ok((
                        (s.hex("key")?, s.number("number", INTEGER_MAX)?),
                        s.hex("gesture")?,
                    ))
                })?
                .into_iter()
                .collect(),
            stopped: o.list("stopped", key)?.into_iter().collect(),
            closed: o.get("closed").as_bool().ok_or(malformed("closed"))?,
        };
        if zone.state()? == state {
            Ok(zone)
        } else {
            Err(malformed("wire form"))
        }
    }
}

/// Whether a role the zone cannot go on without left, and nobody holds it.
fn gone(terms: &Terms, seats: &[Seat]) -> bool {
    terms.agreement.ends_without.iter().any(|role| {
        let of_role = || seats.iter().filter(|s| s.role == *role);
        of_role().any(|s| s.left) && !of_role().any(|s| !s.left)
    })
}

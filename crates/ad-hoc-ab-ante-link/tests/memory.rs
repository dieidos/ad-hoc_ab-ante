//! What the heap of a Rust program holds once a link ends: what `packages/link/node/test/memory.test.mjs` searches in the module, here in Rust.
//!
//! Every block taken here stays as it was when it is given back: what a program would leave behind can still be read. Searched: the
//! whole heap of this program, both sides in it. Not searched: the stack, the registers, and what the system wrote to disk. Texts do stay:
//! only the keys are zeroed here.

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashSet;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use ad_hoc_ab_ante_envelope::exchange_public;
use ad_hoc_ab_ante_link::*;
use ed25519_dalek::SigningKey;

/// Before each block: the one taken before it, where it begins, its size, whether it is held, and whether it is watched.
struct Head {
    before: *mut Head,
    block: *mut u8,
    size: usize,
    held: AtomicBool,
    watched: bool,
}
struct Keeps;
#[global_allocator]
static KEEPS: Keeps = Keeps;
static LAST: AtomicPtr<Head> = AtomicPtr::new(null_mut());
static WATCH: AtomicBool = AtomicBool::new(false);

/// The layout of a block after its head, and where the block begins.
fn whole(layout: Layout) -> (Layout, usize) {
    Layout::new::<Head>()
        .extend(layout)
        .unwrap_or_else(|_| std::process::abort())
}

// SAFETY: each block is taken from `System` with room for its head, and given back to it with the same layout, or never. `realloc` is
// not written: the one Rust gives takes a new block, copies, and gives the old one back here.
unsafe impl GlobalAlloc for Keeps {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let (all, start) = whole(layout);
        // SAFETY: `all` is not empty: it holds a head.
        let at = unsafe { System.alloc_zeroed(all) };
        if at.is_null() {
            return at;
        }
        // SAFETY: `start` is inside the block taken.
        let block = unsafe { at.add(start) };
        let head = at.cast::<Head>();
        let watched = WATCH.load(SeqCst);
        let mut before = LAST.load(SeqCst);
        loop {
            // SAFETY: the room of the head is ours until it is linked just below, and `all` has its alignment.
            unsafe {
                head.write(Head {
                    before,
                    block,
                    size: layout.size(),
                    held: AtomicBool::new(true),
                    watched,
                })
            };
            if !watched {
                return block;
            }
            match LAST.compare_exchange(before, head, SeqCst, SeqCst) {
                Ok(_) => return block,
                Err(now) => before = now,
            }
        }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let (all, start) = whole(layout);
        // SAFETY: the caller gives back a block that `alloc` made with this layout: its head is `start` bytes before it.
        unsafe {
            let at = block.sub(start);
            let head = &*at.cast::<Head>();
            if head.watched {
                head.held.store(false, SeqCst); // left as it was, for good
            } else {
                System.dealloc(at, all);
            }
        }
    }
}

/// The bytes of every watched block, and whether it is still held. Asked while both sides are at rest. Nothing is watched any more,
/// until it is said again: what is read here is copied out of what is searched.
fn heap() -> Vec<(bool, Vec<u8>)> {
    WATCH.store(false, SeqCst);
    let (mut all, mut at) = (Vec::new(), LAST.load(SeqCst));
    while !at.is_null() {
        // SAFETY: a watched block never goes back to the system, and was zeroed when it was taken: each byte of it can be read.
        unsafe {
            let head = &*at;
            let bytes = std::slice::from_raw_parts(head.block, head.size);
            all.push((head.held.load(SeqCst), bytes.to_vec()));
            at = head.before;
        }
    }
    all
}

const SENTENCE: &str = "the orange heron reads at noon";

/// In how many blocks these bytes lie, raw or in hexadecimal: `[still held, given back]`.
fn lies(heap: &[(bool, Vec<u8>)], raw: &[u8]) -> [usize; 2] {
    let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    [true, false].map(|held| {
        heap.iter()
            .filter(|(h, b)| *h == held && (has(b, raw) || has(b, hex.as_bytes())))
            .count()
    })
}
fn has(all: &[u8], some: &[u8]) -> bool {
    let first = some[0];
    let last = (all.len() + 1).saturating_sub(some.len());
    (0..last).any(|i| all[i] == first && all[i..].starts_with(some))
}

/// Bytes that look drawn at random, as a key does: no zero run, no text.
fn drawn(w: &[u8]) -> bool {
    let mut seen = [false; 256];
    w.iter().for_each(|b| seen[*b as usize] = true);
    seen.iter().filter(|s| **s).count() > 20 && !w.is_ascii()
}

/// The private keys of both sides, found as anybody would who reads this heap: 32 bytes whose public key lies there too.
fn keys(heap: &[(bool, Vec<u8>)]) -> HashSet<[u8; 32]> {
    let at = |step: usize| {
        heap.iter()
            .flat_map(move |(_, b)| b.windows(32).step_by(step))
            .filter(|w| drawn(w))
            .map(|w| w.try_into().unwrap())
            .collect::<HashSet<[u8; 32]>>()
    };
    let there = at(1);
    let mut found = at(4);
    found.retain(|k| {
        there.contains(&SigningKey::from_bytes(k).verifying_key().to_bytes())
            || there.contains(&exchange_public(*k))
    });
    found
}

fn until(what: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !what() {
        assert!(Instant::now() < end, "it never came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// One meeting, one question, one end.
fn meet(lasts: Option<u64>) {
    LAST.store(null_mut(), SeqCst);
    WATCH.store(true, SeqCst);
    let ((to_b, for_b), (to_a, for_a)) = (channel::<String>(), channel::<String>());
    let given = |to: std::sync::mpsc::Sender<String>| {
        Given::new(move |text| drop(to.send(text.to_string()))).confirm(|_: &str| true)
    };
    let offer = Offer::on(["ask"]);
    let offer = lasts.into_iter().fold(offer, |o, s| o.lasts(s));
    let a = listen(offer, given(to_b)).unwrap();
    let b = connect(a.invite().unwrap(), given(to_a)).unwrap();
    for (side, road) in [(b.clone(), for_b), (a.clone(), for_a)] {
        std::thread::spawn(move || road.iter().for_each(|text| side.receive(&text)));
    }
    until(|| a.state() == State::Open && b.state() == State::Open);
    a.subscribe("ask", |q| q, true).unwrap();
    let said = b.call("ask", SENTENCE).unwrap();
    assert_eq!(said.wait(Duration::from_secs(20)).unwrap(), SENTENCE);
    std::thread::sleep(Duration::from_millis(100));

    let during = heap();
    WATCH.store(true, SeqCst);
    if lasts.is_none() {
        a.close();
    } // else the hour comes, and nobody touches the links
    until(|| a.state() == State::Closed && b.state() == State::Closed);
    std::thread::sleep(Duration::from_millis(100));
    let after = heap();

    // The control: two keys a side are found while the link lasts, and a text in what was given back. So the search sees both.
    let keys = keys(&during);
    let held = keys.iter().filter(|k| lies(&during, *k)[0] > 0).count();
    assert_eq!((keys.len(), held), (4, 4));
    assert!(lies(&after, SENTENCE.as_bytes())[1] > 0);
    // Once it ended, no key: neither in what is still held, nor in what was given back.
    for key in &keys {
        assert_eq!(lies(&after, key), [0, 0], "a private key stays");
    }
}

#[test]
fn no_private_key_stays_in_the_heap() {
    meet(None);
    meet(Some(4));
}

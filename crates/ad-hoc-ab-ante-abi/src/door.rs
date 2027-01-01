//! The only way in: three functions, and the memory they share. ⛔ With the allocator of
//! `ad-hoc-ab-ante-wiped`, the only `unsafe` code of the protocol's crates that is ours.
//!
//! `take(n)` gives the address of `n` bytes; the caller writes its text there; `call(address, n)` reads it, zeroes it, frees it and gives
//! `address << 32 | n` of the answer; `give(address, n)` zeroes the answer and frees it.

use std::cell::RefCell;

use zeroize::Zeroize;

use crate::Objects;

thread_local!(static OBJECTS: RefCell<Objects> = RefCell::default());

/// The longest text of one call: a kept place, in hexadecimal, and what goes with it.
const TEXT_MAX: usize = 320 << 20;

/// The address of `n` zeroed bytes, or 0 when `n` is 0 or too great.
#[no_mangle]
pub extern "C" fn take(n: usize) -> *mut u8 {
    if n == 0 || n > TEXT_MAX {
        return core::ptr::null_mut();
    }
    Box::into_raw(vec![0u8; n].into_boxed_slice()).cast()
}

/// # Safety
/// `at` and `n` are those of one `take`, or of one answer, given back once.
unsafe fn back(at: *mut u8, n: usize) -> Vec<u8> {
    // SAFETY: the caller's promise; both kinds are boxed slices of exactly `n` bytes.
    unsafe { Box::from_raw(core::ptr::slice_from_raw_parts_mut(at, n)) }.into_vec()
}

/// What one call may leave on the stack: twice and more what the deepest one was measured to use (23 KiB).
const STACK: usize = 64 << 10;

/// Zeroes what the calls before left under this frame: keys pass there, and the allocator does not see them.
#[inline(never)]
fn stack_wiped() {
    let mut under = [0u64; STACK / 8];
    under.zeroize();
}

/// The call itself, in a frame of its own, so that [`stack_wiped`] reaches it.
#[inline(never)]
fn answered(asked: &[u8]) -> Box<[u8]> {
    OBJECTS.with(|o| {
        // Bytes that are no text are no JSON either.
        let said = o
            .borrow_mut()
            .call(std::str::from_utf8(asked).unwrap_or(""));
        said.into_bytes().into_boxed_slice()
    })
}

/// One call. The text is consumed.
///
/// # Safety
/// `at` came from `take(n)`, with this very `n`, and was not given back.
#[no_mangle]
pub unsafe extern "C" fn call(at: *mut u8, n: usize) -> u64 {
    // SAFETY: the promise above.
    let mut asked = unsafe { back(at, n) };
    let said = answered(&asked);
    stack_wiped();
    asked.zeroize();
    let n = said.len() as u64;
    let at = Box::into_raw(said).cast::<u8>() as usize as u64;
    at << 32 | n
}

/// Gives an answer back, zeroed.
///
/// # Safety
/// `at` and `n` are those of one answer of `call`, given back once.
#[no_mangle]
pub unsafe extern "C" fn give(at: *mut u8, n: usize) {
    // SAFETY: the promise above.
    unsafe { back(at, n) }.zeroize();
}

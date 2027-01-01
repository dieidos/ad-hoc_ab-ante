//! The memory of the two WebAssembly modules: **every byte given back is zeroed first**, so that what a message said does not stay in the
//! module once it was handed over. Copies are made by the protocol, by the JSON reader and by the ciphers: here none is forgotten.
//!
//! Linking this crate is all it takes. It acts on WebAssembly only: a native program keeps the allocator it chose.
//!
//! What it does not reach: the module's own stack, and the copies that JavaScript or Python hold.

#![deny(missing_docs)]

#[cfg(target_arch = "wasm32")]
mod wiped {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::mem::MaybeUninit;

    use zeroize::Zeroize;

    struct Wiped;

    // ⛔ `realloc` is not written, on purpose: the one Rust gives takes a new block, copies, and gives the old one back through `dealloc`,
    // which zeroes it. The system's own would move the bytes and leave the old ones.
    //
    // SAFETY: each call goes to `System`, which keeps the contract of `GlobalAlloc`, with the layout it was given; zeroing happens before
    // the block is given back, and touches nothing else.
    unsafe impl GlobalAlloc for Wiped {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: the caller's promise on `layout`, passed on.
            unsafe { System.alloc(layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            // SAFETY: the same.
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
            // SAFETY: the caller gives back a live block of exactly `layout.size()` bytes that nobody else uses. Some were perhaps never
            // written: `MaybeUninit` asks nothing of them.
            unsafe { std::slice::from_raw_parts_mut(at.cast::<MaybeUninit<u8>>(), layout.size()) }
                .zeroize();
            // SAFETY: the caller's promise: `at` came from `alloc` above, so from `System`, with this layout.
            unsafe { System.dealloc(at, layout) }
        }
    }

    #[global_allocator]
    static WIPED: Wiped = Wiped;
}

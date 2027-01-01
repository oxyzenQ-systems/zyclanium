// SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! The test-build counting allocator: every alloc/realloc in the
//! test binary counts (total calls, total bytes). The steady-state
//! test below uses it to pin the renderer's heap behavior: the
//! per-frame allocation count for IDENTICAL data is CONSTANT -
//! no growth, no leak-by-drift. The shipped binary never rides
//! this (cfg(test) only); the release lane keeps the system
//! allocator untouched.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Total allocation calls since process start (alloc + realloc;
/// dealloc does not allocate).
pub static ALLOC_CALLS: AtomicUsize = AtomicUsize::new(0);
/// Total allocated bytes since process start.
pub static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);

/// The system allocator, wrapped with the counters. Deallocating
/// is the system's own business (the tests measure churn, not
/// liveness of individual blocks).
pub struct Counting;

// SAFETY: Counting forwards every operation to the system
// allocator unchanged; the atomics only observe, never mutate the
// allocation state, so the safety contract is System's own.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: forwarded to System with the caller's layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: forwarded to System; the pointer came from
        // System through this wrapper's alloc/realloc.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(new_size, Ordering::Relaxed);
        // SAFETY: forwarded to System with the caller's layout
        // and the new size.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[cfg(test)]
pub fn alloc_snapshot() -> (usize, usize) {
    (
        ALLOC_CALLS.load(Ordering::Relaxed),
        ALLOC_BYTES.load(Ordering::Relaxed),
    )
}

#[global_allocator]
static COUNTING: Counting = Counting;

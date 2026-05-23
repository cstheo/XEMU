//! Static page arena backing the G-stage page table.
//!
//! Reserves a `[Page4K; ARENA_PAGES]` block in `.bss` and hands out pages via
//! a monotonic bump cursor. `alloc_page` returns a single zero-initialised
//! 4 KiB page; `alloc_root` returns four contiguous pages aligned to 16 KiB
//! (the Sv39x4 root requirement) — rounding the cursor up to the next
//! multiple of 4 first.
//!
//! No free: the arena is a one-shot reservation for boot-time table
//! construction. P3+ will grow this when guest memory has to be backed.

use core::{
    cell::UnsafeCell,
    sync::atomic::{AtomicUsize, Ordering},
};

use super::sv39x4::Pte;

/// Total pages reserved for the hypervisor page-table arena.
///
/// Sized for the Sv39x4 root (4 pages) + identity-map intermediates for the
/// hypervisor image + up to 3 pages of alignment slack consumed when
/// `alloc_root` rounds the cursor up to a multiple of 4. The hypervisor image
/// is well under 1 MiB, so the intermediate count is bounded by one vpn1 table
/// (1 page) and one vpn0 table covering each 2 MiB span (a handful of pages).
pub const ARENA_PAGES: usize = 64;

/// One 4 KiB physical frame, 4 KiB-aligned. Newtype around `[u8; 4096]`.
#[repr(C, align(4096))]
pub struct Page4K(pub [u8; 4096]);

impl Page4K {
    /// Const-context constructor for a zeroed page. Used to initialise the
    /// `ARENA` array at compile time.
    const fn zero() -> Self {
        Page4K([0; 4096])
    }
}

/// Newtype wrapper that promises `Sync` for the boot-time arena. The arena is
/// written via raw pointer arithmetic from a single hart during boot and read
/// only afterward, so `Sync` is upheld by construction.
struct ArenaWrapper(UnsafeCell<[Page4K; ARENA_PAGES]>);

// SAFETY: only the boot hart writes the arena, and only before any other hart
// is unparked from OpenSBI HSM. Reads after boot are immutable.
unsafe impl Sync for ArenaWrapper {}

/// Backing storage for the arena.
static ARENA: ArenaWrapper = ArenaWrapper(UnsafeCell::new([const { Page4K::zero() }; ARENA_PAGES]));

/// Bump cursor: index of the next available page in `ARENA`. Monotonic.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Acquire a fresh zero-initialised 4 KiB page from the arena. Returns `None`
/// if the arena is exhausted.
pub fn alloc_page() -> Option<&'static mut Page4K> {
    let idx = NEXT.fetch_add(1, Ordering::AcqRel);
    if idx >= ARENA_PAGES {
        // Roll the cursor back so subsequent calls also see exhaustion.
        NEXT.store(ARENA_PAGES, Ordering::Release);
        return None;
    }
    // SAFETY: index is in-bounds; the arena lives for `'static`; we serve a
    // unique mutable reference because every cursor value is handed out at
    // most once (monotonic bump). The page is then zeroed before return.
    let page: &'static mut Page4K = unsafe {
        let base: *mut Page4K = (*ARENA.0.get()).as_mut_ptr();
        &mut *base.add(idx)
    };
    page.0.fill(0);
    Some(page)
}

/// Acquire a 16 KiB (4-page) block aligned to 16 KiB; rounds the bump cursor
/// up to the next multiple of 4 first. Returns `None` only on exhaustion;
/// up to three pages of alignment slack are discarded.
pub fn alloc_root() -> Option<&'static mut [Pte; 2048]> {
    // CAS-round the cursor up to the next multiple of 4.
    loop {
        let cur = NEXT.load(Ordering::Acquire);
        let aligned = (cur + 3) & !3;
        if aligned + 4 > ARENA_PAGES {
            return None;
        }
        if NEXT
            .compare_exchange(cur, aligned + 4, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            // SAFETY: indices `[aligned..aligned+4)` are in-bounds; the four
            // pages were just reserved exclusively by this CAS; each Page4K
            // is 4 KiB-aligned and four contiguous Page4Ks at a multiple-of-4
            // index yield a 16 KiB-aligned region. The cast to `[Pte; 2048]`
            // is valid because four 4 KiB pages hold exactly 2048 8-byte
            // entries on RV64 and `Pte` is `#[repr(transparent)]` over a
            // `usize`.
            let root: &'static mut [Pte; 2048] = unsafe {
                let base: *mut Page4K = (*ARENA.0.get()).as_mut_ptr();
                let block: *mut Page4K = base.add(aligned);
                &mut *(block as *mut [Pte; 2048])
            };
            // Zero the 16 KiB root.
            for pte in root.iter_mut() {
                *pte = Pte(0);
            }
            return Some(root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page4k_is_4kib() {
        assert_eq!(core::mem::size_of::<Page4K>(), 4096);
        assert_eq!(core::mem::align_of::<Page4K>(), 4096);
    }
}

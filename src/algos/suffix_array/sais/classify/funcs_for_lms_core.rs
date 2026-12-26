//! Batch extraction of LMS offsets from the dense type bitmap.

use crate::BitString;
use alloc::vec::Vec;

use super::lms_masks;

const fn positions() -> [[u32; 8]; 256] {
    let mut table = [[0; 8]; 256];
    let mut mask = 0;
    while mask < 256 {
        let mut remaining = mask as u32;
        let mut i = 0;
        while remaining != 0 {
            table[mask][i] = remaining.trailing_zeros();
            remaining &= remaining - 1;
            i += 1;
        }
        mask += 1;
    }
    table
}

static POSITIONS: [[u32; 8]; 256] = positions();

pub(super) fn collect(types: &BitString) -> Vec<u32> {
    let count: usize = lms_masks(types)
        .map(|mask| mask.count_ones() as usize)
        .sum();
    // A backend can store eight indices even if only the first few
    // are used. The extra space covers the final partial store.
    let mut rows = Vec::<u32>::with_capacity(count + 8);
    let mut written = 0;
    for (word, mut transitions) in lms_masks(types).enumerate() {
        let mut base = (word * 64) as u32;
        while transitions != 0 {
            let mask = transitions as u8;
            if mask != 0 {
                let n = mask.count_ones() as usize;
                // SAFETY: exactly count output indices will be kept.
                // The allocation has eight additional slots, so an
                // eight-lane store starting at written is in bounds.
                unsafe { append(rows.as_mut_ptr().add(written), base, mask) };
                written += n;
            }
            transitions >>= 8;
            base = base.wrapping_add(8);
        }
    }
    // SAFETY: every kept index has been initialized by append.
    unsafe { rows.set_len(written) };
    rows
}

#[inline]
unsafe fn append(dst: *mut u32, base: u32, mask: u8) {
    #[cfg(all(
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        // SAFETY: enabled at compile time; the caller provides eight slots.
        return unsafe { avx2::append_positions(dst, base, mask) };
    }
    #[cfg(all(
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "sse4.1",
        not(target_feature = "avx2")
    ))]
    {
        // SAFETY: enabled at compile time; the caller provides eight slots.
        return unsafe { sse41::append_positions(dst, base, mask) };
    }
    #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
    {
        // SAFETY: enabled at compile time; the caller provides eight slots.
        return unsafe { neon::append_positions(dst, base, mask) };
    }
    #[allow(unreachable_code)]
    // SAFETY: The caller reserves eight writable slots.
    unsafe {
        scalar::append_positions(dst, base, mask)
    }
}

#[cfg(all(
    any(target_arch = "x86", target_arch = "x86_64"),
    any(test, target_feature = "avx2")
))]
mod avx2;
#[cfg(all(target_arch = "aarch64", any(test, target_feature = "neon")))]
mod neon;
mod scalar;
#[cfg(all(
    any(target_arch = "x86", target_arch = "x86_64"),
    any(test, all(target_feature = "sse4.1", not(target_feature = "avx2")))
))]
mod sse41;

#[cfg(test)]
mod tests_for_backend_equivalence;

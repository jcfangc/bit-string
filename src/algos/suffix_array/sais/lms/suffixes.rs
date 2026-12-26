//! Order LMS suffixes directly using fixed-width packed prefixes.

use super::super::compact::{prefix_key, sort_compact};
use crate::{BitStr, low_mask};
use alloc::vec;

/// A successful sort already has the final LMS suffix order, so SA-IS can
/// proceed straight to its last induction. A failed sort leaves the source
/// LMS list intact for ordinary naming and recursion.
pub(in crate::algos::suffix_array::sais) fn try_sort<const BITS: u8>(
    bits: BitStr<'_>,
    lms: &[u32],
    rows: &mut [u32],
) -> bool {
    let n = bits.bit_len() / BITS as usize;
    let real = lms.len() - 1;
    rows[0] = n as u32;
    if real == 0 {
        return true;
    }

    // The high half carries whole symbols in lexicographic order. The
    // low half stores the remaining length, so a shorter zero-padded
    // prefix precedes an equal longer one. Fill ties shortest first.
    let span = 32 / BITS as usize;
    let shift = 64 - span * BITS as usize;
    let mut keys = vec![0u64; real];
    let mut heads = [0usize; 256];
    let mut previous = [0u64; 256];
    let limit = (real / 32).max(64);
    for (&pos, entry) in lms[..real].iter().rev().zip(&mut keys) {
        let key = prefix_key::<BITS>(bits, pos as usize, span);
        *entry = (key << shift) | (n as u64 - u64::from(pos));
        let digit = (*entry >> 56) as usize;
        heads[digit] += 1;
        // In an oversized bucket, an inversion that survives the next
        // radix digit signals extra sorting work. Fall back before
        // allocating the second workspace.
        if heads[digit] > limit && *entry < previous[digit] && *entry >> 48 == previous[digit] >> 48
        {
            return false;
        }
        previous[digit] = *entry;
    }
    let mut entries = vec![0u64; real];
    let mut sum = 0;
    for count in &mut heads {
        let start = sum;
        sum += *count;
        *count = start;
    }
    for key in keys.iter().copied() {
        let pos = &mut heads[(key >> 56) as usize];
        entries[*pos] = key;
        *pos += 1;
    }

    let mut start = 0;
    let mut budget = real;
    for end in heads {
        let bucket = &mut entries[start..end];
        if !bucket.is_sorted() {
            sort_compact(bucket, shift as u32, &mut keys);
        }
        for group in bucket.chunk_by_mut(|a, b| *a >> shift == *b >> shift) {
            if group.len() > 1 && !resolve::<BITS>(bits, n, group, &mut budget) {
                return false;
            }
        }
        start = end;
    }
    for (&entry, row) in entries.iter().zip(&mut rows[1..]) {
        *row = n as u32 - entry as u32;
    }
    true
}

fn resolve<const BITS: u8>(
    bits: BitStr<'_>,
    n: usize,
    group: &mut [u64],
    budget: &mut usize,
) -> bool {
    let width = BITS as usize;
    let span = 32 / width;
    let chunk = 64 / width;
    let less = |x: u64, y: u64, budget: &mut usize| -> Option<bool> {
        let a = x as u32 as usize;
        let b = y as u32 as usize;
        let mut depth = span;
        while depth < a.min(b) {
            *budget = budget.checked_sub(1)?;
            let wa = bits.get_chunk((n - a + depth) * width);
            let wb = bits.get_chunk((n - b + depth) * width);
            let k = (wa ^ wb).trailing_zeros() as usize / width;
            if k >= a.min(b) - depth {
                break;
            }
            if k < chunk {
                let mask = low_mask(width);
                return Some(((wa >> (k * width)) & mask) < ((wb >> (k * width)) & mask));
            }
            depth += chunk;
        }
        Some(a < b)
    };

    if group.len() > 16 {
        // In an overlapping chain, deleting the same first d symbols
        // from two adjacent suffixes gives the previous pair exactly.
        // One comparison therefore determines the entire chain order.
        // Stable radix passes preserve ascending length within ties.
        // Small buckets sort the entire row, including that length.
        let gap = group[1].wrapping_sub(group[0]);
        if gap > chunk as u64 || !group.windows(2).all(|p| p[1].wrapping_sub(p[0]) == gap) {
            return false;
        }
        let gap = gap as usize;
        if gap > span {
            // Verify any symbols of the common gap outside the key.
            let prefix = |entry: u64| {
                bits.get_chunk((n - entry as u32 as usize) * width) & low_mask(gap * width)
            };
            let first = prefix(group[1]);
            if group[2..].iter().any(|&entry| prefix(entry) != first) {
                return false;
            }
        }
        let Some(forward) = less(group[0], group[1], budget) else {
            return false;
        };
        if !forward {
            group.reverse();
        }
        return true;
    }

    // Bound both the number of insertion moves and the total amount
    // of extra packed text examined across all unresolved groups.
    for i in 1..group.len() {
        let key = group[i];
        let mut j = i;
        while j > 0 {
            let Some(before) = less(key, group[j - 1], budget) else {
                return false;
            };
            if !before {
                break;
            }
            group[j] = group[j - 1];
            j -= 1;
        }
        group[j] = key;
    }
    true
}

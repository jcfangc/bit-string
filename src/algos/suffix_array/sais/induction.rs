//! Bucket-wise final induction on packed codes or small integer names.

use crate::{BitStr, WORD_BITS, code_mask};
use alloc::vec::Vec;

/// Induction visits predecessors in suffix order, so the word-crossing
/// branch is difficult to predict. Both endpoint words exist. When they
/// coincide the upper part contributes only bits outside the code mask.
#[inline]
pub(super) fn predecessor<const BITS: u8>(bits: BitStr<'_>, index: usize) -> u8 {
    let width = BITS as usize;
    if WORD_BITS.is_multiple_of(width) {
        return crate::algos::code_at::<BITS>(bits, index);
    }
    let offset = bits.start() + index * width;
    let words = bits.source().words();
    let lo = words[offset / WORD_BITS];
    let hi = words[(offset + (width - 1)) / WORD_BITS];
    let shift = offset % WORD_BITS;
    // Splitting the left shift keeps both counts below the word size.
    let value = (lo >> shift) | ((hi << 1) << (WORD_BITS - 1 - shift));
    value as u8 & code_mask::<BITS>()
}

/// Each bucket consists of L rows followed by S rows. A predecessor of an
/// L suffix in bucket c is L if its code p is at least c. All p < c
/// buckets have already finished their L rows, so their S predecessors
/// can be parked directly in the unused space behind those L rows.
///
/// During the backward pass, transfer each parked group into its final
/// place after processing the S suffixes of c. This avoids revisiting
/// the L rows or storing a predecessor code or type in every SA entry.
pub(super) fn by_bucket<const SPARSE: bool>(
    code: impl Fn(usize) -> u8,
    counts: &[usize],
    lms: &[u32],
    rows: &mut [u32],
) {
    let n = rows.len() - 1;
    if n == 0 {
        rows[0] = 0;
        return;
    }
    // The unique sentinel is bucket zero in counts. The callback
    // returns zero-based codes for the real symbols only.
    let alphabet = counts.len() - 1;
    debug_assert!((1..=256).contains(&alphabet));
    let mut heads = [0usize; 256];
    let mut tails = [0usize; 256];
    let mut offset = 1;
    for (c, &count) in counts[1..].iter().enumerate() {
        heads[c] = offset;
        offset += count;
        tails[c] = offset - 1;
    }

    // The first LMS suffix is the sentinel, which induces the last
    // real suffix. Other LMS suffixes are sorted by their first code.
    let last = code(n - 1) as usize;
    rows[heads[last]] = (n - 1) as u32;
    heads[last] += 1;
    let mut seeds = &lms[1..];

    // Each parked group contains an S-to-L transition, and there are
    // at most as many of those as LMS positions (the text ends in S).
    // There is also at most one such group per pair of codes p < c.
    let mut groups = Vec::with_capacity(lms.len().min(alphabet * (alphabet - 1) / 2));
    let mut previous = if SPARSE { [0; 256] } else { heads };
    let mut checkpoints = [0usize; 256];
    let mut start = 1;
    for c in 0..alphabet {
        if counts[c + 1] == 0 {
            continue;
        }
        checkpoints[c] = groups.len();
        let mut row = start;
        while row < heads[c] {
            // Equal predecessors extend this bucket beyond the current
            // interval. The interval itself is stable, so several source
            // rows can be loaded together ahead of their scattered writes.
            let stop = heads[c];
            let mut append = |index: u32, rows: &mut [u32]| {
                if index != 0 {
                    let prev = index - 1;
                    let p = code(prev as usize) as usize;
                    // When there are more possible code pairs than rows,
                    // log a group on its first write instead of checking
                    // every lower bucket. Code zero has no lower bucket.
                    if SPARSE && p < c && previous[p] != c {
                        groups.push((p as u32, heads[p] as u32));
                        previous[p] = c;
                    }
                    rows[heads[p]] = prev;
                    heads[p] += 1;
                }
            };
            while stop - row >= 4 {
                let batch: [u32; 4] = rows[row..row + 4].try_into().unwrap();
                for index in batch {
                    append(index, rows);
                }
                row += 4;
            }
            for i in row..stop {
                append(rows[i], rows);
            }
            row = stop;
        }

        // Record only the lower buckets that received S predecessors
        // of this bucket's L rows. Later groups append after these.
        if !SPARSE {
            for p in 0..c {
                if previous[p] != heads[p] {
                    groups.push((p as u32, previous[p] as u32));
                    previous[p] = heads[p];
                }
            }
            previous[c] = heads[c];
        }

        // Only LMS suffixes in the S part of c can induce L predecessors.
        // Each predecessor here is strictly greater than c.
        let split = seeds.partition_point(|&index| code(index as usize) as usize == c);
        for &index in &seeds[..split] {
            let prev = index - 1;
            let p = code(prev as usize) as usize;
            rows[heads[p]] = prev;
            heads[p] += 1;
        }
        seeds = &seeds[split..];
        start += counts[c + 1];
    }

    let mut end = rows.len();
    for c in (0..alphabet).rev() {
        if counts[c + 1] == 0 {
            continue;
        }
        let mut row = end;
        while row > tails[c] + 1 {
            let stop = tails[c] + 1;
            let mut prepend = |index: u32, rows: &mut [u32]| {
                if index != 0 {
                    let prev = index - 1;
                    let p = code(prev as usize) as usize;
                    // A larger predecessor is L-type. Those buckets have
                    // closed, redirecting all discarded writes to row 0.
                    let dest = tails[p];
                    rows[dest] = prev;
                    tails[p] = dest - usize::from(p <= c);
                }
            };
            while row - stop >= 4 {
                let batch: [u32; 4] = rows[row - 4..row].try_into().unwrap();
                for index in batch.into_iter().rev() {
                    prepend(index, rows);
                }
                row -= 4;
            }
            for i in (stop..row).rev() {
                prepend(rows[i], rows);
            }
            row = stop;
        }
        tails[c] = 0;

        // The S rows of c follow its L rows in the final order, hence
        // their predecessors were placed first in this backwards pass.
        // A source interval can overlap its destination. Unconsumed
        // groups always lie strictly before that destination.
        for &(p, first) in &groups[checkpoints[c]..] {
            let p = p as usize;
            let first = first as usize;
            let stop = heads[p];
            tails[p] -= stop - first;
            let dest = tails[p] + 1;
            if dest != first {
                rows.copy_within(first..stop, dest);
            }
            heads[p] = first;
        }
        groups.truncate(checkpoints[c]);
        end -= counts[c + 1];
    }
    rows[0] = n as u32;
}

#[cfg(test)]
mod tests_for_predecessor;

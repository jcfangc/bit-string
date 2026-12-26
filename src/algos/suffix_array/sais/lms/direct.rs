//! Intern repeated LMS substrings before sorting their representatives.

use crate::BitStr;
use alloc::{vec, vec::Vec};

use super::{sort_and_name, sort_groups};

/// A word stores each short substring exactly, including the final LMS
/// character. The top set bit distinguishes lengths even with trailing zeros.
/// On a cache collision we sort one more representative. The sorting pass
/// assigns equal names even to duplicates that missed the cache.
pub(in crate::algos::suffix_array::sais) fn representatives<const BITS: u8>(
    bits: BitStr<'_>,
    lms: &[u32],
    rows: &mut [u32],
) -> (Vec<u32>, usize) {
    let len = lms.len() - 1;
    if len < 64 {
        return sort_and_name::<BITS>(bits, lms, rows);
    }

    let width = usize::from(BITS);
    let slots = len.next_power_of_two().min(1 << 14);
    let shift = 64 - slots.ilog2();
    let mut cache = vec![(0u64, 0u32); slots];
    let mut names = vec![0u32; lms.len()];
    let mut entries = Vec::with_capacity(len.min(1024));
    // The last real substring contains the unique sentinel.
    for (i, pair) in lms[..len].windows(2).enumerate() {
        let start = pair[0] as usize;
        let size = (pair[1] as usize - start + 1) * width;
        if size < 64 {
            let end = 1u64 << size;
            let spelling = (bits.get_chunk(start * width) & (end - 1)) | end;
            let slot = spelling.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> shift;
            let entry = &mut cache[slot as usize];
            if entry.0 == spelling {
                names[i] = entry.1;
                continue;
            }
            *entry = (spelling, i as u32);
        }
        entries.push(i as u64);
        names[i] = i as u32;
    }
    entries.push((len - 1) as u64);
    names[len - 1] = (len - 1) as u32;

    // LMS positions cannot be adjacent, so both arrays fit in SA.
    // If all names are unique the sorted positions are already final.
    let (order, ranks) = rows.split_at_mut(lms.len());
    let count = sort_groups::<BITS>(bits, lms, order, ranks, entries);
    for id in &mut names[..len] {
        *id = ranks[*id as usize];
    }
    (names, count)
}

#[cfg(test)]
mod tests_for_representatives;

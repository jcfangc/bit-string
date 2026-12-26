//! Prefix keys for sorting reduced suffixes and naming LMS substrings.

use alloc::{vec, vec::Vec};

const MAX_BUCKET: usize = 4096;

/// Partition LMS substrings by their first name. Three more names, a
/// completion bit and the LMS ordinal fit in one u64. Narrowing each
/// name from 15 to 13 bits allows 24 index bits instead of 18.
/// An extension sorts before its proper prefix. For length three the
/// fourth digit is the largest marker. For length four use the completion bit.
pub(super) fn prefix_names<const WIDTH: u32>(
    symbols: &[u32],
    lms: &[u32],
    alphabet: usize,
) -> Option<(Vec<u32>, usize)> {
    let index_bits = 63 - 3 * WIDTH;
    let complete = 1u64 << index_bits;
    let mask = complete - 1;
    debug_assert!(alphabet < 1 << WIDTH && lms.len() <= 1 << index_bits);
    let count = lms.len() - 1;
    let mut names = vec![0u32; lms.len()];
    let mut tails = vec![0u32; alphabet];
    for &p in &lms[..count] {
        tails[symbols[p as usize] as usize] += 1;
    }
    bucket_starts(&mut tails);
    let mut keys = vec![0u64; count];
    for (idx, pair) in lms.windows(2).enumerate() {
        let i = pair[0] as usize;
        let x = symbols[i + 1] as u64;
        let y = symbols[i + 2] as u64;
        let z = if pair[1] == pair[0] + 2 {
            (1 << WIDTH) - 1
        } else {
            symbols[i + 3] as u64
        };
        let key = (x << (64 - WIDTH))
            | (y << (64 - 2 * WIDTH))
            | (z << (64 - 3 * WIDTH))
            | (u64::from(pair[1] - pair[0] <= 3) << index_bits)
            | idx as u64;
        let tail = &mut tails[symbols[i] as usize];
        keys[*tail as usize] = key;
        *tail += 1;
    }
    let mut name = 0;
    let mut start = 0;
    for end in tails {
        let end = end as usize;
        if end == start {
            continue;
        }
        let group = &mut keys[start..end];
        group.sort_unstable_by_key(|v| v >> index_bits);
        let mut p = 0;
        while p < group.len() {
            let key = group[p] & !mask;
            let first_idx = (group[p] & mask) as usize;
            let mut q = p + 1;
            name += 1;
            names[first_idx] = name;
            while q < group.len() && group[q] & !mask == key {
                q += 1;
            }
            if q > p + 1 {
                let slice = |id: u64| {
                    let idx = (id & mask) as usize;
                    &symbols[lms[idx] as usize..=lms[idx + 1] as usize]
                };
                if key & complete != 0 {
                    for &row in &group[p + 1..q] {
                        names[(row & mask) as usize] = name;
                    }
                } else if q - p > MAX_BUCKET {
                    return None;
                } else {
                    // Resolve only longer equal-prefix substrings. The
                    // shorter length loses when the common part ties.
                    group[p..q].sort_unstable_by(|&a, &b| {
                        let left = slice(a);
                        let right = slice(b);
                        let len = left.len().min(right.len());
                        left[..len]
                            .cmp(&right[..len])
                            .then_with(|| right.len().cmp(&left.len()))
                    });
                    names[(group[p] & mask) as usize] = name;
                    for i in p + 1..q {
                        name += u32::from(slice(group[i]) != slice(group[i - 1]));
                        names[(group[i] & mask) as usize] = name;
                    }
                }
            }
            p = q;
        }
        start = end;
    }
    Some((names, name as usize + 1))
}

fn bucket_starts(counts: &mut [u32]) {
    let mut start = 0;
    for count in counts {
        let size = *count;
        *count = start;
        start += size;
    }
}

/// For each suffix, store the next two names and its position in three
/// 21-bit fields. A shared prefix cannot have reached the unique zero
/// sentinel. Compare up to eight further names before falling back.
pub(super) fn sort_dense(symbols: &[u32], alphabet: usize) -> Option<Vec<u32>> {
    const MASK: u64 = (1 << 21) - 1;
    let n = symbols.len();
    let mut starts = vec![0u32; alphabet];
    for &code in symbols {
        starts[code as usize] += 1;
    }
    if starts.iter().any(|&count| count as usize > MAX_BUCKET) {
        return None;
    }
    bucket_starts(&mut starts);
    let mut keys = vec![0u64; n];
    let key = |i: usize| {
        let x = symbols.get(i + 1).copied().unwrap_or(0) as u64;
        let y = symbols.get(i + 2).copied().unwrap_or(0) as u64;
        (x << 42) | (y << 21) | i as u64
    };
    for (i, &code) in symbols.iter().enumerate() {
        let entry = &mut starts[code as usize];
        keys[*entry as usize] = key(i);
        *entry += 1;
    }
    let mut start = 0;
    for end in starts {
        let end = end as usize;
        let bucket = &mut keys[start..end];
        start = end;
        if bucket.len() < 2 {
            continue;
        }
        bucket.sort_unstable();
        for group in bucket.chunk_by_mut(|a, b| (a ^ b) & !MASK == 0) {
            if group.len() == 1 {
                continue;
            }
            if group.len() > 64 {
                return None;
            }
            let tail = |row: u64| {
                let offset = (row & MASK) as usize + 3;
                &symbols[offset..n.min(offset + 8)]
            };
            group.sort_unstable_by(|&a, &b| tail(a).cmp(tail(b)));
            if group.windows(2).any(|w| tail(w[0]) == tail(w[1])) {
                return None;
            }
        }
    }
    Some(keys.into_iter().map(|x| (x & MASK) as u32).collect())
}

/// With three-bit digits a 4,096-entry direct-address table covers
/// LMS substrings of three or four names. Digit seven is the end
/// marker. The sentinel maps to rank zero through the first slot.
pub(super) fn table_names(symbols: &[u32], lms: &[u32]) -> Option<(Vec<u32>, usize)> {
    let mut slots = [0u32; 4096];
    let mut names = vec![0u32; lms.len()];
    for (entry, pair) in names.iter_mut().zip(lms.windows(2)) {
        let i = pair[0] as usize;
        let z = match pair[1] - pair[0] {
            2 => 7,
            3 => symbols[i + 3],
            _ => return None,
        };
        let key = (symbols[i] << 9) | (symbols[i + 1] << 6) | (symbols[i + 2] << 3) | z;
        slots[key as usize] = 1;
        *entry = key;
    }
    let mut acc = 0;
    for slot in &mut slots {
        acc += *slot;
        *slot = acc;
    }
    for entry in &mut names {
        *entry = slots[*entry as usize];
    }
    Some((names, acc as usize + 1))
}

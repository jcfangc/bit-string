//! Dense alphabets let each unique first name determine a suffix's
//! exact rank. Only the remaining buckets need storage for collisions.

use crate::{WORD_BITS, low_mask};
use alloc::{vec, vec::Vec};

const MAX_BUCKET: usize = 96;
const MAX_CHUNKS: usize = 4;

type Link = (u32, u32); // suffix position and previous link

// The first repeat in a bucket adds links for both occurrences.
// Each subsequent repeat adds just one.
const MAX_LINKS_PER_REPEAT: usize = 2;

/// Fraction of positions with distinct names across the whole reduced text.
struct DistinctNameRatio {
    distinct_names: usize,
    total_positions: usize,
}

/// Budget one reduced text (one u32 per position) for collision links.
/// One repeat can cost two links of two u32s each, so every four
/// positions must contribute at least three distinct names on average.
/// Computing an exact collision histogram before this test adds a scan.
/// In a sweep of 48 inputs of 1,048,576 symbols (one to eight bits), relaxing
/// this guard with exact counts changed just three recursive decisions.
const fn min_distinct_ratio() -> DistinctNameRatio {
    let total_positions = MAX_LINKS_PER_REPEAT * size_of::<Link>() / size_of::<u32>();
    DistinctNameRatio {
        distinct_names: total_positions - 1,
        total_positions,
    }
}

const MIN_DISTINCT_RATIO: DistinctNameRatio = min_distinct_ratio();

pub(super) const fn fits_link_budget(len: usize, alphabet: usize) -> bool {
    let ratio = MIN_DISTINCT_RATIO;
    // Each full group pays for one repeat. Divide first to avoid overflow.
    let repeats_per_group = ratio.total_positions - ratio.distinct_names;
    let max_repeats = (len / ratio.total_positions) * repeats_per_group;
    len - alphabet <= max_repeats
}

/// Dense first-symbol buckets, storing only collisions in a separate
/// list. Singleton suffixes go directly into their final output bucket.
pub(super) fn dense_links(symbols: &[u32], alphabet: usize) -> Option<Vec<u32>> {
    const EMPTY: u32 = u32::MAX;
    const SIGN: u32 = 1 << 31;

    let len = symbols.len();
    if !fits_link_budget(len, alphabet) {
        return None;
    }
    let index_bits = (len - 1).ilog2() as usize + 1;
    // A head is either EMPTY, an untagged suffix offset, or a tagged
    // index into links. The caller guarantees offsets below 2^31.
    let mut heads = vec![EMPTY; alphabet];
    let collision_bound = MAX_LINKS_PER_REPEAT * (len - alphabet);
    let mut links = Vec::<Link>::with_capacity(collision_bound);
    for (i, &name) in symbols.iter().enumerate() {
        let head = &mut heads[name as usize];
        if *head == EMPTY {
            *head = i as u32;
            continue;
        }
        let previous = if *head & SIGN == 0 {
            let previous = links.len() as u32;
            links.push((*head, EMPTY));
            previous
        } else {
            *head & !SIGN
        };
        *head = links.len() as u32 | SIGN;
        links.push((i as u32, previous));
    }
    let width = (alphabet - 1).ilog2() as usize + 1;
    let span = (WORD_BITS - index_bits) / width;
    if span == 0 {
        return None;
    }
    let prefix = |position, count| integer_prefix(symbols, width, position, count);
    let mut rows = Vec::with_capacity(len);
    let mut group = [0u32; MAX_BUCKET];
    for head in heads {
        if head == EMPTY {
            continue;
        }
        if head & SIGN == 0 {
            rows.push(head);
            continue;
        }
        let mut link = head & !SIGN;
        let mut count = 0;
        while link != EMPTY {
            if count == group.len() {
                return None;
            }
            let (index, next) = links[link as usize];
            group[count] = index;
            count += 1;
            link = next;
        }
        resolve_group(&mut group[..count], len, index_bits, span, 1, &prefix)?;
        rows.extend_from_slice(&group[..count]);
    }
    Some(rows)
}

fn resolve_group(
    rows: &mut [u32],
    len: usize,
    index_bits: usize,
    span: usize,
    depth: usize,
    prefix: &impl Fn(usize, usize) -> u64,
) -> Option<()> {
    if depth > MAX_CHUNKS * span {
        return None;
    }
    let mut keys = [0u64; MAX_BUCKET];
    let keys = &mut keys[..rows.len()];
    let mask = low_mask(index_bits);
    for (key, &row) in keys.iter_mut().zip(rows.iter()) {
        *key = (prefix(row as usize + depth, span) << index_bits) | (len - 1 - row as usize) as u64;
    }
    keys.sort_unstable();
    for (row, &key) in rows.iter_mut().zip(keys.iter()) {
        *row = (len - 1 - (key & mask) as usize) as u32;
    }
    let mut start = 0;
    while start < keys.len() {
        let mut end = start + 1;
        while end < keys.len() && keys[end] >> index_bits == keys[start] >> index_bits {
            end += 1;
        }
        // The trailing zero sentinel is unique. An equal padded prefix
        // of two distinct suffixes cannot have reached either sentinel.
        if end - start > 1 {
            resolve_group(
                &mut rows[start..end],
                len,
                index_bits,
                span,
                depth + span,
                prefix,
            )?;
        }
        start = end;
    }
    Some(())
}

#[inline]
fn integer_prefix(symbols: &[u32], width: usize, position: usize, count: usize) -> u64 {
    let valid = symbols.len().saturating_sub(position).min(count);
    if valid == 0 {
        return 0;
    }
    let mut key = 0;
    for &name in &symbols[position..position + valid] {
        key = (key << width) | u64::from(name);
    }
    key << ((count - valid) * width)
}

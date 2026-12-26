//! Integer SA-IS for the reduced text. All names preceding the unique
//! zero sentinel are positive. Small packed keys can therefore use zero
//! padding without changing suffix order.

use super::{bucket_bounds, classify::reduced::classify, induction, sais_with_buckets, single_lms};
use alloc::{vec, vec::Vec};

mod buckets;
mod funcs_for_prefix;
mod small;

use funcs_for_prefix::{prefix_names, sort_dense, table_names};

/// Sort the dense LMS names in text order, including the trailing sentinel.
/// Try increasingly general methods. Every unresolved prefix tie reaches
/// another exact sorter or the ordinary SA-IS induction below.
pub(super) fn sort(symbols: &[u32], alphabet: usize) -> Vec<u32> {
    // Each name comes from a disjoint L-to-S pair of a text with at
    // most u32::MAX rows, including the sentinel. The high bit is free
    // for the tags used by linked buckets and induction at every level.
    debug_assert!(symbols.len() <= (u32::MAX / 2) as usize);
    debug_assert!(alphabet <= symbols.len());
    if let Some(rows) = small::try_sort(symbols, alphabet) {
        return rows;
    }
    if let Some(rows) = buckets::dense_links(symbols, alphabet) {
        return rows;
    }
    // Try bounded local ordering for medium-density names, where a
    // first-symbol bucket averages roughly eight entries or fewer.
    if symbols.len() <= 1 << 21
        && alphabet >= symbols.len() / 8
        && let Some(rows) = sort_dense(symbols, alphabet)
    {
        return rows;
    }
    let classified = classify(symbols, alphabet);

    let lms = &classified.lms;
    if lms.len() == 1 {
        return single_lms(symbols.len(), |i| symbols[i]);
    }
    // Amortize the fixed table on longer texts. Sparse LMS arrays can
    // have long common prefixes and use ordinary induction below.
    let named = if alphabet < 8 && symbols.len() >= 1024 {
        table_names(symbols, lms)
    } else if lms.len() <= symbols.len() / 8 {
        None
    } else if alphabet < 1 << 15 && lms.len() <= 1 << 18 {
        prefix_names::<15>(symbols, lms, alphabet)
    } else if alphabet < 1 << 13 && lms.len() <= 1 << 24 {
        prefix_names::<13>(symbols, lms, alphabet)
    } else {
        None
    };
    if let Some((names, alphabet)) = named {
        let order = if names.len() == alphabet {
            let mut order = vec![0u32; lms.len()];
            for (&position, &rank) in lms.iter().zip(&names) {
                order[rank as usize] = position;
            }
            order
        } else {
            let mut order = sort(&names, alphabet);
            for entry in &mut order {
                *entry = lms[*entry as usize];
            }
            order
        };
        let mut rows = vec![0u32; symbols.len()];
        if alphabet_fits_buckets(symbols.len(), classified.counts.len()) {
            induction::by_bucket::<false>(
                |i| (symbols[i] - 1) as u8,
                &classified.counts,
                &order,
                &mut rows,
            );
        } else {
            let mut buckets = vec![0u32; classified.counts.len()];
            induce(symbols, &classified.counts, &order, &mut rows, &mut buckets);
        }
        return rows;
    }
    sais_with_buckets(
        classified,
        |a, b, n| symbols[a..a + n] == symbols[b..b + n],
        sort,
        |_, counts, lms, rows, buckets| induce(symbols, counts, lms, rows, buckets),
    )
}

// The zero sentinel takes a separate slot. Use the same small-alphabet
// pass as the top level only when there is room for its checkpoints.
fn alphabet_fits_buckets(len: usize, alphabet: usize) -> bool {
    alphabet <= 257 && len >= (alphabet - 1) * (alphabet - 2) / 2
}

/// Every LMS seed has an L-type predecessor. Each induced row records
/// whether its own predecessor is S-type in the high bit. This bit is
/// available even when a full code and the index cannot share one u32.
/// Zero represents both an empty slot and the suffix with no predecessor.
fn induce(symbols: &[u32], counts: &[usize], lms: &[u32], rows: &mut [u32], buckets: &mut [u32]) {
    const SIGN: u32 = 1 << 31;
    rows.fill(0);
    bucket_bounds(counts, buckets, true);
    for &i in lms.iter().rev() {
        let cursor = &mut buckets[symbols[i as usize] as usize];
        *cursor -= 1;
        rows[*cursor as usize] = i;
    }
    // Equal symbols inherit the L-type of the suffix just induced.
    bucket_bounds(counts, buckets, false);
    for i in 0..rows.len() {
        let index = rows[i];
        if index as i32 > 0 {
            let prev = index - 1;
            let code = symbols[prev as usize];
            let before = symbols[prev.saturating_sub(1) as usize];
            let cursor = &mut buckets[code as usize];
            rows[*cursor as usize] = prev | (u32::from(before < code) << 31);
            *cursor += 1;
        }
    }
    // The reverse pass inherits S on equality. Clear each tag as it
    // is consumed, including those written earlier in this pass.
    bucket_bounds(counts, buckets, true);
    for i in (0..rows.len()).rev() {
        let index = rows[i];
        if index & SIGN != 0 {
            rows[i] = index & !SIGN;
            let prev = (index & !SIGN) - 1;
            let code = symbols[prev as usize];
            let before = symbols[prev.saturating_sub(1) as usize];
            let cursor = &mut buckets[code as usize];
            *cursor -= 1;
            rows[*cursor as usize] = prev | (u32::from(before <= code && prev != 0) << 31);
        }
    }
}

#[cfg(test)]
mod tests_for_reduced;

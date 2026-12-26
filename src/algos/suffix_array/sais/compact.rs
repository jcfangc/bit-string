//! Fixed-width integer radix sorting on rows that also carry their index.

use crate::{BitStr, low_mask};
use alloc::{vec, vec::Vec};

/// Put the first symbol in the most significant digit of a fixed-width
/// key. The view zero-pads the final word. Callers distinguish a short
/// suffix from real trailing zeros using the length stored with the key.
#[inline]
pub(super) fn prefix_key<const BITS: u8>(bits: BitStr<'_>, position: usize, count: usize) -> u64 {
    let width = BITS as usize;
    let span = count * width;
    debug_assert!((1..=64).contains(&span));
    let raw = bits.get_chunk(position * width);
    match BITS {
        1 => raw.reverse_bits() >> (64 - span),
        2 => {
            let reversed = raw.reverse_bits();
            (((reversed & 0x5555_5555_5555_5555) << 1) | ((reversed & 0xaaaa_aaaa_aaaa_aaaa) >> 1))
                >> (64 - span)
        }
        4 => {
            let reversed = raw.swap_bytes();
            (((reversed & 0x0f0f_0f0f_0f0f_0f0f) << 4) | ((reversed & 0xf0f0_f0f0_f0f0_f0f0) >> 4))
                >> (64 - span)
        }
        8 => raw.swap_bytes() >> (64 - span),
        _ => {
            let mask = (1u64 << BITS) - 1;
            let mut key = 0;
            let mut word = raw;
            for _ in 0..count {
                key = (key << BITS) | (word & mask);
                word >>= BITS;
            }
            key
        }
    }
}

pub(super) fn sort_compact(rows: &mut [u64], index_bits: u32, scratch: &mut [u64]) {
    if rows.len() < 2 {
        return;
    }
    if rows.len() <= 64 {
        rows.sort_unstable();
        return;
    }
    let mask = !low_mask(index_bits as usize);
    let first = rows[0];
    let changed = rows.iter().fold(0, |acc, &row| acc | (row ^ first)) & mask;
    if changed != 0 {
        let shift = ((63 - changed.leading_zeros()) / 8) * 8;
        if rows.len() >= 512 && shift >= 8 && (mask >> (shift - 8) & 255) != 0 {
            sort_two_bytes(rows, mask, shift, scratch);
            if finish(rows, mask) {
                return;
            }
        }
        radix(rows, mask, shift, scratch);
    }
}

// Stable counting passes on the two highest varying bytes. This leaves
// small subgroups for the bounded insertion pass, even when the keys
// share a long prefix.
fn sort_two_bytes(rows: &mut [u64], mask: u64, shift: u32, scratch: &mut [u64]) {
    let digit = |row: u64, shift| ((row & mask) >> shift & 255) as usize;
    let mut lo = [0; 256];
    let mut hi = [0; 256];
    for &row in rows.iter() {
        lo[digit(row, shift - 8)] += 1;
        hi[digit(row, shift)] += 1;
    }
    scatter(
        rows,
        scratch,
        lo,
        hi,
        |row| digit(row, shift - 8),
        |row| digit(row, shift),
    );
}

#[inline]
fn scatter(
    rows: &mut [u64],
    scratch: &mut [u64],
    mut lo: [usize; 256],
    mut hi: [usize; 256],
    lower: impl Fn(u64) -> usize,
    upper: impl Fn(u64) -> usize,
) {
    starts(&mut lo, 0);
    starts(&mut hi, 0);
    let scratch = &mut scratch[..rows.len()];
    for &row in rows.iter() {
        let next = &mut lo[lower(row)];
        scratch[*next] = row;
        *next += 1;
    }
    for &row in scratch.iter() {
        let next = &mut hi[upper(row)];
        rows[*next] = row;
        *next += 1;
    }
}

// A linear movement budget bounds the work even on large equal-prefix
// buckets. The caller finishes with radix sorting if it is exhausted.
fn finish(rows: &mut [u64], mask: u64) -> bool {
    let mut budget = rows.len();
    for i in 1..rows.len() {
        let key = rows[i];
        let mut j = i;
        while j > 0 && rows[j - 1] & mask > key & mask {
            if budget == 0 {
                rows[j] = key;
                return false;
            }
            rows[j] = rows[j - 1];
            j -= 1;
            budget -= 1;
        }
        rows[j] = key;
    }
    true
}

fn radix(rows: &mut [u64], mask: u64, shift: u32, scratch: &mut [u64]) {
    if rows.len() <= 64 {
        rows.sort_unstable();
        return;
    }
    let digit = |key: u64| ((key & mask) >> shift & 255) as usize;
    let mut ends = [0; 256];
    for &row in rows.iter() {
        ends[digit(row)] += 1;
    }
    starts(&mut ends, 0);
    let scratch = &mut scratch[..rows.len()];
    for &row in rows.iter() {
        let i = &mut ends[digit(row)];
        scratch[*i] = row;
        *i += 1;
    }
    rows.copy_from_slice(scratch);
    if shift >= 8 && (mask >> (shift - 8) & 255) != 0 {
        let mut start = 0;
        for end in ends {
            if end - start > 1 {
                radix(&mut rows[start..end], mask, shift - 8, scratch);
            }
            start = end;
        }
    }
}

fn starts(counts: &mut [usize; 256], mut total: usize) {
    for count in counts {
        let n = *count;
        *count = total;
        total += n;
    }
}

// Read each source word once, visiting suffixes from shortest to longest.
// New symbols enter the high end of the numeric lexicographic key.
#[inline]
fn prefixes<const BITS: u8>(
    bits: BitStr<'_>,
    mut visit: impl FnMut(usize, u64) -> Option<()>,
) -> Option<()> {
    let width = usize::from(BITS);
    let mut end = bits.bit_len() / width;
    let mut prefix = 0;
    while end > 0 {
        let start = end.saturating_sub(64 / width);
        let word = bits.get_chunk(start * width);
        for i in (start..end).rev() {
            let current = word >> ((i - start) * width);
            prefix = (prefix >> width) | (current << (64 - width));
            visit(i, prefix)?;
        }
        end = start;
    }
    Some(())
}

/// For short texts with small first-symbol buckets, two counting passes
/// can order all suffixes before induction would pay for its bucket setup.
/// Keep 16 bits for length and use all remaining whole prefix symbols.
pub(super) fn short_order<const BITS: u8>(bits: BitStr<'_>) -> Option<Vec<usize>> {
    let len = bits.bit_len() / usize::from(BITS);
    debug_assert!(len <= u16::MAX as usize);
    let span = 48 / usize::from(BITS);
    let mask = !low_mask(64 - span * usize::from(BITS));
    let mut keys = Vec::with_capacity(len + 1);
    keys.push(0);
    let lower = |key: u64| (key >> 48) as u8 as usize;
    let upper = |key: u64| (key >> 56) as usize;
    let mut lo = [0; 256];
    let mut hi = [0; 256];
    lo[0] = 1;
    hi[0] = 1;
    let mut previous = 0;
    prefixes::<BITS>(bits, |i, prefix| {
        let key = prefix & mask;
        // Bound each high-byte bucket by the number of low-byte bins.
        // Adjacent equal full keys already prove the order is unresolved.
        hi[upper(key)] += 1;
        if hi[upper(key)] > 256 || (key == previous && len - i > span) {
            return None;
        }
        previous = key;
        lo[lower(key)] += 1;
        keys.push(key | (len - i) as u64);
        Some(())
    })?;
    scatter(&mut keys, &mut vec![0; len + 1], lo, hi, lower, upper);
    if !finish(&mut keys, mask) {
        return None;
    }
    // Stable passes preserve shorter suffixes first on zero padding.
    // A tie between two full prefixes still needs ordinary induction.
    if keys
        .windows(2)
        .any(|p| (p[0] ^ p[1]) & mask == 0 && p[0] as u16 as usize >= span)
    {
        return None;
    }
    Some(
        keys.into_iter()
            .map(|key| len - key as u16 as usize)
            .collect(),
    )
}

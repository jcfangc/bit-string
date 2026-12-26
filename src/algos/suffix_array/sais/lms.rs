//! Order LMS suffixes directly or name their substrings and sort the reduced text.

use crate::{BitStr, code_mask, low_mask};
use alloc::{vec, vec::Vec};

use super::compact::sort_compact;

mod direct;
mod suffixes;

/// A packed prefix can settle the order of whole LMS suffixes. On a
/// tie that exceeds the comparison budget, name the LMS substrings
/// instead. Repeated names need the order of the remaining names too.
pub(super) fn order<const BITS: u8>(bits: BitStr<'_>, lms: &mut Vec<u32>, rows: &mut [u32]) {
    let len = lms.len();
    if !suffixes::try_sort::<BITS>(bits, lms, rows) {
        let (names, count) = direct::representatives::<BITS>(bits, lms, rows);
        if count < len {
            let mut order = super::reduced::sort(&names, count);
            for i in &mut order {
                *i = lms[*i as usize];
            }
            *lms = order;
            return;
        }
    }
    lms.copy_from_slice(&rows[..len]);
}

// LSD-packed source word -> lexicographic key with an extra bit per code.
// Global sentinel is zero, real symbols are shifted by one, and the LMS
// end marker is greater than every real symbol. This orders a proper
// extension before its shorter LMS prefix.
#[inline]
fn key<const BITS: u8>(
    bits: BitStr<'_>,
    start: usize,
    end: usize,
    depth: usize,
    digits: usize,
) -> u64 {
    let width = usize::from(BITS);
    let len = bits.bit_len() / width;
    let position = start + depth;
    let valid = (end + 1).saturating_sub(position).min(digits);
    let real = valid.min(len.saturating_sub(position));
    let mut value = encoded_codes::<BITS>(bits, position, real);
    if real < digits {
        value = (value << (width + 1)) | if real < valid { 0 } else { (1u64 << width) + 1 };
        value <<= (digits - real - 1) * (width + 1);
    }
    value
}

#[inline]
fn encoded_codes<const BITS: u8>(bits: BitStr<'_>, position: usize, real: usize) -> u64 {
    let width = usize::from(BITS);
    if real == 0 {
        return 0;
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    if BITS == 7 {
        use crate::traits::WordCodes;

        // Each seven-bit code has a spare carry bit after expansion.
        // Adding one before reversal cannot carry into the next byte.
        let raw = bits.get_chunk(position * width);
        // SAFETY: BMI2 is enabled at compile time.
        let bytes = unsafe { core::arch::x86_64::_pdep_u64(raw, 0x7f7f_7f7f_7f7f_7f7f) };
        let names = bytes + const { crate::lane_ones(8) };
        return names.reverse_codes::<8>(real);
    }
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    if matches!(BITS, 1 | 2 | 4 | 8) {
        let ordered = super::compact::prefix_key::<BITS>(bits, position, real);
        let ones = const { crate::lane_ones(BITS as usize + 1) };
        let fields = ones * u64::from(code_mask::<BITS>());
        // SAFETY: BMI2 is enabled at compile time. Each carry from +1
        // fits in its own expanded digit, including the largest code.
        let expanded = unsafe { core::arch::x86_64::_pdep_u64(ordered, fields) };
        return expanded + (ones & low_mask(real * (width + 1)));
    }
    let mut word = bits.get_chunk(position * width);
    let mask = u64::from(code_mask::<BITS>());
    let mut value = 0;
    for _ in 0..real {
        value = (value << (width + 1)) | ((word & mask) + 1);
        word >>= width;
    }
    value
}

/// For a short list we can sort every LMS substring without a cache.
fn sort_and_name<const BITS: u8>(
    bits: BitStr<'_>,
    lms: &[u32],
    rows: &mut [u32],
) -> (Vec<u32>, usize) {
    let mut names = vec![0; lms.len()];
    let entries = (0..(lms.len() - 1) as u64).collect();
    let count = sort_groups::<BITS>(bits, lms, rows, &mut names, entries);
    (names, count)
}

/// Refine equal prefixes in fixed-width chunks through the next LMS
/// position. The sentinel has rank zero and needs no sorting.
fn sort_groups<const BITS: u8>(
    bits: BitStr<'_>,
    lms: &[u32],
    rows: &mut [u32],
    names: &mut [u32],
    mut entries: Vec<u64>,
) -> usize {
    rows[0] = *lms.last().unwrap();
    if entries.is_empty() {
        return 1;
    }
    let len = entries.len();
    // A subset of representatives still carries the original LMS indices.
    let index_bits = (lms.len() - 1).ilog2() + 1;
    let mask = low_mask(index_bits as usize);
    let digits = (64 - index_bits as usize) / (usize::from(BITS) + 1);
    // Sparse representatives often share many high bytes. For bounded
    // groups integer sorting avoids repeated counting/scattering passes.
    let compare = len < lms.len() - 1 && len <= 1 << 20;
    let mut pending = vec![(0, len, 0)];
    let mut scratch = if compare { Vec::new() } else { vec![0; len] };
    while let Some((start, end, depth)) = pending.pop() {
        let group = &mut entries[start..end];
        for entry in group.iter_mut() {
            let i = (*entry & mask) as usize;
            let value = key::<BITS>(bits, lms[i] as usize, lms[i + 1] as usize, depth, digits);
            *entry = (value << index_bits) | i as u64;
        }
        if compare {
            group.sort_unstable();
        } else {
            sort_compact(group, index_bits, &mut scratch);
        }
        let mut a = 0;
        while a < group.len() {
            let mut b = a + 1;
            while b < group.len() && group[b] >> index_bits == group[a] >> index_bits {
                b += 1;
            }
            let i = (group[a] & mask) as usize;
            let length = (lms[i + 1] - lms[i]) as usize + 1;
            if b - a > 1 && length >= depth + digits {
                pending.push((start + a, start + b, depth + digits));
            } else {
                // The final row position of this group is already known.
                // It provisionally names every identical LMS substring.
                for &entry in &group[a..b] {
                    names[(entry & mask) as usize] = (start + a + 1) as u32;
                }
            }
            a = b;
        }
    }
    let mut previous = 0;
    let mut dense = 0;
    for (slot, entry) in rows[1..=len].iter_mut().zip(entries) {
        let i = (entry & mask) as usize;
        *slot = lms[i];
        let name = names[i];
        if previous != name {
            dense += 1;
        }
        previous = name;
        names[i] = dense;
    }
    dense as usize + 1
}

#[cfg(test)]
mod tests_for_keys;

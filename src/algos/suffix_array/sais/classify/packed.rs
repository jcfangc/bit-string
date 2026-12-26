//! S/L classification over compressed source words.

use alloc::vec;

use crate::{BitStr, BitString, WORD_BITS, low_mask, traits::WordsEdit, word_len};

use super::{Classification, compact, finish, lane_mask};

#[cfg(all(
    any(target_arch = "x86", target_arch = "x86_64"),
    any(test, target_feature = "avx2")
))]
mod avx2;
pub(super) mod extract;
mod limits;
#[cfg(all(target_arch = "aarch64", any(test, target_feature = "neon")))]
mod neon;
#[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
mod planes;
#[cfg(all(
    any(target_arch = "x86", target_arch = "x86_64"),
    any(test, all(target_feature = "sse4.1", not(target_feature = "avx2")))
))]
mod sse41;

#[cfg(test)]
mod tests_for_backend_equivalence;

/// For a binary alphabet every one is L-type, and every zero before
/// the final one is S-type. Zeros after the final one are L-type.
fn binary(bits: BitStr<'_>) -> Classification<u32> {
    let len = bits.bit_len();
    let mut words = vec![0; word_len(len + 1)];
    words[len / WORD_BITS] = 1 << (len % WORD_BITS);
    let mut seen_one = false;
    let mut ones = 0;
    let mut end = len;
    while end != 0 {
        let start = (end - 1) / WORD_BITS * WORD_BITS;
        let take = end - start;
        let valid = low_mask(take);
        let value = bits.get_chunk(start) & valid;
        ones += value.count_ones() as usize;
        let s = if seen_one {
            !value & valid
        } else if value != 0 {
            seen_one = true;
            !value & low_mask(WORD_BITS - value.leading_zeros() as usize)
        } else {
            0
        };
        words[start / WORD_BITS] |= s;
        end = start;
    }
    finish(words, len, vec![1, len - ones, ones])
}

#[inline]
fn equal(a: u64, b: u64, low: u64, high: u64) -> u64 {
    let diff = a ^ b;
    !(diff | ((diff | high).wrapping_sub(low))) & high
}

/// Compare neighboring fields in four independent source words. Each
/// result is a dense bitmask with one bit per complete source field.
#[inline]
fn scalar<const BITS: u8>(left: &[u64; 4], right: &[u64; 4]) -> ([u64; 4], [u64; 4]) {
    let low = lane_mask::<BITS>();
    let high = low << (BITS - 1);
    let mut lt = [0; 4];
    let mut eq = [0; 4];
    for i in 0..4 {
        let a = left[i];
        let b = right[i];
        let lower_ge = ((a | high).wrapping_sub(b & !high)) & high;
        lt[i] = compact::<BITS>(((!a & b) | (!(a ^ b) & !lower_ge)) & high, high);
        eq[i] = compact::<BITS>(equal(a, b, low, high), high);
    }
    (lt, eq)
}

#[inline]
fn compare<const BITS: u8>(left: &[u64; 4], right: &[u64; 4]) -> ([u64; 4], [u64; 4]) {
    #[cfg(all(
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        // SAFETY: enabled at compile time, both arrays have four words.
        return unsafe { avx2::compare::<BITS>(left, right) };
    }
    #[cfg(all(
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "sse4.1",
        not(target_feature = "avx2")
    ))]
    {
        // SAFETY: enabled at compile time, both arrays have four words.
        return unsafe { sse41::compare::<BITS>(left, right) };
    }
    #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
    {
        // SAFETY: enabled at compile time, both arrays have four words.
        return unsafe { neon::compare::<BITS>(left, right) };
    }
    #[allow(unreachable_code)]
    scalar::<BITS>(left, right)
}

/// The scalar block path counts one symbol value at a time. For SIMD,
/// count over sparse bit planes at widths 2–4 and shard larger alphabets.
#[inline]
fn count<const BITS: u8, const SCALAR: bool>(word: u64, take: usize, counts: &mut [usize]) {
    if BITS >= 5 {
        count_sharded::<BITS>(word, take, counts);
        return;
    }
    let width = BITS as usize;
    let low = lane_mask::<BITS>();
    let valid = low_mask(take * width);
    if SCALAR {
        let high = low << (width - 1);
        for code in 0..1usize << BITS {
            counts[code + 1] +=
                (equal(word, code as u64 * low, low, high) & valid).count_ones() as usize;
        }
    } else {
        let valid = valid & low;
        count_planes::<BITS>(
            [
                word & valid,
                (word >> 1) & valid,
                (word >> 2) & valid,
                (word >> 3) & valid,
            ],
            valid,
            take,
            counts,
        );
    }
}

// Both sparse packed fields and dense bit planes use the same histogram.
#[inline]
fn count_planes<const BITS: u8>(
    [a, b, c, d]: [u64; 4],
    valid: u64,
    take: usize,
    counts: &mut [usize],
) {
    if BITS == 2 {
        let both = (a & b).count_ones() as usize;
        let a_only = a.count_ones() as usize - both;
        let b_only = b.count_ones() as usize - both;
        counts[1] += take - a_only - b_only - both;
        counts[2] += a_only;
        counts[3] += b_only;
        counts[4] += both;
    } else {
        let groups = [valid & !a & !b, a & !b, !a & b, a & b];
        for (i, group) in groups.into_iter().enumerate() {
            if BITS == 3 {
                let upper = (group & c).count_ones() as usize;
                counts[i + 1] += group.count_ones() as usize - upper;
                counts[i + 5] += upper;
            } else {
                let lower = group & !c;
                let upper = group & c;
                let lo_one = (lower & d).count_ones() as usize;
                let hi_one = (upper & d).count_ones() as usize;
                counts[i + 1] += lower.count_ones() as usize - lo_one;
                counts[i + 5] += upper.count_ones() as usize - hi_one;
                counts[i + 9] += lo_one;
                counts[i + 13] += hi_one;
            }
        }
    }
}

/// Four independent histogram counters per symbol break the long
/// update dependency chain on repeated codes. The final reduction is
/// bounded by the size of the declared alphabet.
#[inline]
fn count_sharded<const BITS: u8>(mut word: u64, mut take: usize, counts: &mut [usize]) {
    let width = BITS as usize;
    let mask = low_mask(width);
    while take >= 4 {
        for lane in 0..4 {
            counts[4 * ((word & mask) as usize + 1) + lane] += 1;
            word >>= width;
        }
        take -= 4;
    }
    for lane in 0..take {
        counts[4 * ((word & mask) as usize + 1) + lane] += 1;
        word >>= width;
    }
}

/// Compare packed words and join their masks into 64 S/L flags at a
/// time. Adjacent source groups share a boundary symbol. On x86-64
/// without SSE4.1 the four-bit classifier uses simple shift propagation
/// and scalar LMS extraction.
fn blocked<const BITS: u8, const SCALAR: bool>(bits: BitStr<'_>) -> Classification<u32> {
    debug_assert!((2..=8).contains(&BITS));
    let width = BITS as usize;
    let len = bits.bit_len() / width;
    let lanes = WORD_BITS / width;
    let mask = low_mask(width);
    let mut words = vec![0; word_len(len + 1)];
    words[len / WORD_BITS] = 1 << (len % WORD_BITS);
    let alphabet = (1usize << BITS) + 1;
    let mut counts = vec![0; if BITS >= 5 { alphabet * 4 } else { alphabet }];
    counts[0] = 1;
    let mut following = 0;
    let mut next_is_s = true;
    let mut end = len;
    while end != 0 {
        let start = (end - 1) / WORD_BITS * WORD_BITS;
        let take = end - start;
        let groups = take.div_ceil(lanes);
        let mut current = [0u64; 8];
        let mut add_count = |word: u64, group: usize| {
            let valid = (take - group * lanes).min(lanes);
            count::<BITS, SCALAR>(word, valid, &mut counts);
        };
        if !SCALAR && WORD_BITS.is_multiple_of(width) && take == WORD_BITS {
            // Reuse the aligned/shifted word-copy backend for complete
            // layouts. It already dispatches short copies to scalar.
            bits.source()
                .words()
                .copy_bits(bits.start() + start * width, take * width)
                .paste_to(&mut current, 0);
            for (g, &value) in current[..groups].iter().enumerate() {
                add_count(value, g);
            }
        } else {
            for (g, value) in current[..groups].iter_mut().enumerate() {
                *value = bits.get_chunk((start + g * lanes) * width);
                add_count(*value, g);
            }
        }
        let mut s = 0u64;
        let mut same = 0u64;
        for batch in (0..groups).step_by(4) {
            let n = (groups - batch).min(4);
            let left: &[u64; 4] = current[batch..batch + 4].try_into().unwrap();
            let mut right = [0u64; 4];
            for (i, value) in right[..n].iter_mut().enumerate() {
                let g = batch + i;
                let next = if g + 1 < groups {
                    current[g + 1] & mask
                } else {
                    following
                };
                *value = current[g] >> width | (next << ((lanes - 1) * width));
            }
            let (lt, eq) = compare::<BITS>(left, &right);
            for i in 0..n {
                let offset = (batch + i) * lanes;
                let valid = low_mask((take - offset).min(lanes));
                s |= (lt[i] & valid) << offset;
                same |= (eq[i] & valid) << offset;
            }
        }
        // The virtual sentinel is strictly smaller than every real code.
        let last = 1u64 << (take - 1);
        if end == len {
            s &= !last;
            same &= !last;
        }
        // Only the rightmost block can be partial, and its final
        // comparison against the sentinel is strictly greater.
        s = if SCALAR {
            propagate_by_doubling(s, same, next_is_s)
        } else {
            propagate(s, same, WORD_BITS, next_is_s)
        };
        words[start / WORD_BITS] |= s;
        next_is_s = s & 1 != 0;
        following = current[0] & mask;
        end = start;
    }
    if BITS >= 5 {
        counts = counts
            .as_chunks::<4>()
            .0
            .iter()
            .map(|group| group.iter().sum())
            .collect();
    }
    if SCALAR {
        return finish(words, len, counts);
    }
    let s_type = BitString::from_owned_words(words, len + 1).unwrap();
    let lms = extract::collect(&s_type);
    Classification {
        s_type,
        lms,
        counts,
    }
}

fn propagate_by_doubling(mut s: u64, mut equal: u64, next_is_s: bool) -> u64 {
    if next_is_s {
        s |= equal & (1 << (WORD_BITS - 1));
    }
    let mut shift = 1;
    while shift < WORD_BITS && equal != 0 {
        s |= equal & (s >> shift);
        equal &= equal >> shift;
        shift *= 2;
    }
    s
}

/// A less-than flag is an S-type anchor. An equal run inherits its
/// right-hand anchor or the type passed from the following block.
#[inline]
pub(super) fn propagate(s: u64, equal: u64, take: usize, next_is_s: bool) -> u64 {
    if equal == 0 {
        return s;
    }
    let carry = u64::from(next_is_s) << (take - 1);
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    {
        // LT and EQ are disjoint. An EQ bit immediately before
        // an LT flag is necessarily the end of an equal run.
        let selected_ends = equal & ((s >> 1) | carry);
        if selected_ends == 0 {
            return s;
        }
        let ends = equal & !(equal >> 1);
        let starts = equal & !(equal << 1);
        if ends == starts {
            return s | selected_ends;
        }
        // PEXT and PDEP transfer the selected run-end flags to
        // the corresponding run starts. Subtraction fills all
        // those disjoint intervals in one word.
        // SAFETY: this branch is compiled only with BMI2 enabled.
        let selected_starts = unsafe {
            core::arch::x86_64::_pdep_u64(
                core::arch::x86_64::_pext_u64(selected_ends, ends),
                starts,
            )
        };
        s | (selected_ends << 1).wrapping_sub(selected_starts)
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
    {
        // In reverse bit order, carries propagate toward the
        // preceding symbols. There is at most one seed per run.
        let e = equal.reverse_bits();
        let seeds = ((s.reverse_bits() << 1) | carry.reverse_bits()) & e;
        let fill = ((e.wrapping_add(seeds)) ^ e) & e;
        s | fill.reverse_bits()
    }
}

fn baseline<const BITS: u8>(bits: BitStr<'_>) -> Classification<u32> {
    let len = bits.bit_len() / BITS as usize;
    if BITS <= 4 {
        super::classify_packed::<BITS, u32>(bits)
    } else {
        super::classify::<u32>(len + 1, (1 << BITS) + 1, &|i| {
            if i == len {
                0
            } else {
                usize::from(crate::algos::code_at::<BITS>(bits, i)) + 1
            }
        })
    }
}

/// Select only by symbol width, length and the compile-time backend.
pub(in crate::algos::suffix_array::sais) fn selected<const BITS: u8>(
    bits: BitStr<'_>,
) -> Classification<u32> {
    use limits::Method;
    let (method, minimum) = limits::CHOICES[BITS as usize - 1];
    if bits.bit_len() / (BITS as usize) < minimum {
        return baseline::<BITS>(bits);
    }
    match method {
        Method::Baseline => baseline::<BITS>(bits),
        Method::Binary => binary(bits),
        Method::ScalarBlock => blocked::<BITS, true>(bits),
        Method::Blocked => blocked::<BITS, false>(bits),
        #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
        Method::Planes => planes::classify::<BITS>(bits),
    }
}

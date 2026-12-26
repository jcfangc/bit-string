use crate::{lane_ones, low_mask, traits::WordCodes};

/// The scalar block path counts one symbol value at a time. For SIMD,
/// count over sparse bit planes at widths 2–4 and shard larger alphabets.
#[inline]
pub(super) fn count<const BITS: u8, const SCALAR: bool>(
    word: u64,
    take: usize,
    counts: &mut [usize],
) {
    if BITS >= 5 {
        count_sharded::<BITS>(word, take, counts);
        return;
    }
    let width = BITS as usize;
    let low = const { lane_ones(BITS as usize) };
    let valid = low_mask(take * width);
    if SCALAR {
        for code in 0..1usize << BITS {
            counts[code + 1] +=
                (word.equal_code_flags::<BITS>(code as u64 * low) & valid).count_ones() as usize;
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
pub(super) fn count_planes<const BITS: u8>(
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

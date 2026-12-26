#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

use crate::lane_ones;

// Each load applies the scalar lane test to four complete words.
#[target_feature(enable = "avx2")]
pub(super) fn count<const BITS: u8>(groups: &[[u64; 4]], repeated: u64) -> usize {
    let ones = const { lane_ones(BITS as usize) };
    let high = ones << (BITS - 1);
    let repeated = _mm256_set1_epi64x(repeated as i64);
    let low = _mm256_set1_epi64x((high - ones) as i64);
    let high = _mm256_set1_epi64x(high as i64);
    let mut count = 0;
    for group in groups {
        // SAFETY: The group contains 32 initialized bytes; alignment is not required.
        let words = unsafe { _mm256_loadu_si256(group.as_ptr().cast()) };
        let xor = _mm256_xor_si256(words, repeated);
        // Adding each lane's low-bit mask sets its high bit on nonzero
        // low bits. Clear the high bits first to avoid cross-lane carries.
        let sum = _mm256_add_epi64(_mm256_and_si256(xor, low), low);
        let matches = _mm256_andnot_si256(_mm256_or_si256(sum, xor), high);
        let mut lanes = [0u64; 4];
        // SAFETY: The destination contains 32 writable bytes.
        unsafe { _mm256_storeu_si256(lanes.as_mut_ptr().cast(), matches) };
        count += lanes
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum::<usize>();
    }
    count
}

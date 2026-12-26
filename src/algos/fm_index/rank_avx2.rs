#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

// Compile-time dispatch guarantees AVX2. Each load is backed by exactly four
// words, and this is the same lane test as the scalar code, four words at once.
#[target_feature(enable = "avx2")]
pub(super) fn count(groups: &[[u64; 4]], repeated: u64, low: u64, high: u64) -> usize {
    let repeated = _mm256_set1_epi64x(repeated as i64);
    let low = _mm256_set1_epi64x(low as i64);
    let high = _mm256_set1_epi64x(high as i64);
    let mut count = 0;
    for group in groups {
        // SAFETY: The group contains 32 initialized bytes; alignment is not required.
        let words = unsafe { _mm256_loadu_si256(group.as_ptr().cast()) };
        let xor = _mm256_xor_si256(words, repeated);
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

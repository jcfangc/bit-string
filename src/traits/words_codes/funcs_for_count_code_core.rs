use crate::{assert_valid_width, code_mask, lane_ones};

/// Counts matches among `count` consecutive codes starting at `bit_start`.
#[inline]
pub(super) fn count_code<const BITS: u8>(
    words: &[u64],
    bit_start: usize,
    count: usize,
    code: u8,
) -> usize {
    assert_valid_width::<BITS>();
    debug_assert!(code <= code_mask::<BITS>());
    let repeated = u64::from(code) * const { lane_ones(BITS as usize) };
    #[cfg(all(
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    ))]
    {
        use crate::WORD_BITS;

        let width = usize::from(BITS);
        let lanes = WORD_BITS / width;
        if WORD_BITS.is_multiple_of(width)
            && count >= lanes * 4
            && bit_start.is_multiple_of(WORD_BITS)
        {
            let first = bit_start / WORD_BITS;
            let (groups, _) = words[first..first + count / lanes].as_chunks::<4>();
            // SAFETY: This branch is compiled only with AVX2 enabled.
            let matches = unsafe { avx2::count::<BITS>(groups, repeated) };
            let consumed = groups.len() * 4 * lanes;
            return matches
                + scalar::count::<BITS>(
                    words,
                    bit_start + consumed * width,
                    count - consumed,
                    repeated,
                );
        }
    }
    scalar::count::<BITS>(words, bit_start, count, repeated)
}

mod scalar;

#[cfg(all(
    any(target_arch = "x86", target_arch = "x86_64"),
    any(test, target_feature = "avx2")
))]
mod avx2;

#[cfg(test)]
mod tests_for_backend_equivalence;

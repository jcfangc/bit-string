//! Compare fixed-width codes without unpacking the source words.

use crate::assert_valid_width;

/// Compare each pair of corresponding codes in four independent words.
/// The two arrays hold the less-than and equality masks. Bit i of each
/// mask describes code i, counting from the least significant end.
/// A partial code at the top of a word is ignored.
#[inline]
pub(super) fn compare_code_words<const BITS: u8>(
    left: &[u64; 4],
    right: &[u64; 4],
) -> ([u64; 4], [u64; 4]) {
    assert_valid_width::<BITS>();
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
    scalar::compare::<BITS>(left, right)
}

#[cfg(all(
    any(target_arch = "x86", target_arch = "x86_64"),
    any(test, target_feature = "avx2")
))]
mod avx2;
#[cfg(all(target_arch = "aarch64", any(test, target_feature = "neon")))]
mod neon;
mod scalar;
#[cfg(all(
    any(target_arch = "x86", target_arch = "x86_64"),
    any(test, all(target_feature = "sse4.1", not(target_feature = "avx2")))
))]
mod sse41;

#[cfg(test)]
mod tests_for_backend_equivalence;

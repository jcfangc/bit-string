#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

use super::{compact, lane_mask};

#[target_feature(enable = "avx2")]
pub(super) unsafe fn compare<const BITS: u8>(
    left: &[u64; 4],
    right: &[u64; 4],
) -> ([u64; 4], [u64; 4]) {
    // SAFETY: the caller ensures AVX2 support; each load reads one
    // complete array of four words.
    unsafe {
        let a = _mm256_loadu_si256(left.as_ptr().cast());
        let b = _mm256_loadu_si256(right.as_ptr().cast());
        if BITS == 8 {
            let sign = _mm256_set1_epi8(i8::MIN);
            let lt = _mm256_cmpgt_epi8(_mm256_xor_si256(b, sign), _mm256_xor_si256(a, sign));
            let eq = _mm256_cmpeq_epi8(a, b);
            let lt = _mm256_movemask_epi8(lt) as u32;
            let eq = _mm256_movemask_epi8(eq) as u32;
            return (
                core::array::from_fn(|i| ((lt >> (8 * i)) & 255) as u64),
                core::array::from_fn(|i| ((eq >> (8 * i)) & 255) as u64),
            );
        }
        let low = lane_mask::<BITS>();
        let high = low << (BITS - 1);
        let lo = _mm256_set1_epi64x(low as i64);
        let hi = _mm256_set1_epi64x(high as i64);
        let diff = _mm256_xor_si256(a, b);
        let eq = _mm256_andnot_si256(
            _mm256_or_si256(diff, _mm256_sub_epi64(_mm256_or_si256(diff, hi), lo)),
            hi,
        );
        let lower_ge = _mm256_and_si256(
            _mm256_sub_epi64(_mm256_or_si256(a, hi), _mm256_andnot_si256(hi, b)),
            hi,
        );
        let lt = _mm256_and_si256(
            _mm256_or_si256(
                _mm256_andnot_si256(a, b),
                _mm256_andnot_si256(_mm256_or_si256(diff, lower_ge), hi),
            ),
            hi,
        );
        let mut l = [0u64; 4];
        let mut e = [0u64; 4];
        _mm256_storeu_si256(l.as_mut_ptr().cast(), lt);
        _mm256_storeu_si256(e.as_mut_ptr().cast(), eq);
        (
            l.map(|flags| compact::<BITS>(flags, high)),
            e.map(|flags| compact::<BITS>(flags, high)),
        )
    }
}

#[target_feature(enable = "avx2")]
pub(super) unsafe fn append_positions(dst: *mut u32, base: u32, mask: u8) {
    // SAFETY: the caller provides eight writable output slots.
    unsafe {
        let indices = _mm256_loadu_si256(super::extract::POSITIONS[mask as usize].as_ptr().cast());
        let positions = _mm256_add_epi32(indices, _mm256_set1_epi32(base as i32));
        _mm256_storeu_si256(dst.cast(), positions);
    }
}

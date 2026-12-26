#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

use super::{compact, lane_mask};

#[target_feature(enable = "sse4.1")]
pub(super) unsafe fn compare<const BITS: u8>(
    left: &[u64; 4],
    right: &[u64; 4],
) -> ([u64; 4], [u64; 4]) {
    let low = lane_mask::<BITS>();
    let high = low << (BITS - 1);
    let mut l = [0u64; 4];
    let mut e = [0u64; 4];
    // SAFETY: the caller ensures SSE4.1 support; each vector holds two
    // complete words of the four-word input arrays.
    unsafe {
        // The 32-bit halves are explicitly repeated for x86 as well.
        let lo = _mm_set_epi32(
            (low >> 32) as i32,
            low as i32,
            (low >> 32) as i32,
            low as i32,
        );
        let hi = _mm_set_epi32(
            (high >> 32) as i32,
            high as i32,
            (high >> 32) as i32,
            high as i32,
        );
        for i in [0, 2] {
            let a = _mm_loadu_si128(left.as_ptr().add(i).cast());
            let b = _mm_loadu_si128(right.as_ptr().add(i).cast());
            if BITS == 8 {
                let sign = _mm_set1_epi8(i8::MIN);
                let lt = _mm_movemask_epi8(_mm_cmpgt_epi8(
                    _mm_xor_si128(b, sign),
                    _mm_xor_si128(a, sign),
                )) as u32;
                let eq = _mm_movemask_epi8(_mm_cmpeq_epi8(a, b)) as u32;
                l[i] = (lt & 255) as u64;
                l[i + 1] = (lt >> 8) as u64;
                e[i] = (eq & 255) as u64;
                e[i + 1] = (eq >> 8) as u64;
            } else {
                let diff = _mm_xor_si128(a, b);
                let eq = _mm_andnot_si128(
                    _mm_or_si128(diff, _mm_sub_epi64(_mm_or_si128(diff, hi), lo)),
                    hi,
                );
                let lower_ge = _mm_and_si128(
                    _mm_sub_epi64(_mm_or_si128(a, hi), _mm_andnot_si128(hi, b)),
                    hi,
                );
                let lt = _mm_and_si128(
                    _mm_or_si128(
                        _mm_andnot_si128(a, b),
                        _mm_andnot_si128(_mm_or_si128(diff, lower_ge), hi),
                    ),
                    hi,
                );
                _mm_storeu_si128(l.as_mut_ptr().add(i).cast(), lt);
                _mm_storeu_si128(e.as_mut_ptr().add(i).cast(), eq);
            }
        }
    }
    if BITS == 8 {
        (l, e)
    } else {
        (
            l.map(|flags| compact::<BITS>(flags, high)),
            e.map(|flags| compact::<BITS>(flags, high)),
        )
    }
}

#[target_feature(enable = "sse4.1")]
pub(super) unsafe fn append_positions(dst: *mut u32, base: u32, mask: u8) {
    // SAFETY: the caller provides eight writable output slots.
    unsafe {
        let indices = super::extract::POSITIONS[mask as usize].as_ptr();
        let base = _mm_set1_epi32(base as i32);
        for i in [0, 4] {
            let values = _mm_loadu_si128(indices.add(i).cast());
            _mm_storeu_si128(dst.add(i).cast(), _mm_add_epi32(values, base));
        }
    }
}

#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

use super::scalar;

#[target_feature(enable = "sse4.1")]
pub(super) unsafe fn compare(a: &[u32], b: &[u32]) -> (u64, u64) {
    let mut lt = 0;
    let mut eq = 0;
    let end = a.len() / 4 * 4;
    // SAFETY: the caller ensures SSE4.1 support and equal slice lengths.
    // Loads are restricted to complete four-lane vectors.
    unsafe {
        let sign = _mm_set1_epi32(i32::MIN);
        for i in (0..end).step_by(4) {
            let a = _mm_loadu_si128(a.as_ptr().add(i).cast());
            let b = _mm_loadu_si128(b.as_ptr().add(i).cast());
            let less = _mm_cmpgt_epi32(_mm_xor_si128(b, sign), _mm_xor_si128(a, sign));
            let same = _mm_cmpeq_epi32(a, b);
            lt |= (_mm_movemask_ps(_mm_castsi128_ps(less)) as u64) << i;
            eq |= (_mm_movemask_ps(_mm_castsi128_ps(same)) as u64) << i;
        }
    }
    if end != a.len() {
        let (l, e) = scalar::compare(&a[end..], &b[end..]);
        lt |= l << end;
        eq |= e << end;
    }
    (lt, eq)
}

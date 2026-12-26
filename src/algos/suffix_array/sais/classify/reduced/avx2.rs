#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

use super::scalar;

#[target_feature(enable = "avx2")]
pub(super) unsafe fn compare(a: &[u32], b: &[u32]) -> (u64, u64) {
    let mut lt = 0;
    let mut eq = 0;
    let end = a.len() / 8 * 8;
    // SAFETY: the caller ensures AVX2 support and equal slice lengths.
    // Loads are restricted to complete eight-lane vectors.
    unsafe {
        let sign = _mm256_set1_epi32(i32::MIN);
        for i in (0..end).step_by(8) {
            let a = _mm256_loadu_si256(a.as_ptr().add(i).cast());
            let b = _mm256_loadu_si256(b.as_ptr().add(i).cast());
            let less = _mm256_cmpgt_epi32(_mm256_xor_si256(b, sign), _mm256_xor_si256(a, sign));
            let same = _mm256_cmpeq_epi32(a, b);
            lt |= (_mm256_movemask_ps(_mm256_castsi256_ps(less)) as u64) << i;
            eq |= (_mm256_movemask_ps(_mm256_castsi256_ps(same)) as u64) << i;
        }
    }
    if end != a.len() {
        let (l, e) = scalar::compare(&a[end..], &b[end..]);
        lt |= l << end;
        eq |= e << end;
    }
    (lt, eq)
}

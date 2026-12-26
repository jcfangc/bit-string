use core::arch::aarch64::*;

use super::scalar;

#[target_feature(enable = "neon")]
pub(super) unsafe fn compare(a: &[u32], b: &[u32]) -> (u64, u64) {
    let mut lt = 0;
    let mut eq = 0;
    let end = a.len() / 4 * 4;
    // SAFETY: the caller ensures NEON support and equal slice lengths.
    // Loads are restricted to complete four-lane vectors.
    unsafe {
        let weights = vld1q_u32([1u32, 2, 4, 8].as_ptr());
        for i in (0..end).step_by(4) {
            let a = vld1q_u32(a.as_ptr().add(i));
            let b = vld1q_u32(b.as_ptr().add(i));
            let less = vcltq_u32(a, b);
            let same = vceqq_u32(a, b);
            lt |= (vaddvq_u32(vandq_u32(less, weights)) as u64) << i;
            eq |= (vaddvq_u32(vandq_u32(same, weights)) as u64) << i;
        }
    }
    if end != a.len() {
        let (l, e) = scalar::compare(&a[end..], &b[end..]);
        lt |= l << end;
        eq |= e << end;
    }
    (lt, eq)
}

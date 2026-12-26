use core::arch::aarch64::*;

use super::{compact, lane_mask};

#[target_feature(enable = "neon")]
pub(super) unsafe fn compare<const BITS: u8>(
    left: &[u64; 4],
    right: &[u64; 4],
) -> ([u64; 4], [u64; 4]) {
    let low = lane_mask::<BITS>();
    let high = low << (BITS - 1);
    let mut l = [0u64; 4];
    let mut e = [0u64; 4];
    // SAFETY: the caller ensures NEON support; each vector holds two
    // complete words of the four-word input arrays.
    unsafe {
        let lo = vdupq_n_u64(low);
        let hi = vdupq_n_u64(high);
        for i in [0, 2] {
            let a = vld1q_u64(left.as_ptr().add(i));
            let b = vld1q_u64(right.as_ptr().add(i));
            let diff = veorq_u64(a, b);
            let eq = vbicq_u64(hi, vorrq_u64(diff, vsubq_u64(vorrq_u64(diff, hi), lo)));
            let lower_ge = vandq_u64(vsubq_u64(vorrq_u64(a, hi), vbicq_u64(b, hi)), hi);
            let lt = vandq_u64(
                vorrq_u64(vbicq_u64(b, a), vbicq_u64(hi, vorrq_u64(diff, lower_ge))),
                hi,
            );
            vst1q_u64(l.as_mut_ptr().add(i), lt);
            vst1q_u64(e.as_mut_ptr().add(i), eq);
        }
    }
    (
        l.map(|flags| compact::<BITS>(flags, high)),
        e.map(|flags| compact::<BITS>(flags, high)),
    )
}

#[target_feature(enable = "neon")]
pub(super) unsafe fn append_positions(dst: *mut u32, base: u32, mask: u8) {
    // SAFETY: the caller provides eight writable output slots.
    unsafe {
        let indices = super::extract::POSITIONS[mask as usize].as_ptr();
        let base = vdupq_n_u32(base);
        for i in [0, 4] {
            let values = vld1q_u32(indices.add(i));
            vst1q_u32(dst.add(i), vaddq_u32(values, base));
        }
    }
}

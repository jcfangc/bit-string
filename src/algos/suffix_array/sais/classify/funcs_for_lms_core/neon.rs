use core::arch::aarch64::*;

#[target_feature(enable = "neon")]
pub(super) unsafe fn append_positions(dst: *mut u32, base: u32, mask: u8) {
    // SAFETY: the caller provides eight writable output slots.
    unsafe {
        let indices = super::POSITIONS[mask as usize].as_ptr();
        let base = vdupq_n_u32(base);
        for i in [0, 4] {
            let values = vld1q_u32(indices.add(i));
            vst1q_u32(dst.add(i), vaddq_u32(values, base));
        }
    }
}

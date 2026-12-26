#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

#[target_feature(enable = "sse4.1")]
pub(super) unsafe fn append_positions(dst: *mut u32, base: u32, mask: u8) {
    // SAFETY: the caller provides eight writable output slots.
    unsafe {
        let indices = super::POSITIONS[mask as usize].as_ptr();
        let base = _mm_set1_epi32(base as i32);
        for i in [0, 4] {
            let values = _mm_loadu_si128(indices.add(i).cast());
            _mm_storeu_si128(dst.add(i).cast(), _mm_add_epi32(values, base));
        }
    }
}

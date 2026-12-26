#[cfg(target_arch = "x86")]
use core::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;

#[target_feature(enable = "avx2")]
pub(super) unsafe fn append_positions(dst: *mut u32, base: u32, mask: u8) {
    // SAFETY: the caller provides eight writable output slots.
    unsafe {
        let indices = _mm256_loadu_si256(super::POSITIONS[mask as usize].as_ptr().cast());
        let positions = _mm256_add_epi32(indices, _mm256_set1_epi32(base as i32));
        _mm256_storeu_si256(dst.cast(), positions);
    }
}

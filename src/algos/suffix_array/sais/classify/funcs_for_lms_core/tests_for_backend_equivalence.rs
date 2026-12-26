extern crate std;

use alloc::vec::Vec;

use super::*;

#[test]
fn batch_lms_offset_extraction_agrees_across_backends() {
    // Include the final eight-position block of a full u32 workspace.
    for base in [100, u32::MAX - 7] {
        for mask in 0..=255u8 {
            let expected: Vec<_> = (0..8)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| i + base)
                .collect();
            let check = |backend: unsafe fn(*mut u32, u32, u8)| {
                let mut out = [base - 1; 8];
                // SAFETY: Each backend has eight writable slots. The CPU
                // feature checks below guard the direct SIMD calls.
                unsafe { backend(out.as_mut_ptr(), base, mask) };
                assert_eq!(&out[..expected.len()], expected.as_slice());
            };
            check(scalar::append_positions);
            check(append);
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            {
                if std::is_x86_feature_detected!("avx2") {
                    check(avx2::append_positions);
                }
                if std::is_x86_feature_detected!("sse4.1") {
                    check(sse41::append_positions);
                }
            }
            #[cfg(target_arch = "aarch64")]
            if std::arch::is_aarch64_feature_detected!("neon") {
                check(neon::append_positions);
            }
        }
    }
}

use crate::{assert_valid_width, lane_ones};

/// Gather the high bit of each complete code into consecutive low bits.
/// Ignore the unused bits above the last complete code.
#[inline]
pub(super) fn compact<const BITS: u8>(flags: u64) -> u64 {
    assert_valid_width::<BITS>();
    if BITS == 1 {
        return flags;
    }
    let mask = const { lane_ones(BITS as usize) << (BITS - 1) };
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    {
        // SAFETY: BMI2 is enabled at compile time.
        unsafe { core::arch::x86_64::_pext_u64(flags, mask) }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
    {
        // Compile-time specializations for evenly spaced lanes.
        let mut x = (flags & mask) >> (BITS - 1);
        if BITS == 2 {
            x = (x | x >> 1) & 0x3333_3333_3333_3333;
            x = (x | x >> 2) & 0x0f0f_0f0f_0f0f_0f0f;
            x = (x | x >> 4) & 0x00ff_00ff_00ff_00ff;
            x = (x | x >> 8) & 0x0000_ffff_0000_ffff;
            return (x | x >> 16) & 0xffff_ffff;
        }
        if BITS == 3 {
            x = (x | x >> 2) & 0x10c3_0c30_c30c_30c3;
            x = (x | x >> 4) & 0x100f_00f0_0f00_f00f;
            x = (x | x >> 8) & 0x001f_0000_ff00_00ff;
            x = (x | x >> 16) & 0x001f_0000_0000_ffff;
            return (x | x >> 32) & 0x1f_ffff;
        }
        if BITS == 4 {
            x = (x | x >> 3) & 0x0303_0303_0303_0303;
            x = (x | x >> 6) & 0x000f_000f_000f_000f;
            x = (x | x >> 12) & 0x0000_00ff_0000_00ff;
            return (x | x >> 24) & 0xffff;
        }
        let masks = const { compress_masks::<BITS>() };
        let mut packed = flags & mask;
        for (stage, &mask) in masks.iter().enumerate() {
            let moving = packed & mask;
            packed = (packed ^ moving) | (moving >> (1 << stage));
        }
        packed
    }
}

/// At each stage move the selected flag down by a power of two.
/// The required shift of lane i is (i + 1)*(BITS-1).
#[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
const fn compress_masks<const BITS: u8>() -> [u64; 6] {
    let width = BITS as usize;
    let mut masks = [0; 6];
    let mut lane = 0;
    while lane < crate::WORD_BITS / width {
        let mut position = lane * width + width - 1;
        let displacement = position - lane;
        let mut stage = 0;
        while stage < 6 {
            let shift = 1usize << stage;
            if displacement & shift != 0 {
                masks[stage] |= 1u64 << position;
                position -= shift;
            }
            stage += 1;
        }
        lane += 1;
    }
    masks
}

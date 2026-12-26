use super::POSITIONS;

#[inline]
pub(super) unsafe fn append_positions(dst: *mut u32, base: u32, mask: u8) {
    for (i, &offset) in POSITIONS[mask as usize][..mask.count_ones() as usize]
        .iter()
        .enumerate()
    {
        // SAFETY: the caller provides at least eight writable slots.
        unsafe { dst.add(i).write(base + offset) };
    }
}

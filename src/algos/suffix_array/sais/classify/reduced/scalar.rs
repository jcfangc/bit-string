#[inline]
pub(super) fn compare(a: &[u32], b: &[u32]) -> (u64, u64) {
    let mut lt = 0;
    let mut eq = 0;
    for (i, (&a, &b)) in a.iter().zip(b).enumerate() {
        lt |= u64::from(a < b) << i;
        eq |= u64::from(a == b) << i;
    }
    (lt, eq)
}

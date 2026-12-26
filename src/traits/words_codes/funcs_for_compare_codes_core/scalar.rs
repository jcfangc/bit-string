use crate::traits::WordCodes;

#[inline]
pub(super) fn compare<const BITS: u8>(left: &[u64; 4], right: &[u64; 4]) -> ([u64; 4], [u64; 4]) {
    let mut lt = [0; 4];
    let mut eq = [0; 4];
    for i in 0..4 {
        let a = left[i];
        let b = right[i];
        lt[i] = a
            .less_than_code_flags::<BITS>(b)
            .compact_code_flags::<BITS>();
        eq[i] = a.equal_code_flags::<BITS>(b).compact_code_flags::<BITS>();
    }
    (lt, eq)
}

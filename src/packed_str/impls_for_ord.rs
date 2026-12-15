use core::cmp::Ordering;

use super::*;

impl<C, const BITS: u8> PackedStr<'_, C, BITS>
where
    C: PackedChar<BITS>,
{
    pub(crate) fn cmp_codes(&self, other: &Self) -> Ordering {
        if BITS == 1 {
            return self.bits.cmp_str(&other.bits);
        }

        let mask = u64::from(crate::code_mask::<BITS>());
        if !self.is_empty() && !other.is_empty() {
            let lhs = self.bits.get_chunk(0) & mask;
            let rhs = other.bits.get_chunk(0) & mask;
            if lhs != rhs {
                return lhs.cmp(&rhs);
            }
        }

        let Some((bit_index, _)) = self.bits.first_differing_bit(&other.bits) else {
            return self.char_len().cmp(&other.char_len());
        };
        // The differing bit may lie in the second word of a split code.
        let width = usize::from(BITS);
        let start = bit_index / width * width;
        let lhs = self.bits.get_chunk(start) & mask;
        let rhs = other.bits.get_chunk(start) & mask;
        lhs.cmp(&rhs)
    }
}

impl<C, const BITS: u8> PartialOrd for PackedStr<'_, C, BITS>
where
    C: PackedChar<BITS>,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp_codes(other))
    }
}

impl<C, const BITS: u8> Ord for PackedStr<'_, C, BITS>
where
    C: PackedChar<BITS>,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.cmp_codes(other)
    }
}

#[cfg(test)]
mod tests_for_ord;

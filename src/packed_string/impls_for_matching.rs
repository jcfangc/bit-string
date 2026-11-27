use super::*;

impl<C, const BITS: u8> PackedString<C, BITS>
where
    C: PackedChar<BITS>,
{
    pub fn matches_at(&self, index: usize, pattern: &Self) -> bool {
        let Some(bit_index) = index.checked_mul(usize::from(BITS)) else {
            return false;
        };
        if index > self.char_len() {
            return false;
        }
        self.bits.matches_at_string(bit_index, &pattern.bits)
    }

    pub fn starts_with(&self, prefix: &Self) -> bool {
        self.bits.starts_with_string(&prefix.bits)
    }

    pub fn ends_with(&self, suffix: &Self) -> bool {
        self.bits.ends_with_string(&suffix.bits)
    }

    pub fn contains(&self, needle: &Self) -> bool {
        crate::packed_str::impls_for_matching::contains_owned::<BITS>(&self.bits, &needle.bits)
    }

    #[inline]
    pub fn contains_str(&self, needle: crate::PackedStr<'_, C, BITS>) -> bool {
        crate::packed_str::impls_for_matching::contains_owned_view::<C, BITS>(&self.bits, needle)
    }

    #[inline]
    pub fn contains_string(&self, needle: &Self) -> bool {
        self.contains(needle)
    }

    pub fn find(&self, needle: &Self) -> Option<usize> {
        crate::packed_str::impls_for_matching::find_owned::<BITS>(&self.bits, &needle.bits)
    }

    #[inline]
    pub fn find_str(&self, needle: crate::PackedStr<'_, C, BITS>) -> Option<usize> {
        crate::packed_str::impls_for_matching::find_owned_view::<C, BITS>(&self.bits, needle)
    }

    #[inline]
    pub fn find_string(&self, needle: &Self) -> Option<usize> {
        self.find(needle)
    }

    pub fn rfind(&self, needle: &Self) -> Option<usize> {
        crate::packed_str::impls_for_matching::rfind_owned::<BITS>(&self.bits, &needle.bits)
    }

    #[inline]
    pub fn rfind_str(&self, needle: crate::PackedStr<'_, C, BITS>) -> Option<usize> {
        crate::packed_str::impls_for_matching::rfind_owned_view::<C, BITS>(&self.bits, needle)
    }

    #[inline]
    pub fn rfind_string(&self, needle: &Self) -> Option<usize> {
        self.rfind(needle)
    }

    pub fn strip_prefix(&self, prefix: &Self) -> Option<Self> {
        self.bits
            .strip_prefix_string(&prefix.bits)
            .map(Self::from_valid_bits)
    }

    pub fn strip_suffix(&self, suffix: &Self) -> Option<Self> {
        self.bits
            .strip_suffix_string(&suffix.bits)
            .map(Self::from_valid_bits)
    }
}

#[cfg(test)]
mod tests_for_search_forms;

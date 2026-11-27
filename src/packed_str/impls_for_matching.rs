use super::*;

mod inner;

pub(crate) fn contains_owned<const BITS: u8>(
    haystack: &crate::BitString,
    needle: &crate::BitString,
) -> bool {
    inner::contains::<BITS, true, true>(haystack.as_bit_str(), needle.as_bit_str())
}

pub(crate) fn find_owned<const BITS: u8>(
    haystack: &crate::BitString,
    needle: &crate::BitString,
) -> Option<usize> {
    inner::find::<BITS, true, true>(haystack.as_bit_str(), needle.as_bit_str())
}

pub(crate) fn rfind_owned<const BITS: u8>(
    haystack: &crate::BitString,
    needle: &crate::BitString,
) -> Option<usize> {
    inner::rfind::<BITS, true, true>(haystack.as_bit_str(), needle.as_bit_str())
}

pub(crate) fn contains_owned_view<C, const BITS: u8>(
    haystack: &crate::BitString,
    needle: PackedStr<'_, C, BITS>,
) -> bool
where
    C: PackedChar<BITS>,
{
    inner::contains::<BITS, true, false>(haystack.as_bit_str(), needle.bits)
}

pub(crate) fn find_owned_view<C, const BITS: u8>(
    haystack: &crate::BitString,
    needle: PackedStr<'_, C, BITS>,
) -> Option<usize>
where
    C: PackedChar<BITS>,
{
    inner::find::<BITS, true, false>(haystack.as_bit_str(), needle.bits)
}

pub(crate) fn rfind_owned_view<C, const BITS: u8>(
    haystack: &crate::BitString,
    needle: PackedStr<'_, C, BITS>,
) -> Option<usize>
where
    C: PackedChar<BITS>,
{
    inner::rfind::<BITS, true, false>(haystack.as_bit_str(), needle.bits)
}

impl<C, const BITS: u8> PackedStr<'_, C, BITS>
where
    C: PackedChar<BITS>,
{
    pub fn matches_at(&self, index: usize, pattern: Self) -> bool {
        let Some(bit_index) = index.checked_mul(usize::from(BITS)) else {
            return false;
        };
        if index > self.char_len() {
            return false;
        }
        self.bits.matches_at_str(bit_index, pattern.bits)
    }

    pub fn starts_with(&self, prefix: Self) -> bool {
        self.bits.starts_with_str(prefix.bits)
    }

    pub fn ends_with(&self, suffix: Self) -> bool {
        self.bits.ends_with_str(suffix.bits)
    }

    pub fn contains(&self, needle: Self) -> bool {
        inner::contains::<BITS, false, false>(self.bits, needle.bits)
    }

    #[inline]
    pub fn contains_str(&self, needle: Self) -> bool {
        self.contains(needle)
    }

    #[inline]
    pub fn contains_string(&self, needle: &PackedString<C, BITS>) -> bool {
        inner::contains::<BITS, false, true>(self.bits, needle.bits().as_bit_str())
    }

    pub fn find(&self, needle: Self) -> Option<usize> {
        inner::find::<BITS, false, false>(self.bits, needle.bits)
    }

    #[inline]
    pub fn find_str(&self, needle: Self) -> Option<usize> {
        self.find(needle)
    }

    #[inline]
    pub fn find_string(&self, needle: &PackedString<C, BITS>) -> Option<usize> {
        inner::find::<BITS, false, true>(self.bits, needle.bits().as_bit_str())
    }

    pub fn rfind(&self, needle: Self) -> Option<usize> {
        inner::rfind::<BITS, false, false>(self.bits, needle.bits)
    }

    #[inline]
    pub fn rfind_str(&self, needle: Self) -> Option<usize> {
        self.rfind(needle)
    }

    #[inline]
    pub fn rfind_string(&self, needle: &PackedString<C, BITS>) -> Option<usize> {
        inner::rfind::<BITS, false, true>(self.bits, needle.bits().as_bit_str())
    }

    pub fn strip_prefix(&self, prefix: Self) -> Option<Self> {
        self.bits
            .strip_prefix_str(prefix.bits)
            .map(Self::from_valid_bit_str)
    }

    pub fn strip_suffix(&self, suffix: Self) -> Option<Self> {
        self.bits
            .strip_suffix_str(suffix.bits)
            .map(Self::from_valid_bit_str)
    }
}

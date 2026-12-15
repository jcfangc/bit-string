//! Alignment consts are caller guarantees when `true`; `false` makes no
//! alignment guarantee and retains the general path.

use crate::BitStr;
use crate::traits::*;
use crate::{WORD_BITS, low_mask};
use core::cmp::Ordering;

impl BitStr<'_> {
    #[inline]
    pub(crate) fn cmp_inner<const HS_WORD_ALIGNED: bool, const ND_WORD_ALIGNED: bool>(
        &self,
        other: &BitStr<'_>,
    ) -> Ordering {
        match self.first_differing_bit_inner::<HS_WORD_ALIGNED, ND_WORD_ALIGNED>(other) {
            Some((_, ordering)) => ordering,
            None => self.bit_len.cmp(&other.bit_len),
        }
    }

    /// Finds the first differing bit in the common portion of the views.
    #[inline]
    pub(super) fn first_differing_bit_inner<
        const HS_WORD_ALIGNED: bool,
        const ND_WORD_ALIGNED: bool,
    >(
        &self,
        other: &BitStr<'_>,
    ) -> Option<(usize, Ordering)> {
        let common = self.bit_len.min(other.bit_len);
        if common == 0 {
            return None;
        }
        let hs_words = self.source.words();
        let nd_words = other.source.words();
        let hs_base = self.start;
        let nd_base = other.start;
        debug_assert!(!HS_WORD_ALIGNED || hs_base.is_multiple_of(WORD_BITS));
        debug_assert!(!ND_WORD_ALIGNED || nd_base.is_multiple_of(WORD_BITS));
        let full = common / WORD_BITS;
        let nd_is_aligned = ND_WORD_ALIGNED || nd_base % WORD_BITS == 0;
        if nd_is_aligned {
            let nd_slice = &nd_words[nd_base / WORD_BITS..];
            let hs_slice = &hs_words[hs_base / WORD_BITS..];
            let ok = if HS_WORD_ALIGNED {
                hs_slice.first_differing_bit::<true>(nd_slice, full, 0)
            } else {
                hs_slice.first_differing_bit::<false>(nd_slice, full, hs_base % WORD_BITS)
            };
            if ok.is_some() {
                return ok;
            }
        } else if HS_WORD_ALIGNED || hs_base % WORD_BITS == 0 {
            let hs_slice = &hs_words[hs_base / WORD_BITS..];
            let nd_slice = &nd_words[nd_base / WORD_BITS..];
            if let Some((index, ordering)) =
                nd_slice.first_differing_bit::<false>(hs_slice, full, nd_base % WORD_BITS)
            {
                return Some((index, ordering.reverse()));
            }
        } else {
            for i in 0..full {
                let pos = i * WORD_BITS;
                let a = hs_words.read_word_at::<false>(hs_base + pos);
                let b = nd_words.read_word_at::<false>(nd_base + pos);
                if a != b {
                    return Some(a.first_differing_bit(b, pos));
                }
            }
        }
        let rem = common % WORD_BITS;
        if rem > 0 {
            let pos = full * WORD_BITS;
            let mask = low_mask(rem);
            let a = hs_words.read_word_at::<HS_WORD_ALIGNED>(hs_base + pos) & mask;
            let b = nd_words.read_word_at::<ND_WORD_ALIGNED>(nd_base + pos) & mask;
            if a != b {
                return Some(a.first_differing_bit(b, pos));
            }
        }
        None
    }
}

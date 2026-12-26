//! Occurrence counts at packed BWT checkpoints.

use alloc::{vec, vec::Vec};
use core::ops::Range;

use crate::{PackedStr, traits::PackedChar};

pub(super) struct Rank {
    slots: Vec<Option<usize>>,
    stride: usize,
    alphabet_len: usize,
    checkpoints: Vec<usize>,
}

impl Rank {
    pub(super) fn new<C, const BITS: u8>(text: PackedStr<'_, C, BITS>, totals: &[usize]) -> Self
    where
        C: PackedChar<BITS>,
    {
        let mut alphabet_len = 0;
        let slots: Vec<_> = totals
            .iter()
            .map(|&total| {
                (total != 0).then(|| {
                    let slot = alphabet_len;
                    alphabet_len += 1;
                    slot
                })
            })
            .collect();
        // A checkpoint stores one counter per used symbol. Increase spacing
        // with the alphabet to bound the space used by the checkpoint table.
        let stride = 256.max(alphabet_len * 8);
        let len = text.char_len();
        let mut counts = vec![0; alphabet_len];
        let mut checkpoints = Vec::with_capacity((len / stride + 1) * alphabet_len);
        checkpoints.extend_from_slice(&counts);
        for index in 0..len {
            let code = usize::from(text.code_at(index));
            counts[slots[code].expect("symbol must occur in the BWT")] += 1;
            if (index + 1) % stride == 0 {
                checkpoints.extend_from_slice(&counts);
            }
        }
        Self {
            slots,
            stride,
            alphabet_len,
            checkpoints,
        }
    }

    /// Count occurrences before both boundaries, skipping absent symbols.
    pub(super) fn range<C, const BITS: u8>(
        &self,
        text: PackedStr<'_, C, BITS>,
        code: u8,
        range: Range<usize>,
    ) -> Option<(usize, usize)>
    where
        C: PackedChar<BITS>,
    {
        let slot = self.slots[usize::from(code)]?;
        let lo = self.at(text, code, slot, range.start);
        // As the search interval narrows, both boundaries often use the
        // same checkpoint. Count only the difference for the second rank.
        let hi = if range.start / self.stride == range.end / self.stride {
            lo + text.count_code(code, range)
        } else {
            self.at(text, code, slot, range.end)
        };
        Some((lo, hi))
    }

    fn at<C, const BITS: u8>(
        &self,
        text: PackedStr<'_, C, BITS>,
        code: u8,
        slot: usize,
        end: usize,
    ) -> usize
    where
        C: PackedChar<BITS>,
    {
        let block = end / self.stride;
        let start = block * self.stride;
        self.checkpoints[block * self.alphabet_len + slot] + text.count_code(code, start..end)
    }
}

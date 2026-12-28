#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Map transformed UTF-8 ranges back to the source.
//!
//! ```
//! use text_spanmap::{Edit, SpanMap};
//!
//! let source = "کتاب\u{640} 🙂";
//! let mark = source.find('\u{640}').unwrap();
//! let mapped = SpanMap::new(source).apply([Edit::new(mark..mark + 2, "")])?;
//! assert_eq!(mapped.text(), "کتاب 🙂");
//! assert_eq!(mapped.original_fragments(0..mapped.text().len())?,
//!            vec![0..mark, mark + 2..source.len()]);
//! # Ok::<(), text_spanmap::RangeError>(())
//! ```
//!
//! Pass half-open byte ranges on Unicode scalar boundaries. Unchanged
//! text maps exactly. Created text maps to an anchor, and a rewritten
//! range retains the provenance of the entire range that was replaced.

mod transform;

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

#[cfg(feature = "sentences")]
pub use sentencize::{Segmenter, SegmenterOptions};
#[cfg(feature = "unicode")]
pub use transform::Normalization;
#[cfg(feature = "sentences")]
pub use transform::SentenceSpan;
#[cfg(feature = "urdu")]
pub use urdu_text::Options as UrduOptions;

/// An edit to a byte range in the current text.
///
/// Use an empty range to insert text and an empty replacement to delete it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Edit<'a> {
    /// The half-open byte range to replace.
    pub range: Range<usize>,
    /// Replacement text.
    pub replacement: Cow<'a, str>,
}

impl<'a> Edit<'a> {
    /// Construct an edit from borrowed or owned replacement text.
    pub fn new(range: Range<usize>, replacement: impl Into<Cow<'a, str>>) -> Self {
        Self {
            range,
            replacement: replacement.into(),
        }
    }
}

/// A range or edit order that cannot be used.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum RangeError {
    /// The start is greater than the end.
    Reversed,
    /// At least one endpoint is beyond the end of the text.
    OutOfBounds,
    /// At least one endpoint splits a UTF-8 scalar value.
    NotCharBoundary,
    /// Edits must be in input order and their nonempty ranges cannot overlap.
    UnsortedOrOverlappingEdit,
}

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Reversed => "byte range start follows its end",
            Self::OutOfBounds => "byte range exceeds the text length",
            Self::NotCharBoundary => "byte range splits a UTF-8 scalar value",
            Self::UnsortedOrOverlappingEdit => "edits are unsorted or overlapping",
        })
    }
}

impl std::error::Error for RangeError {}

/// Select a source side at a boundary with ambiguous provenance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Bias {
    /// Use the preceding original boundary or the start of a replacement's provenance.
    Left,
    /// Use the following original boundary or the end of a replacement's provenance.
    Right,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Origin {
    Linear(usize),
    Replacement(Arc<[Range<usize>]>),
    Insertion(usize),
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Run {
    output: Range<usize>,
    origin: Origin,
}

impl Run {
    fn clipped(&self, range: &Range<usize>) -> Range<usize> {
        self.output.start.max(range.start)..self.output.end.min(range.end)
    }

    fn map_linear(&self, offset: usize, source_start: usize) -> usize {
        source_start + (offset - self.output.start)
    }

    fn boundary(&self, offset: usize, bias: Bias) -> usize {
        match &self.origin {
            Origin::Linear(start) => self.map_linear(offset, *start),
            Origin::Insertion(anchor) => *anchor,
            Origin::Replacement(fragments) => {
                if offset == self.output.start || offset != self.output.end && bias == Bias::Left {
                    fragments[0].start
                } else {
                    fragments[fragments.len() - 1].end
                }
            }
        }
    }

    fn bounds(&self, range: &Range<usize>) -> Option<Range<usize>> {
        match &self.origin {
            Origin::Linear(start) => {
                let clipped = self.clipped(range);
                Some(self.map_linear(clipped.start, *start)..self.map_linear(clipped.end, *start))
            }
            Origin::Replacement(fragments) => {
                Some(fragments[0].start..fragments[fragments.len() - 1].end)
            }
            Origin::Insertion(_) => None,
        }
    }
}

/// Transformed text and its mapping to a borrowed UTF-8 source.
///
/// A single run represents a contiguous unchanged region. Edits can be
/// applied repeatedly while retaining the initial source and its byte offsets.
#[derive(Clone, Debug)]
pub struct SpanMap<'a> {
    original: &'a str,
    text: Cow<'a, str>,
    runs: Vec<Run>,
}

impl<'a> SpanMap<'a> {
    /// Create an identity mapping. The original text is borrowed.
    pub fn new(original: &'a str) -> Self {
        let runs = if original.is_empty() {
            Vec::new()
        } else {
            vec![Run {
                output: 0..original.len(),
                origin: Origin::Linear(0),
            }]
        };
        Self {
            original,
            text: Cow::Borrowed(original),
            runs,
        }
    }

    /// The initial source text.
    pub fn original(&self) -> &'a str {
        self.original
    }

    /// The current text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Apply ordered edits whose ranges refer to the current text.
    ///
    /// Multiple insertions at one offset are applied in the supplied order.
    /// Insertions at the start of a replacement must precede that replacement.
    ///
    /// # Errors
    ///
    /// Rejects invalid UTF-8 ranges and edits that overlap or go backward.
    pub fn apply<'e>(&self, edits: impl IntoIterator<Item = Edit<'e>>) -> Result<Self, RangeError> {
        let mut edits = edits.into_iter().peekable();
        if edits.peek().is_none() {
            return Ok(self.clone());
        }
        let mut builder = Builder {
            text: String::with_capacity(self.text.len()),
            runs: Vec::new(),
        };
        let mut cursor = 0;
        for edit in edits {
            let range = edit.range;
            self.validate(&range)?;
            if range.start < cursor {
                return Err(RangeError::UnsortedOrOverlappingEdit);
            }
            self.copy(cursor..range.start, &mut builder);
            if edit.replacement == self.text[range.clone()] {
                self.copy(range.clone(), &mut builder);
            } else if !edit.replacement.is_empty() {
                let fragments = self.fragments(&range);
                let origin = if fragments.is_empty() {
                    Origin::Insertion(self.boundary(range.start, Bias::Right))
                } else {
                    Origin::Replacement(Arc::from(fragments))
                };
                builder.push(&edit.replacement, origin);
            }
            cursor = range.end;
        }
        self.copy(cursor..self.text.len(), &mut builder);
        Ok(Self {
            original: self.original,
            text: Cow::Owned(builder.text),
            runs: builder.runs,
        })
    }

    /// Map an output range to sorted, coalesced original byte fragments.
    ///
    /// Deletions create gaps, and insertions contribute zero source bytes.
    /// Any part of a replacement maps to its entire original provenance.
    ///
    /// # Errors
    ///
    /// Rejects reversed, out-of-bounds, and non-UTF-8-aligned ranges.
    pub fn original_fragments(&self, range: Range<usize>) -> Result<Vec<Range<usize>>, RangeError> {
        self.validate(&range)?;
        Ok(self.fragments(&range))
    }

    /// Map an output range to the smallest original range covering its fragments.
    ///
    /// A result can include deleted bytes between fragments. When no source
    /// bytes contributed, returns a zero-width range at the right-biased
    /// original boundary of the output start.
    ///
    /// # Errors
    ///
    /// Rejects reversed, out-of-bounds, and non-UTF-8-aligned ranges.
    pub fn original_span(&self, range: Range<usize>) -> Result<Range<usize>, RangeError> {
        self.validate(&range)?;
        let mut bounds = self
            .overlapping(&range)
            .filter_map(|run| run.bounds(&range));
        if let Some(first) = bounds.next() {
            return Ok(bounds.fold(first, |cover, next| {
                cover.start.min(next.start)..cover.end.max(next.end)
            }));
        }
        let anchor = self.boundary(range.start, Bias::Right);
        Ok(anchor..anchor)
    }

    /// Map an output offset to an original UTF-8 boundary.
    ///
    /// At a deleted gap, choose its left or right edge. Inside a replacement,
    /// choose the start or end of its provenance. Inside an insertion both
    /// biases return its anchor.
    ///
    /// # Errors
    ///
    /// Rejects offsets outside the text or within a UTF-8 scalar value.
    pub fn original_boundary(&self, offset: usize, bias: Bias) -> Result<usize, RangeError> {
        self.validate(&(offset..offset))?;
        Ok(self.boundary(offset, bias))
    }

    fn validate(&self, range: &Range<usize>) -> Result<(), RangeError> {
        if range.start > range.end {
            Err(RangeError::Reversed)
        } else if range.end > self.text.len() {
            Err(RangeError::OutOfBounds)
        } else if !self.text.is_char_boundary(range.start) || !self.text.is_char_boundary(range.end)
        {
            Err(RangeError::NotCharBoundary)
        } else {
            Ok(())
        }
    }

    fn boundary(&self, offset: usize, bias: Bias) -> usize {
        let index = self.runs.partition_point(|run| run.output.end <= offset);
        if let Some(run) = self.runs.get(index) {
            if run.output.start < offset || bias == Bias::Right {
                return run.boundary(offset, bias);
            }
        }
        match bias {
            Bias::Right => self.original.len(),
            Bias::Left => index
                .checked_sub(1)
                .map_or(0, |i| self.runs[i].boundary(offset, bias)),
        }
    }

    fn overlapping(&self, range: &Range<usize>) -> impl Iterator<Item = &Run> {
        let start = if range.is_empty() {
            self.runs.len()
        } else {
            self.runs
                .partition_point(|run| run.output.end <= range.start)
        };
        let end = range.end;
        self.runs[start..]
            .iter()
            .take_while(move |run| run.output.start < end)
    }

    fn copy(&self, range: Range<usize>, builder: &mut Builder) {
        for run in self.overlapping(&range) {
            let clipped = run.clipped(&range);
            let origin = match &run.origin {
                Origin::Linear(start) => Origin::Linear(run.map_linear(clipped.start, *start)),
                origin => origin.clone(),
            };
            builder.push(&self.text[clipped], origin);
        }
    }

    fn fragments(&self, range: &Range<usize>) -> Vec<Range<usize>> {
        let mut fragments = Vec::new();
        for run in self.overlapping(range) {
            match &run.origin {
                Origin::Replacement(pieces) => fragments.extend(pieces.iter().cloned()),
                _ => fragments.extend(run.bounds(range)),
            }
        }
        coalesce(fragments)
    }
}

fn coalesce(mut fragments: Vec<Range<usize>>) -> Vec<Range<usize>> {
    fragments.sort_unstable_by_key(|r| r.start);
    let mut written = 0;
    for index in 0..fragments.len() {
        let next = fragments[index].clone();
        if written > 0 && fragments[written - 1].end >= next.start {
            fragments[written - 1].end = fragments[written - 1].end.max(next.end);
        } else {
            fragments[written] = next;
            written += 1;
        }
    }
    fragments.truncate(written);
    fragments
}

struct Builder {
    text: String,
    runs: Vec<Run>,
}

impl Builder {
    fn push(&mut self, text: &str, origin: Origin) {
        let start = self.text.len();
        self.text.push_str(text);
        let end = self.text.len();
        if let Some(last) = self.runs.last_mut() {
            let contiguous = match (&last.origin, &origin) {
                (Origin::Linear(a), Origin::Linear(b)) => *a + last.output.len() == *b,
                (Origin::Insertion(a), Origin::Insertion(b)) => a == b,
                (Origin::Replacement(a), Origin::Replacement(b)) => Arc::ptr_eq(a, b),
                _ => false,
            };
            if contiguous {
                last.output.end = end;
                return;
            }
        }
        self.runs.push(Run {
            output: start..end,
            origin,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragments_coalesce_overlaps_without_bridging_deleted_gaps() {
        let result = coalesce(vec![8..9, 1..3, 8..12, 0..1, 1..2, 3..5]);
        assert_eq!(result, [0..5, 8..12]);
        assert!(coalesce(Vec::new()).is_empty());
    }

    #[test]
    fn repeated_identity_edits_keep_one_linear_run() {
        let source = "आँख اردو";
        let map = SpanMap::new(source);
        let mapped = map
            .apply(source.char_indices().map(|(start, ch)| {
                let end = start + ch.len_utf8();
                Edit::new(start..end, &source[start..end])
            }))
            .unwrap();
        assert_eq!(mapped.text(), source);
        assert_eq!(map.runs, mapped.runs);
    }
}

use crate::{Edit, SpanMap};

#[cfg(feature = "unicode")]
use unicode_normalization::{is_nfc, is_nfd, UnicodeNormalization};
#[cfg(feature = "unicode")]
use unicode_segmentation::UnicodeSegmentation;

/// Canonical Unicode normalization forms.
#[cfg(feature = "unicode")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Normalization {
    /// Canonical decomposition followed by canonical composition.
    Nfc,
    /// Canonical decomposition with combining marks in canonical order.
    Nfd,
}

impl SpanMap<'_> {
    /// Collapse Unicode whitespace to single ASCII spaces and trim the edges.
    ///
    /// Interior collapsed spaces retain the provenance of the full run.
    pub fn collapse_whitespace(&self) -> Self {
        let text = self.text();
        let mut chars = text.char_indices().peekable();
        let edits = std::iter::from_fn(move || {
            while let Some((start, ch)) = chars.next() {
                if ch.is_whitespace() {
                    let mut end = start + ch.len_utf8();
                    while let Some(&(offset, next)) = chars.peek() {
                        if !next.is_whitespace() {
                            break;
                        }
                        end = offset + next.len_utf8();
                        chars.next();
                    }
                    if start == 0 || end == text.len() {
                        return Some(Edit::new(start..end, ""));
                    }
                    if &text[start..end] != " " {
                        return Some(Edit::new(start..end, " "));
                    }
                }
            }
            None
        });
        self.apply(edits)
            .expect("character indices are ordered and aligned")
    }
}

#[cfg(feature = "unicode")]
impl SpanMap<'_> {
    /// Apply NFC or NFD. Changed graphemes map to their full source clusters.
    pub fn normalize(&self, form: Normalization) -> Self {
        let edits = self
            .text()
            .grapheme_indices(true)
            .filter_map(|(start, cluster)| {
                let replacement: String = match form {
                    Normalization::Nfc if !is_nfc(cluster) => cluster.nfc().collect(),
                    Normalization::Nfd if !is_nfd(cluster) => cluster.nfd().collect(),
                    _ => return None,
                };
                Some(Edit::new(start..start + cluster.len(), replacement))
            });
        self.apply(edits)
            .expect("grapheme indices are ordered and aligned")
    }

    /// Rewrite extended grapheme clusters independently.
    ///
    /// Use [`SpanMap::apply`] for transformations that depend on surrounding
    /// clusters, such as context-dependent case mapping.
    pub fn rewrite_graphemes(&self, mut rewrite: impl FnMut(&str) -> String) -> Self {
        let edits = self
            .text()
            .grapheme_indices(true)
            .filter_map(|(start, cluster)| {
                let replacement = rewrite(cluster);
                (replacement != cluster)
                    .then(|| Edit::new(start..start + cluster.len(), replacement))
            });
        self.apply(edits)
            .expect("grapheme indices are ordered and aligned")
    }
}

#[cfg(feature = "urdu")]
impl SpanMap<'_> {
    /// Apply `urdu-text` normalization options while retaining span mappings.
    pub fn normalize_urdu(&self, options: &crate::UrduOptions) -> Self {
        let options_per_scalar = crate::UrduOptions {
            collapse_whitespace: false,
            ..*options
        };
        let mut buffer = String::new();
        let edits = self.text().char_indices().filter_map(|(start, ch)| {
            let mut utf8 = [0; 4];
            let scalar: &str = ch.encode_utf8(&mut utf8);
            urdu_text::normalize_into(scalar, &options_per_scalar, &mut buffer);
            if buffer == scalar {
                None
            } else {
                Some(Edit::new(start..start + scalar.len(), buffer.clone()))
            }
        });
        let mapped = self
            .apply(edits)
            .expect("character indices are ordered and aligned");
        if options.collapse_whitespace {
            mapped.collapse_whitespace()
        } else {
            mapped
        }
    }

    /// Apply the `urdu-text` search preset, including zero-width word separators.
    pub fn normalize_urdu_for_search(&self) -> Self {
        let separators = self
            .text()
            .match_indices('\u{200b}')
            .map(|(start, mark)| Edit::new(start..start + mark.len(), " "));
        self.apply(separators)
            .expect("match indices are ordered and aligned")
            .normalize_urdu(&crate::UrduOptions {
                ascii_digits: true,
                ..crate::UrduOptions::default()
            })
    }
}

#[cfg(feature = "sentences")]
use std::ops::Range;

/// A sentence's range in the transformed text and its cover in the source.
#[cfg(feature = "sentences")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SentenceSpan {
    /// The aligned byte range in the transformed text.
    pub normalized: Range<usize>,
    /// The original byte range covering the sentence's provenance.
    pub original: Range<usize>,
}

#[cfg(feature = "sentences")]
impl SpanMap<'_> {
    /// Lazily project the configured segmenter's sentence ranges into the source.
    ///
    /// To exclude deleted gaps, pass each returned normalized range to
    /// [`SpanMap::original_fragments`].
    pub fn sentence_spans(
        &self,
        segmenter: &crate::Segmenter,
    ) -> impl Iterator<Item = SentenceSpan> + '_ {
        segmenter.span_iter(self.text()).map(|(start, end)| {
            let normalized = start..end;
            let original = self
                .original_span(normalized.clone())
                .expect("sentencize produces aligned, in-bounds ranges");
            SentenceSpan {
                normalized,
                original,
            }
        })
    }
}

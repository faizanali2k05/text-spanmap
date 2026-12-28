#![forbid(unsafe_code)]

use std::ops::Range;

use text_spanmap::{Bias, Edit, RangeError, SpanMap};

#[test]
fn unicode_identity_uses_aligned_bytes() {
    let source = "اردو 🙂 हिंदी é";
    let map = SpanMap::new(source);
    for (offset, ch) in source.char_indices() {
        let range = offset..offset + ch.len_utf8();
        assert_eq!(map.original_span(range.clone()).unwrap(), range);
        assert_eq!(map.original_boundary(offset, Bias::Left).unwrap(), offset);
        assert_eq!(map.original_boundary(offset, Bias::Right).unwrap(), offset);
    }
    assert_eq!(map.original(), source);
    assert_eq!(map.text(), source);
    assert_eq!(map.original_span(1..2), Err(RangeError::NotCharBoundary));
    assert_eq!(
        map.original_span(source.len()..source.len() + 1),
        Err(RangeError::OutOfBounds)
    );
    assert_eq!(
        map.original_span(Range { start: 2, end: 0 }),
        Err(RangeError::Reversed)
    );
}

#[test]
fn insertions_deletions_and_replacements_have_distinct_provenance() {
    let map = SpanMap::new("aب🙂c")
        .apply([
            Edit::new(1..1, "x"),
            Edit::new(1..3, ""),
            Edit::new(3..7, "üé"),
        ])
        .unwrap();
    assert_eq!(map.text(), "axüéc");
    assert_eq!(map.original_span(1..2).unwrap(), 1..1);
    assert!(map.original_fragments(1..2).unwrap().is_empty());
    assert_eq!(map.original_span(2..4).unwrap(), 3..7);
    assert_eq!(map.original_span(4..6).unwrap(), 3..7);
    assert_eq!(map.original_fragments(0..7).unwrap(), [0..1, 3..8]);
    assert_eq!(map.original_span(0..7).unwrap(), 0..8);
    assert_eq!(map.original_boundary(2, Bias::Left).unwrap(), 1);
    assert_eq!(map.original_boundary(2, Bias::Right).unwrap(), 3);
    assert_eq!(map.original_boundary(4, Bias::Left).unwrap(), 3);
    assert_eq!(map.original_boundary(4, Bias::Right).unwrap(), 7);
}

#[test]
fn replacements_after_deletions_keep_disjoint_sources() {
    let first = SpanMap::new("a🙂بc").apply([Edit::new(1..5, "")]).unwrap();
    let second = first.apply([Edit::new(0..4, "xyz")]).unwrap();
    let third = second
        .apply([Edit::new(1..2, "Q"), Edit::new(2..2, "!")])
        .unwrap();
    assert_eq!(first.text(), "aبc");
    assert_eq!(second.text(), "xyz");
    assert_eq!(third.text(), "xQ!z");
    assert_eq!(third.original(), "a🙂بc");
    for range in [0..1, 1..2, 3..4, 0..4] {
        assert_eq!(third.original_fragments(range).unwrap(), [0..1, 5..8]);
    }
    assert_eq!(third.original_span(0..4).unwrap(), 0..8);
    assert_eq!(third.original_span(2..3).unwrap(), 8..8);
}

#[test]
fn handles_empty_and_completely_deleted_text_at_boundaries() {
    let no_input = SpanMap::new("");
    assert_eq!(no_input.original_span(0..0).unwrap(), 0..0);
    let map = SpanMap::new("é").apply([Edit::new(0..2, "")]).unwrap();
    assert!(map.text().is_empty());
    assert_eq!(map.original_boundary(0, Bias::Left).unwrap(), 0);
    assert_eq!(map.original_boundary(0, Bias::Right).unwrap(), 2);
    let inserted = map
        .apply([Edit::new(0..0, "🙂"), Edit::new(0..0, "!")])
        .unwrap();
    assert_eq!(inserted.text(), "🙂!");
    assert!(inserted.original_fragments(0..5).unwrap().is_empty());
    assert_eq!(inserted.original_span(0..5).unwrap(), 2..2);
    assert_eq!(inserted.original_boundary(4, Bias::Left).unwrap(), 2);
}

#[test]
fn rejects_unordered_overlapping_and_split_scalar_edits_atomically() {
    let map = SpanMap::new("m🙂text");
    for (edits, error) in [
        (vec![Edit::new(2..5, "")], RangeError::NotCharBoundary),
        (vec![Edit::new(0..20, "")], RangeError::OutOfBounds),
        (
            vec![Edit::new(5..7, "ab"), Edit::new(6..9, "")],
            RangeError::UnsortedOrOverlappingEdit,
        ),
        (
            vec![Edit::new(7..7, "x"), Edit::new(5..5, "y")],
            RangeError::UnsortedOrOverlappingEdit,
        ),
    ] {
        assert_eq!(map.apply(edits).unwrap_err(), error);
        assert_eq!(map.text(), "m🙂text");
    }
}

#[test]
fn identical_replacements_keep_exact_mappings() {
    let map = SpanMap::new("𐐷é").apply([Edit::new(0..6, "𐐷é")]).unwrap();
    assert_eq!(map.original_span(0..4).unwrap(), 0..4);
    assert_eq!(map.original_span(4..6).unwrap(), 4..6);
}

#[test]
fn collapse_whitespace_preserves_interior_sources_and_trims_edges() {
    let input = "  اردو\u{a0}\t漢字  ";
    let map = SpanMap::new(input).collapse_whitespace();
    assert_eq!(map.text(), "اردو 漢字");
    let output_space = map.text().find(' ').unwrap();
    let input_space = input.find('\u{a0}').unwrap();
    assert_eq!(
        map.original_span(output_space..output_space + 1).unwrap(),
        input_space..input_space + 3
    );
    assert_eq!(map.original_boundary(0, Bias::Left).unwrap(), 0);
    assert_eq!(map.original_boundary(0, Bias::Right).unwrap(), 2);
    assert_eq!(
        map.original_boundary(map.text().len(), Bias::Left).unwrap(),
        input.len() - 2
    );
    assert_eq!(
        map.original_boundary(map.text().len(), Bias::Right)
            .unwrap(),
        input.len()
    );
}

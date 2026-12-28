#![forbid(unsafe_code)]

#[cfg(any(feature = "urdu", feature = "sentences"))]
use text_spanmap::SpanMap;

#[cfg(feature = "urdu")]
#[test]
fn urdu_options_match_the_upstream_normalizer() {
    use text_spanmap::UrduOptions;

    let input = " \u{200e}كِتـاب\u{200b} ﻻ آ ۲۰۲۴ ١٢٣ \t\u{200d}۔";
    for bits in 0..128 {
        let enabled = |index| bits & (1 << index) != 0;
        let options = UrduOptions {
            expand_presentation_forms: enabled(0),
            fold_letters: enabled(1),
            strip_aerab: enabled(2),
            strip_tatweel: enabled(3),
            strip_format_marks: enabled(4),
            ascii_digits: enabled(5),
            collapse_whitespace: enabled(6),
        };
        let mapped = SpanMap::new(input).normalize_urdu(&options);
        assert_eq!(mapped.text(), urdu_text::normalize_with(input, &options));
    }
    let indexed = SpanMap::new(input).normalize_urdu_for_search();
    assert_eq!(indexed.text(), urdu_text::normalize_for_search(input));
    let index = indexed.text().find("لا").unwrap();
    assert_eq!(
        &input[indexed.original_span(index..index + 2).unwrap()],
        "ﻻ"
    );
    let digit = indexed.text().find("2024").unwrap();
    assert_eq!(
        &input[indexed.original_span(digit..digit + 4).unwrap()],
        "۲۰۲۴"
    );
}

#[cfg(feature = "sentences")]
#[test]
fn sentence_offsets_project_to_multilingual_source() {
    use text_spanmap::{Edit, Segmenter, SegmenterOptions};

    let input = "  Héllo 🙂!  اردو۔ اگلا؟";
    let mapped = SpanMap::new(input).apply([Edit::new(2..5, "He")]).unwrap();
    let options = SegmenterOptions {
        unicode_boundaries: true,
        lowercase_boundaries: true,
        ..SegmenterOptions::default()
    };
    let segmenter = Segmenter::default().with_options(options);
    let spans: Vec<_> = mapped.sentence_spans(&segmenter).collect();
    assert_eq!(spans.len(), 3);
    assert_eq!(&mapped.text()[spans[0].normalized.clone()], "Hello 🙂!");
    assert_eq!(&input[spans[0].original.clone()], "Héllo 🙂!");
    assert_eq!(&input[spans[1].original.clone()], "اردو۔");
    assert_eq!(&input[spans[2].original.clone()], "اگلا؟");
}

#[cfg(all(feature = "urdu", feature = "sentences"))]
#[test]
fn joins_both_upstream_crates_in_one_pipeline() {
    use text_spanmap::{Segmenter, SegmenterOptions};
    let input = "  كِتـاب۔    ﻻ حاضر؟ ";
    let mapped = SpanMap::new(input).normalize_urdu_for_search();
    let segmenter = Segmenter::default().with_options(SegmenterOptions {
        unicode_boundaries: true,
        ..SegmenterOptions::default()
    });
    let spans: Vec<_> = mapped.sentence_spans(&segmenter).collect();
    assert_eq!(spans.len(), 2);
    assert_eq!(&mapped.text()[spans[0].normalized.clone()], "کتاب۔");
    assert_eq!(&input[spans[0].original.clone()], "كِتـاب۔");
    assert_eq!(&mapped.text()[spans[1].normalized.clone()], "لا حاضر؟");
    assert_eq!(&input[spans[1].original.clone()], "ﻻ حاضر؟");
}

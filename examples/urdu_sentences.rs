#![forbid(unsafe_code)]

use text_spanmap::{Segmenter, SegmenterOptions, SpanMap};

fn main() {
    let source = "  كِتـاب۔    ﻻ حاضر؟ ";
    let indexed = SpanMap::new(source).normalize_urdu_for_search();
    let segmenter = Segmenter::default().with_options(SegmenterOptions {
        unicode_boundaries: true,
        ..SegmenterOptions::default()
    });
    for sentence in indexed.sentence_spans(&segmenter) {
        println!(
            "{:?} ← {:?}",
            &indexed.text()[sentence.normalized],
            &source[sentence.original]
        );
    }
}

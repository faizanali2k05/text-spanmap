#![forbid(unsafe_code)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use text_spanmap::{Normalization, SpanMap};

fn measure(label: &str, operations: usize, mut run: impl FnMut()) {
    let start = Instant::now();
    let mut iters = 0;
    while start.elapsed() < Duration::from_millis(650) {
        run();
        iters += 1;
    }
    println!(
        "{label}: {:.0} units/s ({iters} iterations)",
        operations as f64 * f64::from(iters) / start.elapsed().as_secs_f64()
    );
}

fn main() {
    let source = "e\u{301} اردو ا\u{654} क़ 한 👩🏻‍💻\n".repeat(5_000);
    let map = SpanMap::new(&source);
    measure("multilingual NFC source bytes", source.len(), || {
        black_box(map.normalize(Normalization::Nfc));
    });
    let normalized = map.normalize(Normalization::Nfc);
    let ranges: Vec<_> = normalized
        .text()
        .match_indices("اردو")
        .map(|(start, word)| start..start + word.len())
        .collect();
    measure("original cover lookups", ranges.len(), || {
        for range in &ranges {
            black_box(normalized.original_span(black_box(range.clone())).unwrap());
        }
    });
}

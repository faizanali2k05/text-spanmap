# text-spanmap

[![CI](https://github.com/faizanali2k05/text-spanmap/actions/workflows/ci.yml/badge.svg)](https://github.com/faizanali2k05/text-spanmap/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

Map normalized or edited UTF-8 text back to original byte ranges. Use it
for OCR citations, search highlights, sentence chunking, and other text
pipelines that need to retain source provenance.

## Example

```rust
use text_spanmap::{Edit, SpanMap};

fn main() -> Result<(), text_spanmap::RangeError> {
    let original = "Aـ🙂";
    let map = SpanMap::new(original).apply([Edit::new(1..3, "")])?;

    assert_eq!(map.text(), "A🙂");
    assert_eq!(map.original_span(1..5)?, 3..7);
    assert_eq!(map.original_fragments(0..5)?, vec![0..1, 3..7]);
    Ok(())
}
```

Use half-open UTF-8 byte ranges. An edit's offsets refer to the current
text at the start of that call. Pass edits in ascending order and use an
empty range or empty replacement for insertion or deletion. Calling
`apply` again on the result still maps to the initial source.

## Provenance

| Operation | Mapping behavior |
| --- | --- |
| Unchanged text | Exact original byte offsets |
| Deletion | Leaves a gap in original fragments |
| Insertion | Contributes no source bytes and has a zero-width original anchor |
| Replacement | Each output part contributes the whole original provenance of the replaced text |

Use `original_fragments` for sorted, coalesced source ranges that exclude
deleted gaps. Use `original_span` for their smallest enclosing range. An
empty or inserted-only query returns a zero-width span. For ambiguous
offsets between characters, `original_boundary` lets you choose the left
or right side of a deletion or replacement. Invalid ranges return errors.

An identity map borrows the input. Contiguous unchanged text shares one
run, and range queries locate overlapping runs by binary search. A direct
cover query avoids allocating a vector of fragments. The core works
without third-party dependencies when default features are disabled.

## Unicode and optional integrations

| Feature | API |
| --- | --- |
| `unicode` (default) | Canonical NFC and NFD, plus extended-grapheme rewriting |
| `urdu` | Span-preserving `urdu-text` options and search normalization |
| `sentences` | Lazy `sentencize` range projection into the source |

`collapse_whitespace` works without optional features. It trims leading
and trailing runs and maps collapsed interior spaces to the full original
whitespace provenance.

Enable both integration features with `cargo add text-spanmap --features urdu,sentences`.
Here is a pipeline using the Urdu search preset and the configured multilingual
sentence terminators from `sentencize`.

```rust
use text_spanmap::{Segmenter, SegmenterOptions, SpanMap};

let source = "  كِتـاب۔  ﻻ حاضر؟ ";
let indexed = SpanMap::new(source).normalize_urdu_for_search();
let segmenter = Segmenter::default().with_options(SegmenterOptions {
    unicode_boundaries: true,
    ..SegmenterOptions::default()
});

for sentence in indexed.sentence_spans(&segmenter) {
    let normalized = &indexed.text()[sentence.normalized];
    let original = &source[sentence.original];
    println!("{normalized:?} ← {original:?}");
}
```

Run `cargo run --example urdu_sentences --features urdu,sentences` from the
repository. Without sentence integration, any tokenizer or segmenter that
returns UTF-8 byte ranges can call `original_span` or `original_fragments`.

## Limits

- A general replacement has no intrinsic finer-grained alignment. Use small
  explicit edits when the transformation can identify individual source spans.
  Canonically changed graphemes are mapped as a whole.
- Offsets follow logical UTF-8 order, including for right-to-left scripts.
  The library handles byte coordinates, without deriving visual coordinates
  for bidirectional display or converting to UTF-16 and character indices.
- Rewrite rules run in source order. An explicit replacement can describe a
  reordering, with conservative provenance for the entire replacement.
  `rewrite_graphemes` invokes its transform independently for each cluster.
- Unicode normalization covers NFC and NFD. Urdu normalization is opt-in and
  follows the chosen `urdu-text` options. Sentence boundaries follow the
  configured `sentencize` heuristics.

## Related tools

- Hugging Face `tokenizers` and `morpheme` track alignment inside tokenizer
  pipelines. This library exposes standalone ordered edits, original
  fragments, and allocation-free cover queries.
  [Hugging Face alignment](https://docs.rs/tokenizers/latest/tokenizers/tokenizer/normalizer/struct.NormalizedString.html) ·
  [morpheme alignment](https://docs.rs/morpheme/latest/morpheme/normalized_string/)
- `string-offsets` converts coordinate units for an existing string.
  `text-spanmap` projects coordinates between changed text and its source.
  [string-offsets documentation](https://docs.rs/string-offsets/)
- `urdu-text` and `sentencize` own their language and segmentation rules.
  Optional adapters combine those rules with source mapping.
  [urdu-text](https://github.com/faizanali2k05/urdu-text) ·
  [sentencize](https://github.com/faizanali2k05/sentencize)

## Development

Minimum supported Rust is **1.85**. CI tests stable Rust on Linux, Windows,
and macOS, and the MSRV on Linux. The benchmarks cover multilingual NFC
and original span lookups.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo test --locked --no-default-features
RUSTDOCFLAGS="-D warnings" cargo doc --locked --all-features --no-deps
cargo bench --locked --bench spanmap
cargo deny --locked --all-features check advisories
cargo package --locked --all-features
```

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at
your option.

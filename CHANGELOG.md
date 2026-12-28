# Changelog

## 0.1.0

- Add UTF-8 byte span projection for insertions, deletions, and replacements.
- Preserve original source fragments through multiple transformation passes.
- Support canonical NFC and NFD, grapheme rewrites, and whitespace collapse.
- Add optional adapters for urdu-text and sentencize, with a combined example.
- Add multilingual regression tests, normalization and lookup benchmarks,
  and Rust 1.85 and cross-platform CI.

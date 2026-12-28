#![forbid(unsafe_code)]
#![cfg(feature = "unicode")]

use text_spanmap::{Normalization, SpanMap};
use unicode_normalization::UnicodeNormalization;

#[test]
fn canonical_forms_match_unicode_normalization_across_scripts() {
    let cases = [
        "a\u{30a} ، ا\u{654} اردو",
        "e\u{301}\u{327}e\u{323}\u{301} É",
        "क\u{93c}क़ বাংলা গ\u{9bc}",
        "한글 각 ᄀ\u{1161}",
        "🧑🏻‍💻👩‍👩‍👧‍👦 🇵🇰\r\n",
        "\u{327}\u{301}a \u{0345}\u{0344}Σ",
        "ཀྵ ཀ\u{0f73} ﬃ \u{212b}",
    ];
    for input in cases {
        let map = SpanMap::new(input);
        for (form, expected) in [
            (Normalization::Nfc, input.nfc().collect::<String>()),
            (Normalization::Nfd, input.nfd().collect::<String>()),
        ] {
            let current = map.normalize(form);
            assert_eq!(current.text(), expected, "{input:?} {form:?}");
            for (start, ch) in current.text().char_indices() {
                let range = current.original_span(start..start + ch.len_utf8()).unwrap();
                assert!(input.get(range).is_some());
            }
        }
    }
}

#[test]
fn unicode_expansions_and_compositions_keep_their_provenance() {
    let nfd = SpanMap::new("الآ 🙂").normalize(Normalization::Nfd);
    let mark = nfd.text().find('\u{653}').unwrap();
    assert_eq!(
        &nfd.original()[nfd.original_span(mark..mark + 2).unwrap()],
        "آ"
    );
    let nfc = nfd.normalize(Normalization::Nfc);
    assert_eq!(nfc.text(), nfc.original());
    let output = nfc.text().find('آ').unwrap();
    assert_eq!(nfc.original_span(output..output + 2).unwrap(), 4..6);
}

#[test]
fn rewritten_emoji_and_decomposed_clusters_are_atomic() {
    let map = SpanMap::new("a 👨‍👩‍👦 b").rewrite_graphemes(|cluster| {
        if cluster == "👨‍👩‍👦" {
            "[family]".into()
        } else {
            cluster.to_owned()
        }
    });
    assert_eq!(map.text(), "a [family] b");
    assert_eq!(&map.original()[map.original_span(3..9).unwrap()], "👨‍👩‍👦");
    assert_eq!(
        map.original_boundary(1, text_spanmap::Bias::Right).unwrap(),
        1
    );
}

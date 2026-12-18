use super::*;

pub(super) fn run(text: &str) -> InlineRun {
    let fonts = crate::test_support::fixture_fonts();
    InlineRun {
        node_id: NodeId(7),
        text: text.into(),
        face: fonts.select(&["sans-serif"], 400, false).unwrap().clone(),
        families: vec!["sans-serif".into()],
        weight: 400,
        italic: false,
        font_size: 16.0,
        line_height: None,
        letter_spacing: 0.0,
        color: Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
        valign: VAlign::Baseline,
        nowrap: false,
        preserve_spaces: false,
        forced_newlines: false,
        text_transform: crate::text::TextTransform::default(),
        word_breaking: WordBreaking::default(),
        upright: UprightText::None,
        space_advance: std::cell::Cell::new(f32::NAN),
    }
}

pub(super) fn chars(runs: &[InlineRun]) -> Vec<CharInfo> {
    flatten_chars(
        runs,
        &crate::test_support::fixture_fonts(),
        &mut Diagnostics::default(),
        true,
        None,
    )
}

pub(super) fn signature(words: &[Word]) -> String {
    words
        .iter()
        .map(|w| {
            format!(
                "{:?}",
                (
                    w.width.to_bits(),
                    w.space_after.to_bits(),
                    w.break_after,
                    w.dictionary_break,
                    w.native_space.map(|(id, v)| (id, v.to_bits())),
                    w.segs
                        .iter()
                        .map(|s| (
                            &s.text,
                            s.node_id,
                            s.face.index(),
                            s.source_bytes,
                            s.source_utf16,
                            &s.original_units,
                            s.width.to_bits(),
                            s.native_width.to_bits(),
                            s.leading_kern.to_bits(),
                            s.trailing_kern.to_bits()
                        ))
                        .collect::<Vec<_>>(),
                    w.emergency.as_ref().map(|v| signature(v)),
                    w.hyphen
                        .as_ref()
                        .map(|v| signature(std::slice::from_ref(v.as_ref())))
                )
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn word_fast_path_matches_general_split_for_policies_and_sources() {
    for text in [
        "abc",
        "a-b/c.d",
        "abc def",
        "éclair",
        "abc\u{ad}def",
        "אבג",
        "",
        "  abc",
        "a\tb",
        "first\nsecond",
    ] {
        for mode in 0..7 {
            let mut r = run(text);
            r.word_breaking.break_all = mode == 1;
            r.word_breaking.emergency = mode == 2;
            r.word_breaking = if mode == 3 {
                r.word_breaking
                    .with_auto_hyphens(Some("auto"), Some("en"), None)
            } else {
                r.word_breaking
            };
            r.nowrap = mode == 4;
            r.preserve_spaces = mode == 5;
            r.forced_newlines = mode == 6;
            let runs = [r];
            let cs = chars(&runs);
            let actual = build_words(&cs, &runs, true, true);
            let expected = reference_build_words(&cs, &runs, true, true);
            assert_eq!(
                signature(&actual),
                signature(&expected),
                "{text:?} mode={mode}"
            );
        }
    }
    let runs = [run("ab"), run("cd")];
    let words = build_words(&chars(&runs), &runs, true, true);
    assert_eq!(words[0].segs.len(), 2, "adjacent sources stay distinct");
}

#[test]
fn scalar_measure_matches_materialized_glyph_advances() {
    let faces = [
        run("").face,
        FontFace::from_bytes(
            include_bytes!("../../assets/fonts/noto-sans-arabic/NotoSansArabic-Regular.ttf")
                .to_vec(),
            "Noto Sans Arabic",
            400,
            false,
        )
        .unwrap(),
    ];
    for face in faces {
        for text in ["", "abc", "office", "a\u{301}", "آ اب"] {
            for rtl in [false, true] {
                for spacing in [-0.5, 0.0, 0.25] {
                    for original in [None, Some(text.encode_utf16().collect::<Vec<_>>())] {
                        let glyphs = original.as_ref().map_or_else(
                            || face.shape_in_shared(text, rtl),
                            |u| face.shape_original_utf16(u),
                        );
                        let expected: f64 =
                            native_text_advance::advances(&face, (16.0, 1.25), &glyphs, spacing)
                                .iter()
                                .sum();
                        assert_eq!(
                            native_text_advance::measure(
                                &face,
                                (16.0, 1.25),
                                spacing,
                                text,
                                rtl,
                                original.as_deref()
                            ),
                            expected
                        );
                    }
                }
            }
        }
    }
}

fn reference_build_words(
    chars: &[CharInfo],
    runs: &[InlineRun],
    capture_sources: bool,
    native_advances: bool,
) -> Vec<Word> {
    // A space is a line-break opportunity only when its run wraps; a `nowrap` run's
    // spaces stay inside the word so its whole text is one unbreakable unit.
    let breakable = |c: &CharInfo| separating_space(c, runs, capture_sources);
    let mut words = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if forced_newline(&chars[i], runs) {
            words.push(break_word());
            i += 1;
            continue;
        }
        if breakable(&chars[i]) || leading_nowrap_space(&chars[i], runs, capture_sources) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && !breakable(&chars[i]) {
            i += 1;
            if wrapping_preserved_space(&chars[i - 1], runs)
                && chars
                    .get(i)
                    .is_none_or(|next| !wrapping_preserved_space(next, runs))
            {
                break;
            }
        }
        let space_after = chars
            .get(i)
            .filter(|c| breakable(c) && !forced_newline(c, runs))
            .map_or(0.0, |c| space_width(c, runs));
        let items = chars[start..i]
            .iter()
            .cloned()
            .map(SourceItem::Character)
            .collect();
        words.extend(breakable_words(items, runs, space_after));
        let spaces = native_word_spaces(&chars[i..], runs, native_advances);
        let last = words.last_mut().expect("a word was pushed");
        last.spaces = spaces;
        last.space_level = chars.get(i).map(|c| c.level);
    }
    words
}

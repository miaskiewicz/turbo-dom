use super::*;

fn fixture() -> (FontRegistry, Vec<InlineRun>) {
    let [face, second] = FontFace::collection_fixture_faces();
    let mut fonts = FontRegistry::new();
    fonts.add(face.clone());
    fonts.add(second.clone());
    let make = |node_id, text: &str, face| InlineRun {
        node_id: NodeId(node_id),
        text: text.into(),
        face,
        families: vec!["same CSS alias".into()],
        weight: 400,
        italic: false,
        font_size: 16.0,
        line_height: Some(25.0),
        letter_spacing: 0.0,
        color: Rgba::BLACK,
        valign: VAlign::Baseline,
        nowrap: false,
        preserve_spaces: false,
        forced_newlines: false,
        text_transform: crate::text::TextTransform::default(),
        word_breaking: WordBreaking::default(),
        upright: UprightText::None,
        space_advance: std::cell::Cell::new(f32::NAN),
    };
    (
        fonts,
        vec![
            make(1, "office alpha ", face),
            make(2, "beta אבג 中文", second),
        ],
    )
}

fn compare(
    runs: &[InlineRun],
    fonts: &FontRegistry,
    original: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
) {
    for policy in [
        (false, None),
        (true, None),
        (true, Some(1.0)),
        (true, Some(1.25)),
        (true, Some(2.0)),
    ] {
        let pair = measure_intrinsic_pair(runs, fonts, original, policy);
        for (width, paired) in [(f32::MAX, pair.0), (0.0, pair.1)] {
            let independent = measure_runs_with_units(
                runs,
                fonts,
                width,
                &mut Diagnostics::default(),
                original,
                policy,
            );
            assert_eq!(
                paired.to_bits(),
                independent.to_bits(),
                "pair {width} {policy:?}"
            );
        }
        for width in [0.0, 1.0, 33.25, f32::MAX] {
            let full = layout_runs_with_units(
                runs,
                fonts,
                width,
                &mut Diagnostics::default(),
                original,
                policy,
            );
            let measured = measure_runs_with_units(
                runs,
                fonts,
                width,
                &mut Diagnostics::default(),
                original,
                policy,
            );
            assert_eq!(
                measured.to_bits(),
                full.width.to_bits(),
                "width={width}, policy={policy:?}"
            );
        }
    }
}

#[test]
fn intrinsic_widths_match_full_mixed_font_bidi_and_negative_spacing_lines() {
    let (fonts, mut runs) = fixture();
    compare(&runs, &fonts, None);
    runs[0].letter_spacing = -1.75;
    runs[1].font_size = 23.25;
    runs[1].valign = VAlign::Super;
    compare(&runs, &fonts, None);
    runs[1].upright = UprightText::All;
    compare(&runs, &fonts, None);
}

#[test]
fn intrinsic_widths_preserve_whitespace_nowrap_newlines_and_break_opportunities() {
    let (fonts, mut runs) = fixture();
    runs[0].text = "  one\t two\nthree  ".into();
    runs[1].text = "auto\u{00ad}matic longword\u{200b}next".into();
    compare(&runs, &fonts, None);
    runs[0].preserve_spaces = true;
    runs[0].forced_newlines = true;
    runs[1].nowrap = true;
    compare(&runs, &fonts, None);
    runs[1].nowrap = false;
    runs[1].word_breaking.break_all = true;
    compare(&runs, &fonts, None);
    runs[1].word_breaking = WordBreaking::from_computed(None, Some("anywhere"), None);
    compare(&runs, &fonts, None);
    runs[1].text = "internationalization automatic".into();
    runs[1].word_breaking =
        WordBreaking::default().with_auto_hyphens(Some("auto"), Some("en"), None);
    compare(&runs, &fonts, None);
    runs[0].text.clear();
    runs[1].text.clear();
    compare(&runs, &fonts, None);
}

#[test]
fn intrinsic_widths_preserve_original_utf16_and_source_rounding() {
    let (fonts, mut runs) = fixture();
    runs.truncate(1);
    runs[0].text = "a\u{fffd}b".into();
    let original = [(NodeId(1), std::sync::Arc::from([0x61, 0xd800, 0x62]))].into();
    compare(&runs, &fonts, Some(&original));
}

#[cfg(feature = "perf")]
#[test]
fn production_min_max_width_queries_emit_no_positioned_glyph_lines() {
    use crate::layout::boxgen::build_box_tree;
    use crate::style::{build_cascade, TokenSet};
    use crate::test_support::literal::{parse_html, style_nodes};
    let nodes = parse_html("<div>alpha beta gamma</div>").unwrap();
    let cascade = build_cascade(
        "*{font-size:16px;font-family:'same CSS alias'}",
        "",
        TokenSet::default(),
    );
    let tree = build_box_tree(&style_nodes(&nodes, &cascade));
    let (fonts, _) = fixture();
    crate::perf::reset();
    let max = crate::layout::flex::natural_width(&tree, &fonts);
    let min = crate::layout::flex::min_content_width(&tree, &fonts);
    assert!(max >= min && min > 0.0);
    assert!(crate::perf::count("layout.intrinsic_line.width_only") >= 2);
    assert_eq!(crate::perf::count("layout.inline_line.emit"), 0);
}

/// On the static (PDF) path a shrink-to-fit box sized to its own text keeps it on one
/// line: its max-content width carries the kerning pairs across spaces (the legacy
/// `kern` table's space+`A` and `T`+space pairs here), so the fit check placing the
/// words must use the same advances. "Inner A" in a float or a nested table cell
/// wrapped at some sizes.
#[test]
fn static_max_content_holds_text_with_kerned_spaces() {
    let font = include_bytes!("../../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
    let face = FontFace::from_bytes(font.to_vec(), "Liberation Serif", 400, false).unwrap();
    let mut fonts = FontRegistry::new();
    fonts.add(face.clone());
    let mut wrapped = Vec::new();
    for text in ["Inner A", "A Year", "Fit To A Width"] {
        for tenths in 60..=400 {
            let font_size = tenths as f32 / 10.0;
            let runs = [InlineRun {
                node_id: NodeId(1),
                text: text.into(),
                face: face.clone(),
                families: vec!["Liberation Serif".into()],
                weight: 400,
                italic: false,
                font_size,
                line_height: None,
                letter_spacing: 0.0,
                color: Rgba::BLACK,
                valign: VAlign::Baseline,
                nowrap: false,
                preserve_spaces: false,
                forced_newlines: false,
                text_transform: crate::text::TextTransform::default(),
                word_breaking: WordBreaking::default(),
                upright: UprightText::None,
                space_advance: std::cell::Cell::new(f32::NAN),
            }];
            let policy = (false, None);
            let width = measure_runs_with_units(
                &runs,
                &fonts,
                f32::MAX,
                &mut Diagnostics::default(),
                None,
                policy,
            );
            let laid = layout_runs_with_units(
                &runs,
                &fonts,
                width,
                &mut Diagnostics::default(),
                None,
                policy,
            );
            if laid.lines.len() != 1 {
                wrapped.push(format!("{text:?} at {font_size}px"));
            }
        }
    }
    assert!(
        wrapped.is_empty(),
        "wrapped at its own max-content width: {wrapped:?}"
    );
}

fn serif_run(text: &str, font_size: f32) -> (FontRegistry, InlineRun) {
    let (mut fonts, mut runs) = fixture();
    let face = FontFace::from_bytes(
        include_bytes!("../../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf").to_vec(),
        "Liberation Serif",
        400,
        false,
    )
    .unwrap();
    fonts.add(face.clone());
    let mut run = runs.remove(0);
    run.face = face;
    run.families = vec!["Liberation Serif".into()];
    run.text = text.into();
    run.font_size = font_size;
    run.line_height = Some(24.0);
    (fonts, run)
}

#[test]
fn static_kerned_text_retains_words_and_wraps_in_a_narrower_box() {
    for size in [10.0, 17.0] {
        let (fonts, run) = serif_run("Inner A", size);
        let runs = [run];
        let (max, min) = measure_intrinsic_pair(&runs, &fonts, None, (false, None));
        assert!(max.is_finite() && min > 0.0 && min < max);
        for (width, lines) in [(max, 1), ((max + min) / 2.0, 2)] {
            let laid = layout_runs_with_units(
                &runs,
                &fonts,
                width,
                &mut Diagnostics::default(),
                None,
                (false, None),
            );
            assert_eq!(laid.lines.len(), lines, "size={size}, width={width}");
            let text: String = laid
                .lines
                .iter()
                .flat_map(|line| &line.runs)
                .map(|run| run.text.as_str())
                .collect();
            assert_eq!(text.replace(' ', ""), "InnerA");
            assert_eq!(
                laid.lines
                    .iter()
                    .flat_map(|line| &line.runs)
                    .map(|run| run.glyphs.len())
                    .sum::<usize>(),
                6
            );
        }
    }
}

fn test_atom(width: f32) -> Word {
    atom_word(
        InlineAtom {
            id: 1,
            width,
            height: 10.0,
            valign: VAlign::Baseline,
            font_size: 16.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
            margin_right: 0.0,
            placeholder: false,
            baseline: None,
        },
        0.0,
    )
}

#[test]
fn static_fit_preserves_empty_line_edges_cursor_fallback_and_reset() {
    let region = |_| (0.0, 10.0);
    for scale in [NativeScale::NONE, NativeScale::STATIC] {
        let mut placer = Placer::new(Align::Left, &region, 0.0, (false, false, scale));
        let word = test_atom(5.0);
        assert!(!placer.needs_wrap(&test_atom(20.0), 2.0));
        placer.place(word.clone());
        assert!(!placer.needs_wrap(&word, 0.0));
        assert!(placer.needs_wrap(&word, 0.25));
        assert!(placer.needs_wrap(&test_atom(5.25), 0.0));
        placer.flush();
        assert!(!placer.needs_wrap(&test_atom(20.0), 0.0));
        placer.place(word.clone());
        assert!(!placer.needs_wrap(&word, 0.0));
    }
    let mut native = Placer::new(
        Align::Left,
        &region,
        0.0,
        (false, true, NativeScale::both(Some(1.0))),
    );
    native.place(test_atom(5.0));
    assert!(!native.needs_wrap(&test_atom(5.0), 0.0));
    assert!(native.needs_wrap(&test_atom(5.0), 0.25));
    assert!(!native.needs_wrap(&break_word(), 20.0));
}

#[test]
fn static_kerned_float_and_nested_table_keep_their_own_text_on_one_line() {
    let (fonts, _) = serif_run("Inner A", 17.0);
    for size in [10.0, 17.0] {
        for body in [
            "<div data-cid='text' style='float:left'>Inner A</div>",
            "<table><tr><td><table><tr><td data-cid='text'>Inner A</td></tr></table></td></tr></table>",
        ] {
            let html = format!("<!doctype html><style>body{{margin:0;font: {size}px/24px 'Liberation Serif'}}table{{border-spacing:0}}td{{padding:0}}</style>{body}");
            let boxes = crate::layout_boxes(&html, "", 300.0, 200.0, &fonts,
                &mut Diagnostics::default()).unwrap();
            let text = boxes.iter().find(|item| item.cid == "text").unwrap();
            assert_eq!(text.height, 24.0, "{size}px {body}");
            assert!(text.width > 0.0 && text.width < 300.0);
        }
    }
}

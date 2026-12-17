use super::super::inline_perf_tests::{chars, run, signature};
use super::super::*;

fn uncached_prepare(words: &mut [Word], scale: f32) {
    for word in words.iter_mut() {
        super::prepare_word(word, scale);
    }
    for i in 1..words.len() {
        let (head, tail) = words.split_at_mut(i);
        let word = &mut head[i - 1];
        let Some([before, middle, after]) = super::space_kerning(word, &tail[0], scale) else {
            continue;
        };
        if let Some(last) = word.segs.last_mut() {
            last.native_width += before;
            last.trailing_kern = before;
        }
        if let Some((_, advance)) = word.native_space.as_mut() {
            *advance += middle;
        }
        if let Some(first) = tail[0].segs.first_mut() {
            first.native_width += after;
            first.leading_kern = after;
        }
    }
}

#[test]
fn native_advance_reuse_matches_uncached_threshold_and_font_keys() {
    for count in [0, 1, 7, 8, 9, 300] {
        let text = (0..count)
            .map(|i| {
                format!(
                    "{}{}",
                    char::from(b'A' + (i % 26) as u8),
                    char::from(b'A' + ((i / 26) % 26) as u8)
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        let r = run(&text);
        let mut words = build_words(&chars(std::slice::from_ref(&r)), &[r], true, true);
        vary_sources(&mut words);
        for scale in [1.0, 1.25, 2.0] {
            let mut actual = words.clone();
            let mut expected = words.clone();
            super::prepare(&mut actual, scale);
            uncached_prepare(&mut expected, scale);
            assert_eq!(
                signature(&actual),
                signature(&expected),
                "count={count} scale={scale}"
            );
        }
    }
}

#[test]
fn cache_keys_distinguish_space_metrics_and_shared_collection_faces() {
    let r = run("A A A A A A A A A A A A A A A A");
    let mut words = build_words(&chars(std::slice::from_ref(&r)), &[r], true, true);
    let faces = FontFace::collection_fixture_faces();
    for (i, word) in words.iter_mut().enumerate() {
        for seg in word.segs.iter_mut().chain(word.spaces.iter_mut()) {
            if i >= 4 {
                seg.font_size += (i % 3) as f32;
                seg.letter_spacing = (i % 2) as f32 * 0.25;
                seg.face = faces[i % 2].clone();
            }
        }
        if i == 7 {
            word.advance_space = word.spaces.first().cloned();
            word.spaces.clear();
        }
    }
    let mut expected = words.clone();
    super::prepare(&mut words, 1.25);
    uncached_prepare(&mut expected, 1.25);
    assert_eq!(signature(&words), signature(&expected));
}

#[test]
fn cached_none_kerning_preserves_real_decomposed_glyphs() {
    let mut r = run("آ ا آ ا آ ا آ ا آ ا");
    r.face = FontFace::from_bytes(
        include_bytes!("../../assets/fonts/noto-sans-arabic/NotoSansArabic-Regular.ttf").to_vec(),
        "Noto Sans Arabic",
        400,
        false,
    )
    .unwrap();
    let mut words = build_words(&chars(std::slice::from_ref(&r)), &[r], true, true);
    let mut expected = words.clone();
    super::prepare(&mut words, 1.0);
    uncached_prepare(&mut expected, 1.0);
    assert_eq!(signature(&words), signature(&expected));
}

fn vary_sources(words: &mut [Word]) {
    for (i, w) in words.iter_mut().enumerate() {
        if i % 11 == 0 {
            w.spaces.clear();
        }
        if i % 13 == 0 {
            w.space_after = 0.0;
        }
        if i % 17 == 0 {
            for s in &mut w.segs {
                s.upright = true;
            }
        }
        if i % 19 == 0 {
            for s in &mut w.segs {
                s.original_units = Some(vec![0xd800]);
            }
        }
    }
}

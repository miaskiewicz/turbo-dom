//! Canvas `measureText` metrics as Chrome 156 computes them (miaskiewicz/turbo-dom#237):
//! the run's width ([`FontFace::measure_canvas`]), its ink box and the font's box and em
//! box, all relative to the alphabetic baseline at the start of the run. A canvas binding
//! shifts them for `textAlign` / `textBaseline`.
use super::FontFace;
use rustybuzz::ttf_parser::GlyphId;

/// Blink's `TextMetrics` before the `textAlign` / `textBaseline` offsets. Lengths are CSS
/// pixels in `f32` like Blink's (the width is the exact 16.16 sum); every box extent is
/// positive away from the baseline / start (`ink_left` is negative when the ink starts
/// right of the origin).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasTextMetrics {
    pub width: f64,
    pub ink_left: f32,
    pub ink_right: f32,
    pub ink_ascent: f32,
    pub ink_descent: f32,
    /// The font's rounded ascent / descent ([`FontFace::html_metrics`]).
    pub font_ascent: f32,
    pub font_descent: f32,
    /// The em box: the OS/2 typo ascent normalized so ascent + descent is the font size,
    /// each snapped to a 1/64 px `LayoutUnit` (Blink `NormalizedTypoAscentAndDescent`).
    pub em_ascent: f32,
    pub em_descent: f32,
}

/// `LayoutUnit::FromFloatRound`: the nearest 1/64 px.
fn layout_unit(value: f32) -> f32 {
    (value * 64.0).round() / 64.0
}

/// How Blink's canvas font shapes a run (`fontKerning` / `textRendering`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CanvasShaping {
    /// `fontKerning: auto`: word by word (`CachingWordShaper`), kerning inside words only.
    #[default]
    WordByWord,
    /// `fontKerning: none`: word by word without the `kern` feature.
    NoKerning,
    /// `fontKerning: normal`, `textRendering: optimizeLegibility | geometricPrecision`:
    /// the whole run is shaped at once, so kerning pairs cross spaces.
    WholeRun,
}

/// The canvas text attributes that change `measureText`: `letterSpacing` and
/// `wordSpacing` in px (added after every character / every space, as Blink does) and the
/// shaping mode.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CanvasTextOptions {
    pub letter_spacing: f32,
    pub word_spacing: f32,
    pub shaping: CanvasShaping,
}

/// The union of two ink rectangles `[left, right, ascent, descent]`.
fn union(a: Option<[f32; 4]>, b: [f32; 4]) -> [f32; 4] {
    a.map_or(b, |u| {
        [
            u[0].min(b[0]),
            u[1].max(b[1]),
            u[2].max(b[2]),
            u[3].max(b[3]),
        ]
    })
}

/// The spacing after glyph `index` of `glyphs` (shaped from `segment`): nothing inside a
/// cluster; at a cluster's end, `letter_spacing` per character and `word_spacing` per
/// space of the cluster's text.
fn spacing(
    segment: &str,
    glyphs: &[super::ShapedGlyph],
    index: usize,
    rtl_clusters: Option<&[usize]>,
    options: CanvasTextOptions,
) -> f64 {
    let start = glyphs[index].cluster as usize;
    let end = match glyphs.get(index + 1) {
        Some(next) if next.cluster as usize == start => return 0.0,
        Some(next) if rtl_clusters.is_none() => next.cluster as usize,
        _ => rtl_clusters
            .and_then(|clusters| {
                clusters
                    .get(clusters.partition_point(|&cluster| cluster <= start))
                    .copied()
            })
            .unwrap_or(segment.len()),
    };
    let text = segment.get(start.min(end)..start.max(end)).unwrap_or("");
    let chars = if rtl_clusters.is_some() {
        text.chars()
            .filter(|ch| ('\u{05d0}'..='\u{05ea}').contains(ch))
            .count() as f32
    } else {
        text.chars().count() as f32
    };
    let spaces = text.matches(' ').count() as f32;
    f64::from(options.letter_spacing * chars + options.word_spacing * spaces)
}

fn canvas_segment_options(segment: &str, options: CanvasTextOptions) -> CanvasTextOptions {
    let arabic_only = segment.chars().next().is_some_and(|ch| {
        ('\u{0621}'..='\u{063a}').contains(&ch) || ('\u{0641}'..='\u{064a}').contains(&ch)
    }) && segment.chars().all(|ch| {
        ('\u{0621}'..='\u{063a}').contains(&ch) || ('\u{0641}'..='\u{065f}').contains(&ch)
    });
    if arabic_only {
        CanvasTextOptions {
            letter_spacing: 0.0,
            ..options
        }
    } else {
        options
    }
}

impl FontFace {
    /// Canvas `measureText(text)` at `font_size` px with default text attributes
    /// ([`Self::canvas_text_metrics_with`]).
    #[must_use]
    pub fn canvas_text_metrics(&self, text: &str, font_size: f32) -> CanvasTextMetrics {
        self.canvas_text_metrics_with(text, font_size, CanvasTextOptions::default())
    }

    /// Canvas `measureText(text)` at `font_size` px under `options`: Blink's 16.16 glyph
    /// advances plus the spacing for the width and the glyph positions, the union of the
    /// glyphs' outline boxes for the ink box (zero when no glyph has ink), and the font and
    /// em boxes.
    #[must_use]
    pub fn canvas_text_metrics_with(
        &self,
        text: &str,
        font_size: f32,
        options: CanvasTextOptions,
    ) -> CanvasTextMetrics {
        let mut pen = 0.0f64;
        let mut ink: Option<[f32; 4]> = None;
        let segments: Vec<&str> = match options.shaping {
            CanvasShaping::WholeRun => vec![text],
            _ => super::canvas_words(text).collect(),
        };
        for segment in segments {
            let segment_options = canvas_segment_options(segment, options);
            let glyphs = self.canvas_shape(segment, options);
            let advances = self.blink_advances(&glyphs, font_size, 1.0);
            let rtl_clusters = self.canvas_rtl_clusters(segment, options, &glyphs);
            for (index, glyph) in glyphs.iter().enumerate() {
                if let Some(rect) = self.glyph_ink(glyph, pen as f32, font_size) {
                    ink = Some(union(ink, rect));
                }
                pen += advances[index];
                pen += spacing(
                    segment,
                    &glyphs,
                    index,
                    rtl_clusters.as_deref(),
                    segment_options,
                );
            }
        }
        let [left, right, ascent, descent] = ink.unwrap_or_default();
        let font = self.html_metrics(font_size);
        let (em_ascent, em_descent) = self.em_box(font_size, font.ascent, font.descent);
        CanvasTextMetrics {
            width: pen,
            ink_left: -left,
            ink_right: right,
            ink_ascent: ascent,
            ink_descent: descent,
            font_ascent: font.ascent,
            font_descent: font.descent,
            em_ascent,
            em_descent,
        }
    }

    fn canvas_rtl_clusters(
        &self,
        segment: &str,
        options: CanvasTextOptions,
        glyphs: &[super::ShapedGlyph],
    ) -> Option<Vec<usize>> {
        if options.letter_spacing != 0.0
            && segment.len() <= 8192
            && segment
                .chars()
                .next()
                .is_some_and(|ch| ('\u{05d0}'..='\u{05ea}').contains(&ch))
            && (options.shaping != CanvasShaping::NoKerning
                || !segment
                    .chars()
                    .any(|ch| ('\u{05b0}'..='\u{05bd}').contains(&ch))
                || self.canvas_hebrew_marks_no_kern_safe(segment))
            && segment.chars().all(|ch| {
                ('\u{05d0}'..='\u{05ea}').contains(&ch) || ('\u{05b0}'..='\u{05bd}').contains(&ch)
            })
        {
            let mut clusters: Vec<_> = glyphs.iter().map(|glyph| glyph.cluster as usize).collect();
            clusters.sort_unstable();
            clusters.dedup();
            Some(clusters)
        } else {
            None
        }
    }

    /// The face's x-height in px (OS/2 `sxHeight`, else half the font size): the CSS `ex`.
    #[must_use]
    pub fn x_height_px(&self, font_size: f32) -> f32 {
        self.ttf()
            .x_height()
            .map_or(font_size / 2.0, |h| f32::from(h) * self.scale(font_size))
    }

    /// The face's cap height in px (OS/2 `sCapHeight`, else the ascent): the CSS `cap`.
    #[must_use]
    pub fn cap_height_px(&self, font_size: f32) -> f32 {
        self.ttf()
            .capital_height()
            .map_or(self.ascent_px(font_size), |h| {
                f32::from(h) * self.scale(font_size)
            })
    }

    /// The advance of U+6C34 (水) in px when the face has the glyph: the CSS `ic` (which
    /// is 1em otherwise).
    #[must_use]
    pub fn ideographic_advance_px(&self, font_size: f32) -> Option<f32> {
        let glyph = self.glyph_index('\u{6c34}')?;
        Some(f32::from(self.glyph_advance(glyph)) * self.scale(font_size))
    }

    fn canvas_shape(&self, text: &str, options: CanvasTextOptions) -> Vec<super::ShapedGlyph> {
        if options.shaping != CanvasShaping::NoKerning {
            return self.shape_shared(text).to_vec();
        }
        let mut glyphs = self.no_kern_glyphs(text);
        if self.hebrew_marks_visual_order(text, &glyphs) == Some(true) {
            glyphs.reverse();
            return glyphs;
        }
        if !text.is_empty()
            && text
                .chars()
                .all(|ch| ('\u{05d0}'..='\u{05ea}').contains(&ch))
            && glyphs
                .first()
                .zip(glyphs.last())
                .is_some_and(|(first, last)| first.cluster < last.cluster)
        {
            // Preserve order within clusters while reversing their visual order.
            let mut start = 0;
            while start < glyphs.len() {
                let mut end = start + 1;
                while end < glyphs.len() && glyphs[end].cluster == glyphs[start].cluster {
                    end += 1;
                }
                glyphs[start..end].reverse();
                start = end;
            }
            glyphs.reverse();
        }
        glyphs
    }

    fn no_kern_glyphs(&self, text: &str) -> Vec<super::ShapedGlyph> {
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        let no_kern =
            rustybuzz::Feature::new(rustybuzz::ttf_parser::Tag::from_bytes(b"kern"), 0, ..);
        let shaped = rustybuzz::shape(&self.faces.borrow_dependent().rb, &[no_kern], buffer);
        super::collect_glyphs(&shaped)
    }

    fn hebrew_marks_visual_order(&self, text: &str, glyphs: &[super::ShapedGlyph]) -> Option<bool> {
        if text.len() > 8192
            || !text
                .chars()
                .next()
                .is_some_and(|ch| ('\u{05d0}'..='\u{05ea}').contains(&ch))
            || !text
                .chars()
                .any(|ch| ('\u{05b0}'..='\u{05bd}').contains(&ch))
            || !text.chars().all(|ch| {
                ('\u{05d0}'..='\u{05ea}').contains(&ch) || ('\u{05b0}'..='\u{05bd}').contains(&ch)
            })
        {
            return None;
        }
        let normal = self.shape_shared(text);
        if glyphs.len() != normal.len() {
            return None;
        }
        let same = |a: &super::ShapedGlyph, b: &super::ShapedGlyph| {
            a.glyph_id == b.glyph_id
                && a.cluster == b.cluster
                && a.x_offset == b.x_offset
                && a.y_offset == b.y_offset
        };
        if glyphs.iter().zip(normal.iter()).all(|(a, b)| same(a, b)) {
            Some(false)
        } else if glyphs
            .iter()
            .rev()
            .zip(normal.iter())
            .all(|(a, b)| same(a, b))
        {
            Some(true)
        } else {
            None
        }
    }

    /// Whether Hebrew marks retain normal glyph order and offsets when kerning is disabled.
    #[must_use]
    pub fn canvas_hebrew_marks_no_kern_safe(&self, text: &str) -> bool {
        if text.len() > 8192 {
            return false;
        }
        self.hebrew_marks_visual_order(text, &self.no_kern_glyphs(text))
            .is_some()
    }

    /// The glyph's outline box at pen position `pen`, or `None` for a glyph without ink.
    fn glyph_ink(&self, glyph: &super::ShapedGlyph, pen: f32, font_size: f32) -> Option<[f32; 4]> {
        let scale = self.scale(font_size);
        let b = self.ttf().glyph_bounding_box(GlyphId(glyph.glyph_id))?;
        let x = pen + glyph.x_offset as f32 * scale;
        let y = glyph.y_offset as f32 * scale;
        Some([
            x + f32::from(b.x_min) * scale,
            x + f32::from(b.x_max) * scale,
            y + f32::from(b.y_max) * scale,
            -(y + f32::from(b.y_min) * scale),
        ])
    }

    /// Blink `NormalizedTypoAscentAndDescent`: the OS/2 typo ascent / descent (else the
    /// font's rounded ascent / descent) scaled so they add up to the font size.
    fn em_box(&self, font_size: f32, ascent: f32, descent: f32) -> (f32, f32) {
        let ttf = self.ttf();
        let scale = self.scale(font_size);
        let (ascent, descent) = ttf
            .typographic_ascender()
            .zip(ttf.typographic_descender())
            .filter(|&(a, d)| i32::from(a) - i32::from(d) > 0)
            .map_or((ascent, descent), |(a, d)| {
                (f32::from(a) * scale, -f32::from(d) * scale)
            });
        let em_ascent = layout_unit(ascent * font_size / (ascent + descent));
        (em_ascent, layout_unit(font_size) - em_ascent)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn split_segment_options_change_only_pure_arabic_letter_spacing() {
        let options = super::CanvasTextOptions {
            letter_spacing: 2.0,
            word_spacing: 3.0,
            shaping: super::CanvasShaping::NoKerning,
        };
        let arabic = super::canvas_segment_options("اب", options);
        assert_eq!(arabic.letter_spacing, 0.0);
        assert_eq!(arabic.word_spacing, options.word_spacing);
        assert_eq!(arabic.shaping, options.shaping);
        assert_eq!(super::canvas_segment_options("ابA", options), options);
        assert_eq!(super::canvas_segment_options("", options), options);
    }

    use super::{CanvasTextMetrics, FontFace};

    fn inter() -> FontFace {
        let path = format!(
            "{}/assets/fonts/inter/Inter-Regular.otf",
            env!("CARGO_MANIFEST_DIR")
        );
        FontFace::from_bytes(std::fs::read(path).unwrap(), "Inter", 400, false).unwrap()
    }

    /// Chrome 156 `measureText` with `16px Inter` (turbo-dom-browser-env's
    /// `canvas_measure_text_chrome156.json`): ink extents within Skia's f32 noise.
    #[test]
    fn canvas_text_metrics_match_chrome156() {
        let m = inter().canvas_text_metrics("Typography", 16.0);
        assert_eq!(m.width, 90.546_875);
        let ink = [m.ink_left, m.ink_right, m.ink_ascent, m.ink_descent];
        let chrome = [-0.765_623_6, 90.124_985, 11.640_603, 3.453_118_3];
        for (got, want) in ink.iter().zip(chrome) {
            assert!((got - want).abs() < 1e-4, "{ink:?} vs {chrome:?}");
        }
        assert_eq!((m.font_ascent, m.font_descent), (16.0, 4.0));
        assert_eq!((m.em_ascent, m.em_descent), (12.8125, 3.1875));
    }

    /// A run without ink (empty, or only spaces) has an empty ink box but its advance.
    #[test]
    fn inkless_runs_have_a_zero_ink_box() {
        let m = inter().canvas_text_metrics(" ", 16.0);
        assert_eq!(
            m,
            CanvasTextMetrics {
                width: 4.5,
                ink_left: 0.0,
                ink_right: 0.0,
                ink_ascent: 0.0,
                ink_descent: 0.0,
                font_ascent: 16.0,
                font_descent: 4.0,
                em_ascent: 12.8125,
                em_descent: 3.1875,
            }
        );
        assert_eq!(inter().canvas_text_metrics("", 16.0).width, 0.0);
    }

    fn serif() -> FontFace {
        let path = format!(
            "{}/assets/fonts/liberation-serif/LiberationSerif-Regular.ttf",
            env!("CARGO_MANIFEST_DIR")
        );
        FontFace::from_bytes(std::fs::read(path).unwrap(), "Liberation Serif", 400, false).unwrap()
    }

    /// Chrome 156 widths under the canvas text attributes (turbo-dom-browser-env's
    /// `canvas_text_attributes_chrome156.json`, 16px).
    #[test]
    fn text_attributes_change_widths_like_chrome156() {
        use super::{CanvasShaping, CanvasTextOptions};
        let width = |face: &FontFace, text, options| {
            face.canvas_text_metrics_with(text, 16.0, options).width
        };
        let shaped = |shaping| CanvasTextOptions {
            shaping,
            ..CanvasTextOptions::default()
        };
        let serif = serif();
        assert_eq!(
            width(&serif, "AVATAR Wave", shaped(CanvasShaping::WordByWord)),
            99.507_812_5
        );
        assert_eq!(
            width(&serif, "AVATAR Wave", shaped(CanvasShaping::WholeRun)),
            99.218_75
        );
        assert_eq!(
            width(&serif, "AVATAR Wave", shaped(CanvasShaping::NoKerning)),
            107.968_75
        );
        let spaced = CanvasTextOptions {
            letter_spacing: 2.0,
            ..CanvasTextOptions::default()
        };
        let m = serif.canvas_text_metrics_with("AVATAR Wave", 16.0, spaced);
        assert_eq!((m.width, m.ink_right), (121.507_812_5, 118.953_125));
        let words = CanvasTextOptions {
            letter_spacing: 1.0,
            word_spacing: 3.0,
            ..CanvasTextOptions::default()
        };
        assert_eq!(width(&inter(), "a b  c", words), 56.421_875);
    }

    #[test]
    fn hebrew_no_kern_reversal_requires_matching_offsets() {
        let face = serif();
        let text = "בְּג";
        let mut glyphs = face.no_kern_glyphs(text);
        assert_eq!(face.hebrew_marks_visual_order(text, &glyphs), Some(true));
        glyphs[0].x_offset += 1;
        assert_eq!(face.hebrew_marks_visual_order(text, &glyphs), None);
        assert!(!face.canvas_hebrew_marks_no_kern_safe("בג"));
        let noto_path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/fonts/noto-sans-hebrew/NotoSansHebrew-Regular.ttf"
        );
        let noto =
            FontFace::from_bytes(std::fs::read(noto_path).unwrap(), "Noto", 400, false).unwrap();
        assert_eq!(
            noto.hebrew_marks_visual_order(text, &noto.no_kern_glyphs(text)),
            Some(false)
        );
    }

    #[test]
    fn x_height_reads_the_os2_table() {
        let x = inter().x_height_px(16.0);
        assert!(x > 7.0 && x < 9.5, "{x}");
    }

    /// Chrome 156's canvas `1cap` with `10px Inter` is 7.275390625 (Inter's sCapHeight
    /// 1490 / 2048 em); Inter has no U+6C34, so `ic` falls back to 1em.
    #[test]
    fn cap_height_and_ideographic_advance() {
        assert_eq!(inter().cap_height_px(10.0), 7.275_390_6);
        assert_eq!(inter().ideographic_advance_px(10.0), None);
    }

    /// With U+6C34 in the face, `ic` is its advance: `Ic Fixture` maps it to 900/1000 em,
    /// and Chrome 156 measures 1ic = 9px at 10px (turbo-dom-browser-env's
    /// `canvas_ic_unit_chrome156.json`).
    #[test]
    fn ideographic_advance_reads_the_water_glyph() {
        let face = crate::test_support::ic_fixture_face();
        assert_eq!(face.ideographic_advance_px(10.0), Some(9.0));
    }

    #[test]
    fn spacing_follows_logical_hebrew_clusters_and_ignores_marks() {
        use super::{spacing, CanvasTextOptions};
        let glyph = |cluster| crate::text::ShapedGlyph {
            glyph_id: 1,
            x_advance: 0,
            x_offset: 0,
            y_offset: 0,
            cluster,
        };
        let options = CanvasTextOptions {
            letter_spacing: 2.0,
            word_spacing: 7.0,
            ..CanvasTextOptions::default()
        };
        // Visual order is reversed; two glyphs share the marked first letter.
        let glyphs = [glyph(4), glyph(0), glyph(0)];
        let clusters = [0, 4];
        assert_eq!(spacing("בְג", &glyphs, 0, Some(&clusters), options), 2.0);
        assert_eq!(spacing("בְג", &glyphs, 1, Some(&clusters), options), 0.0);
        assert_eq!(spacing("בְג", &glyphs, 2, Some(&clusters), options), 2.0);
        let glyphs = [glyph(0), glyph(1)];
        assert_eq!(spacing("a ", &glyphs, 0, None, options), 2.0);
        assert_eq!(spacing("a ", &glyphs, 1, None, options), 9.0);
    }

    #[test]
    fn hebrew_canvas_spacing_counts_letters_under_all_shaping_modes() {
        use super::{CanvasShaping, CanvasTextOptions};
        let face = serif();
        for shaping in [
            CanvasShaping::WordByWord,
            CanvasShaping::WholeRun,
            CanvasShaping::NoKerning,
        ] {
            for text in ["בג", "בְּג"] {
                let base = CanvasTextOptions {
                    shaping,
                    ..CanvasTextOptions::default()
                };
                let spaced = CanvasTextOptions {
                    letter_spacing: 2.0,
                    ..base
                };
                let plain = face.canvas_text_metrics_with(text, 16.0, base);
                let measured = face.canvas_text_metrics_with(text, 16.0, spaced);
                assert_eq!(measured.width - plain.width, 4.0, "{text} {shaping:?}");
                assert_eq!(
                    (measured.font_ascent, measured.font_descent),
                    (plain.font_ascent, plain.font_descent)
                );
                assert!(measured.ink_right.is_finite());
            }
        }
        assert!(!face.canvas_hebrew_marks_no_kern_safe(&"ב".repeat(4097)));
        let mut glyphs = face.no_kern_glyphs("בְּג");
        glyphs.pop();
        assert_eq!(face.hebrew_marks_visual_order("בְּג", &glyphs), None);
    }

    #[test]
    fn arabic_joined_run_ignores_letter_spacing_but_mixed_run_does_not() {
        use super::{CanvasShaping, CanvasTextOptions};
        let face = serif();
        for shaping in [
            CanvasShaping::WordByWord,
            CanvasShaping::WholeRun,
            CanvasShaping::NoKerning,
        ] {
            let base = CanvasTextOptions {
                shaping,
                ..CanvasTextOptions::default()
            };
            let spaced = CanvasTextOptions {
                letter_spacing: 2.0,
                ..base
            };
            let width = |text, options| face.canvas_text_metrics_with(text, 16.0, options).width;
            assert_eq!(width("سلام", spaced), width("سلام", base));
            // Latin first keeps logical clusters increasing for this suppression check.
            assert_eq!(width("aس", spaced) - width("aس", base), 4.0);
        }
    }

    #[test]
    fn no_kern_hebrew_keeps_multiple_substitution_glyphs_in_one_cluster() {
        use super::{CanvasShaping, CanvasTextOptions};
        // Repo-authored box font: ccmp maps aleph to two 500/1000-em glyphs.
        let face = FontFace::from_bytes(
            include_bytes!("../../assets/fonts/ic-fixture/HebrewCluster.ttf").to_vec(),
            "Hebrew Cluster",
            400,
            false,
        )
        .unwrap();
        let glyphs = face.shape_shared("אב");
        assert_eq!(glyphs.len(), 3);
        assert_eq!(glyphs.iter().filter(|glyph| glyph.cluster == 0).count(), 2);
        let raw = face.no_kern_glyphs("אב");
        assert_eq!(
            raw.iter().map(|glyph| glyph.cluster).collect::<Vec<_>>(),
            [0, 0, 2]
        );
        let options = CanvasTextOptions {
            letter_spacing: 2.0,
            shaping: CanvasShaping::NoKerning,
            ..CanvasTextOptions::default()
        };
        let visual = face.canvas_shape("אב", options);
        assert_eq!(
            visual.iter().map(|glyph| glyph.cluster).collect::<Vec<_>>(),
            [2, 0, 0]
        );
        assert_eq!(
            visual
                .iter()
                .map(|glyph| (glyph.glyph_id, glyph.cluster))
                .collect::<Vec<_>>(),
            [(6, 2), (5, 0), (7, 0)]
        );
        let metrics = face.canvas_text_metrics_with("אב", 20.0, options);
        assert_eq!(metrics.width, 34.0);
        assert!(metrics.ink_right > 20.0);
    }
}

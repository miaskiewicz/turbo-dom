//! Native HTML glyph advances; ordinary PDF shaping keeps its existing units.
//!
//! Chromium's Skia glyph callback converts `SkScalar` advances to signed 16.16
//! `HarfBuzz` positions by a clamped integer cast (truncation toward zero).
//! Source: chromium/chromium tag 155.0.8059.80,
//! `third_party/blink/renderer/platform/fonts/skia/skia_text_metrics.h`
//! (`SkiaScalarToHarfBuzzPosition`).
//! Independently captured headed Chrome 155 font controls verify these advances.

use crate::text::FontFace;

/// The advance of `text` shaped in direction `rtl` (its bidi level's,
/// miaskiewicz/turbo-dom#238), or of its `original` UTF-16 units.
pub(super) fn measure(
    face: &FontFace,
    size: (f32, f32),
    letter_spacing: f32,
    text: &str,
    rtl: bool,
    original: Option<&[u16]>,
) -> f64 {
    let glyphs = original.map_or_else(
        || face.shape_in_shared(text, rtl),
        |units| face.shape_original_utf16(units),
    );
    face.blink_advances(&glyphs, size.0, size.1)
        .into_iter()
        .zip(crate::text::cluster_ends(&glyphs))
        .map(|(advance, end)| advance + if end { f64::from(letter_spacing) } else { 0.0 })
        .sum()
}

/// Each shaped glyph's advance ([`FontFace::blink_advances`]) plus `letter_spacing` after
/// each cluster's last glyph.
pub(super) fn advances(
    face: &FontFace,
    (font_size, device_scale): (f32, f32),
    glyphs: &[crate::text::ShapedGlyph],
    letter_spacing: f32,
) -> Vec<f64> {
    face.blink_advances(glyphs, font_size, device_scale)
        .into_iter()
        .zip(crate::text::cluster_ends(glyphs))
        .map(|(advance, end)| advance + if end { f64::from(letter_spacing) } else { 0.0 })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ibm() -> FontFace {
        FontFace::from_bytes(
            include_bytes!("../../assets/fonts/ibm-plex-mono/IBMPlexMono-Regular.ttf").to_vec(),
            "IBM Plex Mono",
            400,
            false,
        )
        .unwrap()
    }

    #[test]
    fn physical_glyph_advances_match_headed_chrome_without_layout_rounding() {
        let ibm = ibm();
        let fira = FontFace::from_bytes(
            include_bytes!("../../assets/fonts/fira-code/FiraCode-Regular.ttf").to_vec(),
            "Fira Code",
            400,
            false,
        )
        .unwrap();
        assert_eq!(
            measure(&ibm, (16.0, 1.0), 0.0, "a", false, None),
            9.599_990_844_726_562
        );
        assert_eq!(
            measure(&fira, (16.0, 1.0), 0.0, "a", false, None),
            9.846_145_629_882_812
        );
        assert_eq!(
            measure(&ibm, (16.0, 1.0), 0.0, "aaaaa", false, None),
            47.999_954_223_632_81
        );
        assert_eq!(
            measure(&ibm, (16.0, 1.0), 0.0, "abc", false, None),
            28.799_972_534_179_688
        );
        assert_ne!(
            measure(&ibm, (16.0, 1.0), 0.0, "abc", false, None),
            3.0 * (9.6_f64 * 128.0).ceil() / 128.0
        );
    }

    #[test]
    fn signed_conversion_spacing_and_original_utf16_preserve_shaper_semantics() {
        let face = ibm();
        let advance = face.shape_shared("a")[0].x_advance;
        let one = |design| face.blink_device_glyph_advance(16.0, 1.0, design);
        let positive = one(advance);
        assert_eq!(one(-advance), -positive);
        assert_eq!(one(0), 0.0);
        // At DSF 2 the font is created at 32px and truncated in device units.
        assert_eq!(
            face.blink_device_glyph_advance(16.0, 2.0, advance),
            f64::from((19.2_f32 * 65536.0) as i32) / 131_072.0
        );
        let original = [0x61, 0x62, 0x63];
        assert_eq!(
            measure(&face, (16.0, 1.0), 0.0, "ignored", false, Some(&original)),
            measure(&face, (16.0, 1.0), 0.0, "abc", false, None)
        );
        assert_eq!(
            measure(&face, (16.0, 1.0), 0.25, "abc", false, None),
            measure(&face, (16.0, 1.0), 0.0, "abc", false, None) + 0.75
        );
        assert_eq!(measure(&face, (16.0, 1.0), 0.0, "", false, None), 0.0);
    }
}

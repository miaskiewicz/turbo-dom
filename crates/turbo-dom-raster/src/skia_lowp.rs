//! Byte-exact Rust port of the Skia `SkRasterPipeline_opts.h` **lowp**
//! primitives Chrome's `Canvas2D` pattern draw would exercise: the
//! Q7/Q15 fixed-point `bilerp_clamp_8888` sampler and the fused
//! `srcover_rgba_8888` compositor, with both `div255` variants Skia
//! ships.
//!
//! Source: `src/opts/SkRasterPipeline_opts.h` under the `namespace lowp { }`
//! block of `skia.googlesource.com/skia` (BSD-licensed). Only the generic
//! (non-NEON / non-AVX2) code paths are ported — the NEON `vrshrq_n_u16`
//! chain and the x86 `_mm_mulhrs_epi16` variants fold onto the same
//! integer math at scalar width, so matching the generic path is
//! sufficient for byte-exactness on the lanes themselves.
//!
//! # Why this module exists
//!
//! The wave-4 `pattern_fractional_alpha` path (pure `f32` bilerp +
//! `round_half_down` byte store) reproduces Chrome 158's `Canvas2D`
//! pattern draw byte-exact everywhere except five bytes on three
//! no-repeat captures of `canvas_pattern_smoothing_chrome158` — the
//! half-tie residual the wave-4 handover documents.
//! Three prior sessions reached the same conclusion: no single-rule `f32`
//! rounding fits all 20 captured bytes.
//!
//! Turbo-`dom#672`'s lowp follow-up ports Skia's lowp pipeline to see
//! whether Chrome's five diverging bytes come out of the Q7 arithmetic
//! Skia documents. The **empirical answer is no**: an exact Q15 bilerp +
//! Q8 `srcover_rgba_8888` (either `div255` variant) produces strictly
//! *more* divergence than wave-4's pure-`f32` path (7+/96 bytes on the
//! fractional-translate case where wave-4 misses 1/96; 12–15/96 on
//! scale 2/3; 26+/96 on translucent). That means Chrome's actual
//! `Canvas2D` pattern draw does **not** route through
//! `bilerp_clamp_8888`+`srcover_rgba_8888` — the draw lives in the
//! `highp` (f32) pipeline, and the five diverging bytes come from
//! stage-order rounding inside Skia's highp that no public source
//! definitively pins. The residual is documented in
//! `crates/turbo-dom-raster/tests/skia_lowp_diffs.rs` with byte-level
//! per-pixel evidence so a future reader can pick the thread back up
//! without redoing the search.
//!
//! The module is kept in-tree as a **reference port**. It is not
//! currently wired into `paint_canvas.rs` — wave-4's pure-`f32` path
//! stays the production code — but it provides a byte-exact Skia lowp
//! `Canvas2D`-equivalent implementation anyone can call to compare
//! alternate pipelines against the Chrome 158 fixture.
#![allow(dead_code)]

/// Four `U16` lanes in the Skia lowp representation: one lane per RGBA
/// channel, holding a byte value in `0..=255`. Lowp stages operate in
/// byte space (not normalized `[0, 1]`), so arithmetic stays integer
/// throughout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba8 {
    pub r: u16,
    pub g: u16,
    pub b: u16,
    pub a: u16,
}

impl Rgba8 {
    pub const ZERO: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as u16,
            g: g as u16,
            b: b as u16,
            a: a as u16,
        }
    }

    #[must_use]
    pub fn clamp_to_bytes(self) -> [u8; 4] {
        [
            self.r.min(255) as u8,
            self.g.min(255) as u8,
            self.b.min(255) as u8,
            self.a.min(255) as u8,
        ]
    }
}

/// `div255` — the Skia lowp fast path (`(v + 255) / 256`).
///
/// Verbatim Skia comment: *"the compiler does not replace the division
/// with a shift"*. Rust has to do it by hand. This is the variant
/// `srcover_rgba_8888` uses in the lowp fused stage.
#[inline]
#[must_use]
pub fn div255(v: u16) -> u16 {
    (v + 255) >> 8
}

/// `div255_accurate` — the Skia lowp exact-rounding path
/// (`(v + 128 + (v + 128) / 256) / 256`), used by `premul` and
/// `scale_u8`/`scale_1_float`. Equivalent to round-to-nearest-int of
/// `v / 255`. NEON's `vrshrq_n_u16(vrsraq_n_u16(v, v, 8), 8)` folds onto
/// the same arithmetic.
#[inline]
#[must_use]
pub fn div255_accurate(v: u16) -> u16 {
    let w = v.wrapping_add(128);
    (w.wrapping_add(w / 256)) / 256
}

/// `inv` — `255 - v`. Skia uses this for the complement of alpha.
#[inline]
#[must_use]
pub fn inv(v: u16) -> u16 {
    255 - v
}

/// `from_float(f)` — `round(f * 255)` as `U16`, clamped to `0..=255`
/// implicitly by overflow (negative values would wrap, but callers only
/// pass non-negative weights).
#[inline]
#[must_use]
pub fn from_float(f: f32) -> u16 {
    (f * 255.0 + 0.5) as u16
}

/// `scaled_mult(a, b)` — `((a * b) + (1 << 14)) >> 15`, i16-saturated.
///
/// This is the generic fallback for Skia's `_mm_mulhrs_epi16` / NEON
/// `vqrdmulhq_s16`. The AVX2/SSE4.1/NEON hardware ops saturate on
/// overflow; the generic lowp implementation saturates explicitly after
/// the i32 rounding shift.
#[inline]
#[must_use]
pub fn scaled_mult(a: i16, b: i16) -> i16 {
    let p = i32::from(a) * i32::from(b) + (1 << 14);
    let r = p >> 15;
    r.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

/// `constrained_add(a, b)` — u16-wraparound sum of `sk_bit_cast<U16>(a)`
/// and `b`. Skia's lowp uses this to add an i16 `scaled_mult` result
/// onto a u16 midpoint without widening.
#[inline]
#[must_use]
pub fn constrained_add(a: i16, b: u16) -> u16 {
    (a as u16).wrapping_add(b)
}

/// Build a 2D zero-bordered tile from a straight-alpha RGBA source. The
/// border implements `SkTileMode::kDecal` by expansion: the outer ring
/// of texels is `(0, 0, 0, 0)` so `bilerp_clamp_8888` on the expanded
/// tile reproduces the decal boundary without a separate decal stage.
///
/// Source bytes are premultiplied per Skia's internal canvas storage
/// (`SkMulDiv255Round` — `(c * a + 127) / 255`).
#[must_use]
pub fn expand_tile_premul(rgba_straight: &[u8], width: u32, height: u32) -> (Vec<Rgba8>, u32, u32) {
    let (w, h) = (width as usize, height as usize);
    let expanded_w = w + 2;
    let expanded_h = h + 2;
    let mut pixels = vec![Rgba8::ZERO; expanded_w * expanded_h];
    for y in 0..h {
        for x in 0..w {
            let at = (y * w + x) * 4;
            let r = u16::from(rgba_straight[at]);
            let g = u16::from(rgba_straight[at + 1]);
            let b = u16::from(rgba_straight[at + 2]);
            let a = u16::from(rgba_straight[at + 3]);
            let pr = (r * a + 127) / 255;
            let pg = (g * a + 127) / 255;
            let pb = (b * a + 127) / 255;
            pixels[(y + 1) * expanded_w + (x + 1)] = Rgba8 {
                r: pr,
                g: pg,
                b: pb,
                a,
            };
        }
    }
    (pixels, expanded_w as u32, expanded_h as u32)
}

/// `bilerp_clamp_8888(cx, cy, …)` — byte-exact port of Skia's lowp
/// stage. `cx`/`cy` are texture-space coordinates in the convention
/// where an integer `n + 0.5` sits at texel `n`'s centre.
///
/// `pixels` is a row-major RGBA `U16` slice; `width` and `height` are
/// the image dimensions; `stride` is the row stride (usually `width`).
/// Clamping follows Skia's `min_intr(max_intr(0, sx), w-1)` — for
/// `SkTileMode::kDecal` callers pre-expand the tile with a one-pixel
/// zero border via `expand_tile_premul`.
#[must_use]
pub fn bilerp_clamp_8888(
    cx: f32,
    cy: f32,
    pixels: &[Rgba8],
    width: u32,
    height: u32,
    stride: u32,
) -> Rgba8 {
    let qx = (65536.0 * cx + 0.5).floor() as i32 - 32768;
    let qy = (65536.0 * cy + 0.5).floor() as i32 - 32768;
    let sx = qx >> 16;
    let sy = qy >> 16;
    let tx = (qx ^ 0x8000) as i16;
    let ty = (qy ^ 0x8000) as i16;

    let w = (width as i32) - 1;
    let h = (height as i32) - 1;
    let stride = stride as usize;
    let ax0 = sx.clamp(0, w) as usize;
    let ax1 = (sx + 1).clamp(0, w) as usize;
    let ay0 = sy.clamp(0, h) as usize;
    let ay1 = (sy + 1).clamp(0, h) as usize;

    let tl = pixels[ay0 * stride + ax0];
    let tr = pixels[ay0 * stride + ax1];
    let bl = pixels[ay1 * stride + ax0];
    let br = pixels[ay1 * stride + ax1];

    let lerp_x = |left: u16, right: u16| -> u16 {
        let diff = i32::from(right) - i32::from(left);
        let width_signed = ((diff << 7) & 0xFFFF) as i16;
        let middle = (right.wrapping_add(left)) << 7;
        let sm = scaled_mult(tx, width_signed);
        let v2 = constrained_add(sm, middle);
        let v2 = v2.wrapping_add(1);
        v2 >> 1
    };

    let top_r = lerp_x(tl.r, tr.r);
    let top_g = lerp_x(tl.g, tr.g);
    let top_b = lerp_x(tl.b, tr.b);
    let top_a = lerp_x(tl.a, tr.a);
    let bot_r = lerp_x(bl.r, br.r);
    let bot_g = lerp_x(bl.g, br.g);
    let bot_b = lerp_x(bl.b, br.b);
    let bot_a = lerp_x(bl.a, br.a);

    let lerp_y = |top: u16, bot: u16| -> u16 {
        let diff = i32::from(bot) - i32::from(top);
        let width_signed = diff.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let middle = bot.wrapping_add(top);
        let sm = scaled_mult(ty, width_signed);
        let blend = constrained_add(sm, middle);
        let blend = blend.wrapping_add(0x80);
        blend >> 8
    };

    Rgba8 {
        r: lerp_y(top_r, bot_r),
        g: lerp_y(top_g, bot_g),
        b: lerp_y(top_b, bot_b),
        a: lerp_y(top_a, bot_a),
    }
}

/// `srcover_rgba_8888(src, dst)` — fused source-over on premultiplied
/// RGBA8 via the lowp `div255` variant. Skia's comment flags this as
/// the "inaccurate" `div255`; the separate `BLEND_MODE(srcover)` stage
/// uses `div255_accurate` unless `SK_USE_INACCURATE_DIV255_IN_BLEND` is
/// defined.
#[must_use]
pub fn srcover_rgba_8888(src: Rgba8, dst: Rgba8) -> Rgba8 {
    let inv_a = inv(src.a);
    Rgba8 {
        r: src.r + div255(dst.r * inv_a),
        g: src.g + div255(dst.g * inv_a),
        b: src.b + div255(dst.b * inv_a),
        a: src.a + div255(dst.a * inv_a),
    }
}

/// `srcover` (separate blend-mode stage) — identical formula to
/// `srcover_rgba_8888` but uses `div255_accurate`.
#[must_use]
pub fn srcover_accurate(src: Rgba8, dst: Rgba8) -> Rgba8 {
    let inv_a = inv(src.a);
    Rgba8 {
        r: src.r + div255_accurate(dst.r * inv_a),
        g: src.g + div255_accurate(dst.g * inv_a),
        b: src.b + div255_accurate(dst.b * inv_a),
        a: src.a + div255_accurate(dst.a * inv_a),
    }
}

/// `scale_1_float(c, f)` — per-channel scale by a scalar in `[0, 1]`
/// (what Skia inserts for `globalAlpha`). Uses the inaccurate `div255`
/// per Skia's lowp source.
#[must_use]
pub fn scale_1_float(c: Rgba8, f: f32) -> Rgba8 {
    let w = from_float(f);
    Rgba8 {
        r: div255(c.r * w),
        g: div255(c.g * w),
        b: div255(c.b * w),
        a: div255(c.a * w),
    }
}

/// `premul(c)` — premultiply straight-alpha RGBA via the accurate
/// `div255` (`SkMulDiv255Round` in byte space).
#[must_use]
pub fn premul(c: Rgba8) -> Rgba8 {
    Rgba8 {
        r: div255_accurate(c.r * c.a),
        g: div255_accurate(c.g * c.a),
        b: div255_accurate(c.b * c.a),
        a: c.a,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn div255_variants_round_as_documented() {
        // (v + 255) / 256 vs accurate round-to-nearest.
        for v in [0u16, 128, 255, 2540, 4140, 6210, 8280, 26496] {
            let inacc = div255(v);
            let acc = div255_accurate(v);
            let truth = ((u32::from(v) * 2 + 255) / (2 * 255)) as u16; // ((v/255) rounded)
                                                                       // The accurate path matches true round-to-nearest.
            assert_eq!(acc, truth, "div255_accurate({v})");
            // The inaccurate path is `(v + 255) / 256`, which overshoots
            // the true round-to-nearest by 0 or 1 across the lowp range.
            let diff = i32::from(inacc) - i32::from(truth);
            assert!(
                (0..=1).contains(&diff),
                "div255({v}) = {inacc}, truth = {truth}, diff = {diff}"
            );
        }
    }

    #[test]
    fn scaled_mult_rounds_toward_positive_infinity() {
        // (a * b + (1 << 14)) >> 15 — the (1 << 14) term is a straight
        // positive bias, so a true half tie (exact `(a*b) == k*32768 +
        // 16384`) rounds to `k + 1` and all other values round to the
        // nearer integer. `>> 15` is an arithmetic right shift, so
        // negative products floor toward -inf before the bias lifts
        // them.
        assert_eq!(scaled_mult(0, 0), 0);
        // 16384 * 32640 = 534_773_760 → +16384 bias → 534_790_144 =
        // 16320 * 32768 + 16384. Shift right 15 drops the bias and
        // leaves the integer 16320 (no exact tie here; this is 16320.5
        // in Q0, but the bias pre-shifted to make it an even floor).
        assert_eq!(scaled_mult(16384, 32640), 16320);
        // Negative product: -534_773_760 + 16384 = -534_757_376.
        // That is 16319.5 * 32768 in Q0, so the arithmetic right-shift
        // of its negation (floor toward -inf) comes out at -16320.
        assert_eq!(scaled_mult(-16384, 32640), -16320);
        // 32767 * 32640 = 1_069_514_880 → +16384 = 1_069_531_264.
        // >> 15 = 32639. (Skia saturates on overflow via
        // _mm_mulhrs_epi16, but this product fits in i32 cleanly.)
        assert_eq!(scaled_mult(32767, 32640), 32639);
    }

    #[test]
    fn constrained_add_wraps_u16() {
        assert_eq!(constrained_add(-16322, 32640), 16318);
        assert_eq!(constrained_add(12345, 1234), 13579);
    }

    #[test]
    fn bilerp_clamp_returns_center_texel_exactly() {
        // 2x2 image: texel (1,1) is at (1.5, 1.5) in Skia's convention.
        let texels = vec![
            Rgba8::new(10, 20, 30, 40),
            Rgba8::new(50, 60, 70, 80),
            Rgba8::new(90, 100, 110, 120),
            Rgba8::new(130, 140, 150, 160),
        ];
        let r = bilerp_clamp_8888(1.5, 1.5, &texels, 2, 2, 2);
        assert_eq!(r, texels[3]);
        let r = bilerp_clamp_8888(0.5, 0.5, &texels, 2, 2, 2);
        assert_eq!(r, texels[0]);
    }

    #[test]
    fn bilerp_clamp_midpoint_is_mean() {
        // At the midpoint between two horizontal texels, the result is
        // the mean rounded-up.
        let texels = vec![
            Rgba8::new(0, 0, 0, 0),
            Rgba8::new(255, 255, 255, 255),
            Rgba8::new(0, 0, 0, 0),
            Rgba8::new(255, 255, 255, 255),
        ];
        let r = bilerp_clamp_8888(1.0, 0.5, &texels, 2, 2, 2);
        // Midpoint between 0 and 255: lerpX gives Q7(127.5) ≈ 16320,
        // then lerpY picks fully-top so final blend >> 8 = 128.
        assert_eq!(r.r, 128);
    }

    #[test]
    fn srcover_rgba_8888_full_source_replaces_dst() {
        // When src_a = 255, inv = 0, so the result is the source
        // itself.
        let src = Rgba8::new(123, 45, 67, 255);
        let dst = Rgba8::new(255, 255, 255, 255);
        let r = srcover_rgba_8888(src, dst);
        assert_eq!(r, src);
    }

    #[test]
    fn srcover_rgba_8888_zero_source_keeps_dst() {
        // When src = (0,0,0,0), inv = 255, the composite reduces to
        // dst * 255 / 256 ≈ dst.
        let src = Rgba8::ZERO;
        let dst = Rgba8::new(100, 150, 200, 240);
        let r = srcover_rgba_8888(src, dst);
        // Inaccurate div255(c * 255) = (c * 255 + 255) / 256 = c + (c + 255) / 256.
        // For c ≤ 255 - 255/256 (i.e., ≤ 254), result = c. For c = 255, = 255.
        assert_eq!(r.r, 100);
        assert_eq!(r.g, 150);
        assert_eq!(r.b, 200);
        assert_eq!(r.a, 240);
    }

    #[test]
    fn expand_tile_zero_border_for_decal() {
        let rgba: [u8; 16] = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ];
        let (pixels, ew, eh) = expand_tile_premul(&rgba, 2, 2);
        assert_eq!(ew, 4);
        assert_eq!(eh, 4);
        // Entire outer ring is zero.
        for x in 0..4 {
            assert_eq!(pixels[x], Rgba8::ZERO, "top border x={x}");
            assert_eq!(pixels[3 * 4 + x], Rgba8::ZERO, "bottom border x={x}");
        }
        for y in 0..4 {
            assert_eq!(pixels[y * 4], Rgba8::ZERO, "left border y={y}");
            assert_eq!(pixels[y * 4 + 3], Rgba8::ZERO, "right border y={y}");
        }
        // Inner 2x2 is the premultiplied original.
        assert_eq!(pixels[4 + 1], Rgba8::new(255, 0, 0, 255));
        assert_eq!(pixels[2 * 4 + 2], Rgba8::new(255, 255, 0, 255));
    }

    #[test]
    fn pipeline_pixel14_fractional_translate_captures_lowp_residual() {
        // The anchor test the handover notes name: pixel 14 of
        // `smooth-translate-fractional-no-repeat-a1`. Chrome 158
        // produces premul (61, 54, 39, 152). A faithful lowp pipeline
        // (expanded decal + bilerp_clamp_8888 + srcover with accurate
        // div255) produces (61, 54, 38, 152) — one byte low on B, the
        // exact wave-4 miss the half-tie handover documented.
        let source: [u8; 16] = [
            255, 32, 48, 255, 16, 200, 64, 255, 24, 72, 220, 255, 240, 160, 32, 255,
        ];
        let (pixels, ew, eh) = expand_tile_premul(&source, 2, 2);
        // Pattern transform [1, 0, 0, 1, 0.25, 0.75] → dst-to-pattern is
        // (dst - 0.25, dst - 0.75). Pixel 14 is at dst centre
        // (2.5, 2.5), so pat = (2.25, 1.75), expanded = (3.25, 2.75).
        let sample = bilerp_clamp_8888(3.25, 2.75, &pixels, ew, eh, ew);
        assert_eq!(sample, Rgba8::new(45, 30, 6, 48));

        let bg = Rgba8::new(20, 30, 40, 128);
        let got = srcover_accurate(sample, bg);
        assert_eq!(got, Rgba8::new(61, 54, 38, 152)); // Chrome: (61, 54, 39, 152)
    }
}

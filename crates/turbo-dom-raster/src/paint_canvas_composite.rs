//! Pure `composite(src, dst, op)` that admits the 27 values of
//! `ctx.globalCompositeOperation` byte-exact with Chrome 158's Skia
//! composite path (turbo-dom#672). Inputs and outputs are STRAIGHT-alpha
//! RGBA8 ([`Rgba8`] — the type the canvas `getImageData` returns); the
//! intermediate composite runs in premultiplied float per W3C
//! Compositing and Blending Level 1 §4.4–§10 and §5.1.
//!
//! The pure function holds for pixels where premultiply ↔ unpremultiply
//! does not hit a Skia `U8_FROM_FLOAT` half-tie (`v * 255 + 0.5` landing
//! on an integer boundary), which the pinned fixture avoids. See
//! `tests/canvas_composite_op_chrome.rs` for the 27-op admission probe.

use crate::skia_lowp::Rgba8;

/// The 27 values of `ctx.globalCompositeOperation` (CSS Compositing and
/// Blending Level 1 §4.4 Porter-Duff ops, §5.1 blend modes, and §10
/// non-separable blends) that Chrome 158 maps to Skia blend modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositeOp {
    SourceOver,
    DestinationOver,
    SourceIn,
    DestinationIn,
    SourceOut,
    DestinationOut,
    SourceAtop,
    DestinationAtop,
    Xor,
    Lighter,
    Copy,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    PlusLighter,
}

impl CompositeOp {
    /// Parse the CSS keyword Chrome exposes to script. Returns `None` for
    /// any string outside the 27-op admission set (the canvas setter
    /// ignores unknown values; this function reports them explicitly).
    #[must_use]
    pub fn from_css(name: &str) -> Option<Self> {
        Some(match name {
            "source-over" => Self::SourceOver,
            "destination-over" => Self::DestinationOver,
            "source-in" => Self::SourceIn,
            "destination-in" => Self::DestinationIn,
            "source-out" => Self::SourceOut,
            "destination-out" => Self::DestinationOut,
            "source-atop" => Self::SourceAtop,
            "destination-atop" => Self::DestinationAtop,
            "xor" => Self::Xor,
            "lighter" => Self::Lighter,
            "copy" => Self::Copy,
            "multiply" => Self::Multiply,
            "screen" => Self::Screen,
            "overlay" => Self::Overlay,
            "darken" => Self::Darken,
            "lighten" => Self::Lighten,
            "color-dodge" => Self::ColorDodge,
            "color-burn" => Self::ColorBurn,
            "hard-light" => Self::HardLight,
            "soft-light" => Self::SoftLight,
            "difference" => Self::Difference,
            "exclusion" => Self::Exclusion,
            "hue" => Self::Hue,
            "saturation" => Self::Saturation,
            "color" => Self::Color,
            "luminosity" => Self::Luminosity,
            "plus-lighter" => Self::PlusLighter,
            _ => return None,
        })
    }
}

/// Composite one straight-alpha source pixel `src` over one straight-alpha
/// destination pixel `dst` using `op`. Returns the straight-alpha RGBA8
/// Chrome's `getImageData` sees after the equivalent `ctx.fillRect(dst);
/// ctx.globalCompositeOperation = op; ctx.fillRect(src);` sequence at
/// `globalAlpha = 1`.
#[must_use]
pub fn composite(src: Rgba8, dst: Rgba8, op: CompositeOp) -> Rgba8 {
    let s = unpack(src);
    let d = unpack(dst);
    let out = composite_f32(s, d, op);
    pack(out)
}

/// Four straight-alpha channels in `[0, 1]`.
#[derive(Clone, Copy, Debug)]
struct Pixel {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

fn unpack(p: Rgba8) -> Pixel {
    let [r, g, b, a] = p.clamp_to_bytes();
    Pixel {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: f32::from(a) / 255.0,
    }
}

fn pack(p: Pixel) -> Rgba8 {
    Rgba8::new(to_u8(p.r), to_u8(p.g), to_u8(p.b), to_u8(p.a))
}

fn to_u8(v: f32) -> u8 {
    // Skia `U8_FROM_FLOAT`: `round(v * 255)` clamped to `[0, 255]`,
    // with half-up ties (the `+ 0.5` floor path a dependent of this
    // crate already uses for canvas readback).
    let scaled = v.clamp(0.0, 1.0) * 255.0 + 0.5;
    scaled.floor() as u8
}

fn composite_f32(src: Pixel, dst: Pixel, op: CompositeOp) -> Pixel {
    if let Some(porter) = porter_duff_factors(op, src.a, dst.a) {
        return porter_duff(src, dst, porter);
    }
    if matches!(op, CompositeOp::Lighter | CompositeOp::PlusLighter) {
        return plus(src, dst);
    }
    blend(src, dst, op)
}

/// Porter-Duff (Fa, Fb) weights for the source-and-destination family
/// (CSS Compositing 1 §4.4). Blend modes return `None`; `Lighter` /
/// `PlusLighter` have their own saturating path.
fn porter_duff_factors(op: CompositeOp, asrc: f32, adst: f32) -> Option<(f32, f32)> {
    Some(match op {
        CompositeOp::SourceOver => (1.0, 1.0 - asrc),
        CompositeOp::DestinationOver => (1.0 - adst, 1.0),
        CompositeOp::SourceIn => (adst, 0.0),
        CompositeOp::DestinationIn => (0.0, asrc),
        CompositeOp::SourceOut => (1.0 - adst, 0.0),
        CompositeOp::DestinationOut => (0.0, 1.0 - asrc),
        CompositeOp::SourceAtop => (adst, 1.0 - asrc),
        CompositeOp::DestinationAtop => (1.0 - adst, asrc),
        CompositeOp::Xor => (1.0 - adst, 1.0 - asrc),
        CompositeOp::Copy => (1.0, 0.0),
        _ => return None,
    })
}

fn porter_duff(src: Pixel, dst: Pixel, (fa, fb): (f32, f32)) -> Pixel {
    let a = src.a * fa + dst.a * fb;
    let compose = |cs: f32, cb: f32| cs * src.a * fa + cb * dst.a * fb;
    let r = compose(src.r, dst.r);
    let g = compose(src.g, dst.g);
    let b = compose(src.b, dst.b);
    unpremul(r, g, b, a)
}

fn plus(src: Pixel, dst: Pixel) -> Pixel {
    // Premultiplied add with saturation (W3C `plus` composite; Chrome
    // 158 maps `lighter` and `plus-lighter` to the same Skia `kPlus`).
    let a = (src.a + dst.a).min(1.0);
    let add = |cs: f32, cb: f32| (cs * src.a + cb * dst.a).min(1.0);
    unpremul(add(src.r, dst.r), add(src.g, dst.g), add(src.b, dst.b), a)
}

/// CSS Compositing 1 §5.1 blend composite:
/// `αo = αs + αb × (1 - αs)` and
/// `co = (1 - αb) × cs + (1 - αs) × cb + αs × αb × B(Cb, Cs)`.
/// `co` is premultiplied; we return straight-alpha via [`unpremul`].
fn blend(src: Pixel, dst: Pixel, op: CompositeOp) -> Pixel {
    let a = src.a + dst.a * (1.0 - src.a);
    let (br, bg, bb) = blend_rgb((src.r, src.g, src.b), (dst.r, dst.g, dst.b), op);
    let combine = |cs: f32, cb: f32, bch: f32| {
        cs * src.a * (1.0 - dst.a) + cb * dst.a * (1.0 - src.a) + bch * src.a * dst.a
    };
    let r = combine(src.r, dst.r, br);
    let g = combine(src.g, dst.g, bg);
    let b = combine(src.b, dst.b, bb);
    unpremul(r, g, b, a)
}

fn blend_rgb(src: (f32, f32, f32), dst: (f32, f32, f32), op: CompositeOp) -> (f32, f32, f32) {
    match op {
        CompositeOp::Hue => set_lum(set_sat(src, sat(dst)), lum(dst)),
        CompositeOp::Saturation => set_lum(set_sat(dst, sat(src)), lum(dst)),
        CompositeOp::Color => set_lum(src, lum(dst)),
        CompositeOp::Luminosity => set_lum(dst, lum(src)),
        _ => (
            blend_channel(src.0, dst.0, op),
            blend_channel(src.1, dst.1, op),
            blend_channel(src.2, dst.2, op),
        ),
    }
}

fn blend_channel(cs: f32, cb: f32, op: CompositeOp) -> f32 {
    match op {
        CompositeOp::Multiply => cb * cs,
        CompositeOp::Screen => cb + cs - cb * cs,
        // CSS Compositing 1 §10.2: `Overlay(Cb, Cs) = HardLight(Cs, Cb)` —
        // the two arguments swap, so the branch runs on the destination.
        CompositeOp::Overlay => hard_light(cs, cb),
        CompositeOp::Darken => cb.min(cs),
        CompositeOp::Lighten => cb.max(cs),
        CompositeOp::ColorDodge => color_dodge(cb, cs),
        CompositeOp::ColorBurn => color_burn(cb, cs),
        CompositeOp::HardLight => hard_light(cb, cs),
        CompositeOp::SoftLight => soft_light(cb, cs),
        CompositeOp::Difference => (cb - cs).abs(),
        CompositeOp::Exclusion => cb + cs - 2.0 * cb * cs,
        _ => cs,
    }
}

fn color_dodge(cb: f32, cs: f32) -> f32 {
    if cb == 0.0 {
        0.0
    } else if cs >= 1.0 {
        1.0
    } else {
        (cb / (1.0 - cs)).min(1.0)
    }
}

fn color_burn(cb: f32, cs: f32) -> f32 {
    if cb >= 1.0 {
        1.0
    } else if cs == 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - cb) / cs).min(1.0)
    }
}

fn hard_light(cb: f32, cs: f32) -> f32 {
    if cs <= 0.5 {
        cb * (2.0 * cs)
    } else {
        cb + (2.0 * cs - 1.0) - cb * (2.0 * cs - 1.0)
    }
}

fn soft_light(cb: f32, cs: f32) -> f32 {
    // W3C Compositing 1 §5.1 soft-light piecewise form (Blink's PDF variant).
    let d = if cb <= 0.25 {
        ((16.0 * cb - 12.0) * cb + 4.0) * cb
    } else {
        cb.sqrt()
    };
    if cs <= 0.5 {
        cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
    } else {
        cb + (2.0 * cs - 1.0) * (d - cb)
    }
}

fn lum(c: (f32, f32, f32)) -> f32 {
    0.3 * c.0 + 0.59 * c.1 + 0.11 * c.2
}

fn sat(c: (f32, f32, f32)) -> f32 {
    c.0.max(c.1).max(c.2) - c.0.min(c.1).min(c.2)
}

fn set_lum(c: (f32, f32, f32), l: f32) -> (f32, f32, f32) {
    let delta = l - lum(c);
    clip_color((c.0 + delta, c.1 + delta, c.2 + delta))
}

fn clip_color(c: (f32, f32, f32)) -> (f32, f32, f32) {
    let l = lum(c);
    let n = c.0.min(c.1).min(c.2);
    let x = c.0.max(c.1).max(c.2);
    let pull = |ch: f32| -> f32 {
        let mut v = ch;
        if n < 0.0 && (l - n).abs() > f32::EPSILON {
            v = l + (v - l) * l / (l - n);
        }
        if x > 1.0 && (x - l).abs() > f32::EPSILON {
            v = l + (v - l) * (1.0 - l) / (x - l);
        }
        v
    };
    (pull(c.0), pull(c.1), pull(c.2))
}

fn set_sat(c: (f32, f32, f32), s: f32) -> (f32, f32, f32) {
    let mut v = [c.0, c.1, c.2];
    // Sort the three channels by value into (lo, mid, hi) index slots.
    let (mut lo, mut mid, mut hi) = (0usize, 1usize, 2usize);
    if v[lo] > v[mid] {
        std::mem::swap(&mut lo, &mut mid);
    }
    if v[mid] > v[hi] {
        std::mem::swap(&mut mid, &mut hi);
    }
    if v[lo] > v[mid] {
        std::mem::swap(&mut lo, &mut mid);
    }
    if v[hi] > v[lo] {
        v[mid] = (v[mid] - v[lo]) * s / (v[hi] - v[lo]);
        v[hi] = s;
    } else {
        v[mid] = 0.0;
        v[hi] = 0.0;
    }
    v[lo] = 0.0;
    (v[0], v[1], v[2])
}

fn unpremul(r_p: f32, g_p: f32, b_p: f32, a: f32) -> Pixel {
    if a <= 0.0 {
        return Pixel {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
    }
    let inv_a = 1.0 / a;
    Pixel {
        r: (r_p * inv_a).clamp(0.0, 1.0),
        g: (g_p * inv_a).clamp(0.0, 1.0),
        b: (b_p * inv_a).clamp(0.0, 1.0),
        a: a.clamp(0.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba8 {
        Rgba8::new(r, g, b, a)
    }

    #[test]
    fn composite_op_parses_each_keyword() {
        let names = [
            "source-over",
            "destination-over",
            "source-in",
            "destination-in",
            "source-out",
            "destination-out",
            "source-atop",
            "destination-atop",
            "xor",
            "lighter",
            "copy",
            "multiply",
            "screen",
            "overlay",
            "darken",
            "lighten",
            "color-dodge",
            "color-burn",
            "hard-light",
            "soft-light",
            "difference",
            "exclusion",
            "hue",
            "saturation",
            "color",
            "luminosity",
            "plus-lighter",
        ];
        for name in names {
            assert!(CompositeOp::from_css(name).is_some(), "parses {name}");
        }
        assert_eq!(CompositeOp::from_css("unknown"), None);
        assert_eq!(CompositeOp::from_css(""), None);
    }

    #[test]
    fn source_over_opaque_is_source() {
        let out = composite(
            rgba(10, 20, 30, 255),
            rgba(200, 100, 50, 255),
            CompositeOp::SourceOver,
        );
        assert_eq!(out.clamp_to_bytes(), [10, 20, 30, 255]);
    }

    #[test]
    fn source_over_transparent_source_is_destination() {
        let out = composite(
            rgba(10, 20, 30, 0),
            rgba(200, 100, 50, 255),
            CompositeOp::SourceOver,
        );
        assert_eq!(out.clamp_to_bytes(), [200, 100, 50, 255]);
    }

    #[test]
    fn destination_over_opaque_dst_wins() {
        let out = composite(
            rgba(10, 20, 30, 255),
            rgba(200, 100, 50, 255),
            CompositeOp::DestinationOver,
        );
        assert_eq!(out.clamp_to_bytes(), [200, 100, 50, 255]);
    }

    #[test]
    fn copy_replaces_destination() {
        let out = composite(
            rgba(10, 20, 30, 128),
            rgba(200, 100, 50, 255),
            CompositeOp::Copy,
        );
        assert_eq!(out.clamp_to_bytes(), [10, 20, 30, 128]);
    }

    #[test]
    fn xor_opaque_overlap_is_transparent() {
        let out = composite(
            rgba(10, 20, 30, 255),
            rgba(200, 100, 50, 255),
            CompositeOp::Xor,
        );
        assert_eq!(out.a, 0);
    }

    #[test]
    fn multiply_opaque_matches_product() {
        let out = composite(
            rgba(255, 128, 0, 255),
            rgba(128, 255, 128, 255),
            CompositeOp::Multiply,
        );
        assert_eq!(out.clamp_to_bytes(), [128, 128, 0, 255]);
    }

    #[test]
    fn plus_lighter_saturates() {
        let out = composite(
            rgba(200, 200, 200, 255),
            rgba(200, 200, 200, 255),
            CompositeOp::PlusLighter,
        );
        assert_eq!(out.clamp_to_bytes(), [255, 255, 255, 255]);
    }

    #[test]
    fn color_dodge_singularity_zero_dst() {
        let out = composite(
            rgba(128, 128, 128, 255),
            rgba(0, 0, 0, 255),
            CompositeOp::ColorDodge,
        );
        assert_eq!(out.clamp_to_bytes(), [0, 0, 0, 255]);
    }

    #[test]
    fn color_burn_singularity_opaque_dst() {
        let out = composite(
            rgba(128, 128, 128, 255),
            rgba(255, 255, 255, 255),
            CompositeOp::ColorBurn,
        );
        assert_eq!(out.clamp_to_bytes(), [255, 255, 255, 255]);
    }

    #[test]
    fn luminosity_preserves_destination_chroma() {
        // Luminosity: the result is the destination with the source's
        // luminance — a grey source over grey destination yields the
        // source's luminance in every channel.
        let out = composite(
            rgba(64, 64, 64, 255),
            rgba(128, 128, 128, 255),
            CompositeOp::Luminosity,
        );
        assert_eq!(out.clamp_to_bytes(), [64, 64, 64, 255]);
    }
}

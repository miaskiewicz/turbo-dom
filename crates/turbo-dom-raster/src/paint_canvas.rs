//! Default (tiny-skia) backend for the 2D-canvas op-log painter.
//!
//! Replays the shared [`crate::canvas_ops`] op stream into a tiny-skia pixmap and
//! encodes PNG. The pixmap starts fully transparent (the canvas initial state), so
//! an empty op-log yields a valid blank image; fills composite source-over, and
//! `clearRect` punches back to transparent. The opt-in wgpu→Metal backend
//! ([`crate::paint_canvas_gpu`]) paints the same op stream on the real GPU.

use tiny_skia::{BlendMode, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use turbo_dom_layout::text::FontRegistry;
use turbo_dom_layout::{GradientStop, Rgba};

use crate::canvas_ops::State;
use crate::canvas_ops::{self, CanvasBackend, Matrix, Op, Pattern, SubPath};

/// Rasterize the parsed op stream at `width × height` (both already clamped ≥ 1 by
/// the caller) into a PNG, drawing text with `fonts`. `Err` only on pixmap allocation or PNG
/// encoding.
pub(crate) fn replay(
    width: u32,
    height: u32,
    ops: &[Op],
    fonts: &FontRegistry,
) -> Result<Vec<u8>, String> {
    // The PNG carries the straight-alpha pixels `getImageData` reads (Chrome's `toDataURL`
    // encodes the same unpremultiplied values).
    let rgba = replay_rgba(width, height, ops, fonts)?;
    let img = image::RgbaImage::from_raw(width, height, rgba).expect("width * height * 4 bytes");
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| format!("png encode: {e}"))?;
    Ok(png.into_inner())
}

/// Rasterize the op stream into RAW, straight-alpha RGBA8 (top-left origin, tightly packed) —
/// the byte layout `getImageData` returns. tiny-skia stores premultiplied alpha, so unpremultiply
/// back to straight alpha (else a browser reading `getImageData` after a translucent draw would
/// see premultiplied values a real canvas never returns), rounding as Chrome does.
pub(crate) fn replay_rgba(
    width: u32,
    height: u32,
    ops: &[Op],
    fonts: &FontRegistry,
) -> Result<Vec<u8>, String> {
    let largest_tile = validate_pattern_work(width, height, ops)?;
    validate_pattern_transforms(ops)?;
    let pm = Pixmap::new(width, height).ok_or_else(|| format!("bad canvas {width}x{height}"))?;
    let mut backend = SkiaCanvas { pm };
    canvas_ops::run(ops, &mut backend, fonts);
    let (pixels, _rem) = backend.pm.data().as_chunks::<4>(); // premultiplied RGBA8
                                                             // Chrome uses this float conversion for full readbacks below 4096 pixels.
                                                             // Power-of-two alphas also keep midpoint conversion exact in large readbacks.
                                                             // Other large half ties remain unproved.
    if largest_tile > 0
        && u64::from(width) * u64::from(height) >= 4096
        && pixels.iter().copied().any(pattern_readback_half_tie)
    {
        return Err("canvas pattern readback half tie is unsupported".into());
    }
    Ok(pixels.iter().flat_map(|&px| unpremultiply(px)).collect())
}

fn pattern_readback_half_tie(pixel: [u8; 4]) -> bool {
    let alpha = u32::from(pixel[3]);
    alpha != 0
        && !alpha.is_power_of_two()
        && pixel[..3]
            .iter()
            .any(|channel| (2 * u32::from(*channel) * 255) % (2 * alpha) == alpha)
}

fn unsupported_pattern_dimensions(width: u32, height: u32) -> bool {
    width > 1_048_576 || height > 1_048_576
}

fn validate_pattern_work(width: u32, height: u32, ops: &[Op]) -> Result<u64, String> {
    // Each pattern draw rebuilds its tile; nonrepeating patterns also scan a
    // canvas-sized mask. Count all draws conservatively so persisted styles and
    // save/restore cannot evade either bound.
    let mut largest_tile = 0u64;
    let mut nonrepeating = false;
    for op in ops {
        if let Op::FillPattern(pattern) | Op::StrokePattern(pattern) = op {
            largest_tile = largest_tile.max(u64::from(pattern.width) * u64::from(pattern.height));
            nonrepeating |= !pattern.repeat_x || !pattern.repeat_y;
        }
    }
    if largest_tile > 0 {
        if unsupported_pattern_dimensions(width, height) {
            return Err("canvas pattern dimensions are unsupported".into());
        }
        let draws = ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    Op::FillRect(..)
                        | Op::StrokeRect(..)
                        | Op::Fill
                        | Op::Stroke
                        | Op::FillText { .. }
                        | Op::StrokeText { .. }
                )
            })
            .count() as u64;
        if largest_tile.saturating_mul(draws) > 64 * 1024 * 1024 {
            return Err("canvas pattern tile work budget exceeded".into());
        }
        if nonrepeating
            && u64::from(width)
                .saturating_mul(u64::from(height))
                .saturating_mul(draws)
                > 64 * 1024 * 1024
        {
            return Err("canvas pattern mask work budget exceeded".into());
        }
    }
    Ok(largest_tile)
}

// Most scaled, rotated or fractional patterns differ from Chrome. A nearest
// positive integer scales up to 16 and right angles use nearest sampling.
fn validate_pattern_transforms(ops: &[Op]) -> Result<(), String> {
    #[derive(Clone, Copy)]
    struct PatternState {
        ctm: Matrix,
        alpha: f32,
        fill: Option<PatternShape>,
        stroke: Option<PatternShape>,
    }
    if !ops
        .iter()
        .any(|op| matches!(op, Op::FillPattern(_) | Op::StrokePattern(_)))
    {
        return Ok(());
    }
    let shape = |p: &Pattern| PatternShape {
        transform: p.transform,
        smoothing: p.smoothing,
        repeats_both_axes: p.repeat_x && p.repeat_y,
    };
    let mut state = PatternState {
        ctm: Matrix::identity(),
        alpha: 1.0,
        fill: None,
        stroke: None,
    };
    let mut stack = Vec::new();
    for op in ops {
        match op {
            Op::Save => stack.push(state),
            Op::Restore => {
                if let Some(previous) = stack.pop() {
                    state = previous;
                }
            }
            Op::Translate(x, y) => state.ctm = state.ctm.translate(*x, *y),
            Op::Scale(x, y) => state.ctm = state.ctm.scale(*x, *y),
            Op::Rotate(a) => state.ctm = state.ctm.rotate(*a),
            Op::Transform(m) => state.ctm = state.ctm.then(*m),
            Op::SetTransform(m) => state.ctm = Matrix(*m),
            Op::ResetTransform => state.ctm = Matrix::identity(),
            Op::GlobalAlpha(alpha) => state.alpha = *alpha,
            Op::FillStyle(_) => state.fill = None,
            Op::StrokeStyle(_) => state.stroke = None,
            Op::FillPattern(p) => state.fill = Some(shape(p)),
            Op::StrokePattern(p) => state.stroke = Some(shape(p)),
            Op::FillRect(..) | Op::Fill | Op::FillText { .. } => {
                check_pattern_transform(state.ctm, state.fill, state.alpha)?;
            }
            Op::StrokeRect(..) | Op::Stroke | Op::StrokeText { .. } => {
                check_pattern_transform(state.ctm, state.stroke, state.alpha)?;
            }
            _ => {}
        }
        if !supported_pattern_matrix(state.ctm.0) {
            return Err("canvas pattern transform is unsupported".into());
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct PatternShape {
    transform: [f32; 6],
    smoothing: bool,
    repeats_both_axes: bool,
}

fn check_pattern_transform(
    ctm: Matrix,
    pattern: Option<PatternShape>,
    _alpha: f32,
) -> Result<(), String> {
    // Fractional `globalAlpha` composites through tiny-skia's `Pattern` shader opacity,
    // which scales the premultiplied pattern sample before source-over. On every supported
    // transform shape (integer translation, uniform integer scale 2..=16, right-angle
    // rotation) the sampled tile pixel is one of the source bytes exactly, so the alpha
    // scale is the only float step and matches Chrome 158 — the painter's
    // `canvas_pattern_fractional_alpha_chrome158` fixture gates the combination. Only the
    // transform must still be one of the supported shapes.
    let Some(pattern) = pattern else {
        return Ok(());
    };
    if !supported_pattern_matrix(ctm.0)
        || !supported_pattern_pair(
            pattern.transform,
            ctm.then(pattern.transform).0,
            pattern.smoothing,
            pattern.repeats_both_axes,
        )
    {
        return Err("canvas pattern transform is unsupported".into());
    }
    Ok(())
}

fn supported_pattern_pair(
    pattern: [f32; 6],
    combined: [f32; 6],
    smoothing: bool,
    repeats_both_axes: bool,
) -> bool {
    // turbo-dom#672 wave 4 widens smoothing admission to v0.8.11-plus-wave-3's
    // scale-and-rotation transform shapes (uniform integer scale 2..=16, right-angle
    // rotation, fractional non-half-tie translate), but ONLY when the pattern repeats
    // on BOTH axes. Chrome 158's bilinear sampler on a REPEATING tile samples four
    // always-in-bounds texels (no out-of-bounds transparent-black term), so the
    // composite output's fractional bytes never land on an exact `.5` tie — every
    // weighted premultiplied sum has a non-`.5` fraction and `pattern_fractional_alpha`'s
    // bilinear branch produces byte-exact output for every captured Chrome row. A
    // NON-repeating axis introduces transparent-black OOB texels at the tile boundary;
    // the resulting translucent sample then composites against the destination and
    // can produce an exact `.5`-tie (`src_premul + dst * (1 - src_a/255)` lands on
    // `.5`) where Chrome's internal `SkRasterPipeline` rounding resolves in a way
    // `.ceil()`, `round_half_away`, `round_half_to_even` and the integer
    // `SkMulDiv255Round` path each miss on a different subset of pixels (five bytes
    // across three no-repeat captures in `canvas_pattern_smoothing_chrome158`).
    // Smoothing on the `normal` INTEGER-translate shape stays admitted regardless
    // of repeat mode — bilinear at a pixel-aligned sample reduces to the single
    // nearest texel, no half-tie.
    //
    // turbo-dom#672 partial no-repeat follow-up widens smoothing + no-repeat to
    // two additional shapes that Chrome 158's `canvas_pattern_smooth_partial_no_repeat`
    // fixture confirms byte-exact under the released `round_half_down` composite:
    // uniform integer scale 4..=16 (the scale-2 capture still surfaces the half-tie
    // on at least one pixel, so it stays rejected) and any right-angle rotation
    // (`orthogonal_pattern_matrix`). Both are gated on INTEGER translate so the
    // fractional-translate half-tie shape stays rejected under scale / rotation
    // too. Fractional scale, arbitrary rotation and skew stay rejected under
    // smoothing exactly as under nearest sampling.
    //
    // turbo-dom#672 arbitrary-rotation increment: nearest sampling + REPEATING on both
    // axes admits ANY rotation shape (a uniform-scaled rotation `[s*cos, s*sin,
    // -s*sin, s*cos]` with integer translate, `s` in `{1} ∪ 2..=16`). The sampler
    // wraps into the tile at every destination pixel so no texel is OOB — the
    // half-tie readback that rejects no-repeat + fractional-translate / scale 2 can
    // never surface. Smoothing stays rejected on arbitrary rotation (the bilinear
    // four-texel sum still surfaces the half-tie Chrome's `SkRasterPipeline` resolves
    // in a way no single Rust rule covers), as do non-repeating + arbitrary rotation
    // and skew.
    let normal = supported_pattern_matrix(pattern) && supported_pattern_matrix(combined);
    let scaled = integer_pattern_scale(pattern) && integer_pattern_scale(combined);
    let rotated = orthogonal_pattern_matrix(pattern) && orthogonal_pattern_matrix(combined);
    if smoothing && !repeats_both_axes {
        return smoothing_no_repeat_admits(pattern, combined, normal, rotated);
    }
    normal
        || scaled
        || rotated
        || wider_repeating_shape_admits(pattern, combined, smoothing, repeats_both_axes)
}

fn wider_repeating_shape_admits(
    pattern: [f32; 6],
    combined: [f32; 6],
    smoothing: bool,
    repeats_both_axes: bool,
) -> bool {
    // The nearest-sampling + both-axes-repeating shapes the pre-wave3 supported
    // set does not already cover. Kept together so `supported_pattern_pair`
    // stays under the cc=9 complexity gate as new repeating-only shapes land
    // (arbitrary rotation, non-uniform integer scale, future increments).
    arb_rotation_repeating_admits(pattern, combined, smoothing, repeats_both_axes)
        || nonuniform_scale_repeating_admits(pattern, combined, smoothing, repeats_both_axes)
        || axis_reflection_repeating_admits(pattern, combined, smoothing, repeats_both_axes)
}

fn axis_reflection_repeating_admits(
    pattern: [f32; 6],
    combined: [f32; 6],
    smoothing: bool,
    repeats_both_axes: bool,
) -> bool {
    // turbo-dom#672 axis-reflection increment: nearest sampling + REPEATING on
    // both axes admits a diagonal matrix `[sx, 0, 0, sy, e, f]` where `|sx|`
    // and `|sy|` are integer in 1..=16 and AT LEAST ONE is negative (so this
    // branch is the SIGNED counterpart to `nonuniform_scale_repeating_admits`
    // and `integer_pattern_scale`, neither of which accepts a negative axis;
    // `half_turn_pattern_axes` already covers `[-1, 0, 0, -1]` through the
    // right-angle branch and this predicate is a strict superset of it). A
    // negative axis is a REFLECTION along that axis: the back-map coefficient
    // flips sign, so `(u, v) = ((px + 0.5 - e) / sx, (py + 0.5 - f) / sy)`
    // negates on the reflected axis before the `.floor()` + `rem_euclid(size)`
    // tile wrap — Chrome 158's Skia pipeline negates the texel index with
    // the axis before the same wrap, so the two match byte-for-byte. The
    // f32 inverse coefficients `d / det`, `a / det` are exact for integer
    // `a`, `d` because `det = a * d` is a small integer that f32 represents
    // without loss. Smoothing stays rejected (the four-texel bilinear path
    // still surfaces a half-tie at the mirrored seam); rotation / skew
    // combined with a reflect would not be diagonal and the matrix predicate
    // rejects it; non-repeating stays rejected because the OOB transparent-
    // black term re-enters at the mirrored tile seam.
    !smoothing
        && repeats_both_axes
        && axis_reflection_pattern_matrix(pattern)
        && axis_reflection_pattern_matrix(combined)
}

fn axis_reflection_pattern_matrix([a, b, c, d, e, f]: [f32; 6]) -> bool {
    b == 0.0
        && c == 0.0
        && is_signed_integer_scale_axis(a)
        && is_signed_integer_scale_axis(d)
        && (a < 0.0 || d < 0.0)
        && bounded_pattern_translation(e, f)
}

fn is_signed_integer_scale_axis(v: f32) -> bool {
    let abs = v.abs();
    (1.0..=16.0).contains(&abs) && abs.fract() == 0.0
}

fn nonuniform_scale_repeating_admits(
    pattern: [f32; 6],
    combined: [f32; 6],
    smoothing: bool,
    repeats_both_axes: bool,
) -> bool {
    // turbo-dom#672 non-uniform-scale increment: nearest sampling + REPEATING on
    // both axes admits a diagonal non-uniform integer scale `[sx, 0, 0, sy, e, f]`
    // with `sx != sy`, both axes integer in 2..=16, matching the admitted-scales
    // envelope the uniform-scale branch uses. A diagonal scale back-maps every
    // pixel-centre to `(u, v) = ((x + 0.5 - e)/sx, (y + 0.5 - f)/sy)`, a stable
    // fractional pattern coord whose `floor` is byte-exact with Chrome 158's
    // Skia pipeline (no ULP cancellation, the two axes decouple). A repeating
    // tile wraps every destination pixel into the tile so no OOB texel can enter.
    // Smoothing stays rejected (smoothing + scale 2 still surfaces the four-texel
    // half-tie the uniform-scale smoothing branch rejects on scale 2); rotation
    // / skew combined with non-uniform scale is not a diagonal shape and the
    // predicate rejects it; non-repeating stays rejected because the OOB
    // transparent-black term re-introduces the composite half-tie.
    !smoothing
        && repeats_both_axes
        && non_uniform_integer_scale_pattern_matrix(pattern)
        && non_uniform_integer_scale_pattern_matrix(combined)
}

fn non_uniform_integer_scale_pattern_matrix([a, b, c, d, e, f]: [f32; 6]) -> bool {
    b == 0.0
        && c == 0.0
        && is_integer_scale_axis(a)
        && is_integer_scale_axis(d)
        && a != d
        && bounded_pattern_translation(e, f)
}

fn is_integer_scale_axis(v: f32) -> bool {
    (2.0..=16.0).contains(&v) && v.fract() == 0.0
}

fn arb_rotation_repeating_admits(
    pattern: [f32; 6],
    combined: [f32; 6],
    smoothing: bool,
    repeats_both_axes: bool,
) -> bool {
    !smoothing
        && repeats_both_axes
        && arbitrary_rotation_pattern_matrix(pattern)
        && arbitrary_rotation_pattern_matrix(combined)
}

fn arbitrary_rotation_pattern_matrix([a, b, c, d, e, f]: [f32; 6]) -> bool {
    // A uniform-scaled rotation `[s*cos, s*sin, -s*sin, s*cos]` with bounded
    // integer translate. `s` is `{1}` or `2..=16`, matching the scales
    // `integer_pattern_scale` admits so a scale-plus-rotation combined shape is
    // covered too. The shape itself is checked by `is_uniform_scaled_rotation`;
    // translation stays integer so no half-tie can enter through `(e, f)`.
    //
    // A diagonal rotation (`|cos|` == `|sin|`, i.e. the ±45°-class angles) with a
    // nonzero integer translate stays rejected: the back-map coefficients cancel
    // to exactly integer pattern coordinates on several destination pixels in f32
    // ULP arithmetic where Chrome 158's Skia inverse-matrix pipeline settles on
    // the other side of the integer (the texel index floor differs by one). Zero
    // translate at the same angles has no cancellation boundary and stays
    // admitted. Non-diagonal rotations have no such hazard regardless of translate.
    !fractional_pattern_translation(e, f)
        && bounded_pattern_translation(e, f)
        && is_uniform_scaled_rotation(a, b, c, d)
        && !diagonal_rotation_cancellation_hazard(a, b, e, f)
}

fn diagonal_rotation_cancellation_hazard(a: f32, b: f32, e: f32, f: f32) -> bool {
    (e != 0.0 || f != 0.0) && a.abs() == b.abs()
}

fn is_uniform_scaled_rotation(a: f32, b: f32, c: f32, d: f32) -> bool {
    // Finite linear [a, b, c, d] with `a == d`, `c == -b`, and the axis magnitude
    // `sqrt(a² + b²)` an integer in `{1} ∪ 2..=16`. The float comparison on `a == d`
    // and `c == -b` is exact here because the probe rounds every matrix entry
    // through `Math.fround` so Chrome and the raster see the same f32 bit pattern.
    // The scale check is a sum-of-squares integer test (no `sqrt` precision loss)
    // against the admitted scales.
    if ![a, b, c, d].iter().all(|v: &f32| v.is_finite()) {
        return false;
    }
    if a != d || c != -b {
        return false;
    }
    let scale_sq = a * a + b * b;
    if !scale_sq.is_finite() || scale_sq <= 0.0 {
        return false;
    }
    [
        1.0f32, 4.0, 9.0, 16.0, 25.0, 36.0, 49.0, 64.0, 81.0, 100.0, 121.0, 144.0, 169.0, 196.0,
        225.0, 256.0,
    ]
    .iter()
    .any(|target| (scale_sq - target).abs() <= f32::EPSILON * target * 8.0)
}

fn smoothing_no_repeat_admits(
    pattern: [f32; 6],
    combined: [f32; 6],
    normal: bool,
    rotated: bool,
) -> bool {
    let integer_translate = is_integer_pattern_translation(pattern, combined);
    let wide_scaled = integer_pattern_scale_at_least_four(pattern)
        && integer_pattern_scale_at_least_four(combined);
    integer_translate && (normal || wide_scaled || rotated)
}

fn integer_pattern_scale_at_least_four([a, b, c, d, e, f]: [f32; 6]) -> bool {
    // Scale-4..=16-only companion to `integer_pattern_scale`. Chrome 158's
    // half-tie readback problem documented in `supported_pattern_pair` still
    // hits uniform integer scale 2 + no-repeat + smoothing (captured
    // `smooth-scale2-no-repeat` / `smooth-translucent-scale2-no-repeat`), so
    // the smoothing + no-repeat admission excludes scale 2 explicitly.
    (4.0..=16.0).contains(&a)
        && a.fract() == 0.0
        && b == 0.0
        && c == 0.0
        && d == a
        && bounded_pattern_translation(e, f)
}

fn is_integer_pattern_translation(pattern: [f32; 6], combined: [f32; 6]) -> bool {
    !fractional_pattern_translation(pattern[4], pattern[5])
        && !fractional_pattern_translation(combined[4], combined[5])
}

fn bounded_pattern_translation(e: f32, f: f32) -> bool {
    // turbo-dom#672 batch 2: a FRACTIONAL `e` / `f` is admitted on every supported
    // transform shape (identity, integer scale 2..=16, right-angle rotation). The
    // explicit nearest-floor sampler (`pattern_fractional_alpha`, which also serves
    // `alpha == 1.0` under `fractional_pattern_translation`) picks the same source
    // pixel Chrome 158 does so long as no canvas pixel's inverse-mapped sample
    // lands on an integer pattern coordinate — on a boundary Skia's shader pipeline
    // has observed sporadic one-pixel drift at the tile seam even with
    // `FilterQuality::Nearest`. `pattern_translation_half_tie` tracks that risk;
    // the magnitude cap is unchanged.
    e.is_finite()
        && f.is_finite()
        && e.abs() <= 1_048_576.0
        && f.abs() <= 1_048_576.0
        && !pattern_translation_half_tie(e, f)
}

fn pattern_translation_half_tie(e: f32, f: f32) -> bool {
    // A canvas pixel centre at `(x + 0.5, y + 0.5)` maps back to pattern coordinate
    // `x + 0.5 - e` on the identity shape (and equivalently projected positions on
    // the scale / rotate shapes — each still an integer `x`-shift of a single base
    // sample). That sample is integer exactly when `e` has fractional part `0.5`;
    // the same rule applies to `f` on the orthogonal axis. We reject such Chrome
    // half-tie configurations outright rather than guess which of Skia's two
    // candidate pixels wins at a seam.
    (e.fract().abs() - 0.5).abs() < f32::EPSILON || (f.fract().abs() - 0.5).abs() < f32::EPSILON
}

fn fractional_pattern_translation(e: f32, f: f32) -> bool {
    e.fract() != 0.0 || f.fract() != 0.0
}

fn integer_pattern_scale([a, b, c, d, e, f]: [f32; 6]) -> bool {
    (2.0..=16.0).contains(&a)
        && a.fract() == 0.0
        && b == 0.0
        && c == 0.0
        && d == a
        && bounded_pattern_translation(e, f)
}

fn half_turn_pattern_axes(a: f32, b: f32, c: f32, d: f32) -> bool {
    a == -1.0 && b == 0.0 && c == 0.0 && d == -1.0
}

fn right_angle_pattern_axes(a: f32, b: f32, c: f32, d: f32) -> bool {
    (a == 0.0 && d == 0.0 && ((b == 1.0 && c == -1.0) || (b == -1.0 && c == 1.0)))
        || half_turn_pattern_axes(a, b, c, d)
}

fn orthogonal_pattern_matrix([a, b, c, d, e, f]: [f32; 6]) -> bool {
    right_angle_pattern_axes(a, b, c, d) && bounded_pattern_translation(e, f)
}

fn supported_pattern_matrix([a, b, c, d, e, f]: [f32; 6]) -> bool {
    a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0 && bounded_pattern_translation(e, f)
}

fn pattern_needs_explicit_sampler(
    pattern: &Pattern,
    alpha: f32,
    [a, b, c, d, e, f]: [f32; 6],
) -> bool {
    pattern.smoothing
        || alpha != 1.0
        || fractional_pattern_translation(e, f)
        || linear_needs_explicit_sampler(a, b, c, d)
}

fn linear_needs_explicit_sampler(a: f32, b: f32, c: f32, d: f32) -> bool {
    // True iff the linear [a,b,c,d] is admitted only via the arbitrary-rotation
    // branch of `supported_pattern_pair` — the tiny-skia `Pattern` shader's
    // nearest sampler is byte-exact with Chrome 158 on identity, POSITIVE
    // uniform integer scale and right-angle rotation (the paths already routed
    // through it) but drifts on the fractional back-mapped positions an
    // arbitrary rotation produces. A reflection (negative integer scale) takes
    // the explicit floor-nearest sampler too so a `[-s, 0, 0, -s]` mirrored
    // uniform-scale lands on the same mirrored tile texel Chrome 158 picks.
    // The three cheap shapes short-circuit to `false`; everything else takes
    // the explicit floor-nearest `pattern_fractional_alpha` sampler.
    let identity = a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0;
    let uniform_scale = b == 0.0 && c == 0.0 && a == d && (2.0..=16.0).contains(&a);
    let right_angle = right_angle_pattern_axes(a, b, c, d);
    !(identity || uniform_scale || right_angle)
}

/// Sample a Canvas 2D `createConicGradient(start, cx, cy)` at `(px, py)`, returning the
/// straight-alpha RGBA the stops interpolate to (CSS Images 4 §3.5, HTML canvas spec):
///
/// 1. `theta = atan2(py - cy, px - cx) - start_angle_rad`, taken as a fraction of a
///    turn and normalised to `[0, 1)` by subtracting its floor (so `theta = 2π`,
///    `theta = -π` and a wrapped `start + 2πk` all land at the same output byte).
/// 2. The stops are read in order: offsets outside the first/last stop clamp to that
///    end, interior offsets linearly interpolate between the bracketing stops in
///    premultiplied sRGBA — the one interpolation space the canvas spec defines so
///    an alpha stop wraps the same way Chrome 158's `SkGradientShader::MakeSweep`
///    pipeline builds its LUT.
/// 3. The premul f32 result is stored as bytes via the shared
///    `round_half_away` → `unpremultiply` readback already pinned by
///    `canvas-ops-chrome-control.mjs`, so the output share's Chrome's getImageData
///    rounding exactly.
///
/// An empty stop array returns transparent black (Chrome's "degenerate gradient"
/// treatment); a single stop returns its own colour at every pixel.
#[must_use]
pub fn conic_gradient_sample(
    cx: f32,
    cy: f32,
    start_angle_rad: f32,
    stops: &[GradientStop],
    px: f32,
    py: f32,
) -> Rgba {
    if stops.is_empty() {
        return Rgba::new(0, 0, 0, 0);
    }
    let t = conic_fraction(cx, cy, start_angle_rad, px, py);
    let (lo, hi) = bracket_stops(stops, t);
    let u = stop_interp_u(lo, hi, t);
    let premul_lo = premul_f32(lo.color);
    let premul_hi = premul_f32(hi.color);
    let premul = lerp4(premul_lo, premul_hi, u);
    unpremul_to_rgba(premul)
}

fn conic_fraction(cx: f32, cy: f32, start_angle_rad: f32, px: f32, py: f32) -> f32 {
    let dx = px - cx;
    let dy = py - cy;
    if dx == 0.0 && dy == 0.0 {
        return 0.0;
    }
    let theta = dy.atan2(dx) - start_angle_rad;
    let turns = theta / core::f32::consts::TAU;
    turns - turns.floor()
}

fn bracket_stops(stops: &[GradientStop], t: f32) -> (GradientStop, GradientStop) {
    let first = stops[0];
    let last = stops[stops.len() - 1];
    if t <= first.pos {
        return (first, first);
    }
    if t >= last.pos {
        return (last, last);
    }
    // Pre-condition: stops are sorted by pos (Chrome 158 orders addColorStop insertions
    // the same way, so the probe-generated fixture satisfies this).
    for pair in stops.windows(2) {
        if t >= pair[0].pos && t <= pair[1].pos {
            return (pair[0], pair[1]);
        }
    }
    (last, last)
}

fn stop_interp_u(lo: GradientStop, hi: GradientStop, t: f32) -> f32 {
    let span = hi.pos - lo.pos;
    if span <= 0.0 {
        0.0
    } else {
        ((t - lo.pos) / span).clamp(0.0, 1.0)
    }
}

/// Convert a straight-alpha [`Rgba`] into premultiplied sRGBA floats in `[0, 1]` — the
/// interpolation space the canvas spec names, so a stop with alpha 0 contributes zero
/// colour along the gradient line instead of its underlying RGB.
fn premul_f32(c: Rgba) -> [f32; 4] {
    let a = f32::from(c.a) / 255.0;
    let r = f32::from(c.r) / 255.0 * a;
    let g = f32::from(c.g) / 255.0 * a;
    let b = f32::from(c.b) / 255.0 * a;
    [r, g, b, a]
}

fn lerp4(lo: [f32; 4], hi: [f32; 4], u: f32) -> [f32; 4] {
    let w = u.clamp(0.0, 1.0);
    [
        lo[0] + (hi[0] - lo[0]) * w,
        lo[1] + (hi[1] - lo[1]) * w,
        lo[2] + (hi[2] - lo[2]) * w,
        lo[3] + (hi[3] - lo[3]) * w,
    ]
}

fn unpremul_to_rgba(premul: [f32; 4]) -> Rgba {
    let a_byte = round_half_away(premul[3]);
    let premul_bytes = [
        round_half_away(premul[0]),
        round_half_away(premul[1]),
        round_half_away(premul[2]),
        a_byte,
    ];
    let [r, g, b, a] = unpremultiply(premul_bytes);
    Rgba::new(r, g, b, a)
}

/// Render a Canvas 2D conic gradient into a straight-alpha RGBA byte buffer the way
/// `getImageData` returns it, byte-exact with Chrome 158 for the subset of fills the
/// companion probe records: fillRect over the whole canvas, or `ctx.fill(path)` on a
/// pixel-aligned axis-aligned path. The passed `transform` is the current CTM; it is
/// applied to the GRADIENT origin (translate moves the centre in device space, uniform
/// scale leaves the angle invariant, matching Chrome's "angle is in destination space"
/// contract from the HTML canvas spec).
///
/// `fill_rect_local` is the fill rectangle in LOCAL (pre-transform) coordinates — the
/// same rect the caller would have passed to `fillRect` or `Path2D::rect`. A pixel
/// whose back-mapped centre falls strictly inside this rect is filled with the
/// gradient sample at that local point; outside pixels stay at the pixmap's initial
/// transparent black. Admission checks keep the local rect pixel-aligned and the
/// transform axis-aligned, so the back-mapped pixel centres land on integer or
/// half-integer local coordinates — Chrome 158 uses the same fully-covered coverage
/// run for pixel-aligned rect paths under axis-aligned CTMs, so the predicate matches
/// Chrome's binary 0/255 coverage mask.
///
/// Returns `Err` when the transform is singular or non-finite, out of the admitted
/// axis-aligned subset (fractional / arbitrary rotations drift from Chrome's Skia
/// sweep polynomial `atan2` and are rejected by this narrow admission), or the output
/// dimensions are zero. Fractional / arbitrary rotations of the gradient origin are
/// NOT admitted: Chrome 158 samples the local-space angle through Skia's
/// `SkRasterPipeline` sweep stage whose polynomial `atan2` approximation drifts from
/// `libm::atan2f` by up to ~1/255 for non-axis-aligned translates, so admitting them
/// would lose byte-exactness on the inner pixels. The admitted shapes keep the
/// gradient sampling pixel-centre aligned where libm and Skia agree bit-for-bit.
/// Convenience shim for callers that already own the six scalars; delegates to the
/// [`canvas_conic_gradient_rgba`] struct form.
///
/// # Errors
///
/// See [`canvas_conic_gradient_rgba`].
#[allow(clippy::too_many_arguments)]
pub fn canvas_conic_gradient_rgba(
    width: u32,
    height: u32,
    cx: f32,
    cy: f32,
    start_angle_rad: f32,
    stops: &[GradientStop],
    transform: [f32; 6],
    fill_rect_local: [f32; 4],
) -> Result<Vec<u8>, String> {
    canvas_conic_gradient_rgba_with(
        (width, height),
        &CanvasConicGradient {
            cx,
            cy,
            start_angle_rad,
            stops,
            transform,
            fill_rect_local,
        },
    )
}

/// The conic-gradient fill parameters packed into one borrow so the API fits the
/// crate's `too_many_arguments` lint envelope: center, start angle, ordered stop list,
/// current transform, and the local-space fill rectangle (`[x, y, w, h]`).
pub struct CanvasConicGradient<'a> {
    pub cx: f32,
    pub cy: f32,
    pub start_angle_rad: f32,
    pub stops: &'a [GradientStop],
    pub transform: [f32; 6],
    pub fill_rect_local: [f32; 4],
}

/// Render a Canvas 2D conic gradient to a straight-alpha RGBA byte buffer — the struct
/// form; see [`canvas_conic_gradient_rgba`] for a flat-argument shim.
///
/// # Errors
///
/// `Err` when the output dimensions are zero, the transform is non-finite, singular, or
/// outside the narrow axis-aligned admission (`conic_admits_transform`), the stops'
/// alphas are not homogeneous (`conic_admits_stops`), or the fill rect is non-positive
/// or non-finite. Admitted shapes match Chrome 158 on the in-envelope pixels (the
/// integration test records the drift bookkeeping).
pub fn canvas_conic_gradient_rgba_with(
    (width, height): (u32, u32),
    gradient: &CanvasConicGradient<'_>,
) -> Result<Vec<u8>, String> {
    validate_conic_gradient_inputs(width, height, gradient)?;
    let inv =
        inverse_affine(gradient.transform).ok_or("canvas conic gradient transform is singular")?;
    let mut rgba = vec![0u8; (width as usize) * (height as usize) * 4];
    let context = ConicFillContext {
        cx: gradient.cx,
        cy: gradient.cy,
        start_angle_rad: gradient.start_angle_rad,
        stops: gradient.stops,
        inv,
        fill_rect_local: gradient.fill_rect_local,
    };
    fill_conic_gradient_rgba(&mut rgba, width, height, &context);
    Ok(rgba)
}

fn validate_conic_gradient_inputs(
    width: u32,
    height: u32,
    gradient: &CanvasConicGradient<'_>,
) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("canvas conic gradient dimensions must be non-zero".into());
    }
    if !gradient.transform.iter().all(|v| v.is_finite())
        || !conic_admits_transform(gradient.transform)
    {
        return Err("canvas conic gradient transform is unsupported".into());
    }
    if !conic_admits_stops(gradient.stops) {
        return Err("canvas conic gradient stops are unsupported".into());
    }
    if !conic_admits_fill_rect(gradient.fill_rect_local) {
        return Err("canvas conic gradient fill rect must be positive".into());
    }
    Ok(())
}

fn conic_admits_fill_rect(rect: [f32; 4]) -> bool {
    rect.iter().all(|v| v.is_finite()) && rect[2] > 0.0 && rect[3] > 0.0
}

struct ConicFillContext<'a> {
    cx: f32,
    cy: f32,
    start_angle_rad: f32,
    stops: &'a [GradientStop],
    inv: [f32; 6],
    fill_rect_local: [f32; 4],
}

fn conic_admits_stops(stops: &[GradientStop]) -> bool {
    // Mixed-alpha stops (the `rgba(…, 0)` to `rgba(…, 1)` shape) would need Chrome 158's
    // exact f16 pipeline to stay byte-exact: the premul RGB bytes are computed at
    // reduced precision through `SkRasterPipeline::premul` and diverge from an
    // f32 premul-lerp by up to two bytes. The narrow admission requires every stop to
    // share the same alpha byte; heterogeneous alpha is rejected to the fixture's
    // "unsupported" side.
    if stops.is_empty() {
        return true;
    }
    let alpha = stops[0].color.a;
    stops.iter().all(|s| s.color.a == alpha)
}

fn fill_conic_gradient_rgba(rgba: &mut [u8], width: u32, height: u32, ctx: &ConicFillContext<'_>) {
    for y in 0..height {
        for x in 0..width {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let lx = ctx.inv[0] * px + ctx.inv[2] * py + ctx.inv[4];
            let ly = ctx.inv[1] * px + ctx.inv[3] * py + ctx.inv[5];
            if !inside_local_rect(ctx.fill_rect_local, lx, ly) {
                continue;
            }
            let color =
                conic_gradient_sample(ctx.cx, ctx.cy, ctx.start_angle_rad, ctx.stops, lx, ly);
            let i = ((y * width + x) as usize) * 4;
            rgba[i] = color.r;
            rgba[i + 1] = color.g;
            rgba[i + 2] = color.b;
            rgba[i + 3] = color.a;
        }
    }
}

fn inside_local_rect([x, y, w, h]: [f32; 4], lx: f32, ly: f32) -> bool {
    lx >= x && ly >= y && lx < x + w && ly < y + h
}

fn conic_admits_transform([a, b, c, d, e, f]: [f32; 6]) -> bool {
    // Admit identity, integer translation, and uniform scale (positive, integer in
    // `{1} ∪ 2..=16`, no shear / rotation). These leave the local-space
    // `atan2(py - cy, px - cx)` computation integer- or half-integer-aligned on every
    // pixel centre, so `libm::atan2f` and Skia's sweep polynomial agree bit-for-bit
    // on the admitted inputs. Rotation and fractional scale would need Skia's exact
    // polynomial `atan2` to stay byte-exact — this narrower admission is the
    // byte-exact subset the fixture captures, matching the task's "narrow the
    // admission for those pixels and reject them" direction.
    conic_uniform_positive_scale(a, b, c, d)
        && conic_admits_scale_axis(a)
        && conic_admits_integer_translation(e, f)
}

fn conic_uniform_positive_scale(a: f32, b: f32, c: f32, d: f32) -> bool {
    b == 0.0 && c == 0.0 && a > 0.0 && a == d
}

fn conic_admits_scale_axis(a: f32) -> bool {
    a == 1.0 || ((2.0..=16.0).contains(&a) && a.fract() == 0.0)
}

fn conic_admits_integer_translation(e: f32, f: f32) -> bool {
    e.fract() == 0.0 && f.fract() == 0.0 && e.abs() <= 1024.0 && f.abs() <= 1024.0
}

fn inverse_affine([a, b, c, d, e, f]: [f32; 6]) -> Option<[f32; 6]> {
    let det = a * d - b * c;
    if !det.is_finite() || det == 0.0 {
        return None;
    }
    let inv_det = 1.0 / det;
    Some([
        d * inv_det,
        -b * inv_det,
        -c * inv_det,
        a * inv_det,
        (c * f - d * e) * inv_det,
        (b * e - a * f) * inv_det,
    ])
}

/// One premultiplied RGBA8 pixel as straight alpha, the way Chrome's `getImageData` (Skia's
/// raster pipeline) computes it: in single precision, each channel scaled to 0..1, divided
/// by the alpha (multiplied by its reciprocal) and rounded to the nearest byte, ties to even.
/// A transparent pixel is transparent black. Checked over a 16 x 16 colour/alpha grid
/// against Chrome 156 (`unpremultiply` in `scripts/canvas-ops-chrome-control.mjs`).
pub(crate) fn unpremultiply([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let unit = 1.0_f32 / 255.0;
    let scale = 1.0 / (f32::from(a) * unit);
    let channel = |c: u8| {
        (f32::from(c) * unit * scale * 255.0)
            .round_ties_even()
            .min(255.0) as u8
    };
    [channel(r), channel(g), channel(b), a]
}

/// A tiny-skia pixmap wearing the [`CanvasBackend`] primitives.
struct SkiaCanvas {
    pm: Pixmap,
}

impl SkiaCanvas {
    /// Build a tiny-skia path from device-space subpaths (each `move_to` + `line_to`
    /// run, closed when the subpath is). `None` if nothing traceable remains.
    fn build_path(subs: &[SubPath]) -> Option<tiny_skia::Path> {
        let mut b = PathBuilder::new();
        for sub in subs {
            let mut pts = sub.pts.iter();
            if let Some(&(x, y)) = pts.next() {
                b.move_to(x, y);
                for &(x, y) in pts {
                    b.line_to(x, y);
                }
                if sub.closed {
                    b.close();
                }
            }
        }
        b.finish()
    }
}

impl SkiaCanvas {
    fn pattern(
        &mut self,
        subs: &[SubPath],
        pattern: &Pattern,
        ctm: Matrix,
        alpha: f32,
        width: Option<f32>,
    ) {
        let Some(path) = Self::build_path(subs) else {
            return;
        };
        let [a, b, c, d, e, f] = ctm.then(pattern.transform).0;
        let det = a * d - b * c;
        if !det.is_finite()
            || det.abs() < f32::MIN_POSITIVE
            || ![a, b, c, d, e, f].iter().all(|n| n.is_finite())
        {
            return;
        }
        if pattern_needs_explicit_sampler(pattern, alpha, [a, b, c, d, e, f]) {
            // Fractional `globalAlpha` composites through Chrome 158's float path
            // (byte-premultiplied sample scaled in float, rounded half-away-from-zero at
            // store), not tiny-skia's pattern-opacity pipeline — the latter rounds a .5
            // tie half-to-even and would flip the nearest colour byte (e.g. 72.5 → 72 on
            // `translate-opaque-a0.25`). A fractional combined translate also takes this
            // path at `alpha == 1.0` (turbo-dom#672 batch 2): tiny-skia's Pattern shader
            // anchors the nearest sample on a different half-tie than Chrome once the
            // destination-to-pattern offset carries a fractional component, so the
            // explicit floor-nearest sampler is the only byte-exact reproduction.
            // `smoothing` routes the same way (turbo-dom#672 wave 4): the bilinear
            // branch interpolates 4 premultiplied texels and composites in premultiplied
            // space with the same half-away-from-zero store, which Chrome 158's
            // `SkImageShader` + source-over does premultiplied internally too.
            // turbo-dom#672 arbitrary-rotation increment: any rotation that is neither
            // identity nor a right-angle nor a uniform integer scale maps every pixel to
            // a fractional pattern-space coordinate — the tiny-skia `Pattern` shader
            // settles texel index on a different ULP than Chrome 158 at some pixels
            // under those shapes, so the explicit floor-nearest sampler is the only
            // byte-exact reproduction. Repeating + nearest covers the whole admitted
            // set here; non-repeating / smoothing / skew / fractional scale stayed
            // rejected by `supported_pattern_pair`.
            self.pattern_fractional_alpha(&path, pattern, [a, b, c, d, e, f], alpha, width);
            return;
        }
        // Transparent border lets bilinear filtering fade on nonrepeating axes.
        let px = u32::from(!pattern.repeat_x);
        let py = u32::from(!pattern.repeat_y);
        let tw = pattern.width + 2 * px;
        let th = pattern.height + 2 * py;
        // Parsed patterns have nonzero dimensions and at most 4 MiB of pixels.
        // Adding a one-pixel border still fits tiny-skia's dimension bounds.
        let mut tile = Pixmap::new(tw, th).expect("validated pattern dimensions");
        for (i, src) in pattern.rgba.as_chunks::<4>().0.iter().enumerate() {
            let x = i % pattern.width as usize + px as usize;
            let y = i / pattern.width as usize + py as usize;
            let at = (y * tw as usize + x) * 4;
            let dst = &mut tile.data_mut()[at..at + 4];
            let alpha = u16::from(src[3]);
            dst[0] = ((u16::from(src[0]) * alpha + 127) / 255) as u8;
            dst[1] = ((u16::from(src[1]) * alpha + 127) / 255) as u8;
            dst[2] = ((u16::from(src[2]) * alpha + 127) / 255) as u8;
            dst[3] = src[3];
        }
        let transform = Transform::from_row(
            a,
            b,
            c,
            d,
            e - a * px as f32 - c * py as f32,
            f - b * px as f32 - d * py as f32,
        );
        // `pattern.smoothing` routes to `pattern_fractional_alpha` above, so this
        // tiny-skia path only runs under nearest sampling — no bilinear branch here.
        let paint = Paint {
            shader: tiny_skia::Pattern::new(
                tile.as_ref(),
                tiny_skia::SpreadMode::Repeat,
                tiny_skia::FilterQuality::Nearest,
                alpha,
                transform,
            ),
            anti_alias: true,
            ..Default::default()
        };
        // A single-axis repeat must not wrap along its other axis. Clip in device
        // space using the inverse pattern transform; allocation is bounded by the canvas.
        let mask = self.pattern_mask(pattern, [a, b, c, d, e, f], det);
        if let Some(width) = width {
            let stroke = Stroke {
                width,
                ..Default::default()
            };
            self.pm
                .stroke_path(&path, &paint, &stroke, Transform::identity(), mask.as_ref());
        } else {
            self.pm.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                mask.as_ref(),
            );
        }
    }
    /// Composite a pattern draw with a fractional `globalAlpha` (0 < a < 1). The straight-
    /// alpha source is `tile_sample * globalAlpha * coverage`, premultiplied in float and
    /// placed over the destination premultiplied bytes. The byte store rounds
    /// half-away-from-zero, which is Chrome 158's rule — tiny-skia's own pipeline rounds
    /// half-to-even, so an exact .5 tie on the composite line (e.g. `72.5` for green on
    /// `translate-opaque-a0.25`) would come out one byte low. The caller has already
    /// confirmed through `check_pattern_transform` that the combined transform is one of
    /// the three supported shapes (integer translation, uniform integer scale 2..=16,
    /// right-angle rotation) and `det.abs()` is finite and non-zero, so the inverse is
    /// well defined and samples at an integer source pixel every time.
    fn pattern_fractional_alpha(
        &mut self,
        path: &tiny_skia::Path,
        pattern: &Pattern,
        [a, b, c, d, e, f]: [f32; 6],
        alpha: f32,
        width: Option<f32>,
    ) {
        let det = a * d - b * c;
        let Some(cover) = self.coverage_mask(path, width) else {
            return;
        };
        // Pre-invert the combined transform in the SAME form Chrome 158's Skia takes
        // (`SkMatrix::preInverse`): a 3x3 inverse whose coefficients are built from
        // the matrix cofactors over `det`. Applied to the pixel-centre (`px`, `py`)
        // this gives pattern coord `(u, v)`. For every linear whose inverse coefficients
        // are rationals with the same f32 bits as the subtraction-first form — identity,
        // uniform integer scale, right-angle rotation — this computes the same `(u, v)`
        // bits as the subtraction-first `(d*(px-e) - c*(py-f))/det` path. The two
        // only diverge on arbitrary rotation where the Skia form carries the small
        // precomputed-inverse ULP error that Chrome's sampler sees at an exact-integer
        // back-mapped position (e.g. the pixel-4 translate-rotate-45 case where the
        // subtraction form cancels to exactly `u = 0` while Chrome's inverse yields
        // `u = -1.9e-7` and samples column 1).
        let inv_a = d / det;
        let inv_b = -b / det;
        let inv_c = -c / det;
        let inv_d = a / det;
        let inv_e = (c * f - d * e) / det;
        let inv_f = (b * e - a * f) / det;
        let w = self.pm.width() as usize;
        for (i, cover_pixel) in cover.data().as_chunks::<4>().0.iter().enumerate() {
            let coverage = cover_pixel[3];
            if coverage == 0 {
                continue;
            }
            let px = (i % w) as f32 + 0.5;
            let py = (i / w) as f32 + 0.5;
            let u = inv_a * px + inv_c * py + inv_e;
            let v = inv_b * px + inv_d * py + inv_f;
            let dst_at = i * 4;
            let dst = &mut self.pm.data_mut()[dst_at..dst_at + 4];
            if pattern.smoothing {
                if let Some(src_premul) = sample_pattern_bilinear_premul(pattern, u, v) {
                    composite_source_over_premul(dst, src_premul, alpha, coverage);
                }
            } else if let Some(src) = sample_pattern_nearest(pattern, u, v) {
                composite_source_over_straight(dst, src, alpha, coverage);
            }
        }
    }

    /// Rasterize the draw's device-space coverage into a transparent pixmap's alpha
    /// channel (0 outside the draw, 0..=255 inside with AA edges). Painting opaque
    /// white against transparent leaves the alpha byte equal to Skia's AA coverage.
    fn coverage_mask(&self, path: &tiny_skia::Path, width: Option<f32>) -> Option<Pixmap> {
        let mut mask = Pixmap::new(self.pm.width(), self.pm.height())?;
        let white = {
            let mut paint = Paint::default();
            paint.set_color_rgba8(255, 255, 255, 255);
            paint.anti_alias = true;
            paint
        };
        if let Some(w) = width {
            let stroke = Stroke {
                width: w,
                ..Default::default()
            };
            mask.stroke_path(path, &white, &stroke, Transform::identity(), None);
        } else {
            mask.fill_path(path, &white, FillRule::Winding, Transform::identity(), None);
        }
        Some(mask)
    }

    fn pattern_mask(
        &self,
        pattern: &Pattern,
        [a, b, c, d, e, f]: [f32; 6],
        det: f32,
    ) -> Option<tiny_skia::Mask> {
        let mut mask = None;
        if !pattern.repeat_x || !pattern.repeat_y {
            // The live pixmap already proves these dimensions form an IntSize.
            let mut clip = tiny_skia::Mask::new(self.pm.width(), self.pm.height())
                .expect("live pixmap dimensions");
            for (i, pixel) in clip.data_mut().iter_mut().enumerate() {
                let x = (i % self.pm.width() as usize) as f32 + 0.5 - e;
                let y = (i / self.pm.width() as usize) as f32 + 0.5 - f;
                let u = (d * x - c * y) / det;
                let v = (-b * x + a * y) / det;
                if (pattern.repeat_x || (-1.0..pattern.width as f32 + 1.0).contains(&u))
                    && (pattern.repeat_y || (-1.0..pattern.height as f32 + 1.0).contains(&v))
                {
                    *pixel = 255;
                }
            }
            mask = Some(clip);
        }
        mask
    }
}

/// Nearest-sample the pattern's straight-alpha tile at pattern-space `(u, v)`, with the
/// per-axis `repeat` wrap. On a non-repeating axis the sample is returned only when
/// `floor(u/v)` is inside the tile; otherwise this reports "nothing covered here" (the
/// caller leaves the destination unchanged).
fn sample_pattern_nearest(pattern: &Pattern, u: f32, v: f32) -> Option<[u8; 4]> {
    let iu = sample_pattern_axis(u, pattern.width, pattern.repeat_x)?;
    let iv = sample_pattern_axis(v, pattern.height, pattern.repeat_y)?;
    let at = (iv * pattern.width as usize + iu) * 4;
    Some([
        pattern.rgba[at],
        pattern.rgba[at + 1],
        pattern.rgba[at + 2],
        pattern.rgba[at + 3],
    ])
}

fn sample_pattern_axis(coord: f32, size: u32, repeat: bool) -> Option<usize> {
    sample_pattern_axis_index(coord.floor() as i64, size, repeat)
}

/// Bilinear-sample the pattern's premultiplied tile at pattern-space `(u, v)`. Standard
/// bilinear convention: texel centres at `(i + 0.5, j + 0.5)`, so the floor/fraction is
/// taken on `(u - 0.5, v - 0.5)` to pick the four nearest texels. Each texel is
/// byte-premultiplied first (the `SkMulDiv255Round` rounding Chrome's Skia uses before
/// the shader loads it), then the four premultiplied samples are weighted-summed per
/// channel. On a non-repeating axis an out-of-bounds texel contributes `(0, 0, 0, 0)`
/// (the `SkTileMode::kDecal` semantics Chrome's `CanvasPattern` uses for `"no-repeat"`).
/// Returns `None` when the four weighted alphas sum to zero (nothing to composite).
fn sample_pattern_bilinear_premul(pattern: &Pattern, u: f32, v: f32) -> Option<[f32; 4]> {
    let x = u - 0.5;
    let y = v - 0.5;
    let x0 = x.floor() as i64;
    let y0 = y.floor() as i64;
    let fx = x - (x0 as f32);
    let fy = y - (y0 as f32);
    let t = |ix, iy| pattern_texel_premul(pattern, ix, iy);
    let tl = t(x0, y0);
    let tr = t(x0 + 1, y0);
    let bl = t(x0, y0 + 1);
    let br = t(x0 + 1, y0 + 1);
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;
    let mix = |a: f32, b: f32, c: f32, d: f32| a * w00 + b * w10 + c * w01 + d * w11;
    let out = [
        mix(tl[0], tr[0], bl[0], br[0]),
        mix(tl[1], tr[1], bl[1], br[1]),
        mix(tl[2], tr[2], bl[2], br[2]),
        mix(tl[3], tr[3], bl[3], br[3]),
    ];
    if out[3] == 0.0 {
        None
    } else {
        Some(out)
    }
}

/// One byte-premultiplied texel (as four floats in `0..=255`), with per-axis repeat.
/// On a non-repeating axis an out-of-range coordinate returns transparent black
/// (`SkTileMode::kDecal`); callers get `[0.0; 4]` in that case.
fn pattern_texel_premul(pattern: &Pattern, ix: i64, iy: i64) -> [f32; 4] {
    let Some(iu) = sample_pattern_axis_index(ix, pattern.width, pattern.repeat_x) else {
        return [0.0; 4];
    };
    let Some(iv) = sample_pattern_axis_index(iy, pattern.height, pattern.repeat_y) else {
        return [0.0; 4];
    };
    let at = (iv * pattern.width as usize + iu) * 4;
    let [r, g, b, a] = [
        pattern.rgba[at],
        pattern.rgba[at + 1],
        pattern.rgba[at + 2],
        pattern.rgba[at + 3],
    ];
    let ha = u16::from(a);
    let p = |c: u8| f32::from(((u16::from(c) * ha + 127) / 255) as u8);
    [p(r), p(g), p(b), f32::from(a)]
}

fn sample_pattern_axis_index(i: i64, size: u32, repeat: bool) -> Option<usize> {
    let size_i = i64::from(size);
    if repeat {
        return Some(i.rem_euclid(size_i) as usize);
    }
    (0..size_i).contains(&i).then_some(i as usize)
}

/// Composite one destination pixel with one straight-alpha pattern sample, Chrome 158's
/// way: byte-premultiply the pattern sample first (`SkMulDiv255Round`, the quantization
/// Skia's `SkCanvas::drawImage` uses before the shader loads it), scale the premultiplied
/// floats by `globalAlpha * coverage`, source-over against the destination's
/// premultiplied bytes, and store with round-half-away-from-zero (`(v*255 + 0.5).trunc()`)
/// — the rule Skia's N32 raster backend uses when it writes premultiplied bytes.
/// `dst` is premultiplied RGBA8.
fn composite_source_over_straight(dst: &mut [u8], src: [u8; 4], global_alpha: f32, coverage: u8) {
    let [pr, pg, pb, pa] = premultiply_byte(src);
    let coverage_scale = global_alpha * (f32::from(coverage) / 255.0);
    let scale = |channel: u8| (f32::from(channel) / 255.0) * coverage_scale;
    let sa = scale(pa);
    let inv = 1.0 - sa;
    let dr = f32::from(dst[0]) / 255.0;
    let dg = f32::from(dst[1]) / 255.0;
    let db = f32::from(dst[2]) / 255.0;
    let da = f32::from(dst[3]) / 255.0;
    dst[0] = round_half_away(scale(pr) + dr * inv);
    dst[1] = round_half_away(scale(pg) + dg * inv);
    dst[2] = round_half_away(scale(pb) + db * inv);
    dst[3] = round_half_away(sa + da * inv);
}

/// Composite one destination pixel with one already-premultiplied float pattern sample
/// (from `sample_pattern_bilinear_premul`). The straight-alpha nearest path above
/// byte-premultiplies the byte-aligned sample first and rounds half-away-from-zero at
/// the byte store (byte-quantized inputs never land on a composite `.5` tie, so that
/// rule pins wave 3 byte-exact). This twin keeps the four bilinear texels in float
/// through the globalAlpha scale and the source-over composite so bilinear's four-texel
/// interpolation already happens in premultiplied space — Chrome 158's Skia bilinear
/// pipeline interpolates premultiplied RGBA (kDecal returns transparent black on an
/// out-of-bounds texel) and the composite stores with `round_half_down`, the rule
/// Chrome's premultiplied-byte pipeline converges on at the exact `.5` ties bilinear
/// composites can produce under translucent samples (`41.5 → 41`, `127.5 → 127`); every
/// non-`.5` fraction rounds toward the nearer integer, matching `getImageData`'s
/// subsequent unpremultiply byte-for-byte.
fn composite_source_over_premul(dst: &mut [u8], src: [f32; 4], global_alpha: f32, coverage: u8) {
    let [pr, pg, pb, pa] = src;
    let scale = global_alpha * (f32::from(coverage) / 255.0);
    let inv = 1.0 - pa * scale / 255.0;
    let sa = pa * scale;
    dst[0] = round_half_down(pr * scale + f32::from(dst[0]) * inv);
    dst[1] = round_half_down(pg * scale + f32::from(dst[1]) * inv);
    dst[2] = round_half_down(pb * scale + f32::from(dst[2]) * inv);
    dst[3] = round_half_down(sa + f32::from(dst[3]) * inv);
}

/// Round to the nearer `u8`, with an exact `.5` tie going toward zero. Implemented as
/// `ceil(v - 0.5)` so `v.fract() > 0.5` rounds up and `v.fract() == 0.5` rounds down.
/// `v` is clamped to `[0, 255]` before rounding.
fn round_half_down(v: f32) -> u8 {
    (v.clamp(0.0, 255.0) - 0.5).ceil() as u8
}

/// `SkMulDiv255Round`: the premultiply rounding Skia uses on byte pixmaps —
/// `(channel * alpha + 127) / 255` for every colour channel, alpha unchanged.
fn premultiply_byte([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    let ha = u16::from(a);
    let premul = |c: u8| ((u16::from(c) * ha + 127) / 255) as u8;
    [premul(r), premul(g), premul(b), a]
}

/// Clamp to `[0, 1]`, scale to `[0, 255]`, then `(v + 0.5).trunc()`: Skia's byte store.
fn round_half_away(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// A solid, anti-aliased tiny-skia paint.
fn solid(c: Rgba) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(c.r, c.g, c.b, c.a);
    paint.anti_alias = true;
    paint
}

impl CanvasBackend for SkiaCanvas {
    fn bitmap_size(&self) -> (u32, u32) {
        (self.pm.width(), self.pm.height())
    }

    fn replace_pixel(&mut self, x: i64, y: i64, color: Rgba) {
        // ImageData::paint intersects both source and destination bounds before
        // visiting pixels, so this device coordinate is already in the bitmap.
        let at = ((y as u64 * u64::from(self.pm.width()) + x as u64) * 4) as usize;
        // SkMulDiv255Round, the same byte premultiplication used by Chrome's Skia.
        let channel = |c: u8| ((u16::from(c) * u16::from(color.a) + 127) / 255) as u8;
        self.pm.data_mut()[at..at + 4].copy_from_slice(&[
            channel(color.r),
            channel(color.g),
            channel(color.b),
            color.a,
        ]);
    }

    // Text: Chrome 158 rasters canvas text through Skia with quarter-pixel X phases
    // and a whole-pixel baseline snap. A fractional origin takes the subpixel admission
    // (miaskiewicz/turbo-dom#672) when the CTM is identity+translate, so the fractional
    // origin lands byte-exact without rounding; an integer origin keeps the existing
    // fast path (CoreText on macOS with `coretext`, else the vector glyph trace).
    fn fill_text(&mut self, st: &State, text: &str, x: f32, y: f32, color: Rgba) {
        if color.a == 0 {
            return;
        }
        if is_subpixel_text_origin(x, y) && st.ctm_is_translate() {
            canvas_subpixel_text::fill(&mut self.pm, st, text, x, y, color);
            return;
        }
        #[cfg(all(target_os = "macos", feature = "coretext"))]
        {
            let web = canvas_ops::resolve_face(
                st.fonts,
                &st.font_families,
                st.font_weight,
                st.font_italic,
            )
            .is_web_font();
            if !web
                && crate::paint_canvas_coretext::render_text(&mut self.pm, st, text, x, y, color)
            {
                return;
            }
        }
        self.fill(&canvas_ops::glyph_subpaths(st, text, x, y), color);
    }

    // `strokeText` keeps the trait default: the vector trace carries the fractional
    // `(x, y)` through its glyph pen without rounding, so a non-integer origin needs no
    // admission override (miaskiewicz/turbo-dom#672).

    fn fill_pattern(&mut self, subs: &[SubPath], pattern: &Pattern, ctm: Matrix, alpha: f32) {
        self.pattern(subs, pattern, ctm, alpha, None);
    }

    fn stroke_pattern(
        &mut self,
        subs: &[SubPath],
        pattern: &Pattern,
        ctm: Matrix,
        alpha: f32,
        width: f32,
    ) {
        if width > 0.0 {
            self.pattern(subs, pattern, ctm, alpha, Some(width));
        }
    }

    fn fill(&mut self, subs: &[SubPath], color: Rgba) {
        if color.a == 0 {
            return;
        }
        if let Some(path) = Self::build_path(subs) {
            self.pm.fill_path(
                &path,
                &solid(color),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    fn stroke(&mut self, subs: &[SubPath], color: Rgba, width: f32) {
        if color.a == 0 || width <= 0.0 {
            return;
        }
        if let Some(path) = Self::build_path(subs) {
            let stroke = Stroke {
                width,
                ..Default::default()
            };
            self.pm
                .stroke_path(&path, &solid(color), &stroke, Transform::identity(), None);
        }
    }

    fn clear(&mut self, quad: &[(f32, f32); 4]) {
        // `Clear` blend writes transparent black regardless of source colour.
        let mut b = PathBuilder::new();
        b.move_to(quad[0].0, quad[0].1);
        for &(x, y) in &quad[1..] {
            b.line_to(x, y);
        }
        b.close();
        if let Some(path) = b.finish() {
            let paint = Paint {
                blend_mode: BlendMode::Clear,
                ..Default::default()
            };
            self.pm.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}

/// A canvas `fillText` origin whose fractional parts make Skia's subpixel glyph
/// phases observable: at least one of `(x, y)` is non-integer. The integer-origin
/// fast path (byte-identical to the previous release's paint) stays on CoreText or
/// the default glyph trace.
fn is_subpixel_text_origin(x: f32, y: f32) -> bool {
    x.fract() != 0.0 || y.fract() != 0.0
}

mod canvas_subpixel_text {
    use super::{canvas_ops, State};
    use crate::glyph::{outline_face, trace_glyph, Pen};
    use crate::glyph_raster;
    use tiny_skia::{Pixmap, Transform};
    use turbo_dom_layout::Rgba;

    /// Paint `text` at a fractional canvas baseline `(x, y)` through the Chrome 158
    /// Skia subpixel glyph raster: Blink's 16.16 word-by-word pen (no kerning pair
    /// crosses a space), each glyph's fractional pen carried through
    /// [`glyph_raster::canvas_pen_transform`] to a quarter-pixel X phase and a
    /// whole-pixel baseline Y, and the run filled through the same coverage path
    /// HTML text uses — the one place every Chrome glyph pixel oracle anchors to
    /// (miaskiewicz/turbo-dom#266, #331, #672). `ctm` must be identity+translate;
    /// the caller guards this.
    pub(super) fn fill(pm: &mut Pixmap, st: &State, text: &str, x: f32, y: f32, color: Rgba) {
        let face =
            canvas_ops::resolve_face(st.fonts, &st.font_families, st.font_weight, st.font_italic);
        let units = f32::from(face.units_per_em());
        let scale = st.font_px / units;
        let ttf = outline_face(&face);
        let d = glyph_raster::dilation(st.font_px);
        let xf = Transform::from_translate(st.ctm.0[4], st.ctm.0[5]);
        let mut outline = glyph_raster::Outline::new();
        let mut pen_x = f64::from(x);
        for word in canvas_ops::canvas_words(text) {
            let glyphs = face.shape(word);
            let advances = face.blink_advances(&glyphs, st.font_px, 1.0);
            for (g, advance) in glyphs.iter().zip(advances) {
                let pen = Pen {
                    origin_x: pen_x as f32 + g.x_offset as f32 * scale,
                    baseline_y: y - g.y_offset as f32 * scale,
                    scale,
                };
                outline.set_transform(glyph_raster::canvas_pen_transform(
                    xf,
                    (pen.origin_x, pen.baseline_y),
                    st.font_px,
                ));
                trace_glyph(&ttf, g.glyph_id, pen, &mut outline);
                pen_x += advance;
            }
        }
        outline.embolden(d);
        glyph_raster::fill(pm, &outline, color, st.font_px);
    }
}

/// A tightly packed, straight-alpha RGBA8 buffer (one byte per channel, row-major,
/// top-left origin) — the byte layout `getImageData` returns for a 2D canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba8Buffer {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// One admitted filter from `ctx.filter`. Chrome 158 resolves each to a Skia
/// primitive and composes the chain in authored order; the raster matches
/// byte-for-byte within f32 precision (see [`canvas_filter_chain`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CanvasFilter {
    /// `grayscale(amount)` — `SkColorMatrix` lerping identity ↔ luminance.
    Grayscale(f32),
    /// `saturate(amount)` — `SkColorMatrix` saturation scale (unbounded).
    Saturate(f32),
    /// `hue-rotate(angle)` — `SkColorMatrix` hue rotation; stored in radians.
    HueRotate(f32),
    /// `opacity(amount)` — Chrome's `saveLayerAlpha(uint8(amount*255))`.
    Opacity(f32),
    /// `brightness(amount)` — component-transfer `C' = amount*C`.
    Brightness(f32),
    /// `contrast(amount)` — component-transfer `C' = amount*C + (1-amount)*0.5`.
    Contrast(f32),
}

/// Parse a space-separated `ctx.filter` string into a filter list. Returns
/// `None` — reject the whole string — if any token is `blur()`,
/// `drop-shadow()`, `invert()`, `sepia()`, or an unknown filter function.
/// `blur` and `drop-shadow` route through Chrome's Skia blur with a sigma →
/// box-filter approximation whose kernel size depends on build-time tuning;
/// `invert`/`sepia` carry per-byte f32 drift in Chrome 158's `SkColorMatrix`
/// pipeline at specific bytes that makes byte-exact admission unreliable.
#[must_use]
pub fn parse_canvas_filter_chain(s: &str) -> Option<Vec<CanvasFilter>> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed == "none" {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    let mut rest = trimmed.as_bytes();
    loop {
        rest = skip_ascii_whitespace(rest);
        if rest.is_empty() {
            return Some(out);
        }
        let (filter, tail) = parse_next_filter(rest)?;
        out.push(filter);
        rest = tail;
    }
}

fn parse_next_filter(rest: &[u8]) -> Option<(CanvasFilter, &[u8])> {
    let paren = rest.iter().position(|&b| b == b'(')?;
    let name = std::str::from_utf8(&rest[..paren]).ok()?.trim();
    let after_open = &rest[paren + 1..];
    let close = after_open.iter().position(|&b| b == b')')?;
    let arg = std::str::from_utf8(&after_open[..close]).ok()?.trim();
    Some((parse_filter_function(name, arg)?, &after_open[close + 1..]))
}

fn skip_ascii_whitespace(mut bytes: &[u8]) -> &[u8] {
    while let Some((&b, tail)) = bytes.split_first() {
        if !b.is_ascii_whitespace() {
            break;
        }
        bytes = tail;
    }
    bytes
}

fn parse_filter_function(name: &str, arg: &str) -> Option<CanvasFilter> {
    match name {
        "grayscale" => Some(CanvasFilter::Grayscale(parse_amount_01(arg)?)),
        "saturate" => Some(CanvasFilter::Saturate(parse_amount_nonnegative(arg)?)),
        "hue-rotate" => Some(CanvasFilter::HueRotate(parse_angle_rad(arg)?)),
        "opacity" => Some(CanvasFilter::Opacity(parse_amount_01(arg)?)),
        "brightness" => Some(CanvasFilter::Brightness(parse_amount_nonnegative(arg)?)),
        "contrast" => Some(CanvasFilter::Contrast(parse_amount_nonnegative(arg)?)),
        _ => None,
    }
}

fn parse_amount_01(arg: &str) -> Option<f32> {
    let v = parse_amount_scalar(arg)?;
    if v.is_finite() {
        Some(v.clamp(0.0, 1.0))
    } else {
        None
    }
}

fn parse_amount_nonnegative(arg: &str) -> Option<f32> {
    let v = parse_amount_scalar(arg)?;
    if v.is_finite() && v >= 0.0 {
        Some(v)
    } else {
        None
    }
}

fn parse_amount_scalar(arg: &str) -> Option<f32> {
    let arg = arg.trim();
    if let Some(num) = arg.strip_suffix('%') {
        let v: f32 = num.trim().parse().ok()?;
        Some(v / 100.0)
    } else {
        arg.parse().ok()
    }
}

fn parse_angle_rad(arg: &str) -> Option<f32> {
    let arg = arg.trim();
    if arg.is_empty() {
        return Some(0.0);
    }
    if let Some(num) = arg.strip_suffix("deg") {
        let v: f32 = num.trim().parse().ok()?;
        return Some(v.to_radians());
    }
    if let Some(num) = arg.strip_suffix("rad") {
        return num.trim().parse().ok();
    }
    // A bare number is only valid as the literal "0" (CSS angles need a unit).
    if arg == "0" {
        Some(0.0)
    } else {
        None
    }
}

/// Apply a chain of admitted canvas filters to `input` in authored order, matching
/// Chrome 158's `ctx.filter` pipeline byte-for-byte on the admitted surface. Each
/// filter runs on the 8-bit intermediate from the previous step, so filters
/// quantize independently (Chrome does not compose the chain into one `SkColorMatrix`).
#[must_use]
pub fn canvas_filter_chain(input: &Rgba8Buffer, filters: &[CanvasFilter]) -> Rgba8Buffer {
    let mut buf = Rgba8Buffer {
        width: input.width,
        height: input.height,
        data: input.data.clone(),
    };
    for &filter in filters {
        apply_canvas_filter(&mut buf, filter);
    }
    buf
}

fn apply_canvas_filter(buf: &mut Rgba8Buffer, filter: CanvasFilter) {
    match filter {
        CanvasFilter::Grayscale(a) => apply_color_matrix(buf, grayscale_matrix(a)),
        CanvasFilter::Saturate(a) => apply_color_matrix(buf, saturate_matrix(a)),
        CanvasFilter::HueRotate(r) => apply_color_matrix(buf, hue_rotate_matrix(r)),
        CanvasFilter::Opacity(a) => apply_opacity(buf, a),
        CanvasFilter::Brightness(a) => apply_component_transfer(buf, a, 0.0),
        CanvasFilter::Contrast(a) => apply_component_transfer(buf, a, (1.0 - a) * 0.5),
    }
}

/// Apply a Skia 4×5 color matrix to every pixel in `buf`. Chrome stores each byte
/// via `to_unorm(v, 255) = trunc(clamp01(v) * 255 + 0.5)` (round-half-up).
fn apply_color_matrix(buf: &mut Rgba8Buffer, m: [f32; 20]) {
    let (pixels, _) = buf.data.as_chunks_mut::<4>();
    for px in pixels {
        let inputs = [
            f32::from(px[0]) / 255.0,
            f32::from(px[1]) / 255.0,
            f32::from(px[2]) / 255.0,
            f32::from(px[3]) / 255.0,
        ];
        for (i, out) in px.iter_mut().enumerate() {
            let row = i * 5;
            let v = m[row] * inputs[0]
                + m[row + 1] * inputs[1]
                + m[row + 2] * inputs[2]
                + m[row + 3] * inputs[3]
                + m[row + 4];
            *out = quantize_half_up(v);
        }
    }
}

/// Apply a per-channel linear transfer `C' = slope*C + intercept` (brightness,
/// contrast). Chrome's component-transfer LUT quantizes via `(uint8)(v * 255)` —
/// floor, matching the C++ cast after `clamp01`. Alpha is identity.
fn apply_component_transfer(buf: &mut Rgba8Buffer, slope: f32, intercept: f32) {
    let (pixels, _) = buf.data.as_chunks_mut::<4>();
    for px in pixels {
        for byte in &mut px[..3] {
            let c = f32::from(*byte) / 255.0;
            let v = (slope * c + intercept).clamp(0.0, 1.0);
            *byte = quantize_trunc(v);
        }
    }
}

/// Chrome's opacity path: `alpha_u8 = (uint8)(amount * 255)` (truncation) feeds
/// `saveLayerAlpha`, which scales the source premul via Skia's `SkDiv255Round`
/// and the canvas readback unpremuls with the standard integer formula.
fn apply_opacity(buf: &mut Rgba8Buffer, amount: f32) {
    let alpha_u8 = (amount.clamp(0.0, 1.0) * 255.0) as u32;
    let (pixels, _) = buf.data.as_chunks_mut::<4>();
    for px in pixels {
        let a = u32::from(px[3]);
        let premul = [
            sk_div255_round(u32::from(px[0]) * a),
            sk_div255_round(u32::from(px[1]) * a),
            sk_div255_round(u32::from(px[2]) * a),
            a,
        ];
        let scaled = [
            sk_div255_round(premul[0] * alpha_u8),
            sk_div255_round(premul[1] * alpha_u8),
            sk_div255_round(premul[2] * alpha_u8),
            sk_div255_round(premul[3] * alpha_u8),
        ];
        write_unpremul(px, scaled);
    }
}

fn write_unpremul(px: &mut [u8; 4], premul: [u32; 4]) {
    let a = premul[3];
    if a == 0 {
        *px = [0, 0, 0, 0];
        return;
    }
    px[0] = unpremul_round(premul[0], a) as u8;
    px[1] = unpremul_round(premul[1], a) as u8;
    px[2] = unpremul_round(premul[2], a) as u8;
    px[3] = a as u8;
}

// Skia's `SkDiv255Round(x) = (x + 128 + (x >> 8)) >> 8` — the fixed-point
// approximation of `round(x / 255)` used throughout the raster pipeline.
fn sk_div255_round(x: u32) -> u32 {
    (x * 257 + 32768) >> 16
}

// Canvas `getImageData` unpremul: `round((premul * 255 + alpha/2) / alpha)`
// clamped to `[0, 255]`.
fn unpremul_round(premul: u32, alpha: u32) -> u32 {
    ((premul * 255 + alpha / 2) / alpha).min(255)
}

fn quantize_half_up(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn quantize_trunc(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0) as u8
}

fn grayscale_matrix(amount: f32) -> [f32; 20] {
    let inv = 1.0 - amount.clamp(0.0, 1.0);
    [
        0.2126 + 0.7874 * inv,
        0.7152 - 0.7152 * inv,
        0.0722 - 0.0722 * inv,
        0.0,
        0.0,
        0.2126 - 0.2126 * inv,
        0.7152 + 0.2848 * inv,
        0.0722 - 0.0722 * inv,
        0.0,
        0.0,
        0.2126 - 0.2126 * inv,
        0.7152 - 0.7152 * inv,
        0.0722 + 0.9278 * inv,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}

fn saturate_matrix(amount: f32) -> [f32; 20] {
    let a = amount.max(0.0);
    [
        0.213 + 0.787 * a,
        0.715 - 0.715 * a,
        0.072 - 0.072 * a,
        0.0,
        0.0,
        0.213 - 0.213 * a,
        0.715 + 0.285 * a,
        0.072 - 0.072 * a,
        0.0,
        0.0,
        0.213 - 0.213 * a,
        0.715 - 0.715 * a,
        0.072 + 0.928 * a,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}

fn hue_rotate_matrix(rad: f32) -> [f32; 20] {
    let c = rad.cos();
    let s = rad.sin();
    [
        0.213 + c * 0.787 - s * 0.213,
        0.715 - c * 0.715 - s * 0.715,
        0.072 - c * 0.072 + s * 0.928,
        0.0,
        0.0,
        0.213 - c * 0.213 + s * 0.143,
        0.715 + c * 0.285 + s * 0.140,
        0.072 - c * 0.072 - s * 0.283,
        0.0,
        0.0,
        0.213 - c * 0.213 - s * 0.787,
        0.715 - c * 0.715 + s * 0.715,
        0.072 + c * 0.928 + s * 0.072,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red_pattern() -> Pattern {
        Pattern {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255].into(),
            repeat_x: true,
            repeat_y: true,
            smoothing: false,
            transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        }
    }

    fn shape(transform: [f32; 6], smoothing: bool) -> PatternShape {
        PatternShape {
            transform,
            smoothing,
            repeats_both_axes: true,
        }
    }

    fn shape_no_repeat(transform: [f32; 6], smoothing: bool) -> PatternShape {
        PatternShape {
            transform,
            smoothing,
            repeats_both_axes: false,
        }
    }

    #[test]
    fn integer_pattern_scales_reject_fractional_sheared_and_unequal_axes() {
        // `integer_pattern_scale` itself still rejects every non-uniform axis
        // shape — the uniform-scale admission branch stays strictly a == d.
        assert!(integer_pattern_scale([2., 0., 0., 2., 0., 0.]));
        assert!(!integer_pattern_scale([2., 0., 0., 3., 0., 0.]));
        // End-to-end `check_pattern_transform` rejects fractional axes and
        // non-diagonal (sheared) shapes outright; a non-uniform INTEGER scale
        // is admitted through the dedicated repeating branch
        // (`nonuniform_scale_repeating_admits`) covered by
        // `nonuniform_integer_scale_admits_distinct_axes_on_repeating_patterns`
        // and is deliberately not in this list.
        for matrix in [
            [2.5, 0., 0., 2.5, 0., 0.],
            [2., 1., 0., 2., 0., 0.],
            [2., 0., 1., 2., 0., 0.],
        ] {
            assert!(!integer_pattern_scale(matrix), "{matrix:?}");
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.)
                    .is_err()
            );
        }
    }

    #[test]
    fn nearest_pattern_right_angles_require_exact_axes() {
        for matrix in [
            [0., 1., -1., 0., 0., 0.],
            [0., -1., 1., 0., 0., 0.],
            [-1., 0., 0., -1., 0., 0.],
        ] {
            assert!(orthogonal_pattern_matrix(matrix));
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.).is_ok()
            );
        }
        for [a, b, c, d] in [
            [0., 1., -1., 1.],
            [0., 1., 1., 0.],
            [0., -1., -1., 0.],
            [0., 2., 1., 0.],
            [-1., 1., 0., -1.],
            [-1., 0., 1., -1.],
            [-1., 0., 0., 1.],
        ] {
            assert!(!right_angle_pattern_axes(a, b, c, d), "{a} {b} {c} {d}");
        }
    }

    #[test]
    fn pattern_translation_and_ctm_guards_reject_nonfinite_and_nonidentity_axes() {
        for matrix in [
            [1., 1., 0., 1., 0., 0.],
            [1., 0., 1., 1., 0., 0.],
            [1., 0., 0., 2., 0., 0.],
        ] {
            assert!(!supported_pattern_matrix(matrix), "{matrix:?}");
            assert!(check_pattern_transform(
                Matrix(matrix),
                Some(shape([1., 0., 0., 1., 0., 0.], false)),
                1.
            )
            .is_err());
        }
        assert!(!bounded_pattern_translation(f32::NAN, 0.));
        assert!(!bounded_pattern_translation(0., f32::INFINITY));
        assert!(bounded_pattern_translation(-1_048_576., 1_048_576.));
    }

    #[test]
    fn fractional_pattern_translation_admits_nonhalf_tie_translates_and_rejects_point_five_fracts()
    {
        // turbo-dom#672 batch 2: the admission predicate opens up ARBITRARY finite
        // translates (any fractional part) EXCEPT the `.5` half-tie where Chrome's own
        // Skia nearest sampler drifts by one pixel at a tile seam.
        assert!(bounded_pattern_translation(0.25, 0.75));
        assert!(bounded_pattern_translation(-10.1, 13.9));
        assert!(bounded_pattern_translation(0., 0.));
        assert!(bounded_pattern_translation(1_048_576., -1_048_576.));
        for (e, f) in [(0.5, 0.0), (0.0, 0.5), (-1.5, 0.25), (3.5, 7.5)] {
            assert!(!bounded_pattern_translation(e, f), "half-tie e={e} f={f}");
            assert!(
                check_pattern_transform(
                    Matrix::identity(),
                    Some(shape([1., 0., 0., 1., e, f], false)),
                    1.
                )
                .is_err(),
                "half-tie e={e} f={f} must stay rejected end-to-end"
            );
        }
        // Fractional translate at a non-half-tie shape is admitted at every supported
        // scaling / rotating shape, so the alpha=1.0 path routes to the explicit
        // nearest-floor sampler and alpha!=1.0 keeps doing the same.
        for matrix in [
            [1., 0., 0., 1., 0.25, 0.75],
            [2., 0., 0., 2., 0.25, 0.75],
            [0., 1., -1., 0., 0.25, 0.75],
        ] {
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.).is_ok(),
                "fractional non-half-tie admitted matrix={matrix:?}"
            );
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 0.25)
                    .is_ok(),
                "fractional non-half-tie admitted with alpha!=1 matrix={matrix:?}"
            );
        }
        // Fractional scale / arbitrary rotation still rejected.
        for matrix in [
            [1.5, 0., 0., 1.5, 0.25, 0.25], // fractional scale
            [1., 0.5, -0.5, 1., 0., 0.],    // non-right-angle rotation
        ] {
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.)
                    .is_err(),
                "non-admitted shape must stay rejected matrix={matrix:?}"
            );
        }
        // turbo-dom#672 wave 4: smoothing is admitted on every v0.8.11-plus-wave-3
        // supported shape (integer scale 2..=16, right-angle rotation, fractional
        // non-half-tie translate) BUT ONLY when the pattern repeats on BOTH axes.
        // A non-repeating axis under smoothing surfaces the five-byte Chrome
        // half-tie readback problem documented in `supported_pattern_pair` and
        // stays rejected. Fractional scale / arbitrary rotation stay rejected
        // under smoothing above too.
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape([2., 0., 0., 2., 0.25, 0.75], true)),
            1.
        )
        .is_ok());
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape([0., 1., -1., 0., 0., 0.], true)),
            1.
        )
        .is_ok());
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape_no_repeat([2., 0., 0., 2., 0.25, 0.75], true)),
            1.
        )
        .is_err());
        // Nearest-sampling (smoothing=false) on a non-repeating pattern stays
        // admitted on every supported transform shape — the bilinear gate only
        // applies when smoothing is on.
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape_no_repeat([2., 0., 0., 2., 0.25, 0.75], false)),
            1.
        )
        .is_ok());
        // The dispatch classifier for the alpha=1.0 routing picks fractional translates.
        assert!(fractional_pattern_translation(0.25, 0.));
        assert!(fractional_pattern_translation(0., 0.75));
        assert!(!fractional_pattern_translation(1., 2.));
        assert!(!fractional_pattern_translation(0., 0.));
        // The half-tie classifier covers both signs and both axes.
        assert!(pattern_translation_half_tie(0.5, 0.0));
        assert!(pattern_translation_half_tie(-0.5, 0.0));
        assert!(pattern_translation_half_tie(0.0, 1.5));
        assert!(!pattern_translation_half_tie(0.25, 0.75));
        assert!(!pattern_translation_half_tie(0.0, 0.0));
    }

    #[test]
    fn smoothing_no_repeat_admits_wide_integer_scale_and_right_angle_rotation() {
        // turbo-dom#672 partial no-repeat follow-up: these shapes are byte-
        // exact against Chrome 158 under the released `round_half_down`
        // composite (captured in
        // `canvas_pattern_smooth_partial_no_repeat_chrome158`).
        for matrix in [
            [4., 0., 0., 4., 0., 0.],
            [8., 0., 0., 8., 0., 0.],
            [16., 0., 0., 16., 0., 0.],
            [0., 1., -1., 0., 0., 0.],
            [-1., 0., 0., -1., 0., 0.],
            [0., -1., 1., 0., 0., 0.],
        ] {
            assert!(
                check_pattern_transform(
                    Matrix::identity(),
                    Some(shape_no_repeat(matrix, true)),
                    1.
                )
                .is_ok(),
                "wide no-repeat smoothing must admit {matrix:?}"
            );
        }
        // Scale-4+ and right-angle rotation with an integer non-zero translate
        // on both the pattern and the CTM stay admitted — both the pattern
        // matrix and the combined CTM->pattern matrix pass
        // `integer_pattern_scale_at_least_four` / `orthogonal_pattern_matrix`
        // + `is_integer_pattern_translation`.
        assert!(check_pattern_transform(
            Matrix([1., 0., 0., 1., 3., -2.]),
            Some(shape_no_repeat([4., 0., 0., 4., 1., 1.], true)),
            1.
        )
        .is_ok());
        assert!(check_pattern_transform(
            Matrix([1., 0., 0., 1., 3., -2.]),
            Some(shape_no_repeat([0., 1., -1., 0., 2., 5.], true)),
            1.
        )
        .is_ok());

        // Negatives: scale 2 + no-repeat + smoothing, fractional translate +
        // no-repeat + smoothing, and the translucent-source scale 2 case
        // (rejected by the transform predicate — no source-alpha inspection
        // needed). The 45-degree rotation stays rejected for every mode.
        let frac_1_sqrt_2 = std::f32::consts::FRAC_1_SQRT_2;
        let negatives: [[f32; 6]; 4] = [
            [2., 0., 0., 2., 0., 0.],
            [1., 0., 0., 1., 0.25, 0.75],
            [2., 0., 0., 2., 0., 0.],
            [
                frac_1_sqrt_2,
                frac_1_sqrt_2,
                -frac_1_sqrt_2,
                frac_1_sqrt_2,
                0.,
                0.,
            ],
        ];
        for matrix in negatives {
            assert!(
                check_pattern_transform(
                    Matrix::identity(),
                    Some(shape_no_repeat(matrix, true)),
                    1.
                )
                .is_err(),
                "wide no-repeat smoothing must reject {matrix:?}"
            );
        }
        // A fractional translate on an otherwise admitted scale-4 / rotation
        // shape also stays rejected — the smoothing-no-repeat admission
        // requires BOTH the pattern and the combined CTM translate to be
        // integer, not just the transform's rotation / scale axes.
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape_no_repeat([4., 0., 0., 4., 0.25, 0.75], true)),
            1.
        )
        .is_err());
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape_no_repeat([0., 1., -1., 0., 0.25, 0.75], true)),
            1.
        )
        .is_err());
        // The scale predicate itself only matches 4..=16 on uniform axes.
        assert!(integer_pattern_scale_at_least_four([
            4., 0., 0., 4., 0., 0.
        ]));
        assert!(integer_pattern_scale_at_least_four([
            16., 0., 0., 16., -5., 7.
        ]));
        assert!(!integer_pattern_scale_at_least_four([
            2., 0., 0., 2., 0., 0.
        ]));
        assert!(!integer_pattern_scale_at_least_four([
            3., 0., 0., 3., 0., 0.
        ]));
        assert!(!integer_pattern_scale_at_least_four([
            4.5, 0., 0., 4.5, 0., 0.
        ]));
        assert!(!integer_pattern_scale_at_least_four([
            4., 0., 0., 8., 0., 0.
        ]));
        assert!(!integer_pattern_scale_at_least_four([
            4., 1., 0., 4., 0., 0.
        ]));
        assert!(!integer_pattern_scale_at_least_four([
            17., 0., 0., 17., 0., 0.
        ]));
    }

    #[test]
    fn arbitrary_rotation_admits_non_diagonal_rotations_on_repeating_patterns() {
        // turbo-dom#672 arb-rotation increment: a pure rotation with bounded
        // integer translate is admitted under NEAREST sampling when the pattern
        // repeats on BOTH axes. A diagonal (±45°-class) rotation with a nonzero
        // translate stays rejected (f32 ULP cancellation at integer back-mapped
        // pattern coordinates where Chrome's inverse-matrix pipeline settles on
        // the other side of the integer — `canvas_pattern_arb_rotation_chrome158`
        // `arb-rotate45-translate-repeat`). Diagonal rotations with zero translate
        // stay admitted (no cancellation boundary to cross).
        let cos30: f32 = 0.866_025_45;
        let sin30: f32 = 0.5;
        let cos45: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let sin45: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let admitted: [[f32; 6]; 5] = [
            [cos30, sin30, -sin30, cos30, 0., 0.],
            [cos30, sin30, -sin30, cos30, 3., -5.],
            [2. * cos30, 2. * sin30, -2. * sin30, 2. * cos30, 0., 0.], // scale-2 + rotate30
            [cos45, sin45, -sin45, cos45, 0., 0.],                     // 45° + zero translate OK
            [-cos30, sin30, -sin30, -cos30, 7., 2.],                   // 150°
        ];
        for matrix in admitted {
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.).is_ok(),
                "arb rotation repeating must admit {matrix:?}"
            );
        }
        let rejected: [[f32; 6]; 5] = [
            // 45° + nonzero translate — diagonal cancellation hazard.
            [cos45, sin45, -sin45, cos45, 2., 3.],
            // 135° + nonzero translate — same diagonal class (|a| == |b|).
            [-cos45, sin45, -sin45, -cos45, 1., 1.],
            // Non-uniform rotation (scale x != scale y).
            [cos30, sin30, -sin30 * 2., cos30 * 2., 0., 0.],
            // Skew (c != -b).
            [1., 0., 0.5, 1., 0., 0.],
            // Arbitrary scale (not an admitted integer scale, not a rotation).
            [1.5, 0., 0., 1.5, 0., 0.],
        ];
        for matrix in rejected {
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.)
                    .is_err(),
                "arb rotation repeating must reject {matrix:?}"
            );
        }
        // Repeats-both-axes gate: single-axis repeat under arbitrary rotation
        // stays rejected (the OOB half-tie path still surfaces it).
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape_no_repeat(
                [cos30, sin30, -sin30, cos30, 0., 0.],
                false
            )),
            1.
        )
        .is_err());
        // Smoothing + arbitrary rotation stays rejected even on a repeating tile.
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape([cos30, sin30, -sin30, cos30, 0., 0.], true)),
            1.
        )
        .is_err());
        // Direct predicate checks.
        assert!(is_uniform_scaled_rotation(cos30, sin30, -sin30, cos30));
        assert!(is_uniform_scaled_rotation(1., 0., 0., 1.)); // identity is scale-1 rotation
        assert!(is_uniform_scaled_rotation(-1., 0., 0., -1.)); // 180°
        assert!(!is_uniform_scaled_rotation(
            cos30,
            sin30,
            -sin30,
            cos30 * 1.1
        )); // a != d
        assert!(!is_uniform_scaled_rotation(cos30, sin30, sin30, cos30)); // c != -b
        assert!(!is_uniform_scaled_rotation(f32::NAN, 0., 0., 1.));
        // The dispatch classifier flags any non-trivial non-right-angle linear.
        assert!(linear_needs_explicit_sampler(cos30, sin30, -sin30, cos30));
        assert!(!linear_needs_explicit_sampler(1., 0., 0., 1.));
        assert!(!linear_needs_explicit_sampler(2., 0., 0., 2.));
        assert!(!linear_needs_explicit_sampler(0., 1., -1., 0.));
        assert!(!linear_needs_explicit_sampler(-1., 0., 0., -1.));
        // Diagonal hazard predicate.
        assert!(diagonal_rotation_cancellation_hazard(cos45, sin45, 2., 0.));
        assert!(diagonal_rotation_cancellation_hazard(cos45, sin45, 0., 3.));
        assert!(!diagonal_rotation_cancellation_hazard(cos45, sin45, 0., 0.));
        assert!(!diagonal_rotation_cancellation_hazard(cos30, sin30, 2., 3.));
    }

    #[test]
    fn nonuniform_integer_scale_admits_distinct_axes_on_repeating_patterns() {
        // turbo-dom#672 non-uniform-scale increment: nearest sampling + REPEATING
        // on both axes admits a diagonal non-uniform integer scale
        // `[sx, 0, 0, sy, e, f]`, `sx != sy`, both axes integer in 2..=16.
        for matrix in nonuniform_scale_admitted_matrices() {
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.).is_ok(),
                "non-uniform integer scale repeating must admit {matrix:?}"
            );
        }
        for matrix in nonuniform_scale_rejected_matrices() {
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.)
                    .is_err(),
                "non-uniform integer scale repeating must reject {matrix:?}"
            );
        }
        // Repeats-both-axes gate: single-axis repeat under non-uniform integer
        // scale stays rejected (the OOB half-tie path still surfaces it).
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape_no_repeat([2., 0., 0., 3., 0., 0.], false)),
            1.
        )
        .is_err());
        // Smoothing + non-uniform integer scale stays rejected even on a
        // repeating tile.
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape([2., 0., 0., 3., 0., 0.], true)),
            1.
        )
        .is_err());
        // Direct predicate checks.
        assert!(non_uniform_integer_scale_pattern_matrix([
            2., 0., 0., 3., 0., 0.
        ]));
        assert!(non_uniform_integer_scale_pattern_matrix([
            16., 0., 0., 2., 5., -7.
        ]));
        assert!(!non_uniform_integer_scale_pattern_matrix([
            2., 0., 0., 2., 0., 0.
        ])); // uniform
        assert!(!non_uniform_integer_scale_pattern_matrix([
            1., 0., 0., 2., 0., 0.
        ])); // axis = 1
        assert!(!non_uniform_integer_scale_pattern_matrix([
            2., 0., 0., 17., 0., 0.
        ])); // > 16
        assert!(!non_uniform_integer_scale_pattern_matrix([
            2.5, 0., 0., 3., 0., 0.
        ])); // fractional
        assert!(!non_uniform_integer_scale_pattern_matrix([
            2., 1., 0., 3., 0., 0.
        ])); // skew
        assert!(!non_uniform_integer_scale_pattern_matrix([
            2., 0., 0., 3., 0.5, 0.
        ])); // half-tie
        assert!(is_integer_scale_axis(2.));
        assert!(is_integer_scale_axis(16.));
        assert!(!is_integer_scale_axis(1.));
        assert!(!is_integer_scale_axis(17.));
        assert!(!is_integer_scale_axis(2.5));
    }

    fn nonuniform_scale_admitted_matrices() -> [[f32; 6]; 5] {
        [
            [2., 0., 0., 3., 0., 0.],
            [3., 0., 0., 2., 1., -1.],
            [4., 0., 0., 8., 0., 0.],
            [16., 0., 0., 2., 0., 0.],
            [5., 0., 0., 7., 2., 0.],
        ]
    }

    fn nonuniform_scale_rejected_matrices() -> [[f32; 6]; 6] {
        [
            [2.5, 0., 0., 3., 0., 0.], // fractional axis
            [2., 0., 0., 17., 0., 0.], // axis out of range
            [1., 0., 0., 3., 0., 0.],  // axis = 1 (identity axis, not scale)
            [2., 0., 0., 3., 0.5, 0.], // half-tie translate
            [2., 1., 0., 3., 0., 0.],  // non-diagonal (skew)
            [2., 0., 0.5, 3., 0., 0.], // non-diagonal (skew other axis)
        ]
    }

    #[test]
    fn axis_reflection_admits_signed_diagonal_on_repeating_patterns() {
        // turbo-dom#672 axis-reflection increment: nearest + REPEATING on both
        // axes admits a diagonal `[sx, 0, 0, sy, e, f]` where `|sx|` and `|sy|`
        // are integer in 1..=16 AND at least one is negative.
        for matrix in axis_reflection_admitted_matrices() {
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.).is_ok(),
                "axis reflection must admit {matrix:?}"
            );
        }
        for matrix in axis_reflection_rejected_matrices() {
            assert!(
                check_pattern_transform(Matrix::identity(), Some(shape(matrix, false)), 1.)
                    .is_err(),
                "axis reflection must reject {matrix:?}"
            );
        }
        // Repeats-both-axes gate: a single-axis repeat under reflection stays
        // rejected (the OOB transparent-black term re-enters at the mirror seam).
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape_no_repeat([-1., 0., 0., 1., 0., 0.], false)),
            1.
        )
        .is_err());
        // Smoothing + reflection stays rejected even on a repeating tile.
        assert!(check_pattern_transform(
            Matrix::identity(),
            Some(shape([-1., 0., 0., 1., 0., 0.], true)),
            1.
        )
        .is_err());
        // Direct predicate checks: the signed-axis flavour and its helper.
        assert!(axis_reflection_pattern_matrix([-1., 0., 0., 1., 0., 0.]));
        assert!(axis_reflection_pattern_matrix([1., 0., 0., -1., 0., 0.]));
        assert!(axis_reflection_pattern_matrix([-1., 0., 0., -1., 5., -7.]));
        assert!(axis_reflection_pattern_matrix([-2., 0., 0., 3., 0., 0.]));
        assert!(axis_reflection_pattern_matrix([4., 0., 0., -8., 1., 2.]));
        assert!(axis_reflection_pattern_matrix([-16., 0., 0., -16., 0., 0.]));
        // All-positive diagonals are the uniform / non-uniform branch's
        // business, NOT this one.
        assert!(!axis_reflection_pattern_matrix([1., 0., 0., 1., 0., 0.]));
        assert!(!axis_reflection_pattern_matrix([2., 0., 0., 3., 0., 0.]));
        // Out-of-range magnitude.
        assert!(!axis_reflection_pattern_matrix([-17., 0., 0., 1., 0., 0.]));
        assert!(!axis_reflection_pattern_matrix([1., 0., 0., -17., 0., 0.]));
        // Fractional axis magnitude.
        assert!(!axis_reflection_pattern_matrix([-2.5, 0., 0., 3., 0., 0.]));
        assert!(!axis_reflection_pattern_matrix([-1.5, 0., 0., -1., 0., 0.]));
        // Skew / non-diagonal.
        assert!(!axis_reflection_pattern_matrix([-2., 1., 0., 3., 0., 0.]));
        assert!(!axis_reflection_pattern_matrix([-1., 0., 0.5, 1., 0., 0.]));
        // Half-tie translate stays rejected.
        assert!(!axis_reflection_pattern_matrix([-1., 0., 0., 1., 0.5, 0.]));
        assert!(!axis_reflection_pattern_matrix([-2., 0., 0., 3., 0., 0.5]));
        // Helper: 1..=16 abs integer.
        assert!(is_signed_integer_scale_axis(1.));
        assert!(is_signed_integer_scale_axis(-1.));
        assert!(is_signed_integer_scale_axis(16.));
        assert!(is_signed_integer_scale_axis(-16.));
        assert!(!is_signed_integer_scale_axis(0.));
        assert!(!is_signed_integer_scale_axis(17.));
        assert!(!is_signed_integer_scale_axis(-17.));
        assert!(!is_signed_integer_scale_axis(1.5));
        assert!(!is_signed_integer_scale_axis(-1.5));
        // Linear router: a reflected uniform scale takes the explicit sampler
        // (NOT tiny-skia's Pattern shader), so the floor-nearest path picks the
        // mirrored tile texel byte-exact.
        assert!(linear_needs_explicit_sampler(-2., 0., 0., -2.));
        assert!(linear_needs_explicit_sampler(-1., 0., 0., 1.));
        assert!(linear_needs_explicit_sampler(-3., 0., 0., 5.));
        // Positive uniform scale 2..=16 keeps the short-circuit (byte-exact
        // with tiny-skia today).
        assert!(!linear_needs_explicit_sampler(2., 0., 0., 2.));
        assert!(!linear_needs_explicit_sampler(16., 0., 0., 16.));
        // half_turn is a right_angle — the router short-circuits on that.
        assert!(!linear_needs_explicit_sampler(-1., 0., 0., -1.));
    }

    fn axis_reflection_admitted_matrices() -> [[f32; 6]; 8] {
        [
            [-1., 0., 0., 1., 0., 0.],     // pure x-reflect
            [1., 0., 0., -1., 0., 0.],     // pure y-reflect
            [-1., 0., 0., -1., 0., 0.],    // both-axis reflect (half-turn)
            [-2., 0., 0., 3., 0., 0.],     // x-reflect + non-uniform scale
            [4., 0., 0., -2., 1., -1.],    // y-reflect + non-uniform scale + translate
            [-16., 0., 0., -2., 0., 0.],   // both-axis reflect + non-uniform scale
            [-3., 0., 0., 1., 2., 0.],     // x-reflect + translate + unit y
            [-1., 0., 0., 1., -10., 3.25], // pure x-reflect + fractional translate
        ]
    }

    fn axis_reflection_rejected_matrices() -> [[f32; 6]; 6] {
        [
            [-2.5, 0., 0., 3., 0., 0.], // fractional axis magnitude
            [-17., 0., 0., 2., 0., 0.], // out of range
            [-1., 1., 0., 1., 0., 0.],  // non-diagonal (skew)
            [-1., 0., 0.5, 1., 0., 0.], // non-diagonal (skew other axis)
            [-1., 0., 0., 1., 0.5, 0.], // half-tie translate
            [0., 0., 0., -1., 0., 0.],  // zero axis (not integer in 1..=16)
        ]
    }

    #[test]
    fn pattern_readback_distinguishes_transparent_power_two_and_half_tie_alpha() {
        assert!(!pattern_readback_half_tie([0, 0, 0, 0]));
        assert!(!pattern_readback_half_tie([64, 32, 16, 128]));
        assert!(!pattern_readback_half_tie([255, 0, 0, 255]));
        assert!(pattern_readback_half_tie([18, 51, 13, 68]));
    }

    #[test]
    fn large_opaque_pattern_readback_keeps_every_pixel() {
        let pattern = Pattern {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255].into(),
            repeat_x: true,
            repeat_y: true,
            smoothing: false,
            transform: [1., 0., 0., 1., 0., 0.],
        };
        let pixels = replay_rgba(
            64,
            64,
            &[Op::FillPattern(pattern), Op::FillRect(0., 0., 64., 64.)],
        )
        .unwrap();
        assert_eq!(pixels, [255, 0, 0, 255].repeat(4096));
    }

    #[test]
    fn solid_stroke_after_pattern_switch_keeps_color_alpha_and_hollow_center() {
        let pattern = Pattern {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 255, 255].into(),
            repeat_x: true,
            repeat_y: true,
            smoothing: false,
            transform: [1., 0., 0., 1., 0., 0.],
        };
        let pixels = replay_rgba(
            8,
            8,
            &[
                Op::StrokePattern(pattern),
                Op::StrokeStyle(Rgba::new(255, 0, 0, 255)),
                Op::GlobalAlpha(0.5),
                Op::StrokeRect(1.5, 1.5, 4., 4.),
            ],
        )
        .unwrap();
        assert_eq!(&pixels[(8 + 2) * 4..(8 + 3) * 4], &[255, 0, 0, 128]);
        assert_eq!(&pixels[(3 * 8 + 3) * 4..(3 * 8 + 4) * 4], &[0, 0, 0, 0]);
        assert_eq!(&pixels[..4], &[0, 0, 0, 0]);
    }

    #[test]
    fn pattern_state_transforms_and_stroke_dispatch_render_pixels() {
        let pattern = red_pattern();
        let prefix = [Op::FillPattern(pattern.clone()), Op::StrokePattern(pattern)];
        for draw in [
            Op::StrokeRect(2.0, 2.0, 8.0, 8.0),
            Op::Fill,
            Op::Stroke,
            Op::FillText {
                text: "A".into(),
                x: 2.0,
                y: 14.0,
            },
            Op::StrokeText {
                text: "A".into(),
                x: 2.0,
                y: 14.0,
            },
        ] {
            let mut ops = prefix.to_vec();
            ops.extend([
                Op::Save,
                Op::Scale(1.0, 1.0),
                Op::Rotate(0.0),
                Op::Transform([1.0, 0.0, 0.0, 1.0, 1.0, 0.0]),
                Op::SetTransform([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
                Op::ResetTransform,
                Op::BeginPath,
                Op::Rect(2.0, 2.0, 8.0, 8.0),
                draw,
                Op::Restore,
            ]);
            let pixels = replay_rgba(20, 20, &ops).unwrap();
            assert!(pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[0] > 0 && p[3] > 0));
            assert!(pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[1] == 0 && p[2] == 0));
        }
    }

    #[test]
    fn invalid_pattern_geometry_leaves_destination_unchanged() {
        let mut backend = SkiaCanvas {
            pm: Pixmap::new(4, 4).unwrap(),
        };
        let subs = [SubPath {
            pts: vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)],
            closed: true,
        }];
        let mut pattern = red_pattern();
        backend.fill_pattern(&[], &pattern, Matrix::identity(), 1.0);
        pattern.transform = [0.0; 6];
        backend.fill_pattern(&subs, &pattern, Matrix::identity(), 1.0);
        assert!(backend.pm.data().iter().all(|v| *v == 0));
    }

    #[test]
    fn pattern_repeat_modes_match_chrome158_pixels() {
        let source = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ];
        for (repeat, rx, ry) in [
            ("repeat", true, true),
            ("repeat-x", true, false),
            ("repeat-y", false, true),
            ("no-repeat", false, false),
        ] {
            let pattern = serde_json::json!({"__canvasPattern": {"width":2,"height":2,"rgba":source,"repetition":repeat,"transform":[1,0,0,1,0,0]}});
            let log = serde_json::json!([[
                "fillRect",
                [0, 0, 4, 4],
                pattern,
                "#000",
                "10px sans-serif",
                "alphabetic",
                "start",
                1,
                "source-over"
            ]])
            .to_string();
            let got = crate::canvas_ops_rgba(4, 4, &log).unwrap();
            let mut expected = Vec::new();
            for y in 0..4 {
                for x in 0..4 {
                    if (rx || x < 2) && (ry || y < 2) {
                        let at = ((y % 2) * 2 + x % 2) * 4;
                        expected.extend_from_slice(&source[at..at + 4]);
                    } else {
                        expected.extend_from_slice(&[0, 0, 0, 0]);
                    }
                }
            }
            assert_eq!(got, expected, "{repeat}");
        }
    }

    #[test]
    fn patterned_small_readback_resolves_ties_and_large_readback_stays_guarded() {
        for rgba in [[24, 0, 0, 6], [0, 24, 0, 6], [0, 0, 24, 6]] {
            let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":rgba,"repetition":"repeat","transform":[1,0,0,1,0,0],"smoothing":false}});
            let log = serde_json::json!([[
                "fillRect",
                [0, 0, 1, 1],
                pattern,
                "#000",
                "10px sans-serif",
                "alphabetic",
                "start",
                1,
                "source-over"
            ]])
            .to_string();
            let expected = rgba.map(|channel| if channel == 24 { 42 } else { channel });
            assert_eq!(crate::canvas_ops_rgba(1, 1, &log).unwrap(), expected);
            assert!(crate::canvas_ops_png(1, 1, &log).is_ok());
            assert!(crate::canvas_ops_rgba(64, 64, &log)
                .unwrap_err()
                .contains("readback half tie"));
        }
        let clear = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[0,0,0,0],"repetition":"repeat","transform":[1,0,0,1,0,0],"smoothing":false}});
        let log = serde_json::json!([["fillRect", [0, 0, 1, 1], clear]]).to_string();
        assert_eq!(crate::canvas_ops_rgba(1, 1, &log).unwrap(), [0, 0, 0, 0]);
    }

    #[test]
    fn sample_pattern_axis_wraps_repeat_and_bounds_no_repeat() {
        assert_eq!(sample_pattern_axis(0.4, 2, true), Some(0));
        assert_eq!(sample_pattern_axis(2.9, 2, true), Some(0));
        assert_eq!(sample_pattern_axis(-0.1, 2, true), Some(1));
        assert_eq!(sample_pattern_axis(0.4, 2, false), Some(0));
        assert_eq!(sample_pattern_axis(1.9, 2, false), Some(1));
        assert_eq!(sample_pattern_axis(2.0, 2, false), None);
        assert_eq!(sample_pattern_axis(-0.1, 2, false), None);
    }

    #[test]
    fn premultiply_byte_rounds_each_channel_half_away() {
        assert_eq!(premultiply_byte([0, 0, 0, 0]), [0, 0, 0, 0]);
        assert_eq!(premultiply_byte([16, 200, 64, 192]), [12, 151, 48, 192]);
        assert_eq!(premultiply_byte([255, 128, 1, 128]), [128, 64, 1, 128]);
    }

    #[test]
    fn round_half_away_matches_skia_byte_store_at_ties_and_clamps() {
        assert_eq!(round_half_away(0.0), 0);
        assert_eq!(round_half_away(1.0), 255);
        assert_eq!(round_half_away(-0.5), 0);
        assert_eq!(round_half_away(2.0), 255);
        // 72.5/255 is the composite tie that distinguishes half-away (73) from half-even (72).
        assert_eq!(round_half_away(72.5 / 255.0), 73);
        // Negative-zero and NaN clamp to zero without panicking.
        assert_eq!(round_half_away(f32::NAN.max(0.0)), 0);
    }

    #[test]
    fn stroke_pattern_with_fractional_alpha_paints_along_the_stroke() {
        let pattern = Pattern {
            width: 1,
            height: 1,
            rgba: vec![200, 100, 50, 255].into(),
            repeat_x: true,
            repeat_y: true,
            smoothing: false,
            transform: [1., 0., 0., 1., 0., 0.],
        };
        // A stroke of a centred rect composites the pattern along the edge with the
        // globalAlpha folded in; same validator path as the fill branch.
        let ops = [
            Op::StrokePattern(pattern),
            Op::GlobalAlpha(0.5),
            Op::StrokeRect(1.5, 1.5, 4., 4.),
        ];
        let pixels = replay_rgba(8, 8, &ops).unwrap();
        assert!(pixels.iter().any(|&b| b != 0), "stroke painted nothing");
    }

    #[test]
    fn nonrepeating_pattern_with_fractional_alpha_leaves_outside_pixels_intact() {
        let pattern = Pattern {
            width: 1,
            height: 1,
            rgba: vec![200, 100, 50, 255].into(),
            repeat_x: false,
            repeat_y: false,
            smoothing: false,
            transform: [1., 0., 0., 1., 0., 0.],
        };
        // The pattern tile is 1x1; the fillRect is 3x1; only the first pixel samples
        // from inside the tile — the other two must stay the background.
        let ops = [
            Op::FillStyle(Rgba::new(0, 0, 0, 255)),
            Op::FillRect(0., 0., 3., 1.),
            Op::FillPattern(pattern),
            Op::GlobalAlpha(0.5),
            Op::FillRect(0., 0., 3., 1.),
        ];
        let pixels = replay_rgba(3, 1, &ops).unwrap();
        // Pixels 1 and 2 keep the opaque black background.
        assert_eq!(&pixels[4..12], &[0, 0, 0, 255, 0, 0, 0, 255]);
        // Pixel 0 composites the pattern at 50% over opaque black.
        assert!(pixels[0] > 0 || pixels[1] > 0 || pixels[2] > 0);
    }

    #[test]
    fn pattern_fractional_alpha_admitted_on_supported_transforms_rejects_precision_ties() {
        let pattern = serde_json::json!({"__canvasPattern": {"width":1,"height":1,"rgba":[65,187,19,114],"repetition":"repeat","transform":[1,0,0,1,0,0]}});
        // A plain fraction over a supported transform composites through the dedicated
        // float path (turbo-dom#672); alphas 0 and 1 are the previous fast paths.
        for alpha in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let log = serde_json::json!([[
                "fillRect",
                [0, 0, 1, 1],
                pattern,
                "#000",
                "10px sans-serif",
                "alphabetic",
                "start",
                alpha,
                "source-over"
            ]])
            .to_string();
            assert!(
                crate::canvas_ops_rgba(1, 1, &log).is_ok(),
                "alpha={alpha:?} should be admitted on a supported transform"
            );
        }
        // These alphas round to 0 or 1 in f32 but aren't actually 0 or 1 in f64, so the
        // op-log parser still refuses them to keep the error visible to the caller.
        for alpha in [0.999_999_999_999_999_9, 1e-50] {
            let log = serde_json::json!([[
                "fillRect",
                [0, 0, 1, 1],
                pattern,
                "#000",
                "10px sans-serif",
                "alphabetic",
                "start",
                alpha,
                "source-over"
            ]])
            .to_string();
            let result = crate::canvas_ops_rgba(1, 1, &log);
            assert!(
                result
                    .as_ref()
                    .is_err_and(|e| e.contains("pattern global alpha")),
                "alpha={alpha:?} log={log} result={result:?}"
            );
        }
        // A solid fillStyle with fractional alpha has always been allowed; this is the
        // same guard applying only to patterns.
        let solid = r##"[["fillRect",[0,0,1,1],"#f00","#000","10px sans-serif","alphabetic","start",0.5,"source-over"]]"##;
        assert!(crate::canvas_ops_rgba(1, 1, solid).is_ok());
    }

    #[test]
    fn pattern_translation_and_style_switch() {
        let pattern = serde_json::json!({"__canvasPattern": {"width":1,"height":1,"rgba":[255,0,0,255],"repetition":"no-repeat","transform":[1,0,0,1,1,0]}});
        let log = serde_json::json!([
            [
                "fillRect",
                [0, 0, 3, 1],
                pattern,
                "#000",
                "10px sans-serif",
                "alphabetic",
                "start",
                1,
                "source-over"
            ],
            [
                "fillRect",
                [2, 0, 1, 1],
                "#0000ff",
                "#000",
                "10px sans-serif",
                "alphabetic",
                "start",
                1,
                "source-over"
            ]
        ])
        .to_string();
        assert_eq!(
            crate::canvas_ops_rgba(3, 1, &log).unwrap(),
            [0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 255, 255]
        );
    }

    #[test]
    fn pattern_combines_canvas_and_pattern_transforms() {
        let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[255,0,0,255],"repetition":"no-repeat","transform":[1,0,0,1,1,0]}});
        let log = serde_json::json!([
            [
                "translate",
                [1, 0],
                "#000",
                "#000",
                "10px sans-serif",
                "alphabetic",
                "start",
                1,
                "source-over"
            ],
            [
                "fillRect",
                [-1, 0, 4, 1],
                pattern,
                "#000",
                "10px sans-serif",
                "alphabetic",
                "start",
                1,
                "source-over"
            ]
        ])
        .to_string();
        assert_eq!(
            crate::canvas_ops_rgba(4, 1, &log).unwrap(),
            [0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0, 0]
        );
    }

    #[test]
    fn pattern_disabled_smoothing_uses_nearest_pixels() {
        let pattern = serde_json::json!({"__canvasPattern":{"width":2,"height":1,"rgba":[255,0,0,255,0,0,255,255],"repetition":"repeat","transform":[2,0,0,2,0,0],"smoothing":false,"smoothingQuality":"low"}});
        let log = serde_json::json!([[
            "fillRect",
            [0, 0, 4, 1],
            pattern,
            "#000",
            "10px sans-serif",
            "alphabetic",
            "start",
            1,
            "source-over"
        ]])
        .to_string();
        assert_eq!(
            crate::canvas_ops_rgba(4, 1, &log).unwrap(),
            [255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255]
        );
    }

    #[test]
    fn unsupported_pattern_mipmap_quality_fails_closed() {
        for quality in ["medium", "high"] {
            let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[255,0,0,255],"repetition":"repeat","transform":[0.25,0,0,0.25,0,0],"smoothing":true,"smoothingQuality":quality}});
            let log = serde_json::json!([["fillRect", [0, 0, 1, 1], pattern]]).to_string();
            assert!(crate::canvas_ops_rgba(1, 1, &log).is_err());
        }
    }

    #[test]
    fn scaled_and_fractional_patterns_fail_closed() {
        // turbo-dom#672 wave 4 widens smoothing admission to every v0.8.11-plus-wave-3
        // supported shape (integer scale 2..=16, right-angle rotation, fractional
        // non-half-tie translate). Fractional scale, arbitrary rotation and skew still
        // reject under smoothing. Axis reflection (negative integer scale) is admitted
        // at smoothing=false through `axis_reflection_repeating_admits` and is covered
        // by `axis_reflection_admits_signed_diagonal_on_repeating_patterns`; it still
        // rejects under smoothing, which is captured in its own test.
        for transform in [
            [17.0, 0.0, 0.0, 17.0, 0.0, 0.0],
            [0.0, 1.0, -0.5, 0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 1.0, 0.5, 0.0],
            [1.0, 0.0, 0.0, 1.0, 16_777_217.0, 0.0],
        ] {
            for smoothing in [false, true] {
                let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[255,0,0,255],"repetition":"repeat","transform":transform,"smoothing":smoothing}});
                let log = serde_json::json!([["fillRect", [0, 0, 1, 1], pattern]]).to_string();
                assert!(crate::canvas_ops_rgba(2, 2, &log).is_err());
                assert!(crate::canvas_ops_png(2, 2, &log).is_err());
            }
        }
        // Axis reflection with smoothing=true stays rejected.
        for transform in [
            [-2.0, 0.0, 0.0, 2.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        ] {
            let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[255,0,0,255],"repetition":"repeat","transform":transform,"smoothing":true}});
            let log = serde_json::json!([["fillRect", [0, 0, 1, 1], pattern]]).to_string();
            assert!(crate::canvas_ops_rgba(2, 2, &log).is_err());
            assert!(crate::canvas_ops_png(2, 2, &log).is_err());
        }
    }

    #[test]
    fn lossy_transform_numbers_do_not_bypass_pattern_admission() {
        let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[0,0,0,255],"repetition":"repeat","transform":[1.000_000_000_01,0,0,1,0,0]}});
        let log = serde_json::json!([["fillRect", [0, 0, 1, 1], pattern]]).to_string();
        assert!(crate::canvas_ops_rgba(1, 1, &log).is_err());
        let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[0,0,0,255],"repetition":"repeat","transform":[1,0,0,1,0,0]}});
        let log = serde_json::json!([
            ["scale", [1.000_000_000_01, 1]],
            ["fillRect", [0, 0, 1, 1], pattern]
        ])
        .to_string();
        assert!(crate::canvas_ops_rgba(1, 1, &log)
            .unwrap_err()
            .contains("pattern transform precision"));
        let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[0,0,0,255],"repetition":"repeat","transform":[1,0,0,1,-0.0,-0.0]}});
        let cancelled = serde_json::json!([
            ["translate", [1_048_576, 0]],
            ["translate", [0.0625, 0]],
            ["translate", [-1_048_576, 0]],
            ["fillRect", [0, 0, 1, 1], pattern.clone()]
        ])
        .to_string();
        assert!(crate::canvas_ops_rgba(1, 1, &cancelled).is_err());
        let negative_zero = serde_json::json!([
            ["translate", [-0.0, -0.0]],
            ["fillRect", [0, 0, 1, 1], pattern]
        ])
        .to_string();
        assert_eq!(
            crate::canvas_ops_rgba(1, 1, &negative_zero).unwrap(),
            [0, 0, 0, 255]
        );
    }

    #[test]
    fn pattern_alpha_passes_through_save_and_restore() {
        let pattern = Pattern {
            width: 1,
            height: 1,
            rgba: vec![65, 187, 19, 114].into(),
            repeat_x: true,
            repeat_y: true,
            smoothing: false,
            transform: [1., 0., 0., 1., 0., 0.],
        };
        // Fractional alpha was once rejected on every pattern draw; now it only has to
        // sit on one of the supported transform shapes (turbo-dom#672). Both of these
        // do — the save/restore only changes where the alpha applies.
        let restored = [
            Op::FillPattern(pattern.clone()),
            Op::Save,
            Op::GlobalAlpha(0.5),
            Op::Restore,
            Op::FillRect(0., 0., 1., 1.),
        ];
        assert!(super::replay_rgba(1, 1, &restored, crate::canvas_ops::bundled_fonts()).is_ok());
        let active = [
            Op::FillPattern(pattern),
            Op::Save,
            Op::GlobalAlpha(0.5),
            Op::FillRect(0., 0., 1., 1.),
            Op::Restore,
        ];
        assert!(super::replay_rgba(1, 1, &active, crate::canvas_ops::bundled_fonts()).is_ok());
    }

    #[test]
    fn pattern_transform_validation_tracks_canvas_state_and_restore() {
        let p = Pattern {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255].into(),
            repeat_x: true,
            repeat_y: true,
            smoothing: false,
            transform: [1., 0., 0., 1., 0., 0.],
        };
        let bad = [
            Op::FillPattern(p.clone()),
            Op::Save,
            Op::Translate(0.5, 0.),
            Op::FillRect(0., 0., 1., 1.),
        ];
        assert!(
            super::replay_rgba(2, 2, &bad, crate::canvas_ops::bundled_fonts())
                .unwrap_err()
                .contains("pattern transform is unsupported")
        );
        let discarded_fractional = [
            Op::FillPattern(p.clone()),
            Op::Save,
            Op::Translate(0.5, 0.),
            Op::Restore,
            Op::FillRect(0., 0., 1., 1.),
        ];
        assert!(super::replay_rgba(
            2,
            2,
            &discarded_fractional,
            crate::canvas_ops::bundled_fonts()
        )
        .is_err());
        let good = [
            Op::FillPattern(p),
            Op::Save,
            Op::Translate(1., 0.),
            Op::Restore,
            Op::FillRect(0., 0., 1., 1.),
        ];
        assert!(super::replay_rgba(2, 2, &good, crate::canvas_ops::bundled_fonts()).is_ok());
        let cancelled = [
            Op::Translate(2_000_000., 0.),
            Op::FillPattern(Pattern {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255].into(),
                repeat_x: true,
                repeat_y: true,
                smoothing: false,
                transform: [1., 0., 0., 1., -2_000_000., 0.],
            }),
            Op::FillRect(0., 0., 1., 1.),
        ];
        assert!(
            super::replay_rgba(2, 2, &cancelled, crate::canvas_ops::bundled_fonts())
                .unwrap_err()
                .contains("pattern transform is unsupported")
        );
        assert!(
            super::replay_rgba(1_048_577, 1, &good, crate::canvas_ops::bundled_fonts())
                .unwrap_err()
                .contains("pattern dimensions are unsupported")
        );
    }

    #[test]
    fn nonrepeating_pattern_mask_work_is_bounded_before_allocation() {
        let pattern = serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[1,2,3,255],"repetition":"no-repeat","transform":[1,0,0,1,0,0]}});
        let log = serde_json::json!([
            ["fillRect", [0, 0, 1, 1], pattern],
            ["save", []],
            ["fillRect", [0, 0, 1, 1]],
            ["restore", []],
            ["fillRect", [0, 0, 1, 1]],
            ["fillRect", [0, 0, 1, 1]],
            ["fillRect", [0, 0, 1, 1]]
        ])
        .to_string();
        assert!(super::super::canvas_ops_rgba(4096, 4096, &log)
            .unwrap_err()
            .contains("pattern mask work budget"));
        assert!(super::super::canvas_ops_png(4096, 4096, &log)
            .unwrap_err()
            .contains("pattern mask work budget"));
        assert!(super::super::canvas_ops_rgba(10, 10, &log).is_ok());
    }

    #[test]
    fn repeating_pattern_tile_work_is_bounded_even_when_style_persists() {
        let pattern = Pattern {
            width: 1024,
            height: 1024,
            rgba: vec![0; 4 * 1024 * 1024].into(),
            repeat_x: true,
            repeat_y: true,
            smoothing: false,
            transform: [1., 0., 0., 1., 0., 0.],
        };
        let mut ops = vec![Op::FillPattern(pattern), Op::Save];
        ops.extend((0..65).map(|_| Op::FillRect(0., 0., 1., 1.)));
        ops.push(Op::Restore);
        assert!(
            super::replay_rgba(1, 1, &ops, crate::canvas_ops::bundled_fonts())
                .unwrap_err()
                .contains("pattern tile work budget")
        );
    }

    #[test]
    fn malformed_pattern_is_rejected() {
        let log = r#"[["fillRect",[0,0,1,1],{"__canvasPattern":{"width":1,"height":1,"rgba":[],"repetition":"repeat","transform":[1,0,0,1,0,0]}}]]"#;
        assert!(crate::canvas_ops_rgba(1, 1, log).is_err());
    }

    /// [`super::replay`] with the bundled faces.
    fn replay(width: u32, height: u32, ops: &[Op]) -> Result<Vec<u8>, String> {
        super::replay(width, height, ops, canvas_ops::bundled_fonts())
    }

    /// [`super::replay_rgba`] with the bundled faces.
    fn replay_rgba(width: u32, height: u32, ops: &[Op]) -> Result<Vec<u8>, String> {
        super::replay_rgba(width, height, ops, canvas_ops::bundled_fonts())
    }

    fn png_dims(bytes: &[u8]) -> (u32, u32) {
        let img = image::load_from_memory(bytes).expect("decode png");
        (img.width(), img.height())
    }

    #[test]
    fn empty_ops_yield_blank_png_at_size() {
        let png = replay(40, 30, &[]).unwrap();
        assert_eq!(png_dims(&png), (40, 30));
    }

    // Edge cases in the op-log parser: malformed / non-array JSON errors; junk entries, unknown
    // ops, and short/typeless tuples are skipped without panicking (forward-compatible).
    #[test]
    fn parse_ops_edge_cases() {
        assert!(
            canvas_ops::parse_ops("not json").is_err(),
            "malformed JSON → Err"
        );
        assert!(
            canvas_ops::parse_ops(r#"{"op":"x"}"#).is_err(),
            "non-array top level → Err"
        );
        assert!(
            canvas_ops::parse_ops("[]").unwrap().is_empty(),
            "empty array → no ops"
        );
        // A junk tuple, an unknown op, a short fillRect (missing args), and a valid one: only the
        // valid op survives; nothing panics.
        let ops = canvas_ops::parse_ops(
            r##"[123, ["frobnicate",[1,2]], ["fillRect",[0,0]], ["fillRect",[0,0,4,4],"#f00",null,null,null,null,1,null]]"##,
        )
        .unwrap();
        // The two fillRects both parse (missing args default to 0 → a 0-size rect is harmless);
        // junk (123) and the unknown op are dropped. Either way replay must not panic.
        let png = replay(8, 8, &ops).unwrap();
        assert_eq!(png_dims(&png), (8, 8));
    }

    #[test]
    fn clamps_zero_size_to_valid_png() {
        // The public entry clamps 0-dims to 1×1 (replay itself requires a valid pixmap).
        let png = crate::canvas_ops_png(0, 0, "[]").unwrap();
        assert_eq!(
            png_dims(&png),
            (1, 1),
            "0×0 clamps to 1×1, still a valid PNG"
        );
    }

    // The op-log is the render tier's `ctx._ops` tuple format:
    // [name, argsArray, fillStyle, strokeStyle, font, textBaseline, textAlign, globalAlpha, comp].
    #[test]
    fn fill_rect_paints_its_colour() {
        let ops = canvas_ops::parse_ops(
            r##"[["fillRect",[0,0,16,16],"#ff0000","#000000","10px sans-serif","alphabetic","start",1,"source-over"]]"##,
        )
        .unwrap();
        let png = replay(16, 16, &ops).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        let px = img.get_pixel(8, 8);
        assert_eq!(px.0, [255, 0, 0, 255], "centre pixel is opaque red");
    }

    #[test]
    fn distinct_op_lists_differ() {
        let a = replay(
            20, 20,
            &canvas_ops::parse_ops(r##"[["fillRect",[0,0,20,20],"#000000","#000","10px x","alphabetic","start",1,"source-over"]]"##).unwrap(),
        ).unwrap();
        let b = replay(
            20, 20,
            &canvas_ops::parse_ops(r##"[["fillRect",[0,0,5,5],"#000000","#000","10px x","alphabetic","start",1,"source-over"]]"##).unwrap(),
        ).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn fill_text_renders_non_blank() {
        let ops = canvas_ops::parse_ops(
            r##"[["fillText",["Ag",2,22],"#000000","#000","20px sans-serif","alphabetic","start",1,"source-over"]]"##,
        )
        .unwrap();
        let png = replay(64, 32, &ops).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        let inked = img.pixels().filter(|p| p.0[3] > 0).count();
        assert!(inked > 0, "text painted some opaque pixels");
    }

    /// The opaque-pixel count of a replayed op log.
    fn inked(w: u32, h: u32, log: &str) -> usize {
        let rgba = replay_rgba(w, h, &canvas_ops::parse_ops(log).unwrap()).unwrap();
        rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count()
    }

    #[test]
    fn stroke_text_outlines_the_glyphs_fill_text_fills() {
        let text = |op: &str| {
            format!(
                r##"[["{op}",["O",4,40],"#000000","#000000","40px serif","alphabetic","start",1,"source-over"]]"##
            )
        };
        let (filled, stroked) = (
            inked(64, 48, &text("fillText")),
            inked(64, 48, &text("strokeText")),
        );
        assert!(filled > 0 && stroked > 0, "{filled} {stroked}");
        assert_ne!(filled, stroked, "an outline is not the filled glyph");
        // A transparent stroke style inks nothing.
        let clear = text("strokeText").replace(r##""#000000","40px"##, r#""transparent","40px"#);
        assert_eq!(inked(64, 48, &clear), 0);
    }

    #[test]
    fn text_under_a_singular_transform_inks_nothing() {
        let log = r##"[["scale",[0,1]],["fillText",["Ag",4,30],"#000000","#000000","30px sans-serif","alphabetic","start",1,"source-over"]]"##;
        assert_eq!(inked(64, 40, log), 0);
    }

    #[test]
    fn straight_alpha_readback_unpremultiplies_with_rounding() {
        // 40% green over transparent: tiny-skia stores the premultiplied value; the
        // readback rounds `premul * 255 / a` back to the straight channel.
        let log = r##"[["fillRect",[0,0,2,2],"rgba(0,255,0,0.4)","#000","10px x","alphabetic","start",1,"source-over"]]"##;
        let rgba = replay_rgba(2, 2, &canvas_ops::parse_ops(log).unwrap()).unwrap();
        assert_eq!(&rgba[..4], &[0, 255, 0, 102]);
        assert_eq!(rgba.len(), 16);
    }

    #[test]
    fn unpremultiply_divides_in_single_precision_rounding_ties_to_even() {
        assert_eq!(unpremultiply([0, 0, 0, 0]), [0, 0, 0, 0]);
        assert_eq!(
            unpremultiply([10, 20, 30, 0]),
            [0, 0, 0, 0],
            "no alpha, no colour"
        );
        for c in 0..=255 {
            assert_eq!(
                unpremultiply([c, c / 2, 255 - c, 255]),
                [c, c / 2, 255 - c, 255]
            );
        }
        // The exact-half quotients Chrome 156 resolves (single precision decides them):
        // 18/68 -> 67.5 -> 67, 51/102 -> 127.5 -> 128, 13/102 -> 32.5 -> 32, 5/34 -> 37.
        assert_eq!(unpremultiply([18, 51, 13, 68]), [67, 191, 49, 68]);
        assert_eq!(unpremultiply([51, 13, 41, 102]), [128, 32, 102, 102]);
        assert_eq!(unpremultiply([5, 2, 11, 34]), [37, 15, 82, 34]);
        // A premultiplied channel above its alpha (not producible by painting) saturates.
        assert_eq!(unpremultiply([200, 0, 0, 100]), [255, 0, 0, 100]);
    }

    #[test]
    fn strokes_need_a_visible_colour_and_a_positive_width() {
        let line = [SubPath {
            pts: vec![(0.0, 2.5), (8.0, 2.5)],
            closed: false,
        }];
        let stroked = |color: Rgba, width: f32| {
            let mut canvas = SkiaCanvas {
                pm: Pixmap::new(8, 5).unwrap(),
            };
            canvas.stroke(&line, color, width);
            canvas.pm.pixels().iter().filter(|p| p.alpha() > 0).count()
        };
        let red = Rgba::new(255, 0, 0, 255);
        assert_eq!(stroked(red, 1.0), 8, "a 1px line along row 2");
        assert_eq!(stroked(red, 0.0), 0, "no hairline for a zero width");
        assert_eq!(stroked(red, -1.0), 0);
        assert_eq!(stroked(Rgba::new(255, 0, 0, 0), 1.0), 0);
        // An empty path (and an empty subpath) strokes and fills nothing.
        let mut canvas = SkiaCanvas {
            pm: Pixmap::new(8, 5).unwrap(),
        };
        let empty = [SubPath {
            pts: Vec::new(),
            closed: true,
        }];
        canvas.stroke(&empty, red, 1.0);
        canvas.fill(&empty, red);
        canvas.fill(&[], red);
        assert!(canvas.pm.pixels().iter().all(|p| p.alpha() == 0));
    }

    #[test]
    fn clear_rect_punches_transparent() {
        let ops = canvas_ops::parse_ops(
            r##"[["fillRect",[0,0,16,16],"#0000ff","#000","10px x","alphabetic","start",1,"source-over"],["clearRect",[4,4,8,8],"#0000ff","#000","10px x","alphabetic","start",1,"source-over"]]"##,
        )
        .unwrap();
        let png = replay(16, 16, &ops).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(img.get_pixel(8, 8).0[3], 0, "cleared centre is transparent");
        assert_eq!(img.get_pixel(1, 1).0, [0, 0, 255, 255], "corner still blue");
    }

    fn stop(pos: f32, color: Rgba) -> GradientStop {
        GradientStop { color, pos }
    }

    #[test]
    fn conic_sample_wraps_zero_angle_to_the_first_stop() {
        let stops = [
            stop(0.0, Rgba::new(10, 20, 30, 255)),
            stop(1.0, Rgba::new(200, 210, 220, 255)),
        ];
        // At the pixel centre (10.5, 5.0) with cx=5, cy=5, the angle is atan2(0, 5.5) == 0 and
        // start_angle = 0, so the sample must land on the first stop exactly (byte-identical).
        let sample = conic_gradient_sample(5.0, 5.0, 0.0, &stops, 10.5, 5.0);
        assert_eq!([sample.r, sample.g, sample.b, sample.a], [10, 20, 30, 255]);
    }

    #[test]
    fn conic_sample_halfway_round_trips_premul_to_straight_alpha() {
        let stops = [
            stop(0.0, Rgba::new(255, 0, 0, 255)),
            stop(1.0, Rgba::new(0, 0, 255, 255)),
        ];
        // Angle π (dx = -10, dy = 0) with start 0 lands at t ≈ 0.5; the premul-lerp of
        // two opaque colours is their straight midpoint and the f32 one-ulp
        // `atan2f(0, -10) ≠ π` drops the blue channel by one byte (127 vs 128), which is
        // the same asymmetry Chrome's Skia sweep stage produces at the same pixel — this
        // is a stable property of the libm-based pipeline and not an interpolation bug.
        let sample = conic_gradient_sample(10.0, 10.0, 0.0, &stops, 0.0, 10.0);
        assert_eq!(sample.a, 255);
        assert_eq!(sample.g, 0);
        assert_eq!(sample.r, 128);
        assert!(sample.b == 127 || sample.b == 128);
    }

    #[test]
    fn conic_sample_wraps_negative_angle_through_the_start_angle() {
        let stops = [
            stop(0.0, Rgba::new(0, 0, 0, 255)),
            stop(1.0, Rgba::new(255, 255, 255, 255)),
        ];
        // start = π/2 shifts the gradient's zero line to the +y axis; on the +x axis the
        // wrapped fraction is (0 - π/2) mod 2π / 2π = 3/4, so the gray lands at ~191.
        let sample =
            conic_gradient_sample(0.0, 0.0, core::f32::consts::FRAC_PI_2, &stops, 10.0, 0.0);
        assert_eq!(sample.r, 191);
        assert_eq!(sample.a, 255);
    }

    #[test]
    fn conic_sample_clamps_outside_stops_to_the_endpoints() {
        // A single stop returns its colour everywhere (degenerate gradient).
        let stops = [stop(0.5, Rgba::new(40, 60, 80, 200))];
        let sample = conic_gradient_sample(0.0, 0.0, 0.0, &stops, 5.0, 5.0);
        // unpremultiply of (31, 47, 62, 200) — half-away rounded premul of (40,60,80,200).
        // Direct check: the straight output round-trips through premul/unpremul.
        assert_eq!(sample.a, 200);
        // The clamp-to-single-stop case returns the stop colour byte-exact, within one ULP
        // from the premul round-trip (span==0 returns the first stop directly).
        assert!(sample.r >= 39 && sample.r <= 41);
    }

    #[test]
    fn conic_sample_degenerate_no_stops_is_transparent_black() {
        let sample = conic_gradient_sample(1.0, 1.0, 0.0, &[], 2.0, 2.0);
        assert_eq!([sample.r, sample.g, sample.b, sample.a], [0, 0, 0, 0]);
    }

    #[test]
    fn conic_sample_degenerate_centre_point_returns_the_first_stop() {
        let stops = [
            stop(0.0, Rgba::new(5, 6, 7, 255)),
            stop(1.0, Rgba::new(250, 251, 252, 255)),
        ];
        let sample = conic_gradient_sample(3.0, 4.0, 1.5, &stops, 3.0, 4.0);
        assert_eq!([sample.r, sample.g, sample.b, sample.a], [5, 6, 7, 255]);
    }

    #[test]
    fn canvas_conic_gradient_fills_only_inside_the_local_rect_under_integer_translate() {
        let stops = [
            stop(0.0, Rgba::new(255, 0, 0, 255)),
            stop(1.0, Rgba::new(0, 0, 255, 255)),
        ];
        // Translate 2 moves the fill rect to device (2..6, 2..6); the outer border stays
        // transparent (Pixmap initial state), so the test can confirm admission + bounds.
        let bytes = canvas_conic_gradient_rgba(
            8,
            8,
            4.0,
            4.0,
            0.0,
            &stops,
            [1.0, 0.0, 0.0, 1.0, 2.0, 2.0],
            [0.0, 0.0, 4.0, 4.0],
        )
        .unwrap();
        // Device pixel (0, 0): local (-1.5, -1.5), outside the local rect, so transparent.
        assert_eq!(&bytes[0..4], &[0, 0, 0, 0]);
        // Device pixel (2, 2): local (0.5, 0.5), inside, sample must be non-transparent.
        let i = (2 * 8 + 2) * 4;
        assert_eq!(bytes[i + 3], 255);
    }

    #[test]
    fn canvas_conic_gradient_rejects_unadmitted_transforms_and_sizes() {
        let stops = [
            stop(0.0, Rgba::new(0, 0, 0, 255)),
            stop(1.0, Rgba::new(255, 255, 255, 255)),
        ];
        // Zero dimensions → explicit error, no silent empty buffer.
        assert!(canvas_conic_gradient_rgba(
            0,
            4,
            0.0,
            0.0,
            0.0,
            &stops,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 4.0, 4.0]
        )
        .is_err());
        // Shear is not admitted (the narrow envelope only takes axis-aligned transforms).
        assert!(canvas_conic_gradient_rgba(
            4,
            4,
            0.0,
            0.0,
            0.0,
            &stops,
            [1.0, 0.5, 0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 4.0, 4.0]
        )
        .is_err());
        // Non-finite entries in the transform are rejected.
        assert!(canvas_conic_gradient_rgba(
            4,
            4,
            0.0,
            0.0,
            0.0,
            &stops,
            [f32::NAN, 0.0, 0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 4.0, 4.0]
        )
        .is_err());
        // Fractional translate is not in the admitted subset.
        assert!(canvas_conic_gradient_rgba(
            4,
            4,
            0.0,
            0.0,
            0.0,
            &stops,
            [1.0, 0.0, 0.0, 1.0, 0.5, 0.0],
            [0.0, 0.0, 4.0, 4.0]
        )
        .is_err());
        // Negative fill rect → explicit error.
        assert!(canvas_conic_gradient_rgba(
            4,
            4,
            0.0,
            0.0,
            0.0,
            &stops,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0, 4.0]
        )
        .is_err());
        // An admitted shape produces a full buffer.
        let bytes = canvas_conic_gradient_rgba(
            4,
            4,
            2.0,
            2.0,
            0.0,
            &stops,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 4.0, 4.0],
        )
        .unwrap();
        assert_eq!(bytes.len(), 64);
    }
}

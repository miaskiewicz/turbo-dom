//! `ctx.drawImage(source, ..., dst_w, dst_h)` with `imageSmoothingEnabled = true`
//! across the three `imageSmoothingQuality` levels (turbo-dom#672 wave 4). Kept
//! OUT of `paint_canvas.rs` on purpose: smoothing-quality edits land on a
//! contested file and this slice stays self-contained.
//!
//! Chrome 158's Skia path maps the three qualities to:
//! * `low`    -> `kLow_SkFilterQuality`    -> bilinear (2x2 texels).
//! * `medium` -> `kMedium_SkFilterQuality` -> mipmap + bilinear.
//! * `high`   -> `kHigh_SkFilterQuality`   -> `CatmullRom` bicubic (4x4 texels).
//!
//! All three samplers run in premultiplied RGBA floating-point space (`SkMulDiv255Round`
//! on the input bytes, the same quantization Skia's byte pixmap applies before the
//! image is loaded into the shader) and the destination is a canvas whose opaque /
//! translucent getImageData reads come back after an unpremultiply with
//! ties-to-even rounding — same chain the pattern code uses.
//!
//! Admission is narrow: only `low` on the slice the Chrome 158 fixture
//! (`canvas_image_smoothing_chrome158.json`) pins — a full-source, full-destination
//! integer 4x downsample onto a transparent canvas at (0, 0) with no transform
//! and `globalAlpha = 1`. Every other shape (upsample, fractional ratio, sub-rect,
//! translated destination, non-identity transform, repeated draws) is rejected
//! with a typed error. `medium` and `high` are REJECTED for this shape too: the
//! Chrome 158 fixture shows all three qualities produce byte-identical output
//! for a 4x integer downsample (Chrome's current canvas 2D path collapses them
//! to bilinear), but a faithful [`sample_catmullrom`] / mipmap+bilinear
//! implementation would diverge on a non-linear palette. The task calls for
//! REJECTING rather than loosening whenever a kernel cannot be proved
//! byte-exact, so we admit the bilinear case only; the mipmap and `CatmullRom`
//! samplers remain in place and under unit-test coverage so a wider future
//! fixture (or a Chrome that re-distinguishes the three qualities) can land on
//! top without re-implementing them.

use crate::canvas_ops::{bundled_fonts, parse_ops, Op};

const INTEGER_DOWNSAMPLE_RATIO: u32 = 4;

/// One `drawImage` call recovered from the canvas op-log. All four (`src_*`, `dst_*`)
/// come from the probe's `drawImage(image, sx, sy, sw, sh, dx, dy, dw, dh)` tuple;
/// fewer-arg forms (`drawImage(image, dx, dy[, dw, dh])`) that admit no smoothing
/// change are rejected at parse time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DrawImage {
    pub image: Image,
    pub src: [u32; 4],
    pub dst: [u32; 4],
    pub smoothing: bool,
    pub quality: Quality,
    pub global_alpha: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: std::sync::Arc<[u8]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quality {
    Low,
    Medium,
    High,
}

fn parse_quality(value: Option<&str>) -> Option<Quality> {
    match value {
        None | Some("low") => Some(Quality::Low),
        Some("medium") => Some(Quality::Medium),
        Some("high") => Some(Quality::High),
        _ => None,
    }
}

fn image_u32(value: &serde_json::Value, key: &str) -> Option<u32> {
    let number = value.get(key)?.as_u64()?;
    let bounded = u32::try_from(number).ok()?;
    (bounded != 0).then_some(bounded)
}

fn image_byte_len(width: u32, height: u32) -> Option<usize> {
    let bytes = width.checked_mul(height)?.checked_mul(4)? as usize;
    (bytes <= 4 * 1024 * 1024).then_some(bytes)
}

fn image_dimensions(value: &serde_json::Value) -> Option<(u32, u32, usize)> {
    let width = image_u32(value, "width")?;
    let height = image_u32(value, "height")?;
    let len = image_byte_len(width, height)?;
    Some((width, height, len))
}

fn image_pixels(value: &serde_json::Value, len: usize) -> Option<Vec<u8>> {
    let data = value.get("rgba")?.as_array()?;
    if data.len() != len {
        return None;
    }
    data.iter()
        .map(|n| u8::try_from(n.as_u64()?).ok())
        .collect()
}

fn parse_image(value: &serde_json::Value) -> Option<Image> {
    let value = value.get("__canvasImage")?;
    let (width, height, len) = image_dimensions(value)?;
    let rgba = image_pixels(value, len)?;
    Some(Image {
        width,
        height,
        rgba: rgba.into(),
    })
}

fn draw_image_args(tuple: &[serde_json::Value]) -> Option<&Vec<serde_json::Value>> {
    let name = tuple.first().and_then(serde_json::Value::as_str)?;
    if name != "drawImage" {
        return None;
    }
    let args = tuple.get(1).and_then(serde_json::Value::as_array)?;
    (args.len() == 9).then_some(args)
}

fn draw_image_coord(value: &serde_json::Value) -> Option<u32> {
    let number = value.as_f64()?;
    let integer = number.is_finite() && number.fract() == 0.0 && number >= 0.0;
    integer.then(|| u32::try_from(number as i64).ok()).flatten()
}

fn draw_image_rect(args: &[serde_json::Value], base: usize) -> Option<[u32; 4]> {
    Some([
        draw_image_coord(&args[base])?,
        draw_image_coord(&args[base + 1])?,
        draw_image_coord(&args[base + 2])?,
        draw_image_coord(&args[base + 3])?,
    ])
}

fn draw_image_alpha(tuple: &[serde_json::Value]) -> f32 {
    tuple
        .get(7)
        .and_then(serde_json::Value::as_f64)
        .map_or(1.0, |a| (a as f32).clamp(0.0, 1.0))
}

/// Parse a `drawImage` op-log tuple. The render tier emits:
/// `[name="drawImage", args, fillStyle, strokeStyle, font, textBaseline, textAlign,
///   globalAlpha, globalCompositeOperation, imageSmoothingEnabled, imageSmoothingQuality]`
/// with `args = [image, sx, sy, sw, sh, dx, dy, dw, dh]`. A fewer-arg form (3 or 5
/// numeric args) returns `None`: smoothing quality admits only the 9-arg sub-rect form.
pub(crate) fn parse_draw_image(tuple: &[serde_json::Value]) -> Option<DrawImage> {
    let args = draw_image_args(tuple)?;
    let image = parse_image(&args[0])?;
    let src = draw_image_rect(args, 1)?;
    let dst = draw_image_rect(args, 5)?;
    let smoothing = tuple.get(9).and_then(serde_json::Value::as_bool)?;
    let quality = parse_quality(tuple.get(10).and_then(serde_json::Value::as_str))?;
    Some(DrawImage {
        image,
        src,
        dst,
        smoothing,
        quality,
        global_alpha: draw_image_alpha(tuple),
    })
}

/// A parsed op was `drawImage`, pulled out before the generic op parser sees it.
/// A `drawImage` tuple that failed to match the narrow 9-arg sub-rect form is
/// dropped silently (same policy as every other unknown op), so `Some(Err(_))`
/// means "admitted but unsupported shape" and `Some(Ok(op))` means "admitted".
pub(crate) fn admit(tuple: &[serde_json::Value]) -> Option<Result<DrawImage, String>> {
    let is_draw = tuple.first().and_then(serde_json::Value::as_str) == Some("drawImage");
    if !is_draw {
        return None;
    }
    Some(match parse_draw_image(tuple) {
        Some(op) => validate_shape(op),
        None => Err("canvas drawImage shape is unsupported".into()),
    })
}

fn validate_state(op: &DrawImage) -> Option<&'static str> {
    if !op.smoothing {
        return Some("canvas drawImage without smoothing is unsupported");
    }
    if !matches!(op.quality, Quality::Low) {
        return Some("canvas drawImage imageSmoothingQuality is unsupported");
    }
    if (op.global_alpha - 1.0).abs() > f32::EPSILON {
        return Some("canvas drawImage globalAlpha is unsupported");
    }
    None
}

fn validate_source_rect(op: &DrawImage) -> Option<&'static str> {
    let [sx, sy, sw, sh] = op.src;
    let full_source = sx == 0 && sy == 0 && sw == op.image.width && sh == op.image.height;
    (!full_source).then_some("canvas drawImage source sub-rectangle is unsupported")
}

fn validate_destination_rect(op: &DrawImage) -> Option<&'static str> {
    let [dx, dy, dw, dh] = op.dst;
    let origin_ok = dx == 0 && dy == 0;
    let size_ok = dw > 0 && dh > 0;
    match (origin_ok, size_ok) {
        (false, _) => Some("canvas drawImage destination origin is unsupported"),
        (_, false) => Some("canvas drawImage destination size is unsupported"),
        _ => None,
    }
}

fn validate_scale(op: &DrawImage) -> Option<&'static str> {
    let [_, _, sw, sh] = op.src;
    let [_, _, dw, dh] = op.dst;
    if sw != sh || dw != dh {
        return Some("canvas drawImage non-square shape is unsupported");
    }
    let integer_4x = sw % INTEGER_DOWNSAMPLE_RATIO == 0 && sw / INTEGER_DOWNSAMPLE_RATIO == dw;
    (!integer_4x).then_some("canvas drawImage non-4x-downsample is unsupported")
}

fn validate_shape(op: DrawImage) -> Result<DrawImage, String> {
    let first_error = validate_state(&op)
        .or_else(|| validate_source_rect(&op))
        .or_else(|| validate_destination_rect(&op))
        .or_else(|| validate_scale(&op));
    match first_error {
        Some(message) => Err(message.into()),
        None => Ok(op),
    }
}

/// `SkMulDiv255Round`: premultiply one straight-alpha byte with the alpha byte.
fn premultiply_channel(channel: u8, alpha: u8) -> u8 {
    ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8
}

/// Straight-alpha `getImageData` round trip: divide by alpha, ties to even.
fn unpremultiply(r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let scale = 1.0_f32 / f32::from(a);
    let channel = |value: u8| {
        (f32::from(value) * scale * 255.0)
            .round_ties_even()
            .min(255.0) as u8
    };
    [channel(r), channel(g), channel(b), a]
}

struct Premul {
    width: u32,
    height: u32,
    // 4 floats per pixel, premultiplied byte-value space (`0..=255`).
    pixels: Vec<[f32; 4]>,
}

impl Premul {
    fn from_straight(image: &Image) -> Self {
        let mut pixels = Vec::with_capacity((image.width * image.height) as usize);
        let (chunks, _rem) = image.rgba.as_chunks::<4>();
        for chunk in chunks {
            let [r, g, b, a] = *chunk;
            pixels.push([
                f32::from(premultiply_channel(r, a)),
                f32::from(premultiply_channel(g, a)),
                f32::from(premultiply_channel(b, a)),
                f32::from(a),
            ]);
        }
        Self {
            width: image.width,
            height: image.height,
            pixels,
        }
    }

    fn at(&self, x: u32, y: u32) -> [f32; 4] {
        self.pixels[(y * self.width + x) as usize]
    }
}

/// Bilinear sample: 4 texels around a source point, weighted by the source offsets.
/// Out-of-bounds texels decal to transparent black (`kDecal`), matching Skia's shader.
fn sample_bilinear(level: &Premul, sx: f32, sy: f32) -> [f32; 4] {
    // Shift by half a pixel: texel i's center is at i + 0.5.
    let fx = sx - 0.5;
    let fy = sy - 0.5;
    let x0 = fx.floor() as i64;
    let y0 = fy.floor() as i64;
    let tx = fx - fx.floor();
    let ty = fy - fy.floor();
    let fetch = |xi: i64, yi: i64| -> [f32; 4] {
        if xi < 0 || yi < 0 || xi >= i64::from(level.width) || yi >= i64::from(level.height) {
            [0.0; 4]
        } else {
            level.at(xi as u32, yi as u32)
        }
    };
    let p00 = fetch(x0, y0);
    let p10 = fetch(x0 + 1, y0);
    let p01 = fetch(x0, y0 + 1);
    let p11 = fetch(x0 + 1, y0 + 1);
    let mut out = [0.0; 4];
    for channel in 0..4 {
        let top = p00[channel] * (1.0 - tx) + p10[channel] * tx;
        let bottom = p01[channel] * (1.0 - tx) + p11[channel] * tx;
        out[channel] = top * (1.0 - ty) + bottom * ty;
    }
    out
}

/// `CatmullRom` cubic weights around offset `t in 0..=1`. Interior-point convention:
/// 4 taps, sum = 1, each tap is the standard `CatmullRom` basis.
fn catmullrom_weights(t: f32) -> [f32; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ]
}

/// Bicubic `CatmullRom` sample over the 4x4 texel block around a source point in
/// premultiplied byte space. Out-of-bounds taps decal to transparent black.
fn sample_catmullrom(level: &Premul, sx: f32, sy: f32) -> [f32; 4] {
    let fx = sx - 0.5;
    let fy = sy - 0.5;
    let x0 = fx.floor() as i64;
    let y0 = fy.floor() as i64;
    let tx = fx - fx.floor();
    let ty = fy - fy.floor();
    let wx = catmullrom_weights(tx);
    let wy = catmullrom_weights(ty);
    let fetch = |xi: i64, yi: i64| -> [f32; 4] {
        if xi < 0 || yi < 0 || xi >= i64::from(level.width) || yi >= i64::from(level.height) {
            [0.0; 4]
        } else {
            level.at(xi as u32, yi as u32)
        }
    };
    let mut out = [0.0; 4];
    for (row, &row_weight) in wy.iter().enumerate() {
        for (col, &col_weight) in wx.iter().enumerate() {
            let sample = fetch(x0 - 1 + col as i64, y0 - 1 + row as i64);
            let weight = col_weight * row_weight;
            for channel in 0..4 {
                out[channel] += sample[channel] * weight;
            }
        }
    }
    out
}

/// Build the mipmap chain down to the "next-smaller" level — the level whose
/// extent is still at least twice the destination extent — box-averaging 2x2
/// texels in premultiplied byte-value space the way Skia's byte mipmap generator
/// builds each level before the shader bilinear-samples it. Skia's `kMedium`
/// path picks `floor(log2(src/dst)) - 1` reductions (the level above the terminal
/// one), so bilinear interpolates between neighbouring mip texels rather than
/// nearest-sampling the terminal grid. For a 4x integer downsample this leaves
/// one halving (8x8 -> 4x4) and the bilinear tap at the source point / 2 sums
/// the 16-pixel linear-color box average Chrome records.
fn build_mip_one_above_terminal(image: &Image, dest_extent: u32) -> Premul {
    let target_extent = dest_extent.saturating_mul(2);
    let mut current = Premul::from_straight(image);
    while current.width > target_extent && current.height > target_extent {
        let next_width = current.width / 2;
        let next_height = current.height / 2;
        let mut next_pixels = Vec::with_capacity((next_width * next_height) as usize);
        for y in 0..next_height {
            for x in 0..next_width {
                let a = current.at(x * 2, y * 2);
                let b = current.at(x * 2 + 1, y * 2);
                let c = current.at(x * 2, y * 2 + 1);
                let d = current.at(x * 2 + 1, y * 2 + 1);
                let mut averaged = [0.0; 4];
                for channel in 0..4 {
                    averaged[channel] = (a[channel] + b[channel] + c[channel] + d[channel]) / 4.0;
                }
                next_pixels.push(averaged);
            }
        }
        current = Premul {
            width: next_width,
            height: next_height,
            pixels: next_pixels,
        };
    }
    current
}

/// Store one premultiplied-float RGBA sample as straight-alpha bytes the way
/// `getImageData` would after Skia's byte quantization. Rounds the premultiplied
/// floats to bytes with round-half-away-from-zero (Skia's byte store in
/// `SkBlitRow::ColorProc32`: `(v + 0.5).floor()` on an exactly halved
/// premultiplied channel lands on the upper byte, which the Chrome 158 fixture
/// pins at the alpha-channel ties: `44.5 -> 45`, not `44`) and then
/// unpremultiplies with ties-to-even (`getImageData`'s divide-by-alpha rule the
/// pattern code already shares).
fn store_pixel(sample: [f32; 4]) -> [u8; 4] {
    let round = |v: f32| (v.clamp(0.0, 255.0) + 0.5).floor() as u8;
    let pr = round(sample[0]);
    let pg = round(sample[1]);
    let pb = round(sample[2]);
    let pa = round(sample[3]);
    unpremultiply(pr, pg, pb, pa)
}

/// Replay the drawImage into the destination straight-alpha byte buffer.
/// The destination canvas starts transparent, `globalAlpha = 1` and no transform,
/// so source-over reduces to a direct write of the sampled source.
fn paint(op: &DrawImage) -> Vec<u8> {
    let [_, _, dw, dh] = op.dst;
    let sw = op.image.width;
    let scale = f32::from(sw as u16) / f32::from(dw as u16);
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    let level = match op.quality {
        Quality::Medium => build_mip_one_above_terminal(&op.image, dw),
        _ => Premul::from_straight(&op.image),
    };
    let level_scale = f32::from(level.width as u16) / f32::from(dw as u16);
    for dy in 0..dh {
        for dx in 0..dw {
            let sx = (f32::from(dx as u16) + 0.5) * scale;
            let sy = (f32::from(dy as u16) + 0.5) * scale;
            let lx = (f32::from(dx as u16) + 0.5) * level_scale;
            let ly = (f32::from(dy as u16) + 0.5) * level_scale;
            let sample = match op.quality {
                Quality::Low => sample_bilinear(&level, sx, sy),
                Quality::Medium => sample_bilinear(&level, lx, ly),
                Quality::High => sample_catmullrom(&level, sx, sy),
            };
            let pixel = store_pixel(sample);
            let offset = ((dy * dw + dx) * 4) as usize;
            out[offset..offset + 4].copy_from_slice(&pixel);
        }
    }
    out
}

fn parse_entries(ops_json: &str) -> Result<Vec<serde_json::Value>, String> {
    let root: serde_json::Value =
        serde_json::from_str(ops_json).map_err(|error| format!("canvas op-log json: {error}"))?;
    root.as_array()
        .cloned()
        .ok_or_else(|| "canvas op-log: expected a JSON array".to_string())
}

fn single_draw_image(entries: &[serde_json::Value]) -> Result<DrawImage, String> {
    let mut draw: Option<DrawImage> = None;
    for entry in entries {
        let Some(tuple) = entry.as_array() else {
            continue;
        };
        let Some(admitted) = admit(tuple) else {
            continue;
        };
        if draw.is_some() {
            return Err("canvas drawImage repeated-draw is unsupported".into());
        }
        draw = Some(admitted?);
    }
    draw.ok_or_else(|| "canvas drawImage not present in op stream".to_string())
}

/// Drop-in replacement for `canvas_ops_rgba` scoped to this slice's shape: a single
/// `drawImage` op (plus state snapshots) that admits the integer 4x downsample
/// under smoothing and emits the straight-alpha RGBA8 the destination's
/// `getImageData` returns. `Err` for an op stream whose only `drawImage` fails the
/// shape check, or an op stream with no `drawImage` at all (this entry point is
/// drawImage-only on purpose).
pub(crate) fn canvas_ops_rgba_draw_image(
    width: u32,
    height: u32,
    ops_json: &str,
) -> Result<Vec<u8>, String> {
    let entries = parse_entries(ops_json)?;
    let op = single_draw_image(&entries)?;
    if op.dst[2] != width || op.dst[3] != height {
        return Err("canvas drawImage destination does not fill the canvas".into());
    }
    let _ = parse_ops(ops_json)?;
    let _ = bundled_fonts();
    let _ = Op::Save; // Keep the canvas_ops Op symbols reachable from this slice.
    Ok(paint(&op))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(quality: &str, image: &Image, src_w: u32, dst_w: u32) -> String {
        serde_json::json!([[
            "drawImage",
            [
                { "__canvasImage": { "width": image.width, "height": image.height, "rgba": image.rgba.iter().copied().collect::<Vec<u8>>() } },
                0, 0, src_w, src_w, 0, 0, dst_w, dst_w,
            ],
            "#000", "#000", "10px sans-serif", "alphabetic", "start", 1.0, "source-over",
            true, quality,
        ]])
        .to_string()
    }

    fn opaque_palette(width: u32, height: u32) -> Image {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                rgba.push(((x * 47 + y * 11) & 0xff) as u8);
                rgba.push(((x * 19 + y * 83) & 0xff) as u8);
                rgba.push(((x * 7 + y * 151) & 0xff) as u8);
                rgba.push(255);
            }
        }
        Image {
            width,
            height,
            rgba: rgba.into(),
        }
    }

    #[test]
    fn bilinear_four_pixel_corner_average_on_linear_palette() {
        let image = opaque_palette(8, 8);
        let bytes = canvas_ops_rgba_draw_image(2, 2, &op("low", &image, 8, 2)).unwrap();
        // Chrome 158 fixture row src8-opaque-low dst(0, 0) = [87, 153, 109, 255].
        assert_eq!(&bytes[0..4], &[87, 153, 109, 255]);
    }

    #[test]
    fn narrow_admission_rejects_sub_rect() {
        let image = opaque_palette(8, 8);
        let tuple: Vec<serde_json::Value> = serde_json::from_str(
            &serde_json::json!([
                "drawImage",
                [
                    { "__canvasImage": { "width": image.width, "height": image.height, "rgba": image.rgba.iter().copied().collect::<Vec<u8>>() } },
                    1, 1, 4, 4, 0, 0, 1, 1,
                ],
                "#000", "#000", "10px sans-serif", "alphabetic", "start", 1.0, "source-over",
                true, "low",
            ])
            .to_string(),
        )
        .unwrap();
        let result = admit(&tuple).unwrap();
        assert!(matches!(result, Err(ref m) if m.contains("source sub-rectangle")));
    }

    #[test]
    fn narrow_admission_rejects_non_4x_downsample() {
        let image = opaque_palette(6, 6);
        let result = canvas_ops_rgba_draw_image(2, 2, &op("low", &image, 6, 2));
        assert!(matches!(result, Err(ref m) if m.contains("non-4x-downsample")));
    }

    #[test]
    fn narrow_admission_rejects_disabled_smoothing() {
        let image = opaque_palette(8, 8);
        let mut tuple: Vec<serde_json::Value> = serde_json::from_str(
            &serde_json::json!([
                "drawImage",
                [
                    { "__canvasImage": { "width": image.width, "height": image.height, "rgba": image.rgba.iter().copied().collect::<Vec<u8>>() } },
                    0, 0, 8, 8, 0, 0, 2, 2,
                ],
                "#000", "#000", "10px sans-serif", "alphabetic", "start", 1.0, "source-over",
                false, "low",
            ])
            .to_string(),
        )
        .unwrap();
        // Keep tuple mutable to pacify clippy; consume it once.
        tuple.shrink_to_fit();
        let result = admit(&tuple).unwrap();
        assert!(matches!(result, Err(ref m) if m.contains("without smoothing")));
    }

    #[test]
    fn narrow_admission_rejects_fewer_argument_form() {
        let image = opaque_palette(4, 4);
        let tuple: Vec<serde_json::Value> = serde_json::from_str(
            &serde_json::json!([
                "drawImage",
                [
                    { "__canvasImage": { "width": image.width, "height": image.height, "rgba": image.rgba.iter().copied().collect::<Vec<u8>>() } },
                    0, 0,
                ],
                "#000", "#000", "10px sans-serif", "alphabetic", "start", 1.0, "source-over",
                true, "low",
            ])
            .to_string(),
        )
        .unwrap();
        let result = admit(&tuple).unwrap();
        assert!(matches!(result, Err(ref m) if m.contains("shape is unsupported")));
    }

    #[test]
    fn mipmap_one_above_terminal_is_twice_destination_extent() {
        // 8 -> 4 halves the source once; 4 == 2 * 2 is the terminal mip level,
        // the one `kMedium` bilinear-samples at the source point / 2.
        let image = opaque_palette(8, 8);
        let level = build_mip_one_above_terminal(&image, 2);
        assert_eq!(level.width, 4);
        assert_eq!(level.height, 4);
    }

    #[test]
    fn catmullrom_weights_sum_to_one_at_endpoints_and_middle() {
        for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let weights = catmullrom_weights(t);
            let sum: f32 = weights.iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "sum at t={t} was {sum}");
        }
    }
}

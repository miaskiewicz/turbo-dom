//! Animated WebP container decode (turbo-dom#673, animated WebP slice).
//!
//! Parses a RIFF / `WEBP` / `VP8X` / `ANIM` / `ANMF`… container per WebP
//! Container §4.1 and returns per-frame RGBA composited onto a persistent
//! canvas, matching the pixels Chrome 158's WebCodecs `ImageDecoder` emits
//! for each frame. The VP8 / VP8L sub-chunk pixel decode is delegated to
//! the `image` crate's WebP codec — same single-frame path the still WebP
//! decode would use — by wrapping each ANMF's sub-chunks in a minimal
//! RIFF / WEBP container and calling `image::load_from_memory_with_format`.
//!
//! Compositing follows WebP Container §4.1 and libwebp's
//! `anim_decode.c::BlendPixelNonPremult` straight-alpha source-over
//! (integer `(1 << 24) / blend_alpha` reciprocal, matching Chrome 158 byte
//! for byte on the fixtures). Per-frame disposal is applied AFTER the
//! frame's output is recorded and BEFORE the next frame's draw: the just-
//! drawn subframe's rect is cleared to the `ANIM` background colour. The
//! canvas starts filled with the `ANIM` background colour (its stored
//! BGRA order mapped to RGBA here).
//!
//! The module exposes only data + decode; it never touches V8, so it is
//! usable from the host side (turbo-surf's image pipeline) without
//! entering an isolate.
use image::ImageFormat;

/// Minimum length of a WebP file that has animation chunks: 12-byte RIFF /
/// WEBP header + 8 + 10 (`VP8X`) + 8 + 6 (`ANIM`) + at least one ANMF.
const MIN_ANIMATED_LEN: usize = 12 + 18 + 14 + 24;

/// Upper bound on a decoded animation's uncompressed canvas pixels across
/// every frame. 16 M RGBA pixels ~= 64 MiB per frame; 64 frames max at that
/// size. Shields embedders from an adversarial RIFF with billions of frames.
const PIXEL_BUDGET: u64 = 1 << 26;

/// WebP ANMF blending method (§4.1 frame flags bit 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebpBlend {
    /// Bit value 0: alpha-blend the frame over the current canvas.
    AlphaBlend,
    /// Bit value 1: overwrite the canvas with the frame's straight-alpha pixels.
    NoBlend,
}

/// WebP ANMF disposal method (§4.1 frame flags bit 0).
///
/// Applied AFTER the frame's composited output is recorded and BEFORE the
/// next frame draws — the just-drawn subframe's rect is cleared to the
/// `ANIM` background colour under `DisposeToBackground`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebpDispose {
    /// Bit value 0: keep the canvas intact between frames.
    None,
    /// Bit value 1: clear this frame's rect to the `ANIM` background colour.
    DisposeToBackground,
}

/// One frame of an animated WebP, composited onto the running canvas.
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(PartialEq, Eq))]
pub struct WebpFrame {
    /// Subframe x-offset into the canvas (even, per WebP spec §4.1).
    pub x_offset: u32,
    /// Subframe y-offset into the canvas (even, per WebP spec §4.1).
    pub y_offset: u32,
    /// Subframe width in pixels.
    pub width: u32,
    /// Subframe height in pixels.
    pub height: u32,
    /// Frame display duration in milliseconds (ANMF duration field).
    pub duration_ms: u32,
    /// Alpha-blend vs no-blend (ANMF flags bit 1).
    pub blend: WebpBlend,
    /// Keep vs dispose-to-background (ANMF flags bit 0).
    pub disposal: WebpDispose,
    /// Composited canvas RGBA at this frame — `canvas_width * canvas_height * 4`
    /// straight-alpha bytes (not premultiplied).
    pub rgba: Vec<u8>,
}

/// Decoded animated WebP: canvas metadata plus per-frame composited output.
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(PartialEq, Eq))]
pub struct AnimatedWebpFrames {
    /// Canvas width in pixels (from the `VP8X` chunk).
    pub canvas_width: u32,
    /// Canvas height in pixels (from the `VP8X` chunk).
    pub canvas_height: u32,
    /// Raw `ANIM.loop_count` (0 = play forever; otherwise the number of plays).
    pub loop_count: u16,
    /// `ANIM.bgcolor` expressed as straight RGBA (its wire order is BGRA).
    pub bgcolor: [u8; 4],
    /// One entry per ANMF chunk, in ANMF order.
    pub frames: Vec<WebpFrame>,
}

/// Errors returned by [`decode_animated_webp`]. The variants are broad so
/// embedders can log the family without pulling in a dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebpError {
    /// Missing the RIFF / WEBP header or the file is shorter than possible.
    NotWebp,
    /// RIFF layout refers past the end of the buffer or chunks overlap.
    Truncated,
    /// `VP8X` is missing, malformed, or does not set the animation flag.
    NotAnimated,
    /// `ANIM` is missing or shorter than its 6 byte body.
    MissingAnim,
    /// No `ANMF` chunks or an ANMF whose rect would fall outside the canvas.
    BadFrame,
    /// A sub-image chunk (`VP8 ` / `VP8L` / `ALPH`) was missing or unreadable.
    MissingSubImage,
    /// The `image` crate rejected a sub-image's bytes.
    SubImageDecode,
    /// Decoded canvas would exceed the pixel budget.
    TooLarge,
}

/// Decode an animated WebP container into its canvas metadata + per-frame
/// composited RGBA. Still WebP files (no `VP8X` animation flag) return
/// [`WebpError::NotAnimated`] — callers go through the still decode instead.
pub fn decode_animated_webp(bytes: &[u8]) -> Result<AnimatedWebpFrames, WebpError> {
    // A valid RIFF/WEBP container that is just too short to carry the animation
    // chunks is still a WebP (so a VP8L-only still returns NotAnimated, not
    // NotWebp). Only the magic-byte check gates NotWebp.
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WEBP") {
        return Err(WebpError::NotWebp);
    }
    if bytes.len() < MIN_ANIMATED_LEN {
        return Err(WebpError::NotAnimated);
    }

    let mut canvas_width = 0u32;
    let mut canvas_height = 0u32;
    let mut saw_vp8x = false;
    let mut has_animation = false;
    let mut loop_count = 0u16;
    let mut bgcolor_rgba = [0u8; 4];
    let mut saw_anim = false;
    let mut anmf_payloads: Vec<&[u8]> = Vec::new();

    let mut at = 12usize;
    while at < bytes.len() {
        let header = bytes.get(at..at + 8).ok_or(WebpError::Truncated)?;
        let fourcc = &header[..4];
        let size = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
        let body_end = at
            .checked_add(8)
            .and_then(|n| n.checked_add(size))
            .ok_or(WebpError::Truncated)?;
        let body = bytes.get(at + 8..body_end).ok_or(WebpError::Truncated)?;

        if fourcc == b"VP8X" {
            // §4.1: VP8X body is 10 bytes: flags (1) + reserved (3) +
            // canvas width-1 (3, LE) + canvas height-1 (3, LE).
            if body.len() < 10 {
                return Err(WebpError::NotAnimated);
            }
            let flags = body[0];
            has_animation = flags & 0b0000_0010 != 0;
            canvas_width = read_u24_le(body, 4) + 1;
            canvas_height = read_u24_le(body, 7) + 1;
            saw_vp8x = true;
        } else if fourcc == b"ANIM" {
            // §4.1: ANIM body is 6 bytes: 4 bytes BGRA bgcolor + 2 bytes LE loop count.
            if body.len() < 6 {
                return Err(WebpError::MissingAnim);
            }
            bgcolor_rgba = [body[2], body[1], body[0], body[3]];
            loop_count = u16::from_le_bytes(body[4..6].try_into().unwrap());
            saw_anim = true;
        } else if fourcc == b"ANMF" {
            // §4.1: ANMF body is 16-byte header + optional ALPH + VP8/VP8L sub-image.
            if body.len() < 16 {
                return Err(WebpError::BadFrame);
            }
            anmf_payloads.push(body);
        }

        // RIFF chunks are padded to an even length on the wire (§3).
        at = body_end.checked_add(size & 1).ok_or(WebpError::Truncated)?;
    }

    if !saw_vp8x || !has_animation {
        return Err(WebpError::NotAnimated);
    }
    if !saw_anim {
        return Err(WebpError::MissingAnim);
    }
    if anmf_payloads.is_empty() {
        return Err(WebpError::BadFrame);
    }

    let canvas_pixels = u64::from(canvas_width) * u64::from(canvas_height);
    let frame_count = anmf_payloads.len() as u64;
    if canvas_pixels == 0
        || canvas_pixels
            .checked_mul(frame_count)
            .is_none_or(|total| total > PIXEL_BUDGET)
    {
        return Err(WebpError::TooLarge);
    }

    let canvas_w = canvas_width as usize;
    let canvas_h = canvas_height as usize;
    let mut canvas = vec![0u8; canvas_w * canvas_h * 4];
    for pixel in canvas.chunks_exact_mut(4) {
        pixel.copy_from_slice(&bgcolor_rgba);
    }

    let mut frames = Vec::with_capacity(anmf_payloads.len());
    for body in anmf_payloads {
        let frame = parse_anmf(body, canvas_width, canvas_height)?;
        draw_frame(&mut canvas, canvas_w, canvas_h, &frame)?;
        let snapshot = canvas.clone();
        if matches!(frame.disposal_decoded, WebpDispose::DisposeToBackground) {
            clear_rect(&mut canvas, canvas_w, &frame, bgcolor_rgba);
        }
        frames.push(WebpFrame {
            x_offset: frame.x_offset,
            y_offset: frame.y_offset,
            width: frame.width,
            height: frame.height,
            duration_ms: frame.duration_ms,
            blend: frame.blend_decoded,
            disposal: frame.disposal_decoded,
            rgba: snapshot,
        });
    }

    Ok(AnimatedWebpFrames {
        canvas_width,
        canvas_height,
        loop_count,
        bgcolor: bgcolor_rgba,
        frames,
    })
}

// A parsed ANMF chunk ready to composite.
struct ParsedFrame<'a> {
    x_offset: u32,
    y_offset: u32,
    width: u32,
    height: u32,
    duration_ms: u32,
    blend_decoded: WebpBlend,
    disposal_decoded: WebpDispose,
    sub_image: &'a [u8],
}

fn parse_anmf(body: &[u8], canvas_w: u32, canvas_h: u32) -> Result<ParsedFrame<'_>, WebpError> {
    let x_offset = read_u24_le(body, 0) * 2;
    let y_offset = read_u24_le(body, 3) * 2;
    let width = read_u24_le(body, 6) + 1;
    let height = read_u24_le(body, 9) + 1;
    let duration_ms = read_u24_le(body, 12);
    let flags = body[15];
    let disposal_decoded = if flags & 1 == 0 {
        WebpDispose::None
    } else {
        WebpDispose::DisposeToBackground
    };
    let blend_decoded = if flags & 0b10 == 0 {
        WebpBlend::AlphaBlend
    } else {
        WebpBlend::NoBlend
    };

    if x_offset.checked_add(width).is_none_or(|end| end > canvas_w)
        || y_offset
            .checked_add(height)
            .is_none_or(|end| end > canvas_h)
    {
        return Err(WebpError::BadFrame);
    }

    let sub_image = body.get(16..).ok_or(WebpError::MissingSubImage)?;
    if sub_image.len() < 8 {
        return Err(WebpError::MissingSubImage);
    }

    Ok(ParsedFrame {
        x_offset,
        y_offset,
        width,
        height,
        duration_ms,
        blend_decoded,
        disposal_decoded,
        sub_image,
    })
}

// Decode a frame's sub-image bytes via the `image` crate and composite it
// onto the running canvas.
fn draw_frame(
    canvas: &mut [u8],
    canvas_w: usize,
    canvas_h: usize,
    frame: &ParsedFrame<'_>,
) -> Result<(), WebpError> {
    let rgba = decode_subimage(frame.sub_image, frame.width, frame.height)?;
    assert_eq!(
        rgba.len(),
        (frame.width as usize) * (frame.height as usize) * 4
    );

    let x0 = frame.x_offset as usize;
    let y0 = frame.y_offset as usize;
    let fw = frame.width as usize;
    let fh = frame.height as usize;
    assert!(
        x0 + fw <= canvas_w && y0 + fh <= canvas_h,
        "parse_anmf must bounds-check"
    );

    for row in 0..fh {
        let cy = y0 + row;
        let frame_row_start = row * fw * 4;
        let canvas_row_start = (cy * canvas_w + x0) * 4;
        for col in 0..fw {
            let s = &rgba[frame_row_start + col * 4..frame_row_start + col * 4 + 4];
            let src: [u8; 4] = s.try_into().unwrap();
            let d_pos = canvas_row_start + col * 4;
            let dst: [u8; 4] = canvas[d_pos..d_pos + 4].try_into().unwrap();
            let out = match frame.blend_decoded {
                WebpBlend::AlphaBlend => blend_pixel(src, dst),
                WebpBlend::NoBlend => src,
            };
            canvas[d_pos..d_pos + 4].copy_from_slice(&out);
        }
    }
    Ok(())
}

// Clear the frame's rect on the canvas to `bg_rgba` (disposal = 1).
fn clear_rect(canvas: &mut [u8], canvas_w: usize, frame: &ParsedFrame<'_>, bg_rgba: [u8; 4]) {
    let x0 = frame.x_offset as usize;
    let y0 = frame.y_offset as usize;
    let fw = frame.width as usize;
    let fh = frame.height as usize;
    for row in 0..fh {
        let cy = y0 + row;
        let row_start = (cy * canvas_w + x0) * 4;
        for col in 0..fw {
            let d = row_start + col * 4;
            canvas[d..d + 4].copy_from_slice(&bg_rgba);
        }
    }
}

// Hand the ANMF sub-image chunks to the `image` crate behind a minimal
// still RIFF / WEBP container.
fn decode_subimage(bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, WebpError> {
    if bytes.len() < 8 {
        return Err(WebpError::MissingSubImage);
    }
    let mut body: Vec<u8> = Vec::with_capacity(4 + bytes.len());
    body.extend_from_slice(b"WEBP");
    body.extend_from_slice(bytes);
    let mut riff: Vec<u8> = Vec::with_capacity(8 + body.len());
    riff.extend_from_slice(b"RIFF");
    let size = u32::try_from(body.len()).map_err(|_| WebpError::SubImageDecode)?;
    riff.extend_from_slice(&size.to_le_bytes());
    riff.extend_from_slice(&body);

    let decoded = image::load_from_memory_with_format(&riff, ImageFormat::WebP)
        .map_err(|_| WebpError::SubImageDecode)?;
    let rgba = decoded.to_rgba8();
    if rgba.width() != width || rgba.height() != height {
        return Err(WebpError::SubImageDecode);
    }
    Ok(rgba.into_raw())
}

// libwebp's `BlendPixelNonPremult` (demux/anim_decode.c): straight-alpha
// source-over using an integer `(1 << 24) / blend_alpha` reciprocal. Matches
// Chrome 158's WebCodecs ImageDecoder output byte for byte on the probe's
// fixtures.
fn blend_pixel(src: [u8; 4], dst: [u8; 4]) -> [u8; 4] {
    let src_a = u32::from(src[3]);
    if src_a == 0 {
        return dst;
    }
    let dst_a = u32::from(dst[3]);
    if src_a == 255 || dst_a == 0 {
        return src;
    }
    let blend_a = src_a + (dst_a * (255 - src_a)) / 255;
    // blend_a is strictly positive here because both src_a > 0 (not 0, covered
    // above) and the right-hand term is non-negative.
    let scale = (1u32 << 24) / blend_a;
    let mut out = [0u8; 4];
    for i in 0..3 {
        let src_c = u32::from(src[i]);
        let dst_c = u32::from(dst[i]);
        let unscaled = src_c * src_a + (dst_c * dst_a * (255 - src_a)) / 255;
        out[i] = ((unscaled * scale) >> 24) as u8;
    }
    out[3] = blend_a as u8;
    out
}

fn read_u24_le(body: &[u8], offset: usize) -> u32 {
    u32::from(body[offset])
        | (u32::from(body[offset + 1]) << 8)
        | (u32::from(body[offset + 2]) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_webp_bytes() {
        assert_eq!(decode_animated_webp(b"not a webp"), Err(WebpError::NotWebp));
        assert_eq!(decode_animated_webp(&[0u8; 60]), Err(WebpError::NotWebp));
    }

    #[test]
    fn rejects_still_webp() {
        let still = include_bytes!("../tests/fixtures/images/webp_animated/anim_blend_over.webp");
        // Build a still with VP8L only — reuse the VP8L chunk from the
        // animated fixture and drop ANIM/ANMF, so VP8X animation bit is unset.
        let mut still_bytes: Vec<u8> = b"RIFF\0\0\0\0WEBP".to_vec();
        let mut body = Vec::new();
        // Walk the animated fixture to find a VP8L chunk.
        let mut at = 12;
        while at + 8 <= still.len() {
            let fourcc = &still[at..at + 4];
            let size = u32::from_le_bytes(still[at + 4..at + 8].try_into().unwrap()) as usize;
            if fourcc == b"VP8L" {
                body.extend_from_slice(&still[at..at + 8 + size + (size & 1)]);
                break;
            }
            at += 8 + size + (size & 1);
        }
        let payload_len = 4 + body.len(); // "WEBP" + VP8L
        still_bytes[4..8].copy_from_slice(&(payload_len as u32).to_le_bytes());
        still_bytes.extend_from_slice(&body);
        // A still WebP (no VP8X or VP8X without the animation flag) → NotAnimated.
        // In this case the still has no VP8X at all; the rejection route is
        // the `saw_vp8x` guard, not the animation flag check, but both land on
        // the same error.
        assert_eq!(
            decode_animated_webp(&still_bytes),
            Err(WebpError::NotAnimated)
        );
    }

    #[test]
    fn blend_pixel_matches_libwebp_integer_scale() {
        // The anim_blend_over probe case: magenta@128 alpha-blended over opaque red.
        // libwebp integer blend produces (254, 0, 127, 255) — Chrome 158 matches.
        let src = [255, 0, 255, 128];
        let dst = [255, 0, 0, 255];
        assert_eq!(blend_pixel(src, dst), [254, 0, 127, 255]);

        // Fully opaque source short-circuits to src.
        assert_eq!(
            blend_pixel([10, 20, 30, 255], [1, 2, 3, 255]),
            [10, 20, 30, 255]
        );
        // Fully transparent source short-circuits to dst.
        assert_eq!(blend_pixel([10, 20, 30, 0], [1, 2, 3, 128]), [1, 2, 3, 128]);
        // Destination with zero alpha short-circuits to src.
        assert_eq!(
            blend_pixel([5, 10, 15, 100], [50, 50, 50, 0]),
            [5, 10, 15, 100]
        );
    }

    #[test]
    fn opaque_three_frame_decodes_to_three_canvases() {
        let bytes = include_bytes!(
            "../tests/fixtures/images/webp_animated/anim_3frame_opaque_loop_forever.webp"
        );
        let anim = decode_animated_webp(bytes).expect("decode");
        assert_eq!(anim.canvas_width, 4);
        assert_eq!(anim.canvas_height, 4);
        assert_eq!(anim.loop_count, 0);
        assert_eq!(anim.frames.len(), 3);
        assert_eq!(anim.frames[0].duration_ms, 100);
        assert_eq!(anim.frames[0].rgba[..4], [255, 0, 0, 255]);
        assert_eq!(anim.frames[1].rgba[..4], [0, 255, 0, 255]);
        assert_eq!(anim.frames[2].rgba[..4], [0, 0, 255, 255]);
    }
}

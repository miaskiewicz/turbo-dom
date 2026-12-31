//! Bounded animated GIF decode (turbo-dom#673 animated-GIF slice).
//!
//! Admits GIF89a multi-frame images with the NETSCAPE 2.0 application
//! extension for loop count and the four spec disposal methods
//! (0 = unspecified, 1 = do not dispose, 2 = restore to background,
//! 3 = restore to previous) per ISO 23510 \u00a723. Returns a logical-screen-sized
//! straight-alpha RGBA buffer for every frame composited over the running
//! canvas the way Chrome 158 renders it — see
//! `tests/fixtures/gif_animated_chrome158.json` (byte-exact oracle).
//!
//! No network, color transforms or local-color-table substitution rules
//! beyond spec. The LZW bitstream is handed to the `gif` crate; this module
//! owns the frame compositor so each frame's final RGBA and GIF89a disposal
//! method are surfaced together — Blink's `ImageFrameGenerator` keeps these
//! together, and so does the `image` crate's `AnimationDecoder`, but neither
//! reports the disposal method per frame.
//!
//! Blink treats the GIF background colour as fully transparent (Chromium's
//! `GIFImageReader` ignores the `bg_color` field, see the `gif` crate's own
//! `Reader::bg_color` doc comment), so "restore to background" clears the
//! sub-frame's rectangle to `(0, 0, 0, 0)` rather than to a palette lookup.
use gif::DecodeOptions;
use turbo_dom_layout::image::decode_data_url;

/// One decoded animated-GIF frame. `rgba` is the full logical-screen
/// composited RGBA buffer that the viewer sees at this frame index.
#[derive(Debug)]
#[cfg_attr(test, derive(PartialEq, Eq))]
pub(crate) struct AnimFrame {
    /// Delay in centiseconds (hundredths of a second) as stored in the
    /// graphic control extension, GIF89a \u00a723.
    pub(crate) delay_cs: u16,
    /// GIF89a disposal method (0, 1, 2 or 3).
    pub(crate) dispose: u8,
    /// Full-screen composited RGBA pixels (width \* height \* 4 bytes).
    pub(crate) rgba: Vec<u8>,
}

/// A decoded animated GIF. `loop_count` encodes NETSCAPE 2.0's "Repeat":
/// - `None` means no NETSCAPE block was present. Blink plays the animation
///   once (no repeats past the first pass).
/// - `Some(0)` is the infinite-loop marker Blink exposes as `Infinity` from
///   `ImageDecoder::ImageTrack::repetitionCount` (GIF's NETSCAPE loop count
///   0 means "infinite").
/// - `Some(n >= 1)` is a finite number of repetitions past the first pass.
#[derive(Debug)]
#[cfg_attr(test, derive(PartialEq, Eq))]
pub(crate) struct AnimDecoded {
    pub(crate) width: u16,
    pub(crate) height: u16,
    pub(crate) loop_count: Option<u16>,
    pub(crate) frames: Vec<AnimFrame>,
}

pub(crate) fn decode(url: &str) -> Result<AnimDecoded, &'static str> {
    if url.len() > 8 * 1024 * 1024 {
        return Err("unsupported");
    }
    let url = url.split('#').next().unwrap_or(url);
    let data = decode_data_url(url).ok_or("broken")?;
    if !data
        .mime
        .split(';')
        .next()
        .unwrap_or("")
        .eq_ignore_ascii_case("image/gif")
    {
        return Err("unsupported");
    }
    let bytes = data.bytes;
    if bytes.len() > 6 * 1024 * 1024 {
        return Err("unsupported");
    }
    decode_bytes(&bytes)
}

/// Decode the raw GIF byte stream. Separate entry point used by the
/// integration test fixture (which supplies `gifBase64` directly).
pub(crate) fn decode_bytes(bytes: &[u8]) -> Result<AnimDecoded, &'static str> {
    if bytes.get(..6) != Some(b"GIF89a") && bytes.get(..6) != Some(b"GIF87a") {
        return Err("broken");
    }
    let mut reader = open_reader(bytes)?;
    let width = reader.width();
    let height = reader.height();
    check_canvas_size(width, height)?;
    let loop_count = read_loop_count(reader.repeat());

    let pixel_count = width as usize * height as usize;
    let mut canvas = vec![0u8; pixel_count * 4];
    let mut prev_canvas = vec![0u8; pixel_count * 4];
    let mut frames: Vec<AnimFrame> = Vec::new();
    let global_palette_owned: Option<Vec<u8>> = reader.global_palette().map(<[u8]>::to_vec);

    while let Some(frame) = reader.read_next_frame().map_err(|_| "broken")? {
        composite_frame(
            frame,
            width,
            height,
            global_palette_owned.as_deref(),
            &mut canvas,
            &mut prev_canvas,
            &mut frames,
        )?;
    }

    if frames.is_empty() {
        return Err("broken");
    }

    Ok(AnimDecoded {
        width,
        height,
        loop_count,
        frames,
    })
}

fn open_reader(bytes: &[u8]) -> Result<gif::Decoder<&[u8]>, &'static str> {
    let mut options = DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::Indexed);
    options.allow_unknown_blocks(true);
    options.read_info(bytes).map_err(|_| "broken")
}

fn check_canvas_size(width: u16, height: u16) -> Result<(), &'static str> {
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err("unsupported");
    }
    if u64::from(width) * u64::from(height) > 1_048_576 {
        return Err("unsupported");
    }
    Ok(())
}

/// Map `gif::Repeat` to the `loop_count` surface. The reader cannot say
/// whether any NETSCAPE block was ever present; its `Repeat::Finite(0)`
/// default matches an explicit zero-repetition NETSCAPE block (which our
/// probe never produces). Blink treats `Finite(0)` as "play once"
/// (`repetitionCount = 0`); our fixture exercises `None` / `Some(0)` /
/// `Some(n >= 1)`, so the mapping is unambiguous for admitted inputs.
const fn read_loop_count(repeat: gif::Repeat) -> Option<u16> {
    match repeat {
        gif::Repeat::Infinite => Some(0),
        gif::Repeat::Finite(0) => None,
        gif::Repeat::Finite(n) => Some(n),
    }
}

/// Composite one decoded `gif::Frame` into the running canvas and append an
/// `AnimFrame` to `frames`. See `decode_bytes` for the surrounding state.
#[allow(clippy::too_many_arguments)]
fn composite_frame(
    frame: &gif::Frame<'static>,
    width: u16,
    height: u16,
    global_palette: Option<&[u8]>,
    canvas: &mut [u8],
    prev_canvas: &mut [u8],
    frames: &mut Vec<AnimFrame>,
) -> Result<(), &'static str> {
    let fleft = usize::from(frame.left);
    let ftop = usize::from(frame.top);
    let fw = usize::from(frame.width);
    let fh = usize::from(frame.height);
    if fleft
        .checked_add(fw)
        .is_none_or(|end| end > width as usize)
        || ftop.checked_add(fh).is_none_or(|end| end > height as usize)
    {
        return Err("broken");
    }
    let dispose = dispose_u8(frame.dispose);
    if fw == 0 || fh == 0 {
        // GIF89a allows 0-sized sub-frames (Blink skips the draw). Still
        // record the frame metadata; its RGBA is the prior canvas.
        frames.push(AnimFrame {
            delay_cs: frame.delay,
            dispose,
            rgba: canvas.to_vec(),
        });
        return Ok(());
    }

    let palette_bytes = frame
        .palette
        .as_deref()
        .or(global_palette)
        .ok_or("broken")?;
    if palette_bytes.len() % 3 != 0 {
        return Err("broken");
    }

    // Snapshot the canvas BEFORE drawing, so a subsequent dispose=Previous
    // can restore the overwritten sub-rectangle.
    prev_canvas.copy_from_slice(canvas);

    draw_patch(frame, palette_bytes, width, fleft, ftop, fw, fh, canvas)?;

    frames.push(AnimFrame {
        delay_cs: frame.delay,
        dispose,
        rgba: canvas.to_vec(),
    });

    apply_disposal(dispose, width, fleft, ftop, fw, fh, canvas, prev_canvas);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_patch(
    frame: &gif::Frame<'static>,
    palette_bytes: &[u8],
    width: u16,
    fleft: usize,
    ftop: usize,
    fw: usize,
    fh: usize,
    canvas: &mut [u8],
) -> Result<(), &'static str> {
    let palette_entries = palette_bytes.len() / 3;
    let transparent = frame.transparent;
    // GIF indices outside the palette are a decode error (Blink rejects
    // them). The transparent index — if any — keeps the prior canvas pixel
    // visible.
    for row in 0..fh {
        let patch_row = &frame.buffer[row * fw..(row + 1) * fw];
        let canvas_y = ftop + row;
        for col in 0..fw {
            let index = patch_row[col];
            if transparent == Some(index) {
                continue;
            }
            let palette_i = usize::from(index);
            if palette_i >= palette_entries {
                return Err("broken");
            }
            let dst = ((canvas_y * width as usize) + fleft + col) * 4;
            canvas[dst] = palette_bytes[palette_i * 3];
            canvas[dst + 1] = palette_bytes[palette_i * 3 + 1];
            canvas[dst + 2] = palette_bytes[palette_i * 3 + 2];
            canvas[dst + 3] = 0xff;
        }
    }
    Ok(())
}

/// Apply the disposal method for the frame that just drew, readying the
/// canvas for the next frame. GIF89a §23: 0 = unspecified, 1 = keep,
/// 2 = restore to background (Blink: transparent), 3 = restore to previous.
/// Values 4-7 are reserved; Blink treats them as `Any` and so do we.
#[allow(clippy::too_many_arguments)]
fn apply_disposal(
    dispose: u8,
    width: u16,
    fleft: usize,
    ftop: usize,
    fw: usize,
    fh: usize,
    canvas: &mut [u8],
    prev_canvas: &[u8],
) {
    match dispose {
        2 => {
            for row in 0..fh {
                let start = ((ftop + row) * width as usize + fleft) * 4;
                canvas[start..start + fw * 4].fill(0);
            }
        }
        3 => {
            for row in 0..fh {
                let start = ((ftop + row) * width as usize + fleft) * 4;
                let end = start + fw * 4;
                canvas[start..end].copy_from_slice(&prev_canvas[start..end]);
            }
        }
        _ => {} // 0, 1, reserved: no-op.
    }
}

const fn dispose_u8(d: gif::DisposalMethod) -> u8 {
    match d {
        gif::DisposalMethod::Any => 0,
        gif::DisposalMethod::Keep => 1,
        gif::DisposalMethod::Background => 2,
        gif::DisposalMethod::Previous => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;

    fn fixture() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../tests/fixtures/gif_animated_chrome158.json"
        ))
        .unwrap()
    }

    #[test]
    fn fixture_matches_the_recorded_chrome_pin() {
        let d = fixture();
        assert_eq!(d["browser"], "Chrome/158.0.8127.88");
        assert_eq!(
            d["executableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        assert!(d["cases"].as_array().unwrap().len() >= 8);
    }

    #[test]
    fn every_animated_gif_frame_composites_to_the_chrome_158_pixels() {
        let d = fixture();
        for case in d["cases"].as_array().unwrap() {
            let id = case["id"].as_str().unwrap();
            let gif = STANDARD
                .decode(case["gifBase64"].as_str().unwrap())
                .expect("base64");
            let decoded = decode_bytes(&gif).unwrap_or_else(|e| panic!("{id}: {e}"));
            let expected_width = case["width"].as_u64().unwrap() as u16;
            let expected_height = case["height"].as_u64().unwrap() as u16;
            assert_eq!(decoded.width, expected_width, "{id}: width");
            assert_eq!(decoded.height, expected_height, "{id}: height");

            // repetitionCount mapping (Chrome's ImageTrack.repetitionCount):
            // JSON "Infinity" string => Some(0); integer >=0 => Some(n) except
            // 0 with no NETSCAPE block which stays `None`.
            let repetition = &case["repetitionCount"];
            let loop_count_json = &case["loopCount"];
            let expected_loop = if loop_count_json.is_null() {
                None
            } else if let Some(n) = loop_count_json.as_i64() {
                if n == -1 {
                    Some(0u16) // infinite
                } else {
                    Some(u16::try_from(n).unwrap())
                }
            } else {
                panic!("{id}: unexpected loopCount shape");
            };
            assert_eq!(decoded.loop_count, expected_loop, "{id}: loop_count");

            // Cross-check with the repetitionCount Chrome reported, to catch
            // a drift in our NETSCAPE mapping.
            match (decoded.loop_count, repetition) {
                (None, serde_json::Value::Number(n)) => {
                    assert_eq!(n.as_i64(), Some(0), "{id}: no-NETSCAPE => rep 0");
                }
                (Some(0), serde_json::Value::String(s)) => {
                    assert_eq!(s, "Infinity", "{id}: loop 0 => Infinity");
                }
                (Some(n), serde_json::Value::Number(m)) => {
                    assert_eq!(m.as_u64(), Some(u64::from(n)), "{id}: finite loop");
                }
                _ => panic!("{id}: repetitionCount shape mismatch"),
            }

            let chrome_frames = case["frames"].as_array().unwrap();
            assert_eq!(
                decoded.frames.len(),
                chrome_frames.len(),
                "{id}: frame count"
            );
            for (i, (got, want)) in decoded.frames.iter().zip(chrome_frames).enumerate() {
                let want_delay = want["delayCs"].as_u64().unwrap() as u16;
                let want_dispose = want["dispose"].as_u64().unwrap() as u8;
                assert_eq!(got.delay_cs, want_delay, "{id} frame {i}: delay_cs");
                assert_eq!(got.dispose, want_dispose, "{id} frame {i}: dispose");
                let want_rgba: Vec<u8> = want["chromeRgba"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap() as u8)
                    .collect();
                assert_eq!(got.rgba, want_rgba, "{id} frame {i}: rgba");
            }
        }
    }

    #[test]
    fn non_gif_data_url_is_unsupported() {
        assert_eq!(decode("data:image/png;base64,iVBORw0K"), Err("unsupported"));
    }

    #[test]
    fn empty_frames_are_rejected() {
        // A bare GIF89a header with a logical screen descriptor and trailer,
        // no frames — the gif crate reads zero frames and we reject.
        let mut gif = Vec::new();
        gif.extend_from_slice(b"GIF89a");
        gif.extend_from_slice(&1u16.to_le_bytes()); // width
        gif.extend_from_slice(&1u16.to_le_bytes()); // height
        gif.push(0); // no GCT
        gif.push(0); // bg
        gif.push(0); // aspect
        gif.push(0x3B); // trailer
        assert_eq!(decode_bytes(&gif), Err("broken"));
    }
}

//! Straight-alpha ↔ premultiplied-alpha byte round-trip for the 2D canvas.
//!
//! Chrome stores its canvas backing as premultiplied RGBA8 (Skia's
//! `SkMulDiv255Round`) and converts back to straight alpha in single
//! precision on `getImageData` (`U8_FROM_FLOAT` with round-ties-to-even).
//! `putImageData` is the reverse boundary — straight-alpha bytes go in,
//! premultiplied bytes land in the pixmap.
//!
//! The pure helpers in this module are that boundary. They match Chrome
//! 158 byte-for-byte on every channel/alpha combination; the integration
//! test `tests/canvas_imagedata_premult_chrome.rs` pins twelve edge
//! cases captured through the real browser. Nothing else in the crate
//! depends on this module yet — the op-replay path in `paint_canvas`
//! has its own copies of the same rounding, verified against the same
//! Chrome oracle, and the two are kept bit-identical by the shared
//! fixture coverage.

/// `SkMulDiv255Round`: Skia's byte premultiply — `(channel * alpha + 127) / 255`
/// for every colour channel, alpha unchanged. This is what Chrome's canvas
/// stores after `putImageData` and what every `fillRect` composites against.
#[must_use]
pub fn premultiply_byte([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    let alpha = u16::from(a);
    let mul = |c: u8| ((u16::from(c) * alpha + 127) / 255) as u8;
    [mul(r), mul(g), mul(b), a]
}

/// One premultiplied RGBA8 pixel as straight alpha, the way Chrome's
/// `getImageData` computes it: in single precision, each channel scaled to
/// 0..1, divided by the alpha (multiplied by its reciprocal) and rounded
/// to the nearest byte, ties to even. A transparent pixel is transparent
/// black.
#[must_use]
pub fn unpremultiply_byte([r, g, b, a]: [u8; 4]) -> [u8; 4] {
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

/// `putImageData` → `getImageData` byte round-trip on a canvas pixel: the
/// straight-alpha input goes through Skia's premultiplied store and comes
/// back through Chrome's unpremultiplied read, so partial-alpha inputs
/// come out one or two channels off the input (the rounding is lossy on
/// anything but `0` / `255` alpha).
#[must_use]
pub fn storage_roundtrip(rgba: [u8; 4]) -> [u8; 4] {
    unpremultiply_byte(premultiply_byte(rgba))
}

#[cfg(test)]
mod tests {
    use super::{premultiply_byte, storage_roundtrip, unpremultiply_byte};

    #[test]
    fn premultiply_byte_rounds_half_up() {
        // (c * a + 127) / 255 is Skia's round-half-up on a byte product.
        assert_eq!(premultiply_byte([128, 128, 128, 128]), [64, 64, 64, 128]);
        assert_eq!(premultiply_byte([255, 255, 255, 255]), [255, 255, 255, 255]);
        assert_eq!(premultiply_byte([0, 0, 0, 0]), [0, 0, 0, 0]);
        assert_eq!(premultiply_byte([255, 0, 0, 1]), [1, 0, 0, 1]);
    }

    #[test]
    fn unpremultiply_byte_returns_transparent_black_for_zero_alpha() {
        assert_eq!(unpremultiply_byte([200, 100, 50, 0]), [0, 0, 0, 0]);
    }

    #[test]
    fn unpremultiply_byte_amplifies_low_alpha() {
        // Storage `[5, 2, 1, 5]` lifts to full-channel straight values.
        assert_eq!(unpremultiply_byte([5, 2, 1, 5]), [255, 102, 51, 5]);
    }

    #[test]
    fn storage_roundtrip_is_identity_at_full_alpha() {
        for rgba in [
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [1, 2, 3, 255],
            [128, 64, 200, 255],
        ] {
            assert_eq!(storage_roundtrip(rgba), rgba);
        }
    }

    #[test]
    fn storage_roundtrip_discards_colour_at_zero_alpha() {
        // Chrome stores premultiplied, so the straight-alpha colour of a
        // fully transparent input is lost by the time `getImageData` reads
        // it back — every channel comes back `0`.
        assert_eq!(storage_roundtrip([10, 20, 30, 0]), [0, 0, 0, 0]);
        assert_eq!(storage_roundtrip([255, 255, 255, 0]), [0, 0, 0, 0]);
    }
}

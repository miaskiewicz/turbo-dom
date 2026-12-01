//! Correctness-first cropping of the full painted canvas, without an encoding round trip.
use crate::ScreenshotRect;

/// A half-open rectangle in device pixels, relative to the rendered canvas origin.
/// Captured bounds are nonempty; a zero-sized exclusion mask excludes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DevicePixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Owned tightly packed, top-left-origin, straight-alpha RGBA8 screenshot pixels.
/// RGB beneath zero alpha is retained on input and ignored only when explicitly requested
/// by a comparison policy. No color-space conversion is performed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedScreenshot {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl DecodedScreenshot {
    /// Validate decoded pixels without decoding or resampling. Zero dimensions are allowed
    /// only with an empty byte buffer; the existing screenshot canvas-area limit applies.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, String> {
        let expected = rgba_len(width, height)?;
        if rgba.len() != expected {
            return Err("decoded screenshot length does not match its dimensions".into());
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    pub(crate) fn rgba_mut(&mut self) -> &mut [u8] {
        &mut self.rgba
    }

    /// Encode these straight-alpha pixels. Empty images cannot be PNG encoded.
    pub fn png(&self) -> Result<Vec<u8>, String> {
        use image::ImageEncoder;
        if self.width == 0 || self.height == 0 {
            return Err("cannot encode an empty screenshot".into());
        }
        let mut output = Vec::new();
        image::codecs::png::PngEncoder::new(&mut output)
            .write_image(
                &self.rgba,
                self.width,
                self.height,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|error| format!("png encode: {error}"))?;
        Ok(output)
    }
}

/// Actual clipped bounds and pixels for a page-coordinate region capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotRegion {
    pub bounds: DevicePixelRect,
    pub image: DecodedScreenshot,
}

pub(crate) fn rgba_len(width: u32, height: u32) -> Result<usize, String> {
    if crate::canvas_too_large(width, height) {
        return Err("decoded screenshot exceeds the canvas size limit".into());
    }
    usize::try_from(u64::from(width) * u64::from(height) * 4)
        .map_err(|_| "decoded screenshot byte length overflows address space".into())
}

pub(crate) fn clipped_bounds(
    rect: ScreenshotRect,
    scale: f64,
    canvas: (u32, u32),
) -> Result<Option<DevicePixelRect>, String> {
    let [x, y, width, height] = [rect.x, rect.y, rect.width, rect.height].map(f64::from);
    if ![x, y, width, height].iter().all(|value| value.is_finite()) || width <= 0.0 || height <= 0.0
    {
        return Err(
            "screenshot region must have finite coordinates and positive dimensions".into(),
        );
    }
    // The contract uses f64-evaluated endpoints, including their finite precision.
    // Clip before integer conversion: huge finite regions never saturate into a
    // different requested rectangle or allocate a huge padded canvas.
    let left = (x * scale).floor().clamp(0.0, f64::from(canvas.0));
    let top = (y * scale).floor().clamp(0.0, f64::from(canvas.1));
    let right = ((x + width) * scale).ceil().clamp(0.0, f64::from(canvas.0));
    let bottom = ((y + height) * scale)
        .ceil()
        .clamp(0.0, f64::from(canvas.1));
    if right <= left || bottom <= top {
        return Ok(None);
    }
    Ok(Some(DevicePixelRect {
        x: left as u32,
        y: top as u32,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
    }))
}

pub(crate) fn copy_pixels(
    pixmap: &tiny_skia::Pixmap,
    bounds: DevicePixelRect,
) -> Result<DecodedScreenshot, String> {
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(rgba_len(bounds.width, bounds.height)?)
        .map_err(|_| "cannot allocate screenshot region".to_string())?;
    for y in bounds.y..bounds.y + bounds.height {
        let start = (u64::from(y) * u64::from(pixmap.width()) + u64::from(bounds.x)) as usize;
        for pixel in &pixmap.pixels()[start..start + bounds.width as usize] {
            let color = pixel.demultiply();
            rgba.extend_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
        }
    }
    DecodedScreenshot::new(bounds.width, bounds.height, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> ScreenshotRect {
        ScreenshotRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn rounds_outward_and_clips_in_device_coordinates() {
        assert_eq!(
            clipped_bounds(rect(-0.25, 0.25, 2.5, 1.0), 2.0, (8, 8)).unwrap(),
            Some(DevicePixelRect {
                x: 0,
                y: 0,
                width: 5,
                height: 3
            })
        );
        assert_eq!(
            clipped_bounds(rect(4.0, 0.0, 1.0, 1.0), 2.0, (8, 8)).unwrap(),
            None
        );
        assert_eq!(
            clipped_bounds(rect(-4.0, -4.0, 1.0, 1.0), 2.0, (8, 8)).unwrap(),
            None
        );
    }

    #[test]
    fn rejects_invalid_regions_and_decoded_buffers() {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(clipped_bounds(rect(value, 0.0, 1.0, 1.0), 1.0, (8, 8)).is_err());
        }
        assert!(clipped_bounds(rect(0.0, 0.0, 0.0, 1.0), 1.0, (8, 8)).is_err());
        assert!(clipped_bounds(rect(0.0, 0.0, -1.0, 1.0), 1.0, (8, 8)).is_err());
        assert!(DecodedScreenshot::new(2, 2, vec![0; 15]).is_err());
        assert!(DecodedScreenshot::new(u32::MAX, u32::MAX, Vec::new()).is_err());
        assert!(DecodedScreenshot::new(0, 0, Vec::new())
            .unwrap()
            .png()
            .is_err());
    }
}

#[cfg(test)]
mod precision_tests {
    use super::*;

    #[test]
    fn endpoint_policy_is_ieee_f64_evaluation_not_exact_rational_arithmetic() {
        let tiny = f32::from_bits(1);
        // Lost positive width: the widened sum is exactly 1.0, before floor/ceil.
        let lost_width = ScreenshotRect {
            x: 1.0,
            y: 0.0,
            width: tiny,
            height: 1.0,
        };
        assert_eq!(clipped_bounds(lost_width, 1.0, (4, 4)).unwrap(), None);
        // Lost positive x: the same numeric policy ends at 1.0, not its successor.
        let lost_x = ScreenshotRect {
            x: tiny,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        };
        assert_eq!(
            clipped_bounds(lost_x, 1.0, (4, 4)).unwrap(),
            Some(DevicePixelRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1
            })
        );
        // 0.1 is not an exact binary rational tenth, but f64 multiplication rounds
        // 10.0 * 0.1 to 1.0. Do not substitute a directed/exact endpoint here.
        let scaled = ScreenshotRect {
            x: 9.0,
            y: 0.0,
            width: 1.0,
            height: 10.0,
        };
        assert_eq!(
            clipped_bounds(scaled, 0.1, (4, 4)).unwrap(),
            Some(DevicePixelRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1
            })
        );
    }
}

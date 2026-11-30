//! Exact decoded-pixel comparison; rendering and snapshot provenance stay with the caller.
use crate::{DecodedScreenshot, DevicePixelRect, PreparedScreenshot, ScreenshotRect};

/// Treatment of straight-alpha RGB channels beneath fully transparent pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransparentRgb {
    /// Compare all four stored channels exactly, including invisible RGB.
    Compare,
    /// Normalize RGB to zero independently for each pixel whose alpha is zero.
    Ignore,
}

/// Explicit exact comparison policy. Masks are half-open device-pixel rectangles
/// relative to the output origin; outside portions are clipped. Masked pixels are
/// excluded from both count and channel denominators and rendered black in the diff.
#[derive(Debug, Clone, Copy)]
pub struct DiffOptions<'a> {
    pub transparent_rgb: TransparentRgb,
    pub masks: &'a [DevicePixelRect],
}

/// Exact metrics, without perceptual thresholds, alignment or resampling.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenshotDiff {
    /// Opaque grayscale pixels: each intensity is the largest absolute channel delta.
    pub image: DecodedScreenshot,
    pub changed_pixels: u64,
    pub compared_pixels: u64,
    /// Changed pixels divided by the unmasked area, or zero if none is compared.
    pub changed_ratio: f64,
    pub changed_bounds: Option<DevicePixelRect>,
    pub max_channel_difference: u8,
    /// Sum of absolute RGBA channel deltas divided by four times the unmasked area.
    pub mean_channel_difference: f64,
}

/// Compare equal-sized straight-alpha RGBA images at their existing pixel origins.
/// Unequal dimensions are an error; no implicit padding, scaling or translation occurs.
/// The caller must freeze matching viewport/scale, fonts, assets, background, media,
/// presentation state and renderer identity before rendering. Equality here establishes
/// same-engine pixel equality, not browser parity. No network or rendering is performed.
pub fn compare_screenshots(
    before: &DecodedScreenshot,
    after: &DecodedScreenshot,
    transparent_rgb: TransparentRgb,
) -> Result<ScreenshotDiff, String> {
    compare_screenshots_with_options(
        before,
        after,
        &DiffOptions {
            transparent_rgb,
            masks: &[],
        },
    )
}

/// Exact comparison with explicit device-pixel exclusion masks; unequal dimensions
/// remain an error and no image is rescaled or padded.
pub fn compare_screenshots_with_options(
    before: &DecodedScreenshot,
    after: &DecodedScreenshot,
    options: &DiffOptions<'_>,
) -> Result<ScreenshotDiff, String> {
    if (before.width(), before.height()) != (after.width(), after.height()) {
        return Err("screenshot dimensions differ; exact comparison does not resize or pad".into());
    }
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(before.rgba().len())
        .map_err(|_| "cannot allocate screenshot diff".to_string())?;
    let mut metrics = Metrics::default();
    for (index, (a, b)) in before
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.rgba().as_chunks::<4>().0.iter())
        .enumerate()
    {
        let delta = if is_masked(index, before.width(), options.masks) {
            [0; 4]
        } else {
            metrics.compared += 1;
            channel_delta(a, b, options.transparent_rgb)
        };
        let max = *delta.iter().max().expect("four RGBA channels");
        pixels.extend_from_slice(&[max, max, max, 255]);
        metrics.sum += delta.iter().map(|value| u64::from(*value)).sum::<u64>();
        metrics.max = metrics.max.max(max);
        if max != 0 {
            metrics.record(index, before.width());
        }
    }
    Ok(ScreenshotDiff {
        image: DecodedScreenshot::new(before.width(), before.height(), pixels)?,
        changed_pixels: metrics.changed,
        compared_pixels: metrics.compared,
        changed_ratio: ratio(metrics.changed, metrics.compared),
        changed_bounds: metrics.bounds,
        max_channel_difference: metrics.max,
        mean_channel_difference: ratio(metrics.sum, metrics.compared * 4),
    })
}

fn is_masked(index: usize, width: u32, masks: &[DevicePixelRect]) -> bool {
    let x = (index % width as usize) as u64;
    let y = (index / width as usize) as u64;
    masks.iter().any(|rect| {
        x >= u64::from(rect.x)
            && y >= u64::from(rect.y)
            && x < u64::from(rect.x) + u64::from(rect.width)
            && y < u64::from(rect.y) + u64::from(rect.height)
    })
}

/// A fixed page-coordinate capture. `Canvas` uses each scene's prepared canvas;
/// `Region` applies the same CSS rectangle to both scenes, including occluding peers.
/// Component-anchored alignment and SVG comparison are not supported.
#[derive(Debug, Clone, Copy)]
pub enum DiffCapture {
    Canvas,
    Region(ScreenshotRect),
}

/// Both unmodified captures, their original device-pixel positions and exact diff.
/// An empty region intersection is represented by a 0-by-0 image, never padding.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiff {
    pub before_canvas_size: (u32, u32),
    pub after_canvas_size: (u32, u32),
    pub before: DecodedScreenshot,
    pub after: DecodedScreenshot,
    pub before_bounds: Option<DevicePixelRect>,
    pub after_bounds: Option<DevicePixelRect>,
    pub diff: ScreenshotDiff,
}

/// Render immutable preparations and compare their decoded pixels. Callers must use
/// matching capture inputs and record their provenance (see the `visual_diff` example).
/// Differently clipped region positions or dimensions are rejected, not aligned.
pub fn compare_prepared_screenshots(
    before: &PreparedScreenshot,
    after: &PreparedScreenshot,
    capture: DiffCapture,
    options: &DiffOptions<'_>,
) -> Result<SnapshotDiff, String> {
    let before_canvas_size = before.pixel_size()?;
    let after_canvas_size = after.pixel_size()?;
    let (before, before_bounds) = capture_scene(before, capture)?;
    let (after, after_bounds) = capture_scene(after, capture)?;
    if before_bounds != after_bounds {
        return Err("capture bounds differ; fixed-page comparison does not align images".into());
    }
    let diff = compare_screenshots_with_options(&before, &after, options)?;
    Ok(SnapshotDiff {
        before_canvas_size,
        after_canvas_size,
        before,
        after,
        before_bounds,
        after_bounds,
        diff,
    })
}

fn capture_scene(
    scene: &PreparedScreenshot,
    capture: DiffCapture,
) -> Result<(DecodedScreenshot, Option<DevicePixelRect>), String> {
    match capture {
        DiffCapture::Canvas => {
            let image = scene.rgba()?;
            let bounds = DevicePixelRect {
                x: 0,
                y: 0,
                width: image.width(),
                height: image.height(),
            };
            Ok((image, Some(bounds)))
        }
        DiffCapture::Region(rect) => match scene.region(rect)? {
            Some(region) => Ok((region.image, Some(region.bounds))),
            None => Ok((DecodedScreenshot::new(0, 0, Vec::new())?, None)),
        },
    }
}

fn channel_delta(a: &[u8], b: &[u8], transparent_rgb: TransparentRgb) -> [u8; 4] {
    std::array::from_fn(|channel| {
        let a_value = channel_value(a, channel, transparent_rgb);
        let b_value = channel_value(b, channel, transparent_rgb);
        a_value.abs_diff(b_value)
    })
}

fn channel_value(pixel: &[u8], channel: usize, policy: TransparentRgb) -> u8 {
    if policy == TransparentRgb::Ignore && channel < 3 && pixel[3] == 0 {
        0
    } else {
        pixel[channel]
    }
}

fn ratio(numerator: u64, denominator: u64) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

#[derive(Default)]
struct Metrics {
    compared: u64,
    changed: u64,
    sum: u64,
    max: u8,
    bounds: Option<DevicePixelRect>,
}

impl Metrics {
    fn record(&mut self, index: usize, width: u32) {
        self.changed += 1;
        let x = (index % width as usize) as u32;
        let y = (index / width as usize) as u32;
        self.bounds = Some(match self.bounds {
            None => DevicePixelRect {
                x,
                y,
                width: 1,
                height: 1,
            },
            Some(bounds) => {
                let left = bounds.x.min(x);
                let top = bounds.y.min(y);
                DevicePixelRect {
                    x: left,
                    y: top,
                    width: (bounds.x + bounds.width).max(x + 1) - left,
                    height: (bounds.y + bounds.height).max(y + 1) - top,
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32, pixels: &[u8]) -> DecodedScreenshot {
        DecodedScreenshot::new(width, height, pixels.to_vec()).unwrap()
    }

    #[test]
    fn one_pixel_change_has_exact_channel_metrics_and_bounds() {
        let before = image(2, 1, &[0, 0, 0, 255, 10, 20, 30, 255]);
        let after = image(2, 1, &[0, 0, 0, 255, 14, 18, 30, 250]);
        let diff = compare_screenshots(&before, &after, TransparentRgb::Compare).unwrap();
        assert_eq!(diff.changed_pixels, 1);
        assert_eq!(diff.changed_ratio, 0.5);
        assert_eq!(
            diff.changed_bounds,
            Some(DevicePixelRect {
                x: 1,
                y: 0,
                width: 1,
                height: 1
            })
        );
        assert_eq!(diff.max_channel_difference, 5);
        assert_eq!(diff.mean_channel_difference, 11.0 / 8.0);
        assert_eq!(diff.image.rgba(), &[0, 0, 0, 255, 5, 5, 5, 255]);
    }

    #[test]
    fn identical_pixels_and_disjoint_changes_keep_exact_area_and_bounds() {
        let before = image(3, 2, &[17; 24]);
        let identical = compare_screenshots(&before, &before, TransparentRgb::Compare).unwrap();
        assert_eq!(identical.changed_pixels, 0);
        assert_eq!(identical.max_channel_difference, 0);
        assert_eq!(identical.mean_channel_difference, 0.0);
        assert_eq!(identical.changed_bounds, None);
        let mut pixels = before.rgba().to_vec();
        pixels[0] = 18;
        pixels[20] = 19;
        let after = image(3, 2, &pixels);
        let diff = compare_screenshots(&before, &after, TransparentRgb::Compare).unwrap();
        assert_eq!(diff.changed_pixels, 2);
        assert_eq!(diff.changed_ratio, 2.0 / 6.0);
        assert_eq!(
            diff.changed_bounds,
            Some(DevicePixelRect {
                x: 0,
                y: 0,
                width: 3,
                height: 2
            })
        );
    }

    #[test]
    fn transparent_normalization_is_explicit_and_keeps_visible_alpha_changes() {
        let before = image(1, 1, &[255, 128, 64, 0]);
        let after = image(1, 1, &[0, 0, 0, 0]);
        assert_eq!(
            compare_screenshots(&before, &after, TransparentRgb::Compare)
                .unwrap()
                .changed_pixels,
            1
        );
        let ignored = compare_screenshots(&before, &after, TransparentRgb::Ignore).unwrap();
        assert_eq!(ignored.changed_pixels, 0);
        assert_eq!(ignored.changed_bounds, None);
        let visible = image(1, 1, &[0, 0, 0, 1]);
        assert_eq!(
            compare_screenshots(&after, &visible, TransparentRgb::Ignore)
                .unwrap()
                .max_channel_difference,
            1
        );
    }

    #[test]
    fn movement_dimension_mismatch_and_empty_images_do_not_rescale() {
        let before = image(2, 1, &[255, 0, 0, 255, 0, 0, 0, 255]);
        let after = image(2, 1, &[0, 0, 0, 255, 255, 0, 0, 255]);
        let diff = compare_screenshots(&before, &after, TransparentRgb::Compare).unwrap();
        assert_eq!(diff.changed_pixels, 2);
        assert_eq!(
            diff.changed_bounds,
            Some(DevicePixelRect {
                x: 0,
                y: 0,
                width: 2,
                height: 1
            })
        );
        assert!(compare_screenshots(
            &before,
            &image(1, 2, before.rgba()),
            TransparentRgb::Compare
        )
        .is_err());
        let empty = image(0, 0, &[]);
        let diff = compare_screenshots(&empty, &empty, TransparentRgb::Compare).unwrap();
        assert_eq!(diff.changed_ratio, 0.0);
        assert_eq!(diff.mean_channel_difference, 0.0);
        assert_eq!(diff.changed_bounds, None);
    }
}

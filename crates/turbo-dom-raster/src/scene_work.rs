//! Opt-in work receipts, local to one successful operation.
use crate::shadow_layers::{PaintInput, ShadowLayers};
use std::cell::Cell;
use turbo_dom_layout::Fragment;

/// Actual work performed by an operation, never elapsed time or changed pixels.
/// A scene imported from an existing layout has zero capture work; prior work
/// performed by its caller is deliberately not inferred.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneWorkStats {
    /// Entries into the full-context styled snapshot capture/layout operation.
    pub full_context_capture_calls: u64,
    /// Raster painter invocations after successful canvas allocation.
    pub paint_calls: u64,
    /// Entries into scene-scheduled fragment painting (before opacity rejection).
    /// Generated tile content bypasses this scene schedule.
    pub scheduled_fragment_visits: u64,
    /// Own-content dispatches after selection and clipping guards, including
    /// transparent content, markers and generated tile content; not a count of
    /// primitives or ink. This can exceed `scheduled_fragment_visits`.
    pub own_paint_visits: u64,
    /// Sum of primary logical painter canvas areas; excludes temporary layers.
    /// This is canonical geometry, not a measure of allocated pixel storage.
    pub paint_canvas_pixels: u64,
    /// Successful straight-alpha copy operations, including full-canvas copies.
    pub copy_calls: u64,
    /// Pixels copied into returned images; not pixels whose colors changed.
    pub copied_pixels: u64,
    /// Straight-alpha RGBA8 bytes in returned copies (four per copied pixel).
    pub copied_bytes: u64,
}

/// Output and work performed by this call alone. No process-global counters exist.
pub struct SceneWork<T> {
    pub output: T,
    pub work: SceneWorkStats,
}

pub(crate) struct WorkPaint<'a, I> {
    pub input: &'a I,
    pub work: &'a Cell<SceneWorkStats>,
}
impl<I: PaintInput> PaintInput for WorkPaint<'_, I> {
    fn tile_input(&self) -> impl PaintInput {
        WorkPaint {
            input: self.input.images(),
            work: self.work,
        }
    }
    fn images(&self) -> &crate::PaintImages {
        self.input.images()
    }
    fn layers(&self) -> Option<&ShadowLayers> {
        self.input.layers()
    }
    fn paints_own(&self, fragment: &Fragment) -> bool {
        self.input.paints_own(fragment)
    }
    fn polygon_style(
        &self,
        fragment: &Fragment,
    ) -> Option<&turbo_dom_layout::layout::value::PolygonSpec> {
        self.input.polygon_style(fragment)
    }

    fn painted_canvas(&self, width: u32, height: u32) {
        let mut work = self.work.get();
        work.paint_calls += 1;
        work.paint_canvas_pixels += u64::from(width) * u64::from(height);
        self.work.set(work);
    }
    fn scheduled_fragment(&self) {
        let mut work = self.work.get();
        work.scheduled_fragment_visits += 1;
        self.work.set(work);
    }
    fn opacity_group_alpha(&self, fragment: &Fragment) -> f32 {
        self.input.opacity_group_alpha(fragment)
    }
    fn opacity_group_begin(&self, fragment: &Fragment) {
        self.input.opacity_group_begin(fragment);
    }
    fn opacity_group_composited(&self, fragment: &Fragment) {
        self.input.opacity_group_composited(fragment);
    }
    fn own_paint(&self, fragment: &Fragment) {
        let mut work = self.work.get();
        work.own_paint_visits += 1;
        self.work.set(work);
        self.input.own_paint(fragment);
    }
}

pub(crate) fn copy_pixels(
    pixels: &tiny_skia::Pixmap,
    bounds: crate::DevicePixelRect,
    work: &Cell<SceneWorkStats>,
) -> Result<crate::DecodedScreenshot, String> {
    let output = crate::region::copy_pixels(pixels, bounds)?;
    let mut counts = work.get();
    counts.copy_calls += 1;
    counts.copied_pixels += u64::from(bounds.width) * u64::from(bounds.height);
    counts.copied_bytes += output.rgba().len() as u64;
    work.set(counts);
    Ok(output)
}

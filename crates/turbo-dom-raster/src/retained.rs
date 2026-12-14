//! Transactional retained pixels over immutable, fully laid-out scenes.
use crate::{
    DecodedScreenshot, DevicePixelRect, PreparedPaintScene, Rgba, SceneSource, SceneWorkStats,
};
use std::rc::Rc;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

/// Stable owner of a sequence of captures, independent of reusable DOM handles.
/// The embedder keeps this token for one document; it grants no guest access.
#[derive(Clone, Debug, Default)]
pub struct SceneOwner(Rc<()>);
impl SceneOwner {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

/// Top-left origin, tightly packed straight-alpha RGBA8 in the native painter's
/// sRGB byte convention. Scale is device pixels per CSS pixel, not a resampling step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasDescriptor {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub background: Rgba,
}
impl CanvasDescriptor {
    pub fn pixel_size(self) -> Result<(u32, u32), RenderError> {
        crate::screenshot_pixel_size(self.width, self.height, self.scale)
            .map_err(RenderError::Paint)
    }
}

/// An immutable capture and its frozen resources. Preparation may do full style
/// and layout work; presentation never reads a DOM, runs JS, or advances a clock.
/// Reuse an Rc for exact no-op presentation; distinct captures are compared in full.
pub struct PreparedScene {
    pub(crate) owner: SceneOwner,
    pub(crate) scene: Rc<PreparedPaintScene>,
    pub(crate) canvas: CanvasDescriptor,
    pub(crate) layers: crate::shadow_layers::ShadowLayers,
}
impl PreparedScene {
    pub fn new(
        owner: &SceneOwner,
        scene: Rc<PreparedPaintScene>,
        canvas: CanvasDescriptor,
    ) -> Result<Self, RenderError> {
        canvas.pixel_size()?;
        if scene.snapshot.has_unavailable_vector_clips() {
            return Err(RenderError::Paint(
                "vector clip representation unavailable".into(),
            ));
        }
        if scene.snapshot.paint_metadata().is_some_and(|metadata| {
            metadata
                .polygon_styles()
                .values()
                .any(|style| style.point_count() == 0)
        }) {
            return Err(RenderError::Paint(
                "polygon clip reference unavailable".into(),
            ));
        }
        let mut layers = scene.resources.shadow_layers.clone();
        if let Some(metadata) = scene.snapshot.paint_metadata() {
            layers.extend(
                metadata
                    .shadow_layers()
                    .iter()
                    .map(|(key, value)| (*key, value.clone())),
            );
        }
        Ok(Self {
            owner: owner.clone(),
            scene,
            canvas,
            layers,
        })
    }
}

/// Private renderer identity plus monotonic generation; reset invalidates all tokens.
#[derive(Clone, Debug)]
pub struct SceneRevision {
    renderer: Rc<()>,
    generation: u64,
}
impl PartialEq for SceneRevision {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.renderer, &other.renderer) && self.generation == other.generation
    }
}
impl Eq for SceneRevision {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FallbackPolicy {
    #[default]
    AllowFullRepaint,
    ReturnNeedsFullRepaint,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintMode {
    NoChange,
    Incremental,
    Full,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FullRepaintReason {
    FirstPresentation,
    CanvasChanged,
    ResourcesChanged,
    UnknownEffects,
    ContextChanged,
    TopologyChanged,
    UnboundedContent,
    LargeDamage,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderError {
    StaleRevision,
    ForeignOwner,
    ForeignSource,
    BudgetExceeded,
    Cancelled,
    NoFrame,
    InvalidRegion,
    InvalidConfig,
    RevisionExhausted,
    Paint(String),
}
impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "retained render: {self:?}")
    }
}
impl std::error::Error for RenderError {}

#[derive(Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);
impl CancellationToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    fn check(&self) -> Result<(), RenderError> {
        if self.0.load(Ordering::Relaxed) {
            Err(RenderError::Cancelled)
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
pub struct UpdateRequest {
    pub expected_base: Option<SceneRevision>,
    /// Optional tokens from either the old or next capture. Hints never restrict comparison.
    pub changed_roots: Vec<SceneSource>,
    pub fallback: FallbackPolicy,
    pub cancellation: CancellationToken,
}

/// Payload budgets are checked before allocating frame/output buffers. The region
/// painter additionally enforces its existing 256 MiB temporary-work ceiling.
/// Two immutable input scenes can coexist during an update; each is separately
/// admitted. Caller-owned captures and font shaping caches are not counted as pixels.
#[derive(Clone, Copy, Debug)]
pub struct RetainedRenderConfig {
    pub tile_size: u32,
    pub max_frame_bytes: usize,
    pub max_update_bytes: usize,
    pub max_resource_bytes: usize,
    pub max_tiles: usize,
    pub max_scene_items: usize,
}
impl Default for RetainedRenderConfig {
    fn default() -> Self {
        Self {
            tile_size: 128,
            max_frame_bytes: 64 * 1024 * 1024,
            max_update_bytes: 64 * 1024 * 1024,
            max_resource_bytes: 64 * 1024 * 1024,
            max_tiles: 65_536,
            max_scene_items: 100_000,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderWorkStats {
    /// Preparation happened before present; no capture/style/layout is performed here.
    pub capture_calls: u64,
    pub layout_calls: u64,
    pub examined_items: u64,
    pub paint: SceneWorkStats,
    pub damaged_pixels: u64,
    pub reused_tiles: u64,
    pub output_bytes: u64,
    /// Region painter's largest operation-local requested payload, not process RSS.
    pub peak_paint_bytes: u64,
}

/// Tiles are deterministic, nonoverlapping replacement bytes, never alpha-overlays.
/// On Full, replace the old canvas with the descriptor before applying the tile.
pub struct RgbaTile {
    pub bounds: DevicePixelRect,
    pub image: DecodedScreenshot,
}
impl RgbaTile {
    #[must_use]
    pub fn stride(&self) -> usize {
        self.bounds.width as usize * 4
    }
}
pub struct FrameDelta {
    pub from: Option<SceneRevision>,
    pub to: SceneRevision,
    pub canvas: CanvasDescriptor,
    pub dirty_rects: Vec<DevicePixelRect>,
    pub tiles: Vec<RgbaTile>,
    pub mode: PaintMode,
    pub fallback_reason: Option<FullRepaintReason>,
    pub stats: RenderWorkStats,
}
pub enum UpdateOutcome {
    Applied(Box<FrameDelta>),
    NeedsFullRepaint(FullRepaintReason),
}

struct RetainedFrame {
    scene: PreparedScene,
    revision: SceneRevision,
    pixels: DecodedScreenshot,
}
struct PendingUpdate {
    mode: PaintMode,
    reason: Option<FullRepaintReason>,
    bounds: Vec<DevicePixelRect>,
    stats: RenderWorkStats,
}
/// Single-thread-owned renderer. Scene and revision tokens deliberately use Rc;
/// callers synchronize externally. Returned tiles own their bytes after reset/drop.
pub struct RetainedRenderer {
    config: RetainedRenderConfig,
    identity: Rc<()>,
    frame: Option<RetainedFrame>,
}
impl RetainedRenderer {
    pub fn new(config: RetainedRenderConfig) -> Result<Self, RenderError> {
        if config.tile_size == 0
            || config.tile_size > 4096
            || config.max_scene_items == 0
            || config.max_tiles == 0
        {
            return Err(RenderError::InvalidConfig);
        }
        Ok(Self {
            config,
            identity: Rc::new(()),
            frame: None,
        })
    }
    pub fn reset(&mut self) {
        self.frame = None;
        self.identity = Rc::new(());
    }
    #[must_use]
    pub fn revision(&self) -> Option<SceneRevision> {
        self.frame.as_ref().map(|f| f.revision.clone())
    }

    pub fn present(
        &mut self,
        next: PreparedScene,
        request: &UpdateRequest,
    ) -> Result<UpdateOutcome, RenderError> {
        let PendingUpdate {
            mode,
            reason,
            bounds,
            mut stats,
        } = self.prepare(&next, request)?;
        if mode == PaintMode::Full && bounds.is_empty() {
            return Ok(UpdateOutcome::NeedsFullRepaint(
                reason.expect("full repaint reason"),
            ));
        }
        let tiles = paint_tiles(&next, &bounds, &request.cancellation, &mut stats)?;
        self.commit(next, request, mode, reason, bounds, tiles, stats)
    }

    fn prepare(
        &self,
        next: &PreparedScene,
        request: &UpdateRequest,
    ) -> Result<PendingUpdate, RenderError> {
        request.cancellation.check()?;
        self.validate_request(next, request)?;
        let canvas = next.canvas.pixel_size()?;
        self.admit_canvas(canvas)?;
        let items = crate::retained_damage::items(next, self.config)?;
        let mut stats = RenderWorkStats {
            examined_items: items.len() as u64,
            ..Default::default()
        };
        let plan = self.plan(next, &items, &mut stats)?;
        let (mode, reason, bounds) = self.regions(plan, canvas, request)?;
        admit_output(&bounds, self.config.max_update_bytes)?;
        Ok(PendingUpdate {
            mode,
            reason,
            bounds,
            stats,
        })
    }
    fn admit_canvas(&self, canvas: (u32, u32)) -> Result<(), RenderError> {
        let bytes = crate::region::rgba_len(canvas.0, canvas.1).map_err(RenderError::Paint)?;
        if bytes > self.config.max_frame_bytes
            || tile_count(canvas, self.config.tile_size) > self.config.max_tiles as u64
        {
            return Err(RenderError::BudgetExceeded);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn commit(
        &mut self,
        next: PreparedScene,
        request: &UpdateRequest,
        mode: PaintMode,
        reason: Option<FullRepaintReason>,
        bounds: Vec<DevicePixelRect>,
        tiles: Vec<RgbaTile>,
        mut stats: RenderWorkStats,
    ) -> Result<UpdateOutcome, RenderError> {
        let canvas = next.canvas.pixel_size()?;
        let output_bytes: usize = tiles.iter().map(|t| t.image.rgba().len()).sum();
        let generation = self
            .frame
            .as_ref()
            .map_or(Some(1), |f| f.revision.generation.checked_add(1))
            .ok_or(RenderError::RevisionExhausted)?;
        let to = SceneRevision {
            renderer: self.identity.clone(),
            generation,
        };
        let from = self.revision();
        // Every fallible operation finishes before retained bytes or tokens change.
        let replacement = if mode == PaintMode::Full {
            Some(copy_image(&tiles[0].image)?)
        } else {
            None
        };
        request.cancellation.check()?;
        let pixels = if let Some(image) = replacement {
            image
        } else {
            let mut pixels = self.frame.take().expect("non-full requires a frame").pixels;
            for tile in &tiles {
                replace_pixels(&mut pixels, tile);
            }
            pixels
        };
        stats.damaged_pixels = output_bytes as u64 / 4;
        stats.output_bytes = output_bytes as u64;
        stats.reused_tiles = if mode == PaintMode::Full {
            0
        } else {
            tile_count(canvas, self.config.tile_size) - bounds.len() as u64
        };
        self.frame = Some(RetainedFrame {
            scene: next,
            revision: to.clone(),
            pixels,
        });
        Ok(UpdateOutcome::Applied(Box::new(FrameDelta {
            from,
            to,
            canvas: self.frame.as_ref().unwrap().scene.canvas,
            dirty_rects: bounds,
            tiles,
            mode,
            fallback_reason: reason,
            stats,
        })))
    }

    fn validate_request(
        &self,
        next: &PreparedScene,
        request: &UpdateRequest,
    ) -> Result<(), RenderError> {
        if request.expected_base != self.revision() {
            return Err(RenderError::StaleRevision);
        }
        if self
            .frame
            .as_ref()
            .is_some_and(|f| !Rc::ptr_eq(&f.scene.owner.0, &next.owner.0))
        {
            return Err(RenderError::ForeignOwner);
        }
        if request.changed_roots.len() > self.config.max_scene_items {
            return Err(RenderError::BudgetExceeded);
        }
        for hint in &request.changed_roots {
            let in_next = next.scene.validate(hint).is_ok();
            let in_old = self
                .frame
                .as_ref()
                .is_some_and(|f| f.scene.scene.validate(hint).is_ok());
            if !in_next && !in_old {
                return Err(RenderError::ForeignSource);
            }
        }
        Ok(())
    }

    fn plan(
        &self,
        next: &PreparedScene,
        new: &[&turbo_dom_layout::Fragment],
        stats: &mut RenderWorkStats,
    ) -> Result<crate::retained_damage::Damage, RenderError> {
        let Some(old) = &self.frame else {
            return Ok(crate::retained_damage::Damage::Full(
                FullRepaintReason::FirstPresentation,
            ));
        };
        if old.scene.canvas != next.canvas {
            return Ok(crate::retained_damage::Damage::Full(
                FullRepaintReason::CanvasChanged,
            ));
        }
        if Rc::ptr_eq(&old.scene.scene, &next.scene) {
            return Ok(crate::retained_damage::Damage::Rects(Vec::new()));
        }
        let previous = crate::retained_damage::items(&old.scene, self.config)?;
        crate::retained_damage::compare(&old.scene, &previous, next, new, stats)
    }

    fn regions(
        &self,
        plan: crate::retained_damage::Damage,
        canvas: (u32, u32),
        request: &UpdateRequest,
    ) -> Result<(PaintMode, Option<FullRepaintReason>, Vec<DevicePixelRect>), RenderError> {
        use crate::retained_damage::Damage;
        match plan {
            Damage::Full(reason) => {
                if request.fallback == FallbackPolicy::ReturnNeedsFullRepaint {
                    return Ok((PaintMode::Full, Some(reason), Vec::new()));
                }
                Ok((
                    PaintMode::Full,
                    Some(reason),
                    vec![DevicePixelRect {
                        x: 0,
                        y: 0,
                        width: canvas.0,
                        height: canvas.1,
                    }],
                ))
            }
            Damage::Rects(rects) => {
                let bounds = crate::retained_damage::tiles(&rects, canvas, self.config.tile_size)?;
                if bounds.is_empty() {
                    return Ok((PaintMode::NoChange, None, bounds));
                }
                if bounds.len() as u64 == tile_count(canvas, self.config.tile_size) {
                    return self.regions(
                        Damage::Full(FullRepaintReason::LargeDamage),
                        canvas,
                        request,
                    );
                }
                Ok((PaintMode::Incremental, None, bounds))
            }
        }
    }

    /// Copy an admitted device-space region from the last committed frame.
    pub fn readback(&self, bounds: DevicePixelRect) -> Result<DecodedScreenshot, RenderError> {
        let frame = self.frame.as_ref().ok_or(RenderError::NoFrame)?;
        let (width, height) = (frame.pixels.width(), frame.pixels.height());
        if bounds.width == 0
            || bounds.height == 0
            || u64::from(bounds.x) + u64::from(bounds.width) > u64::from(width)
            || u64::from(bounds.y) + u64::from(bounds.height) > u64::from(height)
        {
            return Err(RenderError::InvalidRegion);
        }
        let bytes = bounds.width as usize * bounds.height as usize * 4;
        if bytes > self.config.max_update_bytes {
            return Err(RenderError::BudgetExceeded);
        }
        let mut rgba = buffer(bytes)?;
        for y in bounds.y..bounds.y + bounds.height {
            let start = (y as usize * width as usize + bounds.x as usize) * 4;
            rgba.extend_from_slice(&frame.pixels.rgba()[start..start + bounds.width as usize * 4]);
        }
        DecodedScreenshot::new(bounds.width, bounds.height, rgba).map_err(RenderError::Paint)
    }
}

fn buffer(bytes: usize) -> Result<Vec<u8>, RenderError> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(bytes)
        .map_err(|_| RenderError::BudgetExceeded)?;
    Ok(result)
}
fn copy_image(image: &DecodedScreenshot) -> Result<DecodedScreenshot, RenderError> {
    let mut rgba = buffer(image.rgba().len())?;
    rgba.extend_from_slice(image.rgba());
    DecodedScreenshot::new(image.width(), image.height(), rgba).map_err(RenderError::Paint)
}
fn replace_pixels(image: &mut DecodedScreenshot, tile: &RgbaTile) {
    let stride = image.width() as usize * 4;
    for y in 0..tile.bounds.height as usize {
        let start = (y + tile.bounds.y as usize) * stride + tile.bounds.x as usize * 4;
        image.rgba_mut()[start..start + tile.stride()]
            .copy_from_slice(&tile.image.rgba()[y * tile.stride()..(y + 1) * tile.stride()]);
    }
}
fn tile_count(canvas: (u32, u32), size: u32) -> u64 {
    u64::from(canvas.0.div_ceil(size)) * u64::from(canvas.1.div_ceil(size))
}

fn paint_tiles(
    scene: &PreparedScene,
    bounds: &[DevicePixelRect],
    cancellation: &CancellationToken,
    stats: &mut RenderWorkStats,
) -> Result<Vec<RgbaTile>, RenderError> {
    let canvas = scene.canvas.pixel_size()?;
    let work = std::cell::Cell::new(SceneWorkStats::default());
    let context = crate::shadow_layers::PaintContext {
        images: &scene.scene.resources.images,
        layers: &scene.layers,
        polygons: scene
            .scene
            .snapshot
            .paint_metadata()
            .map(turbo_dom_layout::layout_snapshot::SnapshotPaintMetadata::polygon_styles),
    };
    let input = crate::scene_work::WorkPaint {
        input: &context,
        work: &work,
    };
    let mut tiles = Vec::new();
    tiles
        .try_reserve_exact(bounds.len())
        .map_err(|_| RenderError::BudgetExceeded)?;
    for &bounds in bounds {
        cancellation.check()?;
        let (raw, mut alloc) = crate::paint_png::window_pixels_with_stats(
            scene.scene.snapshot.galley(),
            canvas,
            bounds,
            scene.canvas.background,
            &input,
            scene.canvas.scale,
            &[],
        )
        .map_err(RenderError::Paint)?;
        crate::prepared::admit_region_copy(&mut alloc).map_err(RenderError::Paint)?;
        stats.peak_paint_bytes = stats.peak_paint_bytes.max(alloc.peak_bytes as u64);
        let pixels = tiny_skia::Pixmap::from_vec(
            raw,
            tiny_skia::IntSize::from_wh(bounds.width, bounds.height).unwrap(),
        )
        .ok_or_else(|| RenderError::Paint("invalid region buffer".into()))?;
        let local = DevicePixelRect {
            x: 0,
            y: 0,
            width: bounds.width,
            height: bounds.height,
        };
        let image =
            crate::scene_work::copy_pixels(&pixels, local, &work).map_err(RenderError::Paint)?;
        tiles.push(RgbaTile { bounds, image });
    }
    stats.paint = work.get();
    Ok(tiles)
}

fn admit_output(bounds: &[DevicePixelRect], limit: usize) -> Result<(), RenderError> {
    let bytes = bounds.iter().try_fold(0usize, |n, b| {
        n.checked_add(b.width as usize * b.height as usize * 4)
            .ok_or(RenderError::BudgetExceeded)
    })?;
    if bytes > limit {
        return Err(RenderError::BudgetExceeded);
    }
    Ok(())
}

#[cfg(test)]
#[path = "retained_tests.rs"]
mod tests;

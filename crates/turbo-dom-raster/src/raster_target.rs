//! Canonical paint geometry is independent of the retained destination storage.
use tiny_skia::{
    BlendMode, FillRule, IntRect, Mask, Paint, Path, Pixmap, PixmapPaint, PixmapRef, Rect,
    Transform, WindowBudget, WindowMask, WindowPixmap, WindowSourceRef,
};

/// Static dispatch keeps the ordinary painter on its existing Pixmap operations.
pub(crate) trait RasterTarget: Sized {
    const WINDOWED: bool = false;
    type Reservation;
    type Alpha: AlphaCoverage;
    fn alpha_mask(
        &mut self,
        bounds: IntRect,
        path: &Path,
        rule: FillRule,
        xf: Transform,
    ) -> Option<Self::Alpha>;
    fn reserve_scratch(
        &mut self,
        bytes: usize,
        stage: AllocationStage,
    ) -> Option<Self::Reservation>;
    fn cull_own_box(
        &mut self,
        _fragment: &turbo_dom_layout::Fragment,
        _xf: Transform,
        _has_shadows: bool,
    ) -> bool {
        false
    }
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn storage_bounds(&self) -> IntRect;
    fn data_mut(&mut self) -> &mut [u8];
    fn fill_rect(&mut self, rect: Rect, paint: &Paint<'_>, xf: Transform, mask: Option<&Mask>);
    fn fill_path(
        &mut self,
        path: &Path,
        paint: &Paint<'_>,
        rule: FillRule,
        xf: Transform,
        mask: Option<&Mask>,
    );
    fn draw_image(
        &mut self,
        x: i32,
        y: i32,
        source: PixmapRef<'_>,
        paint: PixmapPaint,
        xf: Transform,
        mask: Option<&Mask>,
    );
    fn draw_captured_source(
        &mut self,
        _spec: tiny_skia::SparseSourceSpec,
        _generate: impl FnMut(&mut Self, IntRect) -> Option<(Pixmap, Self::Reservation)>,
    ) -> bool {
        unreachable!("window source path is const-disabled for full Pixmap targets")
    }
    fn capture_region(
        &mut self,
        _size: (u32, u32),
        _bounds: IntRect,
        _draw: impl FnOnce(&mut Self),
    ) -> Option<(Pixmap, Self::Reservation)> {
        unreachable!("window capture is const-disabled for full Pixmap targets")
    }
    fn refuse(&mut self, _message: &str) {
        unreachable!("window admission is const-disabled for full Pixmap targets")
    }
    fn record_extra_requested(&mut self, _bytes: usize, _stage: AllocationStage) {}
    fn paint_layer(
        &mut self,
        bounds: IntRect,
        opacity: f32,
        blend: BlendMode,
        draw: impl FnOnce(&mut Self),
    );
    fn apply_path(&mut self, path: &Path, rule: FillRule, xf: Transform, invert: bool);
}

impl RasterTarget for Pixmap {
    type Reservation = ();
    type Alpha = Mask;
    fn alpha_mask(
        &mut self,
        bounds: IntRect,
        path: &Path,
        rule: FillRule,
        xf: Transform,
    ) -> Option<Mask> {
        let mut mask = Mask::new(bounds.width(), bounds.height())?;
        let local =
            Transform::from_translate(-bounds.x() as f32, -bounds.y() as f32).pre_concat(xf);
        mask.fill_path(path, rule, true, local);
        Some(mask)
    }
    fn reserve_scratch(&mut self, _bytes: usize, _stage: AllocationStage) -> Option<()> {
        Some(())
    }
    fn width(&self) -> u32 {
        self.width()
    }
    fn height(&self) -> u32 {
        self.height()
    }
    fn storage_bounds(&self) -> IntRect {
        IntRect::from_xywh(0, 0, self.width(), self.height()).unwrap()
    }
    fn data_mut(&mut self) -> &mut [u8] {
        self.data_mut()
    }
    fn fill_rect(&mut self, rect: Rect, paint: &Paint<'_>, xf: Transform, mask: Option<&Mask>) {
        self.fill_rect(rect, paint, xf, mask);
    }
    fn fill_path(
        &mut self,
        path: &Path,
        paint: &Paint<'_>,
        rule: FillRule,
        xf: Transform,
        mask: Option<&Mask>,
    ) {
        self.fill_path(path, paint, rule, xf, mask);
    }
    fn draw_image(
        &mut self,
        x: i32,
        y: i32,
        source: PixmapRef<'_>,
        paint: PixmapPaint,
        xf: Transform,
        mask: Option<&Mask>,
    ) {
        self.draw_pixmap(x, y, source, &paint, xf, mask);
    }
    fn paint_layer(
        &mut self,
        bounds: IntRect,
        opacity: f32,
        blend: BlendMode,
        draw: impl FnOnce(&mut Self),
    ) {
        let mut layer =
            Pixmap::new(bounds.width(), bounds.height()).expect("layer within admitted canvas");
        draw(&mut layer);
        let paint = PixmapPaint {
            opacity,
            blend_mode: blend,
            ..PixmapPaint::default()
        };
        self.draw_pixmap(
            bounds.x(),
            bounds.y(),
            layer.as_ref(),
            &paint,
            Transform::identity(),
            None,
        );
    }
    fn apply_path(&mut self, path: &Path, rule: FillRule, xf: Transform, invert: bool) {
        let mut mask = Mask::new(self.width(), self.height()).expect("mask within admitted canvas");
        mask.fill_path(path, rule, true, xf);
        if invert {
            mask.invert();
        }
        self.apply_mask(&mask);
    }
}

pub(crate) trait AlphaCoverage {
    fn alpha(&self, x: u32, y: u32) -> u8;
}
impl AlphaCoverage for Mask {
    fn alpha(&self, x: u32, y: u32) -> u8 {
        if x >= self.width() || y >= self.height() {
            0
        } else {
            self.data()[(y * self.width() + x) as usize]
        }
    }
}
pub(crate) struct WindowAlpha {
    mask: WindowMask,
    window: IntRect,
    _storage: Reservation,
}
impl AlphaCoverage for WindowAlpha {
    fn alpha(&self, x: u32, y: u32) -> u8 {
        if x < self.window.left() as u32
            || x >= self.window.right() as u32
            || y < self.window.top() as u32
            || y >= self.window.bottom() as u32
        {
            return 0;
        }
        self.mask.data()[((y - self.window.top() as u32) * self.window.width() + x
            - self.window.left() as u32) as usize]
    }
}

/// Tracked heap payload and own-content certificates.
/// Excludes allocator overhead, stack Probe and inherited path/scan/font metadata.
/// Source and replay buffers are included; `planning_stack_bytes` is separate.
/// Decoded resources are retained by preparation, not allocated by this paint call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowAllocations {
    pub live_bytes: usize,
    pub peak_bytes: usize,
    pub cumulative_bytes: u64,
    pub output_bytes: u64,
    pub returned_bytes: u64,
    pub layer_bytes: u64,
    pub mask_bytes: u64,
    pub raster_row_bytes: u64,
    pub planning_bytes: u64,
    pub glyph_row_bytes: u64,
    pub image_source_bytes: u64,
    pub image_scratch_bytes: u64,
    pub certified_own_boxes_skipped: u64,
    pub unknown_non_box: u64,
    pub unknown_transform: u64,
    pub unknown_effects: u64,
    pub unknown_geometry: u64,
    pub raster_window_constructions: u64,
    pub source_planning_calls: u64,
    pub source_requested_pixels: u64,
    pub source_reads: u64,
    pub source_gathers: u64,
    pub planning_stack_bytes: usize,
    pub source_plan_no_hit: u64,
    pub mask_constructions: u64,
}
#[derive(Clone, Copy)]
pub(crate) enum AllocationStage {
    Output,
    Layer,
    Mask,
    RasterRows,
    Planning,
    GlyphRow,
    ImageSource,
    ImageScratch,
}
struct Ledger {
    limit: usize,
    stats: WindowAllocations,
}
#[derive(Clone)]
struct Account(std::rc::Rc<std::cell::RefCell<Ledger>>);
pub(crate) struct Reservation {
    account: Account,
    bytes: usize,
}
impl Drop for Reservation {
    fn drop(&mut self) {
        self.account.0.borrow_mut().stats.live_bytes -= self.bytes;
    }
}
impl Account {
    fn reserve(&self, bytes: usize, stage: AllocationStage) -> Result<Reservation, String> {
        let mut ledger = self.0.borrow_mut();
        let mut next = ledger.stats;
        let live = next
            .live_bytes
            .checked_add(bytes)
            .ok_or("region payload arithmetic overflow")?;
        if live > ledger.limit {
            return Err("region aggregate payload budget exceeded".into());
        }
        next.live_bytes = live;
        next.peak_bytes = next.peak_bytes.max(live);
        next.cumulative_bytes = next
            .cumulative_bytes
            .checked_add(bytes as u64)
            .ok_or("region allocation counter overflow")?;
        let field = match stage {
            AllocationStage::Output => &mut next.output_bytes,
            AllocationStage::Layer => &mut next.layer_bytes,
            AllocationStage::Mask => &mut next.mask_bytes,
            AllocationStage::RasterRows => &mut next.raster_row_bytes,
            AllocationStage::Planning => &mut next.planning_bytes,
            AllocationStage::GlyphRow => &mut next.glyph_row_bytes,
            AllocationStage::ImageSource => &mut next.image_source_bytes,
            AllocationStage::ImageScratch => &mut next.image_scratch_bytes,
        };
        *field = field
            .checked_add(bytes as u64)
            .ok_or("region stage counter overflow")?;
        ledger.stats = next;
        Ok(Reservation {
            account: self.clone(),
            bytes,
        })
    }
    fn record_planning(
        &self,
        cost: tiny_skia::SourcePlanningCost,
        metadata: usize,
    ) -> Result<(), String> {
        let mut ledger = self.0.borrow_mut();
        let mut next = ledger.stats;
        let replay = cost
            .replay_backing_bytes()
            .checked_add(cost.replay_scratch_bytes())
            .ok_or("planning size overflow")?;
        // Current raster rows were recorded by raster(); they overlap the replay
        // but are not a second allocation event here. Metadata is recorded once
        // by its retained reservation immediately after this receipt.
        let current_rows = cost.target_bytes() - cost.replay_backing_bytes();
        let peak = next
            .live_bytes
            .checked_add(current_rows)
            .and_then(|v| v.checked_add(replay))
            .and_then(|v| v.checked_add(metadata))
            .ok_or("planning peak overflow")?;
        if peak > ledger.limit {
            return Err("region aggregate planning budget exceeded".into());
        }
        next.peak_bytes = next.peak_bytes.max(peak);
        next.planning_bytes = next
            .planning_bytes
            .checked_add(replay as u64)
            .ok_or("planning counter overflow")?;
        next.cumulative_bytes = next
            .cumulative_bytes
            .checked_add(replay as u64)
            .ok_or("planning counter overflow")?;
        next.planning_stack_bytes = next.planning_stack_bytes.max(cost.probe_bytes());
        ledger.stats = next;
        Ok(())
    }
    fn remaining(&self) -> usize {
        let ledger = self.0.borrow();
        ledger.limit - ledger.stats.live_bytes
    }
}

/// Preserve the existing backend/admission diagnostic payloads across checked steps.
enum CheckedError {
    Backend(tiny_skia::WindowError),
    Admission(String),
}
impl std::fmt::Debug for CheckedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Backend(error) => std::fmt::Debug::fmt(error, f),
            Self::Admission(error) => std::fmt::Debug::fmt(error, f),
        }
    }
}

/// Compact target sharing aggregate heap admission with its layers and masks.
/// Errors are sticky: an incomplete render is never returned as a successful image.
pub(crate) struct WindowTarget {
    width: u32,
    height: u32,
    window: IntRect,
    data: Vec<u8>,
    account: Account,
    storage: Reservation,
    error: Option<String>,
}
impl WindowTarget {
    pub(crate) fn new(
        width: u32,
        height: u32,
        window: IntRect,
        limit: usize,
    ) -> Result<Self, String> {
        let account = Account(std::rc::Rc::new(std::cell::RefCell::new(Ledger {
            limit,
            stats: WindowAllocations::default(),
        })));
        Self::allocate(width, height, window, account, AllocationStage::Output)
    }
    fn allocate(
        width: u32,
        height: u32,
        window: IntRect,
        account: Account,
        stage: AllocationStage,
    ) -> Result<Self, String> {
        WindowPixmap::required_bytes(width, height, window)
            .map_err(|e| format!("region destination: {e:?}"))?;
        let len = (window.width() as usize)
            .checked_mul(window.height() as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or("region destination overflow")?;
        let storage = account.reserve(len, stage)?;
        let mut data = Vec::new();
        data.try_reserve_exact(len)
            .map_err(|_| "cannot allocate region destination".to_string())?;
        data.resize(len, 0);
        Ok(Self {
            width,
            height,
            window,
            data,
            account,
            storage,
            error: None,
        })
    }
    pub(crate) fn allocations(&self) -> WindowAllocations {
        self.account.0.borrow().stats
    }
    pub(crate) fn finish(self) -> Result<Vec<u8>, String> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(self.data),
        }
    }
    fn checked<T, E: std::fmt::Debug>(&mut self, result: Result<T, E>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.fail(error);
                None
            }
        }
    }
    fn raster_step<T>(&mut self, draw: impl FnOnce(&mut WindowPixmap<'_>) -> T) -> Option<T> {
        if self.error.is_some() {
            return None;
        }
        let required = self.checked(WindowPixmap::required_bytes(
            self.width,
            self.height,
            self.window,
        ))?;
        let _rows =
            self.reserve_scratch(required - self.data.len(), AllocationStage::RasterRows)?;
        let result = WindowPixmap::new(
            &mut self.data,
            self.width,
            self.height,
            self.window,
            WindowBudget::new(required),
        );
        match result {
            Ok(mut target) => {
                self.account
                    .0
                    .borrow_mut()
                    .stats
                    .raster_window_constructions += 1;
                Some(draw(&mut target))
            }
            Err(error) => {
                self.error = Some(format!("region raster: {error:?}"));
                None
            }
        }
    }
    fn raster(&mut self, draw: impl FnOnce(&mut WindowPixmap<'_>)) {
        let _ = self.raster_step(draw);
    }
    fn plan_source<P>(
        &mut self,
        plan: impl FnOnce(&WindowPixmap<'_>, WindowBudget) -> Result<Option<P>, tiny_skia::WindowError>,
    ) -> Option<P> {
        let account = self.account.clone();
        let outcome = self.raster_step(|target| {
            let cost = target
                .source_planning_cost()
                .map_err(CheckedError::Backend)?;
            let limit = account.remaining() + cost.target_bytes();
            let bytes = cost.replay_backing_bytes() + cost.replay_scratch_bytes();
            let _replay = account
                .reserve(bytes, AllocationStage::Planning)
                .map_err(CheckedError::Admission)?;
            plan(target, WindowBudget::new(limit)).map_err(CheckedError::Backend)
        })?;
        let result = self.checked(outcome)?;
        let mut ledger = self.account.0.borrow_mut();
        ledger.stats.source_planning_calls += 1;
        if result.is_none() {
            ledger.stats.source_plan_no_hit += 1;
        }
        result
    }
    fn sparse_storage(
        &mut self,
        plan: &tiny_skia::SparseSourcePlan,
    ) -> Option<(Vec<u8>, Reservation, Reservation)> {
        let metadata = self.reserve_scratch(plan.retained_bytes(), AllocationStage::Planning)?;
        let bytes = self.checked(
            plan.source_pixels()
                .checked_mul(4)
                .ok_or("sparse source length overflow"),
        )?;
        let storage = self.reserve_scratch(bytes, AllocationStage::ImageSource)?;
        let mut pixels = Vec::new();
        self.checked(
            pixels
                .try_reserve_exact(bytes)
                .map_err(|_| "sparse source allocation failed"),
        )?;
        Some((pixels, metadata, storage))
    }
    fn sparse_source(
        &mut self,
        spec: tiny_skia::SparseSourceSpec,
        mut generate: impl FnMut(&mut Self, IntRect) -> Option<(Pixmap, Reservation)>,
    ) -> Option<bool> {
        let account = self.account.clone();
        let outcome = self.raster_step(|target| {
            let cost = target.source_planning_cost()?;
            let limit = account.remaining() + cost.target_bytes();
            target
                .plan_sparse_source(spec, WindowBudget::new(limit))
                .map(|plan| (cost, plan))
        })?;
        let (cost, plan) = self.checked(outcome)?;
        let accounting = self.account.record_planning(
            cost,
            plan.as_ref()
                .map_or(0, tiny_skia::SparseSourcePlan::retained_bytes),
        );
        self.checked(accounting)?;
        let Some(plan) = plan else {
            let mut ledger = self.account.0.borrow_mut();
            ledger.stats.source_planning_calls += 1;
            ledger.stats.source_plan_no_hit += 1;
            return Some(true);
        };
        {
            let mut ledger = self.account.0.borrow_mut();
            ledger.stats.planning_stack_bytes = ledger
                .stats
                .planning_stack_bytes
                .max(plan.stack_probe_bytes());
            ledger.stats.source_planning_calls += 2;
            ledger.stats.source_requested_pixels += plan.source_pixels() as u64;
            ledger.stats.source_reads += plan.retained_lanes() * 3;
            ledger.stats.source_gathers += plan.gather_calls() * 3;
        }
        let (mut pixels, _metadata, _pixels) = self.sparse_storage(&plan)?;
        let width = match spec {
            tiny_skia::SparseSourceSpec::Image(v) => v.source_size().width(),
            tiny_skia::SparseSourceSpec::Rectangle { source, .. } => source.width(),
        };
        if !self.fill_sparse_pixels(&plan, width, &mut pixels, &mut generate) {
            return Some(self.error.is_some());
        }
        let source = plan
            .source(&pixels)
            .expect("generated exact ordered coverage");
        let result = self.raster_step(|target| {
            target.draw_sparse_source(&plan, source, 1.0, BlendMode::SourceOver)
        })?;
        self.checked(result)?;
        Some(true)
    }
    fn layer_step(
        &mut self,
        bounds: IntRect,
        opacity: f32,
        blend: BlendMode,
        draw: impl FnOnce(&mut Self),
    ) -> Option<()> {
        let plan = self.plan_source(|target, budget| {
            target.plan_nearest_layer(
                bounds.x(),
                bounds.y(),
                bounds.width(),
                bounds.height(),
                budget,
            )
        })?;
        let allocation = Self::allocate(
            bounds.width(),
            bounds.height(),
            plan.source_window(),
            self.account.clone(),
            AllocationStage::Layer,
        );
        let mut child = self.checked(allocation)?;
        draw(&mut child);
        self.checked(child.error.take().map_or(Ok(()), Err))?;
        let source = WindowSourceRef::new(&child.data, child.width, child.height, child.window)
            .expect("owned source geometry validated at allocation");
        let result =
            self.raster_step(|target| target.draw_nearest_layer(&plan, source, opacity, blend))?;
        self.checked(result)
    }
    fn apply_step(
        &mut self,
        path: &Path,
        rule: FillRule,
        xf: Transform,
        invert: bool,
    ) -> Option<()> {
        let required = self.checked(WindowMask::required_bytes(
            self.width,
            self.height,
            self.window,
        ))?;
        let _mask = self.reserve_scratch(required, AllocationStage::Mask)?;
        let mut mask = self.checked(WindowMask::new(
            self.width,
            self.height,
            self.window,
            WindowBudget::new(required),
        ))?;
        self.account.0.borrow_mut().stats.mask_constructions += 1;
        mask.fill_path(path, rule, true, xf);
        if invert {
            for alpha in mask.data_mut() {
                *alpha = 255 - *alpha;
            }
        }
        let result = self.raster_step(|target| target.apply_window_mask(&mask))?;
        self.checked(result)
    }
    fn fill_sparse_pixels(
        &mut self,
        plan: &tiny_skia::SparseSourcePlan,
        width: u32,
        pixels: &mut Vec<u8>,
        generate: &mut impl FnMut(&mut Self, IntRect) -> Option<(Pixmap, Reservation)>,
    ) -> bool {
        let mut indices = plan.indices().peekable();
        while let Some(first) = indices.next() {
            let mut last = first;
            while indices
                .peek()
                .is_some_and(|next| *next == last + 1 && *next / width == first / width)
            {
                last = indices.next().unwrap();
            }
            let capture = IntRect::from_xywh(
                (first % width) as i32,
                (first / width) as i32,
                last - first + 1,
                1,
            )
            .unwrap();
            let Some((source, _storage)) = generate(self, capture) else {
                return false;
            };
            if source.width() != capture.width() || source.height() != 1 {
                self.fail("sparse generator returned foreign capture");
                return false;
            }
            pixels.extend_from_slice(source.data());
        }
        true
    }
    fn fail(&mut self, error: impl std::fmt::Debug) {
        self.error = Some(format!("region paint: {error:?}"));
    }
}
impl RasterTarget for WindowTarget {
    const WINDOWED: bool = true;
    type Reservation = Reservation;
    type Alpha = WindowAlpha;
    fn alpha_mask(
        &mut self,
        bounds: IntRect,
        path: &Path,
        rule: FillRule,
        xf: Transform,
    ) -> Option<WindowAlpha> {
        let captured = self.window.intersect(&bounds)?;
        let window = IntRect::from_xywh(
            captured.x() - bounds.x(),
            captured.y() - bounds.y(),
            captured.width(),
            captured.height(),
        )?;
        let required = self.checked(WindowMask::required_bytes(
            bounds.width(),
            bounds.height(),
            window,
        ))?;
        let storage = self.reserve_scratch(required, AllocationStage::Mask)?;
        let mut mask = self.checked(WindowMask::new(
            bounds.width(),
            bounds.height(),
            window,
            WindowBudget::new(required),
        ))?;
        self.account.0.borrow_mut().stats.mask_constructions += 1;
        let local =
            Transform::from_translate(-bounds.x() as f32, -bounds.y() as f32).pre_concat(xf);
        mask.fill_path(path, rule, true, local);
        Some(WindowAlpha {
            mask,
            window,
            _storage: storage,
        })
    }
    fn reserve_scratch(&mut self, bytes: usize, stage: AllocationStage) -> Option<Reservation> {
        match self.account.reserve(bytes, stage) {
            Ok(reservation) => Some(reservation),
            Err(error) => {
                self.fail(error);
                None
            }
        }
    }
    fn cull_own_box(
        &mut self,
        f: &turbo_dom_layout::Fragment,
        xf: Transform,
        has_shadows: bool,
    ) -> bool {
        let turbo_dom_layout::FragmentContent::Box {
            border,
            border_radius,
            gradient,
            transform,
            ..
        } = &f.content
        else {
            self.account.0.borrow_mut().stats.unknown_non_box += 1;
            return false;
        };
        if !xf.is_identity() || transform.is_some() {
            self.account.0.borrow_mut().stats.unknown_transform += 1;
            return false;
        }
        if has_shadows
            || gradient.is_some()
            || border_radius.is_rounded()
            || [&border.top, &border.right, &border.bottom, &border.left]
                .iter()
                .any(|side| side.width != 0)
        {
            self.account.0.borrow_mut().stats.unknown_effects += 1;
            return false;
        }
        let values = [f.x, f.y, f.width, f.height, f.x + f.width, f.y + f.height];
        if values
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0 || *v >= i32::MAX as f32 || v.fract() != 0.0)
        {
            self.account.0.borrow_mut().stats.unknown_geometry += 1;
            return false;
        }
        let Some(bounds) =
            IntRect::from_xywh(f.x as i32, f.y as i32, f.width as u32, f.height as u32)
        else {
            self.account.0.borrow_mut().stats.unknown_geometry += 1;
            return false;
        };
        if bounds.intersect(&self.window).is_some() {
            return false;
        }
        self.account
            .0
            .borrow_mut()
            .stats
            .certified_own_boxes_skipped += 1;
        true
    }
    fn width(&self) -> u32 {
        self.width
    }
    fn height(&self) -> u32 {
        self.height
    }
    fn storage_bounds(&self) -> IntRect {
        self.window
    }
    fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
    fn fill_rect(&mut self, rect: Rect, paint: &Paint<'_>, xf: Transform, mask: Option<&Mask>) {
        self.raster(|p| p.fill_rect(rect, paint, xf, mask));
    }
    fn fill_path(
        &mut self,
        path: &Path,
        paint: &Paint<'_>,
        rule: FillRule,
        xf: Transform,
        mask: Option<&Mask>,
    ) {
        self.raster(|p| p.fill_path(path, paint, rule, xf, mask));
    }
    fn draw_image(
        &mut self,
        x: i32,
        y: i32,
        source: PixmapRef<'_>,
        paint: PixmapPaint,
        xf: Transform,
        mask: Option<&Mask>,
    ) {
        self.raster(|p| p.draw_pixmap(x, y, source, &paint, xf, mask));
    }
    fn draw_captured_source(
        &mut self,
        spec: tiny_skia::SparseSourceSpec,
        generate: impl FnMut(&mut Self, IntRect) -> Option<(Pixmap, Self::Reservation)>,
    ) -> bool {
        self.sparse_source(spec, generate).unwrap_or(true)
    }
    fn capture_region(
        &mut self,
        size: (u32, u32),
        bounds: IntRect,
        draw: impl FnOnce(&mut Self),
    ) -> Option<(Pixmap, Reservation)> {
        let allocation = Self::allocate(
            size.0,
            size.1,
            bounds,
            self.account.clone(),
            AllocationStage::ImageSource,
        );
        let mut child = self.checked(allocation)?;
        draw(&mut child);
        self.checked(child.error.take().map_or(Ok(()), Err))?;
        let size = tiny_skia::IntSize::from_wh(bounds.width(), bounds.height()).unwrap();
        let pixels = self.checked(
            Pixmap::from_vec(child.data, size).ok_or("captured source storage is invalid"),
        )?;
        Some((pixels, child.storage))
    }
    fn refuse(&mut self, message: &str) {
        self.fail(message);
    }
    fn record_extra_requested(&mut self, bytes: usize, stage: AllocationStage) {
        let mut ledger = self.account.0.borrow_mut();
        let Some(cumulative) = ledger.stats.cumulative_bytes.checked_add(bytes as u64) else {
            drop(ledger);
            self.fail("region cumulative work counter overflow");
            return;
        };
        let field = match stage {
            AllocationStage::ImageScratch => &mut ledger.stats.image_scratch_bytes,
            _ => unreachable!("only repeated image tap weights use transient cumulative records"),
        };
        let Some(value) = field.checked_add(bytes as u64) else {
            drop(ledger);
            self.fail("region stage work counter overflow");
            return;
        };
        *field = value;
        ledger.stats.cumulative_bytes = cumulative;
    }
    fn paint_layer(
        &mut self,
        bounds: IntRect,
        opacity: f32,
        blend: BlendMode,
        draw: impl FnOnce(&mut Self),
    ) {
        let _ = self.layer_step(bounds, opacity, blend, draw);
    }
    fn apply_path(&mut self, path: &Path, rule: FillRule, xf: Transform, invert: bool) {
        let _ = self.apply_step(path, rule, xf, invert);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_layers_masks_and_live_budget_are_separate_from_canonical_area() {
        let window = IntRect::from_xywh(407, 301, 16, 12).unwrap();
        let mut target = WindowTarget::new(1024, 1024, window, 256 * 1024).unwrap();
        target.paint_layer(
            IntRect::from_xywh(0, 0, 1024, 1024).unwrap(),
            0.7,
            BlendMode::SourceOver,
            |child| {
                let rect = Rect::from_xywh(0.0, 0.0, 1024.0, 1024.0).unwrap();
                let mut paint = Paint::default();
                paint.set_color_rgba8(10, 100, 210, 200);
                child.fill_rect(rect, &paint, Transform::identity(), None);
                let path = tiny_skia::PathBuilder::from_rect(rect);
                child.apply_path(&path, FillRule::Winding, Transform::identity(), false);
            },
        );
        let stats = target.allocations();
        assert_eq!(stats.output_bytes, 16 * 12 * 4);
        assert!(stats.layer_bytes > 0 && stats.layer_bytes < 4096);
        assert!(stats.mask_bytes > 0 && stats.planning_bytes > 0 && stats.raster_row_bytes > 0);
        assert_eq!(stats.live_bytes, 16 * 12 * 4);
        assert!(stats.peak_bytes < 256 * 1024);
        target.finish().unwrap();
        let mut no_hit = WindowTarget::new(1024, 1024, window, 256 * 1024).unwrap();
        no_hit.paint_layer(
            IntRect::from_xywh(900, 900, 4, 4).unwrap(),
            1.0,
            BlendMode::SourceOver,
            |_| panic!("no source footprint must not paint a child"),
        );
        assert!(no_hit.allocations().planning_bytes > 0);
        assert_eq!(no_hit.allocations().layer_bytes, 0);
        no_hit.finish().unwrap();
        let mut refused = WindowTarget::new(1024, 1024, window, 1024).unwrap();
        refused.fill_rect(
            Rect::from_xywh(0.0, 0.0, 1024.0, 1024.0).unwrap(),
            &Paint::default(),
            Transform::identity(),
            None,
        );
        assert!(refused.finish().is_err());
    }
}

#[cfg(test)]
mod canonical_boundary_tests {
    use super::*;
    #[test]
    fn canonical_root_gradient_retains_tile_and_large_float_coordinate_phase() {
        for (width, height, window) in [
            (8200, 3, IntRect::from_xywh(8188, 0, 12, 3).unwrap()),
            (3, 8200, IntRect::from_xywh(0, 8188, 3, 12).unwrap()),
            (
                16_777_240,
                1,
                IntRect::from_xywh(16_777_212, 0, 28, 1).unwrap(),
            ),
        ] {
            let mut reference = Pixmap::new(width, height).unwrap();
            let mut capture = WindowTarget::new(width, height, window, 1024 * 1024).unwrap();
            let paint = Paint {
                shader: tiny_skia::LinearGradient::new(
                    tiny_skia::Point::from_xy(window.x() as f32 - 0.375, window.y() as f32 - 0.25),
                    tiny_skia::Point::from_xy(
                        window.right() as f32 + 0.25,
                        window.bottom() as f32 + 0.375,
                    ),
                    vec![
                        tiny_skia::GradientStop::new(
                            0.0,
                            tiny_skia::Color::from_rgba8(247, 31, 83, 128),
                        ),
                        tiny_skia::GradientStop::new(
                            1.0,
                            tiny_skia::Color::from_rgba8(3, 117, 231, 241),
                        ),
                    ],
                    tiny_skia::SpreadMode::Pad,
                    Transform::identity(),
                )
                .unwrap(),
                ..Paint::default()
            };
            let rect = Rect::from_xywh(0.0, 0.0, width as f32, height as f32).unwrap();
            reference.fill_rect(rect, &paint, Transform::identity(), None);
            capture.fill_rect(rect, &paint, Transform::identity(), None);
            let stats = capture.allocations();
            let bytes = capture.finish().unwrap();
            let mut expected = Vec::new();
            for y in window.top()..window.bottom() {
                let from = (y as usize * width as usize + window.left() as usize) * 4;
                expected
                    .extend_from_slice(&reference.data()[from..from + window.width() as usize * 4]);
            }
            assert_eq!(
                bytes, expected,
                "canonical{width}x{height} window{window:?}"
            );
            assert!(stats.peak_bytes < 1024 * 1024);
        }
    }
}

#[cfg(test)]
#[path = "raster_target_coverage_tests.rs"]
mod coverage_controls;

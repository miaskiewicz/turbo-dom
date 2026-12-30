use crate::{
    image_paint, lay_out_with_shadow_layers, paint_height, paint_png, paint_svg, parse_document,
    screenshot_canvas_background, Fragment, FragmentContent, ImageAssets, Rgba, ScreenshotOptions,
    Viewport,
};

/// An immutable, owned snapshot of a screenshot's layout and decoded resources.
///
/// Prepare once per document revision, then call [`Self::png`] or [`Self::svg`] any
/// number of times without parsing, decoding or laying out again. All inputs are
/// consumed into the prepared display list and owned image pixels; no caller data
/// is borrowed. Mutating HTML, CSS, viewport, fonts, image metadata/bytes, canvas
/// contents or IDL state requires constructing a replacement snapshot. Keeping
/// both snapshots alive is safe: neither can change the other's output.
///
/// This explicit lifetime avoids a partial cache key or a caller-maintained
/// revision number silently reusing stale font/layout state. No global scene cache
/// exists, and dropping the snapshot releases its retained resources.
pub struct PreparedScreenshot {
    galley: Fragment,
    decoded: image_paint::DecodedAssets,
    width: u32,
    height: u32,
    background: Rgba,
    scale: f64,
    masks: Vec<crate::ScreenshotMask>,
    shadow_layers: crate::shadow_layers::ShadowLayers,
    polygon_styles: crate::shadow_layers::PolygonStyles,
    paint_admission: crate::shadow_layers::PaintAdmission,
}

pub(crate) fn admit_region_copy(allocations: &mut crate::RegionPaintStats) -> Result<(), String> {
    // The straight-alpha return buffer overlaps the retained premultiplied
    // destination. Admit and report that copy before allocating it.
    let returned =
        usize::try_from(allocations.output_bytes).map_err(|_| "region return size overflow")?;
    let copy_peak = allocations
        .live_bytes
        .checked_add(returned)
        .ok_or("region copy size overflow")?;
    if copy_peak > 256 * 1024 * 1024 {
        return Err("region aggregate copy budget exceeded".into());
    }
    allocations.peak_bytes = allocations.peak_bytes.max(copy_peak);
    allocations.cumulative_bytes = allocations
        .cumulative_bytes
        .checked_add(returned as u64)
        .ok_or("region copy counter overflow")?;
    allocations.returned_bytes = returned as u64;
    Ok(())
}

impl PreparedScreenshot {
    pub(crate) fn from_scene(
        scene: &crate::PreparedPaintScene,
        width: u32,
        height: u32,
        background: Rgba,
        scale: f64,
    ) -> Self {
        Self {
            galley: scene.snapshot.galley().clone(),
            decoded: scene.resources.images.clone(),
            shadow_layers: {
                let mut layers = scene.resources.shadow_layers.clone();
                if let Some(metadata) = scene.snapshot.paint_metadata() {
                    layers.extend(
                        metadata
                            .shadow_layers()
                            .iter()
                            .map(|(key, value)| (*key, value.clone())),
                    );
                }
                layers
            },
            polygon_styles: scene
                .snapshot
                .paint_metadata()
                .map_or_else(Default::default, |metadata| {
                    metadata.polygon_styles().clone()
                }),
            // Scene construction rejects unavailable 3D paint before this handoff.
            paint_admission: crate::shadow_layers::PaintAdmission {
                unavailable_vector_clips: scene.snapshot.has_unavailable_vector_clips(),
                unavailable_3d_transform: scene.snapshot.has_unavailable_3d_transform_paint(),
            },
            width,
            height,
            background,
            scale,
            masks: Vec::new(),
        }
    }

    /// Full prepared canvas dimensions in device pixels, with the same scale and
    /// allocation-budget validation as painting. Does not paint or allocate pixels.
    pub fn pixel_size(&self) -> Result<(u32, u32), String> {
        crate::screenshot_pixel_size(self.width, self.height, self.scale)
    }

    /// Paint the full canvas to straight-alpha RGBA8 without encoding it.
    /// The same source canvas size and resource policies as [`Self::png`] apply.
    pub fn rgba(&self) -> Result<crate::DecodedScreenshot, String> {
        let pixels = self.pixmap()?;
        crate::region::copy_pixels(
            &pixels,
            crate::DevicePixelRect {
                x: 0,
                y: 0,
                width: pixels.width(),
                height: pixels.height(),
            },
        )
    }

    /// Full paint and copy with operation-local work counters. No layout occurs.
    pub fn rgba_with_work(&self) -> Result<crate::SceneWork<crate::DecodedScreenshot>, String> {
        self.ensure_paint_available()?;
        let work = std::cell::Cell::new(crate::SceneWorkStats::default());
        let context = crate::shadow_layers::PaintContext {
            images: &self.decoded,
            layers: &self.shadow_layers,
            polygons: Some(&self.polygon_styles),
        };
        let measured = crate::scene_work::WorkPaint {
            input: &context,
            work: &work,
        };
        let pixels = paint_png::paint_scaled_pixmap_with_masks(
            &self.galley,
            self.width,
            self.height,
            self.background,
            &measured,
            self.scale,
            &self.masks,
        )?;
        let bounds = crate::DevicePixelRect {
            x: 0,
            y: 0,
            width: pixels.width(),
            height: pixels.height(),
        };
        let output = crate::scene_work::copy_pixels(&pixels, bounds, &work)?;
        Ok(crate::SceneWork {
            output,
            work: work.get(),
        })
    }

    /// Capture a rectangle in CSS pixels relative to the snapshot's page origin.
    /// Uses the preparation's `device_scale`, floors left/top and ceils right/bottom
    /// in device pixels, then clips to the existing canvas. Coordinates and dimensions
    /// are widened from `f32` to `f64`; endpoint addition and scaling use ordinary
    /// IEEE-754 `f64` evaluation before rounding, not exact rational arithmetic.
    /// At that precision a tiny positive extent can collapse to an empty interval;
    /// this returns `None`, just like an empty clipped intersection. Invalid/empty
    /// requested rectangles return an error.
    ///
    /// All overlapping content, background and masks are preserved. This first
    /// implementation paints the full canvas before copying the selected pixels;
    /// a small region never bypasses the full-source canvas budget. It performs no
    /// scroll, viewport resize, subtree selection or PNG encode/decode round trip.
    /// SVG region capture is not provided by this raster-only operation.
    pub fn region(
        &self,
        rect: crate::ScreenshotRect,
    ) -> Result<Option<crate::ScreenshotRegion>, String> {
        self.ensure_paint_available()?;
        let canvas = self.pixel_size()?;
        let Some(bounds) = crate::region::clipped_bounds(rect, self.scale, canvas)? else {
            return Ok(None);
        };
        let pixels = self.pixmap()?;
        let image = crate::region::copy_pixels(&pixels, bounds)?;
        Ok(Some(crate::ScreenshotRegion { bounds, image }))
    }

    /// Paint directly into a canonical-coordinate region-sized destination.
    ///
    /// Uses the same prepared layout, DPR, canvas admission and copy arithmetic
    /// as [`Self::region`]. Proven disjoint own boxes are skipped; descendants
    /// remain scheduled. Unknown bounds conservatively replay the original paint
    /// operation (recorded in `allocations.unknown_*`), never omit it. Resources
    /// stay decoded in this snapshot; no layout or PNG encoding occurs here.
    ///
    /// Temporary sources use exact canonical sparse sampling and shadow halos.
    /// Budget or unsupported backend operations return an explicit error without
    /// returning partial pixels; there is no hidden full-page raster fallback.
    pub fn paint_region(
        &self,
        rect: crate::ScreenshotRect,
    ) -> Result<Option<crate::PaintedRegion>, String> {
        self.ensure_paint_available()?;
        if self
            .polygon_styles
            .values()
            .any(turbo_dom_layout::layout::value::PolygonSpec::has_approximate_arc)
        {
            return Err("arc clip window paint unavailable".into());
        }
        let canvas = self.pixel_size()?;
        let Some(bounds) = crate::region::clipped_bounds(rect, self.scale, canvas)? else {
            return Ok(None);
        };
        let work = std::cell::Cell::new(crate::SceneWorkStats::default());
        let context = crate::shadow_layers::PaintContext {
            images: &self.decoded,
            layers: &self.shadow_layers,
            polygons: Some(&self.polygon_styles),
        };
        let input = crate::scene_work::WorkPaint {
            input: &context,
            work: &work,
        };
        let (raw, mut allocations) = paint_png::window_pixels_with_stats(
            &self.galley,
            canvas,
            bounds,
            self.background,
            &input,
            self.scale,
            &self.masks,
        )?;
        let pixmap = tiny_skia::Pixmap::from_vec(
            raw,
            tiny_skia::IntSize::from_wh(bounds.width, bounds.height).unwrap(),
        )
        .ok_or("region pixel storage invalid")?;
        admit_region_copy(&mut allocations)?;
        let image = crate::scene_work::copy_pixels(
            &pixmap,
            crate::DevicePixelRect {
                x: 0,
                y: 0,
                width: bounds.width,
                height: bounds.height,
            },
            &work,
        )?;
        Ok(Some(crate::PaintedRegion {
            region: crate::ScreenshotRegion { bounds, image },
            work: work.get(),
            allocations,
        }))
    }

    /// SVG region output has no defined clipping contract yet. Use [`Self::region`]
    /// for raster pixels; the full-scene [`Self::svg`] API is unchanged.
    pub fn svg_region(&self, _rect: crate::ScreenshotRect) -> Result<String, String> {
        Err("SVG region capture is unsupported; use raster region capture".into())
    }

    fn pixmap(&self) -> Result<tiny_skia::Pixmap, String> {
        self.ensure_paint_available()?;
        let context = crate::shadow_layers::PaintContext {
            images: &self.decoded,
            layers: &self.shadow_layers,
            polygons: Some(&self.polygon_styles),
        };
        paint_png::paint_scaled_pixmap_with_masks(
            &self.galley,
            self.width,
            self.height,
            self.background,
            &context,
            self.scale,
            &self.masks,
        )
    }

    /// Snapshot all inputs, decode resources and perform one layout pass.
    #[must_use]
    pub fn new(
        html: &str,
        external_css: &str,
        viewport: Viewport,
        images: &ImageAssets,
        options: &ScreenshotOptions,
    ) -> Self {
        let mut decoded = image_paint::decode_all(images);
        crate::capture_resources::add_metadata(&mut decoded, options.image_metadata);
        image_paint::add_data_uri_images(
            &mut decoded,
            options.ordered_author_css.unwrap_or(external_css),
            html,
        );
        let tree = parse_document(html, external_css, viewport, &mut decoded, options);
        let (mut galley, shadow_layers, polygon_styles, paint_admission) =
            options.with_fonts(|fonts| {
                lay_out_with_shadow_layers(&tree, external_css, viewport, &decoded, fonts, options)
            });
        let background = screenshot_canvas_background(&galley, options.omit_background);
        let height = paint_height(&galley, viewport, options.full_page);
        // The propagated canvas color is already the painters' initial fill. Its
        // galley slot transports that color; painting it again composites it twice.
        if let FragmentContent::Box { background, .. } = &mut galley.content {
            *background = None;
        }
        Self {
            galley,
            shadow_layers,
            polygon_styles,
            paint_admission,
            decoded,
            width: viewport.width,
            height,
            background,
            scale: options.device_scale,
            masks: options.masks.to_vec(),
        }
    }

    fn ensure_paint_available(&self) -> Result<(), String> {
        if self.paint_admission.unavailable_3d_transform {
            return Err("3D transform group paint unavailable".into());
        }
        if self.paint_admission.unavailable_vector_clips {
            return Err("vector clip representation unavailable".into());
        }
        if self
            .polygon_styles
            .values()
            .any(|style| style.point_count() == 0)
        {
            return Err("polygon clip reference unavailable".into());
        }
        if self
            .polygon_styles
            .values()
            .any(turbo_dom_layout::layout::value::PolygonSpec::has_approximate_arc)
        {
            self.ensure_arc_clips_available()?;
        }
        Ok(())
    }

    fn ensure_arc_clips_available(&self) -> Result<(), String> {
        if !self.scale.is_finite() || self.scale <= 0.0 || self.scale > 1.0 {
            return Err("arc clip scale unavailable".into());
        }
        let mut pending = vec![&self.galley];
        let mut visited = 0usize;
        while let Some(fragment) = pending.pop() {
            visited += 1;
            // Queue admission below keeps visited + pending at most 100,000.
            if matches!(
                &fragment.content,
                FragmentContent::Box {
                    transform: Some(_),
                    ..
                }
            ) {
                return Err("arc clip transform unavailable".into());
            }
            self.ensure_arc_origin_available(fragment)?;
            if fragment.children.len() > 100_000usize.saturating_sub(visited + pending.len()) {
                return Err("arc clip transform budget exceeded".into());
            }
            pending.extend(&fragment.children);
        }
        Ok(())
    }

    fn ensure_arc_origin_available(&self, fragment: &Fragment) -> Result<(), String> {
        if self
            .polygon_styles
            .get(&fragment.node_id)
            .is_some_and(turbo_dom_layout::layout::value::PolygonSpec::has_approximate_arc)
            && (!fragment.x.is_finite()
                || !fragment.y.is_finite()
                || fragment.x.abs() > 512.0
                || fragment.y.abs() > 512.0)
        {
            return Err("arc clip origin unavailable".into());
        }
        Ok(())
    }

    /// Paint the retained layout to PNG without re-reading any preparation input.
    pub fn png(&self) -> Result<Vec<u8>, String> {
        self.ensure_paint_available()?;
        if self.shadow_layers.is_empty() && self.polygon_styles.is_empty() {
            if !self.masks.is_empty() {
                return paint_png::paint_scaled_with_masks(
                    &self.galley,
                    self.width,
                    self.height,
                    self.background,
                    &self.decoded,
                    self.scale,
                    &self.masks,
                );
            }
            if self.scale == 1.0 {
                return paint_png::paint(
                    &self.galley,
                    self.width,
                    self.height,
                    self.background,
                    &self.decoded,
                );
            }
            return paint_png::paint_scaled(
                &self.galley,
                self.width,
                self.height,
                self.background,
                &self.decoded,
                self.scale,
            );
        }

        let context = crate::shadow_layers::PaintContext {
            images: &self.decoded,
            layers: &self.shadow_layers,
            polygons: Some(&self.polygon_styles),
        };
        paint_png::paint_scaled_with_masks(
            &self.galley,
            self.width,
            self.height,
            self.background,
            &context,
            self.scale,
            &self.masks,
        )
    }

    /// Paint the same retained layout to a standalone SVG.
    pub fn svg(&self) -> Result<String, String> {
        self.ensure_paint_available()?;
        if self
            .polygon_styles
            .values()
            .any(turbo_dom_layout::layout::value::PolygonSpec::has_approximate_arc)
        {
            return Err("arc clip SVG replay unavailable".into());
        }
        if self.shadow_layers.is_empty() && self.polygon_styles.is_empty() {
            let pixels = crate::screenshot_pixel_size(self.width, self.height, self.scale)?;
            if !self.masks.is_empty() {
                return Ok(paint_svg::paint_at_size_with_masks(
                    &self.galley,
                    (self.width, self.height),
                    pixels,
                    self.background,
                    &self.decoded,
                    self.scale,
                    &self.masks,
                ));
            }
            if self.scale == 1.0 {
                return Ok(paint_svg::paint(
                    &self.galley,
                    self.width,
                    self.height,
                    self.background,
                    &self.decoded,
                ));
            }
            return Ok(paint_svg::paint_at_size(
                &self.galley,
                (self.width, self.height),
                pixels,
                self.background,
                &self.decoded,
                self.scale,
            ));
        }

        let pixels = crate::screenshot_pixel_size(self.width, self.height, self.scale)?;
        let context = crate::shadow_layers::PaintContext {
            images: &self.decoded,
            layers: &self.shadow_layers,
            polygons: Some(&self.polygon_styles),
        };
        Ok(paint_svg::paint_at_size_with_masks(
            &self.galley,
            (self.width, self.height),
            pixels,
            self.background,
            &context,
            self.scale,
            &self.masks,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_arc_static_paint_and_rejections() {
        fn make(html: &str, scale: f64) -> PreparedScreenshot {
            PreparedScreenshot::new(
                html,
                "",
                Viewport {
                    width: 120,
                    height: 120,
                },
                &ImageAssets::new(),
                &ScreenshotOptions {
                    device_scale: scale,
                    ..ScreenshotOptions::default()
                },
            )
        }

        let html = "<!doctype html><body style='margin:0'><div style='position:absolute;left:10px;top:10px;width:100px;height:100px;background:red;clip-path:path(&quot;M0 50 A50 50 0 0 1 100 50 L100 100 L0 100 Z&quot;)'></div></body>";
        let scene = make(html, 1.0);
        let image = scene.rgba().unwrap();
        let pixel = |x: usize, y: usize| &image.rgba()[(y * 120 + x) * 4..][..4];
        assert_eq!(pixel(60, 60), &[255, 0, 0, 255]);
        assert_eq!(pixel(10, 10), &[255, 255, 255, 255]);
        // Chrome 158 edge control is (255, 5, 5, 255); small AA differences are expected.
        assert!(pixel(20, 30)[1] <= 24);
        let rect = crate::ScreenshotRect {
            x: 10.25,
            y: 10.25,
            width: 40.0,
            height: 40.0,
        };
        assert!(scene.region(rect).unwrap().is_some());
        assert!(scene.paint_region(rect).is_err());
        let small = make(html, 0.5);
        assert!(small.rgba().is_ok());
        assert!(small.region(rect).unwrap().is_some());
        assert!(small.paint_region(rect).is_err());
        assert!(scene.png().is_ok());
        assert!(scene.svg().is_err());
        assert!(make(html, 2.0).rgba().is_err());
        assert!(make(
            &html.replace("left:10px", "transform:scale(2);left:10px"),
            1.0
        )
        .png()
        .is_err());
        assert!(make(&html.replace("left:10px", "left:600px"), 1.0)
            .png()
            .is_err());
    }

    #[test]
    fn bounded_large_arc_matches_chrome158_samples() {
        let html = "<!doctype html><body style='margin:0'><div style='position:absolute;left:10px;top:10px;width:100px;height:100px;background:red;clip-path:path(&quot;M0 0 A50 50 0 1 1 50 50 L0 50 Z&quot;)'></div></body>";
        let scene = PreparedScreenshot::new(
            html,
            "",
            Viewport {
                width: 120,
                height: 120,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        );
        let image = scene.rgba().unwrap();
        for (x, y, expected) in [
            (60, 30, [255, 0, 0, 255]),
            (100, 40, [255, 255, 255, 255]),
            (30, 65, [255, 255, 255, 255]),
        ] {
            assert_eq!(
                &image.rgba()[(y * 120 + x) * 4..][..4],
                &expected,
                "{x},{y}"
            );
        }
    }

    #[test]
    fn bounded_ellipse_arc_matches_chrome158_samples() {
        let html = "<!doctype html><body style='margin:0'><div style='position:absolute;left:10px;top:10px;width:100px;height:80px;background:red;clip-path:path(&quot;M0 30 A50 30 0 0 1 100 30 L100 80 L0 80 Z&quot;)'></div></body>";
        let scene = PreparedScreenshot::new(
            html,
            "",
            Viewport {
                width: 120,
                height: 120,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        );
        let image = scene.rgba().unwrap();
        for (x, y, expected) in [
            (60, 12, [255, 0, 0, 255]),
            (15, 15, [255, 255, 255, 255]),
            (60, 50, [255, 0, 0, 255]),
        ] {
            assert_eq!(
                &image.rgba()[(y * 120 + x) * 4..][..4],
                &expected,
                "{x},{y}"
            );
        }
        let edge = image.rgba()[(22 * 120 + 100) * 4 + 1];
        assert!((72..=136).contains(&edge), "edge {edge}");
    }

    #[test]
    fn bounded_full_ellipse_matches_chrome158_samples() {
        let html = "<!doctype html><body style='margin:0'><div style='position:absolute;left:10px;top:10px;width:100px;height:80px;background:red;clip-path:path(&quot;M0 30 A50 30 0 0 1 100 30 A50 30 0 0 1 0 30 Z&quot;)'></div></body>";
        let scene = PreparedScreenshot::new(
            html,
            "",
            Viewport {
                width: 120,
                height: 120,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        );
        let image = scene.rgba().unwrap();
        for (x, y, expected) in [
            (60, 40, [255, 0, 0, 255]),
            (60, 12, [255, 0, 0, 255]),
            (15, 15, [255, 255, 255, 255]),
            (60, 75, [255, 255, 255, 255]),
        ] {
            assert_eq!(
                &image.rgba()[(y * 120 + x) * 4..][..4],
                &expected,
                "{x},{y}"
            );
        }
        let edge = image.rgba()[(22 * 120 + 100) * 4 + 1];
        assert!((72..=136).contains(&edge), "edge {edge}");
    }

    #[test]
    fn bounded_general_arc_matches_chrome158_samples() {
        let html = "<!doctype html><body style='margin:0'><div style='position:absolute;left:10px;top:10px;width:100px;height:80px;background:red;clip-path:path(&quot;M0 10 A50 30 0 0 1 80 40 L0 60 Z&quot;)'></div></body>";
        let scene = PreparedScreenshot::new(
            html,
            "",
            Viewport {
                width: 120,
                height: 120,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        );
        let image = scene.rgba().unwrap();
        for (x, y, expected) in [
            (50, 20, [255, 0, 0, 255]),
            (20, 50, [255, 0, 0, 255]),
            (95, 20, [255, 255, 255, 255]),
            (50, 65, [255, 255, 255, 255]),
        ] {
            assert_eq!(
                &image.rgba()[(y * 120 + x) * 4..][..4],
                &expected,
                "{x},{y}"
            );
        }
        let edge = image.rgba()[(13 * 120 + 38) * 4 + 1];
        assert!((95..=159).contains(&edge), "edge {edge}");
    }

    #[test]
    fn repeated_paints_do_not_build_a_layout() {
        let before = crate::LAYOUT_PASSES.with(std::cell::Cell::get);
        let scene = PreparedScreenshot::new(
            "<body>snapshot",
            "",
            Viewport {
                width: 20,
                height: 20,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        );
        assert_eq!(crate::LAYOUT_PASSES.with(std::cell::Cell::get), before + 1);
        for _ in 0..3 {
            scene.png().unwrap();
            let _ = scene.svg();
        }
        assert_eq!(crate::LAYOUT_PASSES.with(std::cell::Cell::get), before + 1);
        // The stateless public path is the prepare-per-capture control, using
        // precisely the same inputs and real layout instrumentation.
        for _ in 0..3 {
            crate::screenshot_png_with_options(
                "<body>snapshot",
                "",
                Viewport {
                    width: 20,
                    height: 20,
                },
                &ImageAssets::new(),
                &ScreenshotOptions::default(),
            )
            .unwrap();
        }
        assert_eq!(crate::LAYOUT_PASSES.with(std::cell::Cell::get), before + 4);
    }
}

#[cfg(test)]
#[path = "prepared_window_tests.rs"]
mod window_capture_tests;

#[cfg(test)]
mod region_copy_budget_controls {
    #[test]
    fn return_copy_rejects_aggregate_over_budget_before_allocating() {
        let mut stats = crate::RegionPaintStats {
            live_bytes: 128 * 1024 * 1024 + 1,
            output_bytes: 128 * 1024 * 1024,
            ..Default::default()
        };
        let original = stats;
        assert!(super::admit_region_copy(&mut stats).is_err());
        assert_eq!(stats, original);
    }
    #[test]
    fn direct_region_outside_canvas_returns_none_without_paint() {
        let scene = crate::PreparedScreenshot::new(
            "<div></div>",
            "",
            crate::Viewport {
                width: 8,
                height: 8,
            },
            &crate::ImageAssets::new(),
            &crate::ScreenshotOptions::default(),
        );
        assert!(scene
            .paint_region(crate::ScreenshotRect {
                x: 20.,
                y: 20.,
                width: 1.,
                height: 1.
            })
            .unwrap()
            .is_none());
    }
}

#[cfg(test)]
mod polygon_ownership_tests {
    use super::*;
    use turbo_dom_layout::{NodeId, NodeSources};

    #[test]
    fn split_polygon_source_fails_closed() {
        fn find_clip(f: &Fragment) -> Option<Fragment> {
            if f.clip.is_some() {
                return Some(f.clone());
            }
            f.children.iter().find_map(find_clip)
        }

        let mut scene = PreparedScreenshot::new(
            "<div style='width:100px;height:80px;clip-path:polygon(0 0,100% 0,0 100%)'></div>",
            "",
            Viewport {
                width: 200,
                height: 200,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        );
        let spec = scene.polygon_styles.values().next().unwrap().clone();
        assert_eq!(spec.point_count(), 3);
        let tree = turbo_dom_layout::turbo_dom::Tree::parse("<div></div>");
        let source = tree.query_selector("div").unwrap();
        let mut sources = NodeSources::default();
        sources.elements.insert(NodeId(1), source);
        let mut root = scene.galley.clone();
        let mut first = find_clip(&root).unwrap();
        first.node_id = NodeId(1);
        first.children.clear();
        let mut second = first.clone();
        second.x += 40.0;
        root.children = vec![first.clone()];
        let input = [(source, spec)].into_iter().collect();
        let single = crate::shadow_layers::remap_polygons(Some(&sources), &input, &root);
        assert_eq!(single[&NodeId(1)].point_count(), 3);
        root.children.push(second);
        let split = crate::shadow_layers::remap_polygons(Some(&sources), &input, &root);
        assert_eq!(split[&NodeId(1)].point_count(), 0);
        scene.polygon_styles = split;
        assert_eq!(
            scene.png().unwrap_err(),
            "polygon clip reference unavailable"
        );
        assert_eq!(
            scene.svg().unwrap_err(),
            "polygon clip reference unavailable"
        );
        assert_eq!(
            scene.rgba().unwrap_err(),
            "polygon clip reference unavailable"
        );
        assert_eq!(
            scene
                .region(crate::ScreenshotRect {
                    x: 0.0,
                    y: 0.0,
                    width: 10.0,
                    height: 10.0
                })
                .unwrap_err(),
            "polygon clip reference unavailable"
        );
    }
}

#[cfg(test)]
mod arc_admission_contracts {
    use super::*;

    #[test]
    fn arc_origin_admission_tracks_actual_layout_offsets() {
        for (x, y, allowed) in [
            (512, 0, true),
            (513, 0, false),
            (-512, 0, true),
            (-513, 0, false),
            (0, 512, true),
            (0, 513, false),
            (0, -512, true),
            (0, -513, false),
        ] {
            let html = format!(
                "<body style='margin:0'><div style='position:absolute;left:{x}px;top:{y}px;width:10px;height:10px;clip-path:path(&quot;M0 5 A5 5 0 0 1 10 5 L10 10 Z&quot;);background:red'></div></body>"
            );
            let prepared = PreparedScreenshot::new(
                &html,
                "",
                Viewport {
                    width: 20,
                    height: 20,
                },
                &ImageAssets::new(),
                &ScreenshotOptions::default(),
            );
            let admission = prepared.ensure_paint_available();
            if allowed {
                assert!(admission.is_ok(), "origin {x},{y}: {admission:?}");
                assert!(prepared.rgba().is_ok());
            } else {
                assert_eq!(admission.unwrap_err(), "arc clip origin unavailable");
                assert_eq!(prepared.rgba().unwrap_err(), "arc clip origin unavailable");
            }
        }
    }

    #[test]
    fn arc_admission_rejects_retained_transforms_and_wide_fragment_trees() {
        let mut prepared = PreparedScreenshot::new(
            "<div style='width:10px;height:10px;clip-path:path(&quot;M0 5 A5 5 0 0 1 10 5 L10 10 Z&quot;)'></div>",
            "",
            Viewport {
                width: 20,
                height: 20,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        );
        assert!(prepared.ensure_paint_available().is_ok());
        let leaf = Fragment::new(
            turbo_dom_layout::NodeId(999),
            0.0,
            0.0,
            1.0,
            1.0,
            FragmentContent::Box {
                background: None,
                border: turbo_dom_layout::layout::value::BorderEdges::default(),
                border_radius: turbo_dom_layout::BorderRadii::ZERO,
                shadow: None,
                gradient: None,
                transform: None,
            },
        );
        prepared.galley.children = vec![leaf.clone(); 100_001];
        assert_eq!(
            prepared.ensure_paint_available().unwrap_err(),
            "arc clip transform budget exceeded"
        );
        prepared.galley.children.clear();
        if let FragmentContent::Box { transform, .. } = &mut prepared.galley.content {
            *transform = Some(turbo_dom_layout::Transform2D {
                matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                origin_x: 0.0,
                origin_y: 0.0,
            });
        }
        assert_eq!(
            prepared.ensure_paint_available().unwrap_err(),
            "arc clip transform unavailable"
        );
    }
}

#[cfg(test)]
mod retained_arc_boundary_units {
    use super::*;

    fn prepared() -> PreparedScreenshot {
        PreparedScreenshot::new("<div style='width:10px;height:10px;clip-path:path(&quot;M0 5 A5 5 0 0 1 10 5 L10 10 Z&quot;)'></div>",
            "", Viewport { width:20, height:20 }, &ImageAssets::new(), &ScreenshotOptions::default())
    }
    fn arc_fragment(prepared: &PreparedScreenshot) -> Fragment {
        let id = *prepared.polygon_styles.keys().next().unwrap();
        let mut pending = vec![&prepared.galley];
        while let Some(fragment) = pending.pop() {
            if fragment.node_id == id {
                return fragment.clone();
            }
            pending.extend(&fragment.children);
        }
        panic!("retained arc has a reference fragment");
    }
    #[test]
    fn retained_arc_scale_rejects_nonfinite_zero_and_negative_values() {
        let mut scene = prepared();
        for scale in [f64::NAN, 0.0, -1.0] {
            scene.scale = scale;
            assert_eq!(
                scene.ensure_arc_clips_available().unwrap_err(),
                "arc clip scale unavailable"
            );
        }
    }
    #[test]
    fn retained_arc_origin_rejects_nonfinite_coordinates() {
        let scene = prepared();
        let mut fragment = arc_fragment(&scene);
        for (x, y) in [(f32::NAN, 0.0), (0.0, f32::NAN)] {
            fragment.x = x;
            fragment.y = y;
            assert_eq!(
                scene.ensure_arc_origin_available(&fragment).unwrap_err(),
                "arc clip origin unavailable"
            );
        }
    }
}

#[cfg(test)]
#[path = "prepared_public_clip_gap_tests.rs"]
mod prepared_public_clip_gap_tests;

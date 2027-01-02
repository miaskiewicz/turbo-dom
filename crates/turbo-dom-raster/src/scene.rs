//! Owned layout-to-raster boundary. No DOM serialization or detached relayout.
use crate::{PaintImages, PreparedScreenshot, Rgba, SceneSelection, SceneSource, SceneSourceError};
use crate::{SceneWork, SceneWorkStats};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use turbo_dom_layout::layout_snapshot::{LayoutSnapshot, SourceId};
use turbo_dom_layout::{BoxShadow, NodeId};

/// Immutable capture resources, transferred with the layout that used them.
/// Image keys include captured canvas bitmaps. Every shadow layer is required;
/// a Fragment alone retains only its first box shadow. Glyph fragments already
/// own their `FontFace` data, so painting never looks up a live font registry.
///
/// The caller must capture these from the same revision as the layout. This
/// transfer does not certify CSS effect support or composed-tree completeness.
#[derive(Default)]
pub struct PaintSceneResources {
    pub images: PaintImages,
    pub shadow_layers: HashMap<NodeId, Vec<BoxShadow>>,
}

/// A full-context immutable layout and its owned paint resources. An old scene
/// remains valid after live DOM mutation; only a token from another scene is
/// stale. Dropping a scene releases its image/canvas data and retained font faces.
///
/// Component paint requires private-derived source/effect evidence captured
/// alongside layout; partial source maps fail closed. Raw `ShadowRoot` handles
/// are not accepted or assigned
/// synthetic boxes, and HTML serialization cannot certify a composed capture.
pub struct PreparedPaintScene {
    pub(crate) snapshot: LayoutSnapshot,
    pub(crate) resources: PaintSceneResources,
    identity: Rc<()>,
    composed_hosts: Vec<SourceId>,
}

/// One native premultiplied output pixel and its counterfactual without the
/// selected subtree's own paint. This is not a visibility or ownership claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenePixelDifference {
    pub device_xy: [u32; 2],
    pub full: [u8; 4],
    pub without_selected: [u8; 4],
}

/// Whole-canvas native counterfactual difference; not visibility or ownership proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenePixelDifferenceSummary {
    pub device_size: [u32; 2],
    pub changed_pixels: u64,
    /// Tight half-open device-pixel bounds of differing premultiplied RGBA pixels.
    pub changed_bounds: Option<crate::DevicePixelRect>,
}

/// Selected native paint on a transparent page canvas, including retained
/// ancestor clips and group opacity. Unrelated paint is omitted. These are
/// raster alpha counts, not geometric area, full-scene visibility or occlusion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneAlphaCoverage {
    pub device_size: [u32; 2],
    pub nonzero_pixels: u64,
    pub opaque_pixels: u64,
    /// Sum of native 8-bit alpha samples, with no area normalization.
    pub alpha_sum: u64,
    /// Tight half-open bounds of nonzero alpha samples.
    pub nonzero_bounds: Option<crate::DevicePixelRect>,
}

fn validate_scene_images(resources: &PaintSceneResources) -> Result<(), String> {
    for (name, image) in &resources.images {
        let canonical_empty = image.rgba.is_empty() && image.width == 0 && image.height == 0;
        let expected = (u64::from(image.width) * u64::from(image.height)).checked_mul(4);
        let canonical_pixels = image.width > 0
            && image.height > 0
            && !crate::image_paint::over_budget(image.width, image.height)
            && expected == Some(image.rgba.len() as u64);
        if !canonical_empty && !canonical_pixels {
            return Err(format!("invalid decoded scene image {name:?}"));
        }
    }
    Ok(())
}

impl PreparedPaintScene {
    /// Import an already computed snapshot. The constructor performs no capture
    /// or layout; the receipt does not guess how its caller produced the input.
    pub fn new_with_work(
        snapshot: LayoutSnapshot,
        resources: PaintSceneResources,
    ) -> Result<SceneWork<Self>, String> {
        Ok(SceneWork {
            output: Self::new(snapshot, resources)?,
            work: SceneWorkStats::default(),
        })
    }

    /// Measure this call's full-context snapshot entry, not recursive layout
    /// internals or work previously performed to create the styled input.
    pub fn from_styled_with_work(
        styled: &[turbo_dom_layout::StyledNode],
        identities: &[turbo_dom_layout::layout_snapshot::SourceIdentity],
        inputs: &turbo_dom_layout::layout_snapshot::SnapshotInputs<'_>,
        images: PaintImages,
    ) -> Result<SceneWork<Self>, String> {
        let work = Cell::new(SceneWorkStats::default());
        let output = Self::capture_styled(styled, identities, inputs, images, Some(&work))?;
        Ok(SceneWork {
            output,
            work: work.get(),
        })
    }

    /// Prepare and measure one independent HTML scene. Parsing/styling precedes
    /// exactly one full-context snapshot operation; paint and copy remain zero.
    pub fn from_html_with_work(
        html: &str,
        css: &str,
        viewport: crate::Viewport,
        images: &crate::ImageAssets,
        options: &crate::ScreenshotOptions<'_>,
    ) -> Result<SceneWork<Self>, SceneSourceError> {
        let work = Cell::new(SceneWorkStats::default());
        let output = Self::capture_html(html, css, viewport, images, options, Some(&work))?;
        Ok(SceneWork {
            output,
            work: work.get(),
        })
    }

    /// Selected paint with an operation-local work receipt. The primary canvas
    /// remains page-sized. Visits are dispatches, never a changed-pixel claim.
    pub fn component_rgba_with_work(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        scale: f64,
    ) -> Result<SceneWork<crate::DecodedScreenshot>, SceneSourceError> {
        let work = Cell::new(SceneWorkStats::default());
        let pixels = self.component_pixmap_work(selection, page, scale, Some(&work))?;
        let bounds = crate::DevicePixelRect {
            x: 0,
            y: 0,
            width: pixels.width(),
            height: pixels.height(),
        };
        let output = crate::scene_work::copy_pixels(&pixels, bounds, &work)
            .map_err(SceneSourceError::Paint)?;
        Ok(SceneWork {
            output,
            work: work.get(),
        })
    }

    /// Paint selected content on the full page canvas, then copy the clipped
    /// output region. Empty intersections perform neither paint nor copy.
    pub fn component_region_with_work(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        rect: crate::ScreenshotRect,
        scale: f64,
    ) -> Result<SceneWork<Option<crate::ScreenshotRegion>>, SceneSourceError> {
        self.validate_component(selection)?;
        let canvas = crate::screenshot_pixel_size(page.width, page.height, scale)
            .map_err(SceneSourceError::Paint)?;
        let work = Cell::new(SceneWorkStats::default());
        let Some(bounds) =
            crate::region::clipped_bounds(rect, scale, canvas).map_err(SceneSourceError::Paint)?
        else {
            return Ok(SceneWork {
                output: None,
                work: work.get(),
            });
        };
        let pixels = self.component_pixmap_work(selection, page, scale, Some(&work))?;
        let image = crate::scene_work::copy_pixels(&pixels, bounds, &work)
            .map_err(SceneSourceError::Paint)?;
        Ok(SceneWork {
            output: Some(crate::ScreenshotRegion { bounds, image }),
            work: work.get(),
        })
    }

    /// Transfer one layout and its immutable resources. Reject malformed decoded
    /// buffers before either painter or an orientation transform reads them.
    ///
    /// A lossy 3D transform in the snapshot is NOT rejected here: scene
    /// construction stays source-driven so component-paint queries
    /// (`SnapshotPaintMetadata::supports_component_paint`) and layout metadata
    /// remain inspectable. The paint APIs (`png`/`svg`/`rgba`/`region` and the
    /// prepared screenshot's `ensure_paint_available`) separately refuse
    /// `has_unavailable_3d_transform_paint` before producing pixels.
    pub fn new(snapshot: LayoutSnapshot, resources: PaintSceneResources) -> Result<Self, String> {
        validate_scene_images(&resources)?;
        Ok(Self {
            snapshot,
            resources,
            identity: Rc::new(()),
            composed_hosts: Vec::new(),
        })
    }

    /// Capture a fully styled scene. The forest must include the complete scene
    /// context, including siblings influencing layout and all styled ancestors.
    /// Capturing only a detached component defines an independent fixture, not
    /// an in-page component optimization. Inputs are borrowed for this call only.
    pub fn from_styled(
        styled: &[turbo_dom_layout::StyledNode],
        identities: &[turbo_dom_layout::layout_snapshot::SourceIdentity],
        inputs: &turbo_dom_layout::layout_snapshot::SnapshotInputs<'_>,
        images: PaintImages,
    ) -> Result<Self, String> {
        Self::capture_styled(styled, identities, inputs, images, None)
    }

    fn capture_styled(
        styled: &[turbo_dom_layout::StyledNode],
        identities: &[turbo_dom_layout::layout_snapshot::SourceIdentity],
        inputs: &turbo_dom_layout::layout_snapshot::SnapshotInputs<'_>,
        images: PaintImages,
        work: Option<&Cell<SceneWorkStats>>,
    ) -> Result<Self, String> {
        let snapshot = Self::capture_snapshot(styled, identities, inputs, work)?;
        Self::new(
            snapshot,
            PaintSceneResources {
                images,
                shadow_layers: HashMap::new(),
            },
        )
    }

    fn capture_snapshot(
        styled: &[turbo_dom_layout::StyledNode],
        identities: &[turbo_dom_layout::layout_snapshot::SourceIdentity],
        inputs: &turbo_dom_layout::layout_snapshot::SnapshotInputs<'_>,
        work: Option<&Cell<SceneWorkStats>>,
    ) -> Result<LayoutSnapshot, String> {
        if let Some(work) = work {
            let mut counts = work.get();
            counts.full_context_capture_calls += 1;
            work.set(counts);
        }
        turbo_dom_layout::layout_snapshot::snapshot_html_styled_tree_with_paint(
            styled,
            identities,
            inputs,
            &mut turbo_dom_layout::Diagnostics::default(),
        )
        .map_err(|error| error.to_string())
    }

    /// Trusted embedder boundary: the caller supplies the already composed,
    /// fully styled whole-scene forest, including assigned slots and closed roots
    /// it owns. This API neither traverses guest `ShadowRoot` handles nor grants
    /// closed-root access. Host identities must refer to elements in that forest;
    /// raw roots have no border box and must not be supplied as invented elements.
    /// Effect evidence is still derived from actual styles, never caller flags.
    pub fn from_composed_styled(
        styled: &[turbo_dom_layout::StyledNode],
        identities: &[turbo_dom_layout::layout_snapshot::SourceIdentity],
        hosts: &[SourceId],
        inputs: &turbo_dom_layout::layout_snapshot::SnapshotInputs<'_>,
        images: PaintImages,
    ) -> Result<Self, String> {
        let mut scene = Self::from_styled(styled, identities, inputs, images)?;
        for host in hosts {
            if !scene.snapshot.source(*host).is_some_and(|source| {
                source.kind == turbo_dom_layout::layout_snapshot::SourceKind::Element
            }) {
                return Err(format!("composed host {host:?} is not a captured element"));
            }
        }
        scene.composed_hosts = hosts.to_vec();
        Ok(scene)
    }

    /// Host-box selection includes its captured composed descendants, including
    /// slot-assigned content. Bounds remain an explicit page/anchor choice.
    pub fn composed_host(&self, id: SourceId) -> Result<SceneSource, SceneSourceError> {
        if !self.composed_hosts.contains(&id) {
            return Err(SceneSourceError::NotComposedHost(id));
        }
        self.source(id)
    }

    /// Prepare an independent HTML document scene. This does not reconstruct a
    /// live page or a shadow tree from serialization. All identities are assigned
    /// by the capture and exposed through source paths, not guest attributes.
    /// Capture/resource options are retained; output dimensions/background/scale
    /// are explicit when painting. Nonempty `ScreenshotOptions::masks` are
    /// unsupported here and return a typed error rather than dropping redaction.
    /// Use `PreparedScreenshot::new` for legacy masked document screenshots.
    pub fn from_html(
        html: &str,
        css: &str,
        viewport: crate::Viewport,
        images: &crate::ImageAssets,
        options: &crate::ScreenshotOptions<'_>,
    ) -> Result<Self, SceneSourceError> {
        Self::capture_html(html, css, viewport, images, options, None)
    }

    fn capture_html(
        html: &str,
        css: &str,
        viewport: crate::Viewport,
        images: &crate::ImageAssets,
        options: &crate::ScreenshotOptions<'_>,
        work: Option<&Cell<SceneWorkStats>>,
    ) -> Result<Self, SceneSourceError> {
        if !options.masks.is_empty() {
            return Err(SceneSourceError::UnsupportedCaptureOption("masks"));
        }
        let mut decoded = crate::image_paint::decode_all(images);
        crate::capture_resources::add_metadata(&mut decoded, options.image_metadata);
        crate::image_paint::add_data_uri_images(
            &mut decoded,
            options.ordered_author_css.unwrap_or(css),
            html,
        );
        let tree = crate::parse_document(html, css, viewport, &mut decoded, options);
        #[cfg(test)]
        tests::observe_image_storage(&decoded);
        turbo_dom_layout::set_media_viewport_height(viewport.height as f32);
        let html_options = turbo_dom_layout::HtmlOptions {
            linked_css: css,
            uncapped_images: true,
            ..Default::default()
        };
        let mut styled = crate::with_author_css(&tree, options, |tree| {
            turbo_dom_layout::with_media_environment(options.media, || {
                turbo_dom_layout::style_html_tree(tree, "", viewport.width as f32, &html_options)
            })
        });
        crate::apply_idl_states(&mut styled, options.idl_states);
        crate::shadow_layers::certify_static_paths(&mut styled, &tree);
        let mut identities = Vec::new();
        capture_identities(&styled, &mut Vec::new(), &mut identities);
        let snapshot = options
            .with_fonts(|fonts| {
                let _root_font = turbo_dom_layout::style::root_font_scope(
                    turbo_dom_layout::style::document_root_font_px(&styled),
                );
                let resolver = crate::image_paint::AssetResolver(&decoded);
                let images = turbo_dom_layout::ImageCtx {
                    resolver: &resolver,
                    body_height: None,
                };
                let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
                    width: viewport.width as f32,
                    height: viewport.height as f32,
                    fonts,
                    images: &images,
                };
                Self::capture_snapshot(&styled, &identities, &inputs, work)
            })
            .map_err(SceneSourceError::Capture)?;
        // Layout borrows pixels for intrinsic sizing only. Transfer their owned
        // storage once the resolver borrow ends instead of duplicating every asset.
        Self::new(
            snapshot,
            PaintSceneResources {
                images: decoded,
                shadow_layers: HashMap::new(),
            },
        )
        .map_err(SceneSourceError::Capture)
    }

    /// Resolve an exact captured forest path (root, then child indices including
    /// text). The returned token is permanently tied to this immutable scene.
    pub fn source_at_path(&self, path: &[usize]) -> Result<SceneSource, SceneSourceError> {
        let source = self
            .snapshot
            .sources()
            .iter()
            .find(|source| source.path == path)
            .ok_or_else(|| SceneSourceError::MissingPath(path.to_vec()))?;
        self.source(source.id)
    }

    /// Borrow retained geometry/provenance without re-reading the live document.
    #[must_use]
    pub fn layout(&self) -> &LayoutSnapshot {
        &self.snapshot
    }

    pub fn source(&self, id: SourceId) -> Result<SceneSource, SceneSourceError> {
        if self.snapshot.source(id).is_none() {
            return Err(SceneSourceError::MissingSource(id));
        }
        Ok(SceneSource {
            owner: self.identity.clone(),
            id,
        })
    }

    pub fn select(&self, source: &SceneSource) -> Result<SceneSelection, SceneSourceError> {
        self.validate(source)?;
        Ok(SceneSelection::new(&self.snapshot, source.clone()))
    }

    pub(crate) fn validate(&self, source: &SceneSource) -> Result<(), SceneSourceError> {
        if !Rc::ptr_eq(&self.identity, &source.owner) {
            return Err(SceneSourceError::ForeignScene);
        }
        // A token is minted only after source lookup. The matching owner keeps
        // the immutable source map unchanged, so membership cannot disappear.
        Ok(())
    }

    /// Paint selected own content on an explicit page-sized transparent canvas.
    /// Ancestor own paint and unrelated paint are omitted, while transforms,
    /// clips and group opacity retain the complete context-owned schedule.
    /// Overflow and shadows are clipped only by the explicit page canvas.
    pub fn component_rgba(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        scale: f64,
    ) -> Result<crate::DecodedScreenshot, SceneSourceError> {
        let pixels = self.component_pixmap(selection, page, scale)?;
        crate::region::copy_pixels(
            &pixels,
            crate::DevicePixelRect {
                x: 0,
                y: 0,
                width: pixels.width(),
                height: pixels.height(),
            },
        )
        .map_err(SceneSourceError::Paint)
    }

    /// Measure selected paint alpha on a bounded transparent page canvas.
    /// At most 4,096 fragments and 262,144 device pixels are accepted. Selection
    /// provenance and native paint support use the same fail-closed checks as
    /// component paint. No detached relayout, live reads or geometry estimate.
    pub fn component_alpha_coverage(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        scale: f64,
    ) -> Result<SceneAlphaCoverage, SceneSourceError> {
        self.validate_component(selection)?;
        let (width, height) = crate::screenshot_pixel_size(page.width, page.height, scale)
            .map_err(SceneSourceError::Paint)?;
        if self.snapshot.fragments().len() > 4096 || u64::from(width) * u64::from(height) > 262_144
        {
            return Err(SceneSourceError::Paint(
                "alpha coverage exceeds bounds".into(),
            ));
        }
        let pixels = self.component_pixmap(selection, page, scale)?;
        let mut output = SceneAlphaCoverage {
            device_size: [width, height],
            nonzero_pixels: 0,
            opaque_pixels: 0,
            alpha_sum: 0,
            nonzero_bounds: None,
        };
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (width, height, 0, 0);
        for (index, pixel) in pixels.pixels().iter().enumerate() {
            let alpha = pixel.alpha();
            output.alpha_sum += u64::from(alpha);
            output.opaque_pixels += u64::from(alpha == 255);
            if alpha != 0 {
                output.nonzero_pixels += 1;
                let x = index as u32 % width;
                let y = index as u32 / width;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x + 1);
                max_y = max_y.max(y + 1);
            }
        }
        output.nonzero_bounds = (output.nonzero_pixels != 0).then_some(crate::DevicePixelRect {
            x: min_x,
            y: min_y,
            width: max_x.saturating_sub(min_x),
            height: max_y.saturating_sub(min_y),
        });
        Ok(output)
    }

    /// Compare sampled native output with and without a selected subtree's own
    /// paint. Pixels are premultiplied RGBA on transparent canvas. A changed
    /// sample proves a native output difference, not browser pixel parity;
    /// an unchanged sample does not prove invisibility or occlusion.
    /// At most 1,024 samples, 4,096 fragments and 262,144 device pixels are
    /// accepted. Complex unsupported paint metadata fails closed.
    pub fn component_pixel_differences(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        scale: f64,
        points: &[[u32; 2]],
    ) -> Result<Vec<ScenePixelDifference>, SceneSourceError> {
        self.validate_component(selection)?;
        let (width, height) = crate::screenshot_pixel_size(page.width, page.height, scale)
            .map_err(SceneSourceError::Paint)?;
        if points.len() > 1024
            || self.snapshot.fragments().len() > 4096
            || u64::from(width) * u64::from(height) > 262_144
            || points.iter().any(|[x, y]| *x >= width || *y >= height)
        {
            return Err(SceneSourceError::Paint(
                "pixel comparison exceeds bounds".into(),
            ));
        }
        if points.is_empty() {
            return Ok(Vec::new());
        }
        let (full, without) = self.component_pixel_pair(selection, page, scale)?;
        Ok(points
            .iter()
            .map(|&[x, y]| {
                let rgba = |pixels: &tiny_skia::Pixmap| {
                    let color = pixels.pixel(x, y).expect("validated pixel bounds");
                    [color.red(), color.green(), color.blue(), color.alpha()]
                };
                ScenePixelDifference {
                    device_xy: [x, y],
                    full: rgba(&full),
                    without_selected: rgba(&without),
                }
            })
            .collect())
    }

    /// Compare every device pixel in a bounded canvas against the same scene
    /// without the selected subtree's own paint. Byte comparison uses native
    /// premultiplied RGBA. A difference proves changed native output; zero does
    /// not prove invisibility, occlusion, ownership or browser parity.
    pub fn component_pixel_difference_summary(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        scale: f64,
    ) -> Result<ScenePixelDifferenceSummary, SceneSourceError> {
        self.validate_component(selection)?;
        let (width, height) = crate::screenshot_pixel_size(page.width, page.height, scale)
            .map_err(SceneSourceError::Paint)?;
        if self.snapshot.fragments().len() > 4096 || u64::from(width) * u64::from(height) > 262_144
        {
            return Err(SceneSourceError::Paint(
                "pixel comparison exceeds bounds".into(),
            ));
        }
        let (full, without) = self.component_pixel_pair(selection, page, scale)?;
        validate_pixel_pair(
            (full.width(), full.height(), full.data().len()),
            (without.width(), without.height(), without.data().len()),
            width,
            height,
        )?;
        let mut changed_pixels = 0u64;
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (width, height, 0, 0);
        for (index, (a, b)) in full
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(without.data().as_chunks::<4>().0.iter())
            .enumerate()
        {
            if a != b {
                changed_pixels += 1;
                let x = (index as u32) % width;
                let y = (index as u32) / width;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x + 1);
                max_y = max_y.max(y + 1);
            }
        }
        let changed_bounds = (changed_pixels != 0).then(|| crate::DevicePixelRect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        });
        Ok(ScenePixelDifferenceSummary {
            device_size: [width, height],
            changed_pixels,
            changed_bounds,
        })
    }

    // Caller has validated the selection and comparison resource limits.
    fn component_pixel_pair(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        scale: f64,
    ) -> Result<(tiny_skia::Pixmap, tiny_skia::Pixmap), SceneSourceError> {
        let layers = self
            .snapshot
            .paint_metadata()
            .expect("validated paint metadata")
            .shadow_layers();
        let full = self.paint_context(
            &crate::shadow_layers::PaintContext {
                images: &self.resources.images,
                layers,
                polygons: self
                    .snapshot
                    .paint_metadata()
                    .map(turbo_dom_layout::layout_snapshot::SnapshotPaintMetadata::polygon_styles),
            },
            page,
            scale,
        )?;
        let mut own = std::collections::HashSet::new();
        crate::selection::fragment_addresses(
            self.snapshot.galley(),
            &selection.own_fragments,
            &mut 0,
            &mut own,
        );
        let without = self.paint_context(
            &crate::selection::ExcludedPaint {
                selected: crate::selection::SelectedPaint {
                    resources: &self.resources,
                    layers,
                    polygons: self.snapshot.paint_metadata().map(
                        turbo_dom_layout::layout_snapshot::SnapshotPaintMetadata::polygon_styles,
                    ),
                    own,
                },
            },
            page,
            scale,
        )?;
        Ok((full, without))
    }

    /// Explicit component-anchor rectangle in page coordinates. Neighbors are
    /// suppressed before this crop. Returned bounds retain the page origin.
    pub fn component_region(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        rect: crate::ScreenshotRect,
        scale: f64,
    ) -> Result<Option<crate::ScreenshotRegion>, SceneSourceError> {
        self.validate_component(selection)?;
        let canvas = crate::screenshot_pixel_size(page.width, page.height, scale)
            .map_err(SceneSourceError::Paint)?;
        let Some(bounds) =
            crate::region::clipped_bounds(rect, scale, canvas).map_err(SceneSourceError::Paint)?
        else {
            return Ok(None);
        };
        let pixels = self.component_pixmap(selection, page, scale)?;
        let image = crate::region::copy_pixels(&pixels, bounds).map_err(SceneSourceError::Paint)?;
        Ok(Some(crate::ScreenshotRegion { bounds, image }))
    }

    pub(crate) fn validate_component(
        &self,
        selection: &SceneSelection,
    ) -> Result<(), SceneSourceError> {
        self.validate(&selection.source)?;
        if let Some(source) = self.snapshot.sources().iter().find(|source| {
            self.snapshot
                .unsupported_inline_geometry(source.id)
                .is_some()
                || self.snapshot.unsupported_svg_source_geometry(source.id)
        }) {
            return Err(SceneSourceError::UnsupportedNativeGeometry(source.id));
        }
        if !self.snapshot.paint_metadata().is_some_and(
            turbo_dom_layout::layout_snapshot::SnapshotPaintMetadata::supports_component_paint,
        ) {
            return Err(SceneSourceError::UnknownPaintCapabilities);
        }
        Ok(())
    }

    pub(crate) fn component_pixmap(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        scale: f64,
    ) -> Result<tiny_skia::Pixmap, SceneSourceError> {
        self.component_pixmap_work(selection, page, scale, None)
    }

    fn component_pixmap_work(
        &self,
        selection: &SceneSelection,
        page: crate::Viewport,
        scale: f64,
        work: Option<&Cell<SceneWorkStats>>,
    ) -> Result<tiny_skia::Pixmap, SceneSourceError> {
        self.validate_component(selection)?;
        let mut own = std::collections::HashSet::new();
        crate::selection::fragment_addresses(
            self.snapshot.galley(),
            &selection.own_fragments,
            &mut 0,
            &mut own,
        );
        let context = crate::selection::SelectedPaint {
            resources: &self.resources,
            layers: self
                .snapshot
                .paint_metadata()
                .expect("validated paint metadata")
                .shadow_layers(),
            polygons: self
                .snapshot
                .paint_metadata()
                .map(turbo_dom_layout::layout_snapshot::SnapshotPaintMetadata::polygon_styles),
            own,
        };
        match work {
            Some(work) => self.paint_context(
                &crate::scene_work::WorkPaint {
                    input: &context,
                    work,
                },
                page,
                scale,
            ),
            None => self.paint_context(&context, page, scale),
        }
    }

    pub(crate) fn paint_context(
        &self,
        context: &impl crate::shadow_layers::PaintInput,
        page: crate::Viewport,
        scale: f64,
    ) -> Result<tiny_skia::Pixmap, SceneSourceError> {
        crate::paint_png::paint_scaled_pixmap_with_masks(
            self.snapshot.galley(),
            page.width,
            page.height,
            Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
            context,
            scale,
            &[],
        )
        .map_err(SceneSourceError::Paint)
    }

    /// Retain the full scene at explicit canvas dimensions and background. No
    /// layout, resource decoding, root background propagation or DOM access occurs.
    pub fn screenshot(
        &self,
        width: u32,
        height: u32,
        background: Rgba,
        scale: f64,
    ) -> Result<PreparedScreenshot, String> {
        crate::screenshot_pixel_size(width, height, scale)?;
        Ok(PreparedScreenshot::from_scene(
            self, width, height, background, scale,
        ))
    }
}

fn capture_identities(
    nodes: &[turbo_dom_layout::StyledNode],
    path: &mut Vec<usize>,
    out: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        out.push(turbo_dom_layout::layout_snapshot::SourceIdentity {
            id: SourceId(out.len() as u64 + 1),
            path: path.clone(),
        });
        if let turbo_dom_layout::StyledNode::Element(element) = node {
            capture_identities(&element.children, path, out);
        }
        path.pop();
    }
}

fn validate_pixel_pair(
    full: (u32, u32, usize),
    without: (u32, u32, usize),
    width: u32,
    height: u32,
) -> Result<(), SceneSourceError> {
    if full.0 != width
        || full.1 != height
        || without.0 != width
        || without.1 != height
        || full.2 != without.2
    {
        return Err(SceneSourceError::Paint(
            "pixel comparison dimensions differ".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DecodedStorage {
        name: String,
        pointer: usize,
        bytes: usize,
    }
    thread_local! {
        static IMAGE_STORAGE: std::cell::RefCell<Option<Vec<DecodedStorage>>> =
            const { std::cell::RefCell::new(None) };
    }

    pub(super) fn observe_image_storage(images: &PaintImages) {
        IMAGE_STORAGE.with(|slot| {
            if let Some(storage) = slot.borrow_mut().as_mut() {
                storage.extend(images.iter().map(|(name, image)| DecodedStorage {
                    name: name.clone(),
                    pointer: image.rgba.as_ptr() as usize,
                    bytes: image.rgba.len(),
                }));
            }
        });
    }

    #[test]
    fn html_capture_transfers_decoded_pixel_storage_without_copying() {
        IMAGE_STORAGE.with(|slot| *slot.borrow_mut() = Some(Vec::new()));
        let rgba = [255, 0, 0, 255].repeat(73 * 59);
        let png = crate::DecodedScreenshot::new(73, 59, rgba.clone())
            .unwrap()
            .png()
            .unwrap();
        let images = crate::ImageAssets::from([("pixel".into(), png)]);
        let page = crate::Viewport {
            width: 80,
            height: 65,
        };
        let masks = [crate::ScreenshotMask::new(crate::ScreenshotRect {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        })];
        let options = crate::ScreenshotOptions {
            masks: &masks,
            ..Default::default()
        };
        assert!(matches!(
            PreparedPaintScene::from_html_with_work("", "", page, &images, &options),
            Err(SceneSourceError::UnsupportedCaptureOption("masks"))
        ));
        IMAGE_STORAGE.with(|slot| assert!(slot.borrow().as_ref().unwrap().is_empty()));
        let scene = PreparedPaintScene::from_html_with_work(
            "<body style='margin:0'><img src='pixel' style='display:block'></body>",
            "",
            page,
            &images,
            &crate::ScreenshotOptions::default(),
        )
        .unwrap();
        let storage = IMAGE_STORAGE.with(|slot| slot.borrow_mut().take().unwrap());
        assert_eq!(storage.len(), 1);
        assert_eq!(storage[0].bytes, 17_228);
        assert_eq!(scene.work.full_context_capture_calls, 1);
        assert_eq!(scene.output.resources.images["pixel"].rgba, rgba);
        drop(images);
        let source = scene.output.source_at_path(&[0, 1, 0]).unwrap();
        let selected = scene.output.select(&source).unwrap();
        let painted = scene.output.component_rgba(&selected, page, 1.0).unwrap();
        assert_eq!((painted.width(), painted.height()), (80, 65));
        for (index, pixel) in painted.rgba().as_chunks::<4>().0.iter().enumerate() {
            let expected = if index % 80 < 73 && index / 80 < 59 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 0, 0]
            };
            assert_eq!(*pixel, expected);
        }
        for storage in storage {
            assert_eq!(
                storage.pointer,
                scene.output.resources.images[&storage.name].rgba.as_ptr() as usize,
                "fresh HTML scene duplicated {} decoded image bytes",
                storage.bytes
            );
        }
    }
}

#[cfg(test)]
mod empty_sample_contracts {
    use super::*;

    #[test]
    fn fragmented_polygon_reference_refuses_retained_and_vector_paint() {
        let page = crate::Viewport {
            width: 100,
            height: 100,
        };
        let scene = PreparedPaintScene::from_html(
            "<body style='margin:0'><div style='column-count:2;column-gap:20px;width:100px;height:40px'><div style='height:100px;background:red;clip-path:polygon(0 0,100% 0,100% 100%,0 100%)'></div></div></body>",
            "", page, &crate::ImageAssets::new(), &crate::ScreenshotOptions::default(),
        ).unwrap();
        let polygons = scene.snapshot.paint_metadata().unwrap().polygon_styles();
        assert!(!polygons.is_empty());
        assert!(polygons.values().all(|polygon| polygon.point_count() == 0));
        let selected = scene
            .select(&scene.source_at_path(&[0, 1, 0, 0]).unwrap())
            .unwrap();
        assert!(matches!(
            scene.component_vector_opaque_occlusion_samples(&selected, page, 1.0, &[[1, 1]]),
            Err(SceneSourceError::Paint(message))
                if message == "opaque overwrite profile is unsupported or exceeds bounds"
        ));
        let error = crate::PreparedScene::new(
            &crate::SceneOwner::new(),
            std::rc::Rc::new(scene),
            crate::CanvasDescriptor {
                width: 100,
                height: 100,
                scale: 1.0,
                background: Rgba::new(0, 0, 0, 0),
            },
        )
        .err()
        .expect("fragmented polygon must refuse retained paint");
        assert!(matches!(error, crate::RenderError::Paint(message)
            if message == "polygon clip reference unavailable"));
    }

    #[test]
    fn excluding_one_source_keeps_neighbor_image_pixels_and_resources() {
        let page = crate::Viewport {
            width: 20,
            height: 10,
        };
        let png = crate::DecodedScreenshot::new(1, 1, vec![0, 0, 255, 255])
            .unwrap()
            .png()
            .unwrap();
        let assets = crate::ImageAssets::from([("neighbor.png".into(), png)]);
        let scene = PreparedPaintScene::from_html(
            "<body style='margin:0'><div style='position:absolute;left:0;top:0;width:10px;height:10px;background:red'></div><img src='neighbor.png' style='position:absolute;left:10px;top:0;width:10px;height:10px'></body>",
            "", page, &assets, &crate::ScreenshotOptions::default(),
        ).unwrap();
        let selected = scene
            .select(&scene.source_at_path(&[0, 1, 0]).unwrap())
            .unwrap();
        let samples = scene
            .component_pixel_differences(&selected, page, 1.0, &[[1, 1], [11, 1]])
            .unwrap();
        assert_eq!(samples[0].full, [255, 0, 0, 255]);
        assert_eq!(samples[0].without_selected, [0, 0, 0, 0]);
        assert_eq!(samples[1].full, [0, 0, 255, 255]);
        assert_eq!(samples[1].without_selected, [0, 0, 255, 255]);
    }

    #[test]
    fn empty_difference_query_still_validates_selection_and_viewport() {
        let page = crate::Viewport {
            width: 10,
            height: 10,
        };
        let make = || {
            PreparedPaintScene::from_html(
                "<div style='width:10px;height:10px;background:red'></div>",
                "",
                page,
                &crate::ImageAssets::new(),
                &crate::ScreenshotOptions::default(),
            )
            .unwrap()
        };
        let scene = make();
        let source = scene.source_at_path(&[0, 1, 0]).unwrap();
        let selection = scene.select(&source).unwrap();
        assert_eq!(
            scene
                .component_pixel_differences(&selection, page, 1.0, &[])
                .unwrap(),
            Vec::new()
        );
        assert!(scene
            .component_pixel_differences(&selection, page, f64::NAN, &[])
            .is_err());
        let foreign = make();
        assert_eq!(
            foreign.component_pixel_differences(&selection, page, 1.0, &[]),
            Err(SceneSourceError::ForeignScene)
        );
    }
}

#[cfg(test)]
mod pixel_pair_guard_tests {
    use super::*;
    #[test]
    fn comparison_rejects_each_mismatched_dimension_and_byte_count() {
        let valid = (2, 3, 24);
        assert!(validate_pixel_pair(valid, valid, 2, 3).is_ok());
        for (full, without) in [
            ((1, 3, 24), valid),
            ((2, 1, 24), valid),
            (valid, (1, 3, 24)),
            (valid, (2, 1, 24)),
            (valid, (2, 3, 20)),
        ] {
            assert!(matches!(
                validate_pixel_pair(full, without, 2, 3),
                Err(SceneSourceError::Paint(_))
            ));
        }
    }
}

#[cfg(test)]
mod difference_summary_unit_controls {
    use super::*;
    #[test]
    fn native_difference_summary_counts_changed_and_unchanged_pixels() {
        let page = crate::Viewport {
            width: 20,
            height: 20,
        };
        for (background, count) in [("red", 100), ("transparent", 0)] {
            let scene=PreparedPaintScene::from_html(&format!("<body style='margin:0'><div style='width:10px;height:10px;background:{background}'></div></body>"),
                "",page,&crate::ImageAssets::new(),&crate::ScreenshotOptions::default()).unwrap();
            let selected = scene
                .select(&scene.source_at_path(&[0, 1, 0]).unwrap())
                .unwrap();
            let summary = scene
                .component_pixel_difference_summary(&selected, page, 1.0)
                .unwrap();
            assert_eq!(summary.device_size, [20, 20]);
            assert_eq!(summary.changed_pixels, count);
            let expected = (count > 0).then_some(crate::DevicePixelRect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            });
            assert_eq!(summary.changed_bounds, expected);
        }
    }
}

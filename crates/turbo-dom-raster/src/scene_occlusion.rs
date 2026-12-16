//! Bounded native opaque overwrite evidence, never inferred from box overlap.
use crate::selection::{ExcludedPaint, SelectedPaint};
use crate::shadow_layers::{PaintContext, PaintInput, ShadowLayers};
use crate::{PreparedPaintScene, SceneSelection, SceneSourceError, Viewport};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use turbo_dom_layout::layout_snapshot::SourceId;
use turbo_dom_layout::{Fragment, FragmentContent};

/// One later opaque primitive from the actual native own-paint dispatch order.
/// Source provenance may be absent for anonymous native fragments. This does not
/// assign general pixel ownership or certify browser compositing behavior.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneOpaqueCover {
    pub fragment_index: usize,
    pub source_id: Option<SourceId>,
    /// Independent replay of this one solid fill on a transparent page canvas.
    pub premultiplied_rgba: [u8; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneOpaqueOcclusionSample {
    pub device_xy: [u32; 2],
    pub full: [u8; 4],
    pub without_selected: [u8; 4],
    pub selected_alpha: u8,
    /// Present only when selected paint exists here and a later single opaque
    /// fill overwrites it. Absence is inconclusive, including equal-color paint.
    pub opaque_later_cover: Option<SceneOpaqueCover>,
}

/// Native compositing admission used by this evidence query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneOpaqueOcclusionProfile {
    PlainSolidBoxes,
    ClippedAffineSolidBoxes,
}

/// Actual sampled native opaque overwrite under a declared solid-box profile.
/// This does not certify CSS/frame capture completeness, live host freshness,
/// geometric occlusion away from the samples, or universal pixel ownership.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneOpaqueOcclusionEvidence {
    pub profile: SceneOpaqueOcclusionProfile,
    pub device_size: [u32; 2],
    pub selected_source_id: SourceId,
    pub selected_own_fragments: Vec<usize>,
    /// Actual painter dispatches, not DOM order or an overlap sort. A dispatch
    /// can paint nothing (for example a transparent native container).
    pub own_paint_order: Vec<usize>,
    pub samples: Vec<SceneOpaqueOcclusionSample>,
}

struct TracePaint<'a> {
    context: PaintContext<'a>,
    addresses: &'a HashMap<usize, usize>,
    order: RefCell<Vec<usize>>,
    invalid: Cell<bool>,
}
impl PaintInput for TracePaint<'_> {
    fn images(&self) -> &crate::PaintImages {
        self.context.images
    }
    fn layers(&self) -> Option<&ShadowLayers> {
        Some(self.context.layers)
    }
    fn own_paint(&self, fragment: &Fragment) {
        let mut order = self.order.borrow_mut();
        match self.addresses.get(&(std::ptr::from_ref(fragment) as usize)) {
            Some(&index) if order.len() < 32 && !order.contains(&index) => order.push(index),
            _ => self.invalid.set(true),
        }
    }
}

fn solid_boxes<'a>(fragment: &'a Fragment, output: &mut Vec<&'a Fragment>, clipped: bool) -> bool {
    if output.len() == 32
        || ![fragment.x, fragment.y, fragment.width, fragment.height]
            .iter()
            .all(|value| value.is_finite())
        || fragment.width < 0.0
        || fragment.height < 0.0
        || fragment.opacity != 1.0
        || (!clipped && (fragment.clip.is_some() || fragment.overflow_clip.is_some()))
        || fragment.clip.is_some_and(|clip| {
            !clip_geometry([clip.x, clip.y, clip.width, clip.height], clip.radii)
        })
        || fragment.overflow_clip.is_some_and(|clip| {
            !clip_geometry([clip.x, clip.y, clip.width, clip.height], clip.radii)
        })
    {
        return false;
    }
    match &fragment.content {
        FragmentContent::Box {
            background,
            border,
            border_radius,
            shadow,
            gradient,
            transform,
        } if background.is_none_or(|color| color.a == 0 || color.a == 255)
            && !border.any_visible()
            && (clipped || !border_radius.is_rounded())
            && (!clipped
                || clip_geometry(
                    [fragment.x, fragment.y, fragment.width, fragment.height],
                    *border_radius,
                ))
            && shadow.is_none()
            && gradient.is_none()
            && (clipped || transform.is_none()) => {}
        _ => return false,
    }
    output.push(fragment);
    fragment
        .paint_order()
        .into_iter()
        .all(|index| solid_boxes(&fragment.children[index], output, clipped))
}

fn clip_geometry(rect: [f32; 4], radii: turbo_dom_layout::BorderRadii) -> bool {
    rect.iter().all(|v| v.is_finite() && v.abs() <= 131_072.0)
        && rect[2] >= 0.0
        && rect[3] >= 0.0
        && radii.corners().iter().all(|c| {
            [c.h, c.v]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.0 && *v <= 131_072.0)
        })
}

fn rgba(pixels: &tiny_skia::Pixmap, point: [u32; 2]) -> [u8; 4] {
    let color = pixels.pixel(point[0], point[1]).expect("validated sample");
    [color.red(), color.green(), color.blue(), color.alpha()]
}

impl PreparedPaintScene {
    /// Certify sampled native opaque overwrites for plain solid boxes only.
    /// At most 32 fragments, 128 samples and 65,536 device pixels are accepted.
    /// Rejects all opacity groups, transforms, clips, rounded corners, borders,
    /// shadows, gradients, translucent fills and non-box content. Each covering
    /// primitive is independently replayed after its real dispatch position is
    /// proved later than every selected dispatch. No AABB coverage inference.
    pub fn component_opaque_occlusion_samples(
        &self,
        selection: &SceneSelection,
        page: Viewport,
        scale: f64,
        points: &[[u32; 2]],
    ) -> Result<SceneOpaqueOcclusionEvidence, SceneSourceError> {
        self.opaque_occlusion_profile(
            selection,
            page,
            scale,
            points,
            SceneOpaqueOcclusionProfile::PlainSolidBoxes,
        )
    }

    /// Native sampled opaque overwrites with retained rectangular/rounded clips,
    /// rounded single fills and finite bounded affine transforms. Opacity groups,
    /// translucent fills and multiple-primitive paint still fail closed. Private
    /// component paint metadata also excludes unsupported CSS/vector/3D effects.
    /// A replay alpha of 255 proves full native mask coverage at that sample.
    pub fn component_clipped_affine_opaque_occlusion_samples(
        &self,
        selection: &SceneSelection,
        page: Viewport,
        scale: f64,
        points: &[[u32; 2]],
    ) -> Result<SceneOpaqueOcclusionEvidence, SceneSourceError> {
        self.opaque_occlusion_profile(
            selection,
            page,
            scale,
            points,
            SceneOpaqueOcclusionProfile::ClippedAffineSolidBoxes,
        )
    }

    fn opaque_occlusion_profile(
        &self,
        selection: &SceneSelection,
        page: Viewport,
        scale: f64,
        points: &[[u32; 2]],
        profile: SceneOpaqueOcclusionProfile,
    ) -> Result<SceneOpaqueOcclusionEvidence, SceneSourceError> {
        self.validate_component(selection)?;
        let fail = || {
            SceneSourceError::Paint(
                "opaque overwrite profile is unsupported or exceeds bounds".into(),
            )
        };
        let (width, height) = crate::screenshot_pixel_size(page.width, page.height, scale)
            .map_err(SceneSourceError::Paint)?;
        if self.snapshot.fragments().len() > 32
            || points.len() > 128
            || u64::from(width) * u64::from(height) > 65_536
            || points.iter().any(|[x, y]| *x >= width || *y >= height)
        {
            return Err(fail());
        }
        let mut fragments = Vec::new();
        if !solid_boxes(
            self.snapshot.galley(),
            &mut fragments,
            profile == SceneOpaqueOcclusionProfile::ClippedAffineSolidBoxes,
        ) || fragments.len() != self.snapshot.fragments().len()
        {
            return Err(fail());
        }
        // Match private geometry numbering as well as dispatch addresses.
        if fragments
            .iter()
            .zip(self.snapshot.fragments())
            .enumerate()
            .any(|(index, (fragment, record))| {
                let m = record.world_transform;
                record.index != index
                    || (profile == SceneOpaqueOcclusionProfile::ClippedAffineSolidBoxes
                        && (!m.iter().all(|v| v.is_finite())
                            || m[..4].iter().any(|v| v.abs() > 16.0)
                            || m[4..].iter().any(|v| v.abs() > 131_072.0)
                            || (f64::from(m[0]) * f64::from(m[3])
                                - f64::from(m[1]) * f64::from(m[2]))
                            .abs()
                                < 1.0 / 4096.0))
                    || record.layout_node_id != fragment.node_id
                    || [
                        record.rect.x,
                        record.rect.y,
                        record.rect.width,
                        record.rect.height,
                    ] != [fragment.x, fragment.y, fragment.width, fragment.height]
            })
        {
            return Err(fail());
        }
        let metadata = self.snapshot.paint_metadata().expect("validated metadata");
        if !metadata.shadow_layers().is_empty() {
            return Err(fail());
        }
        let addresses: HashMap<_, _> = fragments
            .iter()
            .enumerate()
            .map(|(index, fragment)| (std::ptr::from_ref(*fragment) as usize, index))
            .collect();
        let trace = TracePaint {
            context: PaintContext {
                images: &self.resources.images,
                layers: metadata.shadow_layers(),
                polygons: None,
            },
            addresses: &addresses,
            order: RefCell::new(Vec::new()),
            invalid: Cell::new(false),
        };
        let full = self.paint_context(&trace, page, scale)?;
        if trace.invalid.get() {
            return Err(fail());
        }
        let order = trace.order.into_inner();
        let last_selected = order
            .iter()
            .rposition(|index| selection.own_fragments.contains(index));
        let selected = self.component_pixmap(selection, page, scale)?;
        let own: HashSet<_> = selection
            .own_fragments
            .iter()
            .map(|&index| std::ptr::from_ref(fragments[index]) as usize)
            .collect();
        let without = self.paint_context(
            &ExcludedPaint {
                selected: SelectedPaint {
                    resources: &self.resources,
                    layers: metadata.shadow_layers(),
                    polygons: None,
                    own,
                },
            },
            page,
            scale,
        )?;
        let mut samples: Vec<_> = points
            .iter()
            .map(|&point| SceneOpaqueOcclusionSample {
                device_xy: point,
                full: rgba(&full, point),
                without_selected: rgba(&without, point),
                selected_alpha: rgba(&selected, point)[3],
                opaque_later_cover: None,
            })
            .collect();
        if let Some(last) = last_selected {
            for &index in order[last + 1..].iter().rev() {
                let fragment = fragments[index];
                if !matches!(fragment.content,FragmentContent::Box { background: Some(color),.. } if color.a == 255)
                {
                    continue;
                }
                let pixels = self.paint_context(
                    &SelectedPaint {
                        resources: &self.resources,
                        layers: metadata.shadow_layers(),
                        polygons: None,
                        own: HashSet::from([std::ptr::from_ref(fragment) as usize]),
                    },
                    page,
                    scale,
                )?;
                for sample in samples.iter_mut().filter(|sample| {
                    sample.selected_alpha > 0 && sample.opaque_later_cover.is_none()
                }) {
                    let color = rgba(&pixels, sample.device_xy);
                    if color[3] == 255 {
                        if sample.full != sample.without_selected {
                            return Err(fail());
                        }
                        sample.opaque_later_cover = Some(SceneOpaqueCover {
                            fragment_index: index,
                            source_id: self.snapshot.fragments()[index].source_id,
                            premultiplied_rgba: color,
                        });
                    }
                }
            }
        }
        Ok(SceneOpaqueOcclusionEvidence {
            profile,
            device_size: [width, height],
            selected_source_id: selection.source.id,
            selected_own_fragments: selection.own_fragments.clone(),
            own_paint_order: order,
            samples,
        })
    }
}

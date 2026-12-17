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
    VectorClippedAffineSolidBoxes,
    TranslucentSolidBoxes,
    GroupSolidBoxes,
}

/// Same-snapshot native mask input in its owner's border-box coordinates.
/// No AABB or flattened-curve substitute; approximate arcs are refused.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneVectorClipInput {
    pub fragment_index: usize,
    pub source_id: SourceId,
    pub points: Vec<[f32; 2]>,
    pub cubic_controls: Vec<Option<[[f32; 2]; 2]>>,
    pub contour_starts: Vec<usize>,
    pub even_odd: bool,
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

/// Native vector-mask inputs joined to the sampled overwrite evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneVectorOpaqueOcclusionEvidence {
    pub occlusion: SceneOpaqueOcclusionEvidence,
    pub vector_clips: Vec<SceneVectorClipInput>,
}

/// Native dispatch/composite chronology, not a per-pixel ownership map.
#[derive(Clone, Debug, PartialEq)]
pub enum SceneGroupPaintEvent {
    OwnPaint {
        fragment_index: usize,
        active_opacity_groups: Vec<usize>,
    },
    OpacityGroupBegin {
        fragment_index: usize,
        opacity: f32,
    },
    OpacityGroupComposited {
        fragment_index: usize,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneGroupOpaqueOcclusionEvidence {
    pub occlusion: SceneOpaqueOcclusionEvidence,
    pub paint_events: Vec<SceneGroupPaintEvent>,
}

/// A later opaque fill within a shared native opacity-buffer context.
/// Replay keeps original layer allocations but composites them at alpha1.
/// This is explicitly not the original page alpha or a final-pixel owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneInnerGroupCover {
    pub fragment_index: usize,
    pub source_id: Option<SourceId>,
    pub shared_opacity_groups: Vec<usize>,
    pub unattenuated_replay_rgba: [u8; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneInnerGroupOcclusionSample {
    pub device_xy: [u32; 2],
    pub full: [u8; 4],
    pub without_selected: [u8; 4],
    pub selected_alpha: u8,
    pub inner_group_cover: Option<SceneInnerGroupCover>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneInnerGroupOcclusionEvidence {
    pub device_size: [u32; 2],
    pub selected_source_id: SourceId,
    pub selected_own_fragments: Vec<usize>,
    pub paint_events: Vec<SceneGroupPaintEvent>,
    pub samples: Vec<SceneInnerGroupOcclusionSample>,
}

/// One-fill coverage replay only. Original opacity conditions still allocate
/// every layer; only its final blend alpha is neutralized. No capture is changed.
struct UnattenuatedPaint<'a> {
    selected: SelectedPaint<'a>,
}
impl PaintInput for UnattenuatedPaint<'_> {
    fn images(&self) -> &crate::PaintImages {
        &self.selected.resources.images
    }
    fn layers(&self) -> Option<&ShadowLayers> {
        Some(self.selected.layers)
    }
    fn paints_own(&self, fragment: &Fragment) -> bool {
        self.selected.paints_own(fragment)
    }
    fn opacity_group_alpha(&self, _fragment: &Fragment) -> f32 {
        1.0
    }
}

struct NativeOpaqueReceipt {
    occlusion: SceneOpaqueOcclusionEvidence,
    vector_clips: Vec<SceneVectorClipInput>,
    paint_events: Vec<SceneGroupPaintEvent>,
}

struct TracePaint<'a> {
    context: PaintContext<'a>,
    addresses: &'a HashMap<usize, usize>,
    order: RefCell<Vec<usize>>,
    invalid: Cell<bool>,
    trace_groups: bool,
    events: RefCell<Vec<SceneGroupPaintEvent>>,
    active_groups: RefCell<Vec<usize>>,
}
impl PaintInput for TracePaint<'_> {
    fn images(&self) -> &crate::PaintImages {
        self.context.images
    }
    fn layers(&self) -> Option<&ShadowLayers> {
        Some(self.context.layers)
    }
    fn polygon_style(
        &self,
        fragment: &Fragment,
    ) -> Option<&turbo_dom_layout::layout::value::PolygonSpec> {
        self.context
            .polygons
            .and_then(|styles| styles.get(&fragment.node_id))
    }
    fn own_paint(&self, fragment: &Fragment) {
        let mut order = self.order.borrow_mut();
        match self.addresses.get(&(std::ptr::from_ref(fragment) as usize)) {
            Some(&index) if order.len() < 32 && !order.contains(&index) => {
                order.push(index);
                if self.trace_groups {
                    self.events
                        .borrow_mut()
                        .push(SceneGroupPaintEvent::OwnPaint {
                            fragment_index: index,
                            active_opacity_groups: self.active_groups.borrow().clone(),
                        });
                }
            }
            _ => self.invalid.set(true),
        }
    }
    fn opacity_group_begin(&self, fragment: &Fragment) {
        if !self.trace_groups {
            return;
        }
        let Some(&index) = self.addresses.get(&(std::ptr::from_ref(fragment) as usize)) else {
            self.invalid.set(true);
            return;
        };
        let mut active = self.active_groups.borrow_mut();
        if active.len() >= 32 || active.contains(&index) || self.events.borrow().len() >= 96 {
            self.invalid.set(true);
            return;
        }
        active.push(index);
        self.events
            .borrow_mut()
            .push(SceneGroupPaintEvent::OpacityGroupBegin {
                fragment_index: index,
                opacity: fragment.opacity,
            });
    }
    fn opacity_group_composited(&self, fragment: &Fragment) {
        if !self.trace_groups {
            return;
        }
        let Some(&index) = self.addresses.get(&(std::ptr::from_ref(fragment) as usize)) else {
            self.invalid.set(true);
            return;
        };
        if self.active_groups.borrow_mut().pop() != Some(index) || self.events.borrow().len() >= 96
        {
            self.invalid.set(true);
            return;
        }
        self.events
            .borrow_mut()
            .push(SceneGroupPaintEvent::OpacityGroupComposited {
                fragment_index: index,
            });
    }
}

fn solid_boxes<'a>(
    fragment: &'a Fragment,
    output: &mut Vec<&'a Fragment>,
    clipped: bool,
    translucent: bool,
    groups: bool,
) -> bool {
    if output.len() == 32
        || ![fragment.x, fragment.y, fragment.width, fragment.height]
            .iter()
            .all(|value| value.is_finite())
        || fragment.width < 0.0
        || fragment.height < 0.0
        || if groups {
            !fragment.opacity.is_finite() || !(0.0..=1.0).contains(&fragment.opacity)
        } else {
            fragment.opacity != 1.0
        }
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
        } if (translucent || background.is_none_or(|color| color.a == 0 || color.a == 255))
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
    fragment.paint_order().into_iter().all(|index| {
        solid_boxes(
            &fragment.children[index],
            output,
            clipped,
            translucent,
            groups,
        )
    })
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
        .map(|receipt| receipt.occlusion)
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
        .map(|receipt| receipt.occlusion)
    }

    /// Sampled opaque overwrites through exact retained polygon/cubic masks.
    /// Adds at most 64 total path knots and 16 contours. Approximate arcs,
    /// ambiguous reference boxes, missing native source proof and other effects
    /// fail closed. Existing plain and clipped-affine entries are unchanged.
    pub fn component_vector_opaque_occlusion_samples(
        &self,
        selection: &SceneSelection,
        page: Viewport,
        scale: f64,
        points: &[[u32; 2]],
    ) -> Result<SceneVectorOpaqueOcclusionEvidence, SceneSourceError> {
        self.opaque_occlusion_profile(
            selection,
            page,
            scale,
            points,
            SceneOpaqueOcclusionProfile::VectorClippedAffineSolidBoxes,
        )
        .map(|receipt| SceneVectorOpaqueOcclusionEvidence {
            occlusion: receipt.occlusion,
            vector_clips: receipt.vector_clips,
        })
    }

    /// Sampled opaque overwrites with translucent solid background fills.
    /// Retains bounded affine/rounded clip admission. A witness must still be a
    /// later single fill with original alpha 255 and independent replay alpha 255.
    /// Translucent covers alone never certify; opacity groups remain refused.
    pub fn component_translucent_solid_opaque_occlusion_samples(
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
            SceneOpaqueOcclusionProfile::TranslucentSolidBoxes,
        )
        .map(|receipt| receipt.occlusion)
    }

    /// Sampled opaque overwrites after real selected opacity-group composites.
    /// Witnesses inside any non-unit opacity group are refused even if their
    /// quantized replay alpha rounds to255. Groups can contain translucent solids;
    /// vector masks, borders, shadows and other multi-primitive effects refuse.
    pub fn component_group_solid_opaque_occlusion_samples(
        &self,
        selection: &SceneSelection,
        page: Viewport,
        scale: f64,
        points: &[[u32; 2]],
    ) -> Result<SceneGroupOpaqueOcclusionEvidence, SceneSourceError> {
        self.opaque_occlusion_profile(
            selection,
            page,
            scale,
            points,
            SceneOpaqueOcclusionProfile::GroupSolidBoxes,
        )
        .map(|receipt| SceneGroupOpaqueOcclusionEvidence {
            occlusion: receipt.occlusion,
            paint_events: receipt.paint_events,
        })
    }

    /// Prove selected paint overwritten inside a shared native opacity buffer.
    /// All selected dispatches must descend from the witness's actual group stack.
    /// Waits for deeper selected group composites before admitting the witness.
    /// Coverage replay preserves original group allocation and neutralizes only
    /// blend alpha; that replay is separately labelled in the returned witness.
    /// Original full/counterfactual samples must still agree. Existing group caps
    /// and solid-only admission apply; different group stacks remain inconclusive.
    pub fn component_inner_group_opaque_occlusion_samples(
        &self,
        selection: &SceneSelection,
        page: Viewport,
        scale: f64,
        points: &[[u32; 2]],
    ) -> Result<SceneInnerGroupOcclusionEvidence, SceneSourceError> {
        let grouped =
            self.component_group_solid_opaque_occlusion_samples(selection, page, scale, points)?;
        let mut fragments = Vec::new();
        if !solid_boxes(self.snapshot.galley(), &mut fragments, true, true, true) {
            // tarpaulin::unreachable: same immutable snapshot already passed identical solid box admission
            return Err(SceneSourceError::Paint(
                "inner-group source profile changed".into(),
            ));
        }
        let events = &grouped.paint_events;
        let selected_events: Vec<_> = events
            .iter()
            .enumerate()
            .filter_map(|(position, event)| match event {
                SceneGroupPaintEvent::OwnPaint {
                    fragment_index,
                    active_opacity_groups,
                } if selection.own_fragments.contains(fragment_index) => {
                    Some((position, active_opacity_groups))
                }
                _ => None,
            })
            .collect();
        let selected_groups: HashSet<_> = selected_events
            .iter()
            .flat_map(|(_, active)| active.iter().copied())
            .collect();
        let metadata = self
            .snapshot
            .paint_metadata()
            .expect("validated group metadata");
        let mut samples: Vec<_> = grouped
            .occlusion
            .samples
            .iter()
            .map(|sample| SceneInnerGroupOcclusionSample {
                device_xy: sample.device_xy,
                full: sample.full,
                without_selected: sample.without_selected,
                selected_alpha: sample.selected_alpha,
                inner_group_cover: None,
            })
            .collect();
        for (position, event) in events.iter().enumerate().rev() {
            let SceneGroupPaintEvent::OwnPaint {
                fragment_index,
                active_opacity_groups: shared,
            } = event
            else {
                continue;
            };
            if shared.is_empty()
                || selected_events.is_empty()
                || !selected_events
                    .iter()
                    .all(|(_, active)| active.starts_with(shared))
            {
                continue;
            }
            let mut last_effect = selected_events
                .iter()
                .map(|(position, _)| *position)
                .max()
                .expect("nonempty selected events");
            for (position, event) in events.iter().enumerate() {
                if let SceneGroupPaintEvent::OpacityGroupComposited { fragment_index } = event {
                    if selected_groups.contains(fragment_index) && !shared.contains(fragment_index)
                    {
                        last_effect = last_effect.max(position);
                    }
                }
            }
            if position <= last_effect {
                continue;
            }
            let fragment = fragments[*fragment_index];
            if !matches!(fragment.content,FragmentContent::Box {background:Some(color),..} if color.a==255)
            {
                continue;
            }
            let pixels = self.paint_context(
                &UnattenuatedPaint {
                    selected: SelectedPaint {
                        resources: &self.resources,
                        layers: metadata.shadow_layers(),
                        polygons: None,
                        own: HashSet::from([std::ptr::from_ref(fragment) as usize]),
                    },
                },
                page,
                scale,
            )?;
            for sample in samples
                .iter_mut()
                .filter(|sample| sample.selected_alpha > 0 && sample.inner_group_cover.is_none())
            {
                let color = rgba(&pixels, sample.device_xy);
                if color[3] == 255 {
                    if sample.full != sample.without_selected {
                        // tarpaulin::unreachable: one fully covered opaque fill overwrites all selected effects inside the shared opacity group
                        return Err(SceneSourceError::Paint(
                            "inner-group overwrite disagrees with native counterfactual".into(),
                        ));
                    }
                    sample.inner_group_cover = Some(SceneInnerGroupCover {
                        fragment_index: *fragment_index,
                        source_id: self.snapshot.fragments()[*fragment_index].source_id,
                        shared_opacity_groups: shared.clone(),
                        unattenuated_replay_rgba: color,
                    });
                }
            }
        }
        Ok(SceneInnerGroupOcclusionEvidence {
            device_size: grouped.occlusion.device_size,
            selected_source_id: grouped.occlusion.selected_source_id,
            selected_own_fragments: grouped.occlusion.selected_own_fragments,
            paint_events: grouped.paint_events,
            samples,
        })
    }

    fn opaque_occlusion_profile(
        &self,
        selection: &SceneSelection,
        page: Viewport,
        scale: f64,
        points: &[[u32; 2]],
        profile: SceneOpaqueOcclusionProfile,
    ) -> Result<NativeOpaqueReceipt, SceneSourceError> {
        let vector = profile == SceneOpaqueOcclusionProfile::VectorClippedAffineSolidBoxes;
        let groups = profile == SceneOpaqueOcclusionProfile::GroupSolidBoxes;
        if vector {
            self.validate(&selection.source)?;
            if let Some(source) = self.snapshot.sources().iter().find(|source| {
                self.snapshot
                    .unsupported_inline_geometry(source.id)
                    .is_some()
                    || self.snapshot.unsupported_svg_source_geometry(source.id)
            }) {
                return Err(SceneSourceError::UnsupportedNativeGeometry(source.id));
            }
            let valid = self.snapshot.paint_metadata().is_some_and(|metadata| {
                metadata.supports_vector_clip_paint()
                    && metadata.unsupported_effects().len() <= 32
                    && metadata.unsupported_effects().iter().all(|effect| {
                        effect.property == "clip-path" && effect.value.len() <= 65_536
                    })
            });
            if !valid {
                return Err(SceneSourceError::UnknownPaintCapabilities);
            }
        } else {
            self.validate_component(selection)?;
        }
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
            profile != SceneOpaqueOcclusionProfile::PlainSolidBoxes,
            profile == SceneOpaqueOcclusionProfile::TranslucentSolidBoxes || groups,
            groups,
        ) || fragments.len() != self.snapshot.fragments().len()
        {
            return Err(fail());
        }
        if groups
            && fragments
                .iter()
                .filter(|fragment| fragment.opacity > 0.0 && fragment.opacity < 1.0)
                .count()
                > 8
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
                    || (profile != SceneOpaqueOcclusionProfile::PlainSolidBoxes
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
            // tarpaulin::unreachable: fresh metadata maps shadows only from fragments already proved shadow free
            return Err(fail());
        }
        let mut vector_clips = Vec::new();
        if vector {
            let (mut knots, mut contours) = (0usize, 0usize);
            for (index, fragment) in fragments.iter().enumerate() {
                let Some(spec) = metadata.polygon_styles().get(&fragment.node_id) else {
                    continue;
                };
                knots = knots.checked_add(spec.point_count()).ok_or_else(fail)?;
                contours = contours
                    .checked_add(spec.contour_count())
                    .ok_or_else(fail)?;
                if knots > 64
                    || contours > 16
                    || spec.curve_slot_count() != spec.point_count()
                    || spec.has_approximate_arc()
                {
                    return Err(fail());
                }
                let clip = fragment.clip.ok_or_else(fail)?;
                if !spec.matches_clip_bounds(clip, fragment.width, fragment.height) {
                    return Err(fail());
                }
                let input = spec
                    .resolve(fragment.width, fragment.height, 1.0)
                    .ok_or_else(fail)?;
                if input.approximate_arc
                    || !input
                        .points
                        .iter()
                        .flatten()
                        .chain(input.curves.iter().flatten().flatten().flatten())
                        .all(|v| v.is_finite() && v.abs() <= 131_072.0)
                {
                    return Err(fail());
                }
                vector_clips.push(SceneVectorClipInput {
                    fragment_index: index,
                    source_id: self.snapshot.fragments()[index]
                        .source_id
                        .ok_or_else(fail)?,
                    points: input.points,
                    cubic_controls: input.curves,
                    contour_starts: input.contour_starts,
                    even_odd: input.even_odd,
                });
            }
            if vector_clips.is_empty() || vector_clips.len() != metadata.polygon_styles().len() {
                return Err(fail());
            }
        }
        let polygons = vector.then_some(metadata.polygon_styles());
        let addresses: HashMap<_, _> = fragments
            .iter()
            .enumerate()
            .map(|(index, fragment)| (std::ptr::from_ref(*fragment) as usize, index))
            .collect();
        let trace = TracePaint {
            context: PaintContext {
                images: &self.resources.images,
                layers: metadata.shadow_layers(),
                polygons,
            },
            addresses: &addresses,
            order: RefCell::new(Vec::new()),
            invalid: Cell::new(false),
            trace_groups: groups,
            events: RefCell::new(Vec::new()),
            active_groups: RefCell::new(Vec::new()),
        };
        let full = self.paint_context(&trace, page, scale)?;
        if trace.invalid.get() || !trace.active_groups.borrow().is_empty() {
            // tarpaulin::unreachable: at most 32 unique paint calls and 8 balanced opacity groups fit trace limits
            return Err(fail());
        }
        let order = trace.order.into_inner();
        let events = trace.events.into_inner();
        let eligible: Vec<usize> = if groups {
            let mut selected_groups = HashSet::new();
            let mut last_effect = None;
            for (position, event) in events.iter().enumerate() {
                match event {
                    SceneGroupPaintEvent::OwnPaint {
                        fragment_index,
                        active_opacity_groups,
                    } if selection.own_fragments.contains(fragment_index) => {
                        last_effect = Some(position);
                        selected_groups.extend(active_opacity_groups.iter().copied());
                    }
                    SceneGroupPaintEvent::OpacityGroupComposited { fragment_index }
                        if selected_groups.contains(fragment_index) =>
                    {
                        last_effect = Some(position);
                    }
                    _ => {}
                }
            }
            events
                .iter()
                .enumerate()
                .filter_map(|(position, event)| match event {
                    SceneGroupPaintEvent::OwnPaint {
                        fragment_index,
                        active_opacity_groups,
                    } if last_effect.is_some_and(|last| position > last)
                        && active_opacity_groups.is_empty() =>
                    {
                        Some(*fragment_index)
                    }
                    _ => None,
                })
                .collect()
        } else {
            order
                .iter()
                .rposition(|index| selection.own_fragments.contains(index))
                .map_or_else(Vec::new, |last| order[last + 1..].to_vec())
        };
        let own: HashSet<_> = selection
            .own_fragments
            .iter()
            .map(|&index| std::ptr::from_ref(fragments[index]) as usize)
            .collect();
        let selected = self.paint_context(
            &SelectedPaint {
                resources: &self.resources,
                layers: metadata.shadow_layers(),
                polygons,
                own: own.clone(),
            },
            page,
            scale,
        )?;
        let without = self.paint_context(
            &ExcludedPaint {
                selected: SelectedPaint {
                    resources: &self.resources,
                    layers: metadata.shadow_layers(),
                    polygons,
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
        {
            for &index in eligible.iter().rev() {
                let fragment = fragments[index];
                if !matches!(fragment.content,FragmentContent::Box { background: Some(color),.. } if color.a == 255)
                {
                    continue;
                }
                let pixels = self.paint_context(
                    &SelectedPaint {
                        resources: &self.resources,
                        layers: metadata.shadow_layers(),
                        polygons,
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
                            // tarpaulin::unreachable: one later fully covered opaque fill overwrites all completed selected effects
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
        Ok(NativeOpaqueReceipt {
            vector_clips,
            paint_events: events,
            occlusion: SceneOpaqueOcclusionEvidence {
                profile,
                device_size: [width, height],
                selected_source_id: selection.source.id,
                selected_own_fragments: selection.own_fragments.clone(),
                own_paint_order: order,
                samples,
            },
        })
    }
}

#[cfg(test)]
mod trace_contracts {
    use super::*;
    use turbo_dom_layout::layout::value::BorderEdges;
    use turbo_dom_layout::{BorderRadii, NodeId};

    fn fragment() -> Fragment {
        Fragment::new(
            NodeId(0),
            0.0,
            0.0,
            8.0,
            8.0,
            FragmentContent::Box {
                background: None,
                border: BorderEdges::default(),
                border_radius: BorderRadii::ZERO,
                shadow: None,
                gradient: None,
                transform: None,
            },
        )
    }

    #[test]
    fn trace_rejects_unknown_duplicate_and_unbalanced_dispatches() {
        let f = fragment();
        let other = fragment();
        let resources = crate::PaintSceneResources::default();
        let layers = ShadowLayers::default();
        let addresses = HashMap::from([(std::ptr::from_ref(&f) as usize, 0)]);
        let trace = |groups| TracePaint {
            context: PaintContext {
                images: &resources.images,
                layers: &layers,
                polygons: None,
            },
            addresses: &addresses,
            order: RefCell::new(Vec::new()),
            invalid: Cell::new(false),
            trace_groups: groups,
            events: RefCell::new(Vec::new()),
            active_groups: RefCell::new(Vec::new()),
        };
        let unknown = trace(true);
        unknown.own_paint(&other);
        assert!(unknown.invalid.get());
        let duplicate = trace(true);
        duplicate.own_paint(&f);
        duplicate.own_paint(&f);
        assert!(duplicate.invalid.get());
        assert_eq!(*duplicate.order.borrow(), vec![0]);
        let unknown_begin = trace(true);
        unknown_begin.opacity_group_begin(&other);
        assert!(unknown_begin.invalid.get());
        let unknown_end = trace(true);
        unknown_end.opacity_group_composited(&other);
        assert!(unknown_end.invalid.get());
        let repeated = trace(true);
        repeated.opacity_group_begin(&f);
        repeated.opacity_group_begin(&f);
        assert!(repeated.invalid.get());
        let unbalanced = trace(true);
        unbalanced.opacity_group_composited(&f);
        assert!(unbalanced.invalid.get());
        let disabled = trace(false);
        disabled.opacity_group_begin(&other);
        disabled.opacity_group_composited(&other);
        assert!(!disabled.invalid.get());
        assert!(disabled.events.borrow().is_empty());
    }

    #[test]
    fn paint_adapters_keep_snapshot_resources_and_selection_identity() {
        let f = fragment();
        let other = fragment();
        let resources = crate::PaintSceneResources::default();
        let layers = ShadowLayers::default();
        let own = HashSet::from([std::ptr::from_ref(&f) as usize]);
        let selected = SelectedPaint {
            resources: &resources,
            layers: &layers,
            polygons: None,
            own,
        };
        assert!(std::ptr::eq(
            selected.images(),
            std::ptr::from_ref(&resources.images)
        ));
        let replay = UnattenuatedPaint { selected };
        assert!(std::ptr::eq(
            replay.images(),
            std::ptr::from_ref(&resources.images)
        ));
        assert!(replay.paints_own(&f));
        assert!(!replay.paints_own(&other));
        assert_eq!(replay.opacity_group_alpha(&f), 1.0);
        let addresses = HashMap::new();
        let trace = TracePaint {
            context: PaintContext {
                images: &resources.images,
                layers: &layers,
                polygons: None,
            },
            addresses: &addresses,
            order: RefCell::new(Vec::new()),
            invalid: Cell::new(false),
            trace_groups: false,
            events: RefCell::new(Vec::new()),
            active_groups: RefCell::new(Vec::new()),
        };
        assert!(std::ptr::eq(
            trace.images(),
            std::ptr::from_ref(&resources.images)
        ));
        let mut output = Vec::new();
        assert!(solid_boxes(&f, &mut output, false, false, false));
        assert_eq!(output.len(), 1);
    }
}

#[cfg(test)]
mod bounded_profile_contracts {
    use super::*;

    fn scene(body: &str) -> (PreparedPaintScene, SceneSelection) {
        let scene = PreparedPaintScene::from_html(
            &format!("<body style='margin:0'>{body}</body>"),
            "",
            Viewport {
                width: 20,
                height: 20,
            },
            &crate::ImageAssets::new(),
            &crate::ScreenshotOptions::default(),
        )
        .unwrap();
        let selected = scene
            .select(&scene.source_at_path(&[0, 1, 0]).unwrap())
            .unwrap();
        (scene, selected)
    }

    #[test]
    fn inner_group_refuses_earlier_opaque_and_later_translucent_covers() {
        let (scene, _) = scene(
            "<div style='opacity:.5;position:relative;width:10px;height:10px;background:blue'><div style='width:10px;height:10px;background:red'></div><div style='position:absolute;left:0;top:0;width:10px;height:10px;background:rgba(0,0,255,.25)'></div></div>"
        );
        let selected = scene
            .select(&scene.source_at_path(&[0, 1, 0, 0]).unwrap())
            .unwrap();
        let receipt = scene
            .component_inner_group_opaque_occlusion_samples(
                &selected,
                Viewport {
                    width: 20,
                    height: 20,
                },
                1.0,
                &[[1, 1]],
            )
            .unwrap();
        assert!(receipt.samples[0].selected_alpha > 0);
        assert_ne!(receipt.samples[0].full, receipt.samples[0].without_selected);
        assert!(receipt.samples[0].inner_group_cover.is_none());
    }

    #[test]
    fn affine_and_group_profiles_refuse_out_of_budget_evidence() {
        let page = Viewport {
            width: 20,
            height: 20,
        };
        for transform in ["scale(17)", "translateX(131073px)", "scale(0)"] {
            let (scene, selected) = scene(&format!(
                "<div style='width:10px;height:10px;background:red;transform:{transform}'></div>"
            ));
            assert!(
                matches!(
                    scene.component_clipped_affine_opaque_occlusion_samples(
                        &selected,
                        page,
                        1.0,
                        &[[1, 1]]
                    ),
                    Err(SceneSourceError::Paint(_))
                ),
                "{transform}"
            );
        }
        let html = format!(
            "{}<div style='width:10px;height:10px;background:red'></div>{}",
            "<div style='opacity:.5'>".repeat(9),
            "</div>".repeat(9)
        );
        let (scene, selected) = scene(&html);
        assert!(matches!(
            scene.component_group_solid_opaque_occlusion_samples(&selected, page, 1.0, &[[1, 1]]),
            Err(SceneSourceError::Paint(_))
        ));
    }

    #[test]
    fn vector_profile_refuses_excessive_knots_and_inline_geometry() {
        let page = Viewport {
            width: 20,
            height: 20,
        };
        let knots = (0..65)
            .map(|i| format!("{}px {}px", i % 10, i / 10))
            .collect::<Vec<_>>()
            .join(",");
        let (scene, selected) = scene(&format!(
            "<div style='width:10px;height:10px;background:red;clip-path:polygon({knots})'></div>"
        ));
        assert!(matches!(
            scene.component_vector_opaque_occlusion_samples(&selected, page, 1.0, &[[1, 1]]),
            Err(SceneSourceError::Paint(_))
        ));
        let (scene, selected) = self::scene("<div style='width:10px;height:10px;clip-path:polygon(0 0,10px 0,0 10px)'><span style='vertical-align:top'>inline</span></div>");
        assert!(matches!(
            scene.component_vector_opaque_occlusion_samples(&selected, page, 1.0, &[[1, 1]]),
            Err(SceneSourceError::UnsupportedNativeGeometry(_))
        ));
    }
    #[test]
    fn vector_profile_refuses_large_cubic_controls_with_bounded_curve_extrema() {
        let (scene, selected) = scene("<div style='width:10px;height:10px;background:red;clip-path:path(&quot;M0 0 C200000 0 -200000 0 0 10 Z&quot;)'></div>");
        let result = scene.component_vector_opaque_occlusion_samples(
            &selected,
            Viewport {
                width: 20,
                height: 20,
            },
            1.0,
            &[[1, 1]],
        );
        assert!(
            matches!(result, Err(SceneSourceError::Paint(_))),
            "{result:?}"
        );
    }
    #[test]
    fn public_inner_group_cover_keeps_counterfactual_equal_through_masks_and_rounding() {
        let page = Viewport {
            width: 20,
            height: 20,
        };
        for opacity in [".125", ".5", ".999"] {
            for transform in ["none", "translate(.25px,.25px)", "scale(1.25)"] {
                for clip in ["", "overflow:hidden;border-radius:4px"] {
                    for nested in [false, true] {
                        let red = "<div style='position:absolute;width:10px;height:10px;background:red'></div>";
                        let selected = if nested {
                            format!("<div style='opacity:.5;width:10px;height:10px'>{red}</div>")
                        } else {
                            red.to_owned()
                        };
                        let html = format!("<div style='position:relative;width:10px;height:10px;opacity:{opacity};transform:{transform};{clip}'>{selected}<div style='position:absolute;left:0;top:0;width:10px;height:10px;background:blue'></div></div>");
                        let (scene, _) = scene(&html);
                        let path: &[usize] = if nested {
                            &[0, 1, 0, 0, 0]
                        } else {
                            &[0, 1, 0, 0]
                        };
                        let selected = scene.select(&scene.source_at_path(path).unwrap()).unwrap();
                        let receipt = scene
                            .component_inner_group_opaque_occlusion_samples(
                                &selected,
                                page,
                                1.0,
                                &[[0, 0], [4, 4], [12, 12]],
                            )
                            .unwrap_or_else(|error| {
                                panic!("{opacity} {transform} {clip} nested={nested}: {error:?}")
                            });
                        let center = &receipt.samples[1];
                        assert!(center.selected_alpha > 0);
                        let witness = center
                            .inner_group_cover
                            .as_ref()
                            .expect("fully covered center");
                        assert_eq!(witness.unattenuated_replay_rgba[3], 255);
                        assert!(!witness.shared_opacity_groups.is_empty());
                        for sample in &receipt.samples {
                            if sample.inner_group_cover.is_some() {
                                assert_eq!(sample.full, sample.without_selected);
                            }
                        }
                    }
                }
            }
        }
    }
}

//! Raster painter: walk a [`Fragment`] galley into a tiny-skia pixmap and encode
//! PNG. Children paint back-to-front in CSS stacking order (§9.9); decoded images
//! are scaled into their box, others fall back to a placeholder. Content past the
//! pixmap edge is clipped by tiny-skia, giving a viewport-clipped screenshot.

use crate::raster_target::RasterTarget;
use tiny_skia::{
    FillRule, GradientStop, IntRect, LinearGradient, Paint, Path, PathBuilder, Pixmap, PixmapPaint,
    Point, Rect, SpreadMode, Transform,
};
use turbo_dom_layout::layout::paint::PaintNode;
use turbo_dom_layout::layout::value::BorderEdges;
#[cfg(test)]
use turbo_dom_layout::layout::value::BorderSide;
use turbo_dom_layout::text::FontFace;
use turbo_dom_layout::{
    border_style_colour, BorderRadii, BoxShadow, ClipRect, ColumnRuleStyle, Fragment,
    FragmentContent, LinearGradient as CssGradient, OverflowClip, PositionedGlyph, Rgba,
    TilePattern, Transform2D as BoxTransform,
};

use std::rc::Rc;

use crate::image_paint::DecodedAssets;
use crate::rrect::{self, Seg};
use crate::shadow_layers::PaintInput;
use crate::tile_cell::TileCell;

/// Neutral fill for an `<img>` box whose pixels we don't have.
const IMAGE_PLACEHOLDER: Rgba = Rgba {
    r: 220,
    g: 220,
    b: 220,
    a: 255,
};

/// Shared painter guard (v0.8.2 R2 M1, extending R1's column-rule guards to every
/// painter): reject a fragment whose size is not finite and positive. A `NaN` or
/// `Infinity` width / height slips past `w <= 0.0` (every `NaN` comparison is
/// false and `Infinity > 0.0`); tiny-skia's own `Rect::from_xywh` + `PathBuilder`
/// contracts silently no-op on non-finite inputs in most paths, but relying on
/// a 3rd-party contract leaves `paint_box_shadow`'s `sw = f.width + 2.0 * spread`
/// → `Inf + Inf = Inf` / `-Inf + Inf = NaN` and the SVG painter (which formats
/// coordinates directly into attributes) emitting `width="NaN"` / `x="NaN"` into
/// the document. Every public-entry painter that reads `f.width` / `f.height`
/// calls this first.
#[inline]
pub(crate) fn fragment_finite_positive(f: &Fragment) -> bool {
    f.width.is_finite() && f.height.is_finite() && f.width > 0.0 && f.height > 0.0
}

/// Paint `galley` into a `width × height` PNG over a `bg` canvas fill (the
/// propagated root/body background). `Err` only on a zero/oversized canvas or a
/// PNG-encode failure.
pub fn paint(
    galley: &Fragment,
    width: u32,
    height: u32,
    bg: Rgba,
    images: &DecodedAssets,
) -> Result<Vec<u8>, String> {
    paint_scaled(galley, width, height, bg, images, 1.0)
}

pub(crate) fn paint_scaled(
    galley: &Fragment,
    width: u32,
    height: u32,
    bg: Rgba,
    images: &DecodedAssets,
    scale: f64,
) -> Result<Vec<u8>, String> {
    paint_scaled_with_masks(galley, width, height, bg, images, scale, &[])
}

pub(crate) fn paint_scaled_with_masks(
    galley: &Fragment,
    width: u32,
    height: u32,
    bg: Rgba,
    images: &impl PaintInput,
    scale: f64,
    masks: &[crate::ScreenshotMask],
) -> Result<Vec<u8>, String> {
    let pm = paint_scaled_pixmap_with_masks(galley, width, height, bg, images, scale, masks)?;
    pm.encode_png().map_err(|e| format!("png encode: {e}"))
}

pub(crate) fn paint_scaled_pixmap_with_masks(
    galley: &Fragment,
    width: u32,
    height: u32,
    bg: Rgba,
    images: &impl PaintInput,
    scale: f64,
    masks: &[crate::ScreenshotMask],
) -> Result<Pixmap, String> {
    let (width, height) = crate::screenshot_pixel_size(width, height, scale)?;
    let mut pm =
        Pixmap::new(width, height).ok_or_else(|| format!("bad canvas {width}x{height}"))?;
    images.painted_canvas(width, height);
    pm.fill(tiny_skia::Color::from_rgba8(bg.r, bg.g, bg.b, bg.a));
    SCALED.with(|memo| memo.borrow_mut().take());
    paint_fragment(
        &mut pm,
        galley,
        images,
        Transform::from_scale(scale as f32, scale as f32),
    );
    crate::masks::paint_png(&mut pm, masks, scale as f32);
    Ok(pm)
}

/// The `window` (x, y, width, height) of the image scaled to `size` px, memoized for
/// the render's next tile of the same image (a background layer draws one image many
/// times; miaskiewicz/turbo-dom#248). Shared, so a hit costs no copy.
type ScaledKey = (
    usize,
    turbo_dom_layout::image::Orientation,
    (u32, u32),
    (u32, u32, u32, u32),
);
thread_local! {
    static SCALED: std::cell::RefCell<Option<(ScaledKey, Option<Rc<Pixmap>>)>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) type ImageAllocationWitness = ((u32, u32), (u32, u32, u32, u32), usize);
#[cfg(test)]
type ImagePlanWitness = ((u32, u32), (u32, u32, u32, u32), Transform, bool);
#[cfg(test)]
thread_local! {
    pub(crate) static TEXTURE_PLAN_WITNESS: std::cell::RefCell<Vec<(Rect,Transform,Transform,bool)>> = const {std::cell::RefCell::new(Vec::new())};
    pub(crate) static TEXTURE_ALLOCATION_WITNESS: std::cell::RefCell<Vec<(u32,u32,usize)>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static IMAGE_PLAN_WITNESS: std::cell::RefCell<Vec<ImagePlanWitness>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static IMAGE_ALLOCATION_WITNESS: std::cell::RefCell<Vec<ImageAllocationWitness>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn scaled(
    image: &crate::image_paint::DecodedImage,
    orientation: turbo_dom_layout::image::Orientation,
    size: (u32, u32),
    window: (u32, u32, u32, u32),
) -> Option<Rc<Pixmap>> {
    let key = (
        std::ptr::from_ref(image) as usize,
        orientation,
        size,
        window,
    );
    SCALED.with(|memo| {
        let mut memo = memo.borrow_mut();
        if let Some((_, pixmap)) = memo.as_ref().filter(|(seen, _)| *seen == key) {
            return pixmap.clone();
        }
        let pixmap = image
            .oriented(orientation)
            .scaled_window(size, window)
            .map(Rc::new);
        #[cfg(test)]
        if let Some(pixels) = &pixmap {
            IMAGE_ALLOCATION_WITNESS
                .with(|trace| trace.borrow_mut().push((size, window, pixels.data().len())));
        }
        *memo = Some((key, pixmap.clone()));
        pixmap
    })
}

/// The part `(x, y, width, height)` of a `size` image box drawn through `place` (box
/// px to device px) that can reach a `canvas`-sized pixmap, in whole box px: the
/// painter resamples only that window, so the scratch never exceeds the canvas's
/// reach however large the layout box (a 40000px `<img>` or `background-size`;
/// round-1 review of 0.7.0, finding 4). `None` when none of it can show.
fn visible_window(
    place: Transform,
    size: (u32, u32),
    canvas: (u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let device = Rect::from_xywh(0.0, 0.0, canvas.0 as f32, canvas.1 as f32)?;
    let local = PathBuilder::from_rect(device)
        .transform(place.invert()?)?
        .bounds();
    let x0 = local.left().floor().max(0.0);
    let y0 = local.top().floor().max(0.0);
    let x1 = local.right().ceil().min(size.0 as f32);
    let y1 = local.bottom().ceil().min(size.1 as f32);
    (x1 > x0 && y1 > y0).then_some((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
}

/// Compose a box's CSS `transform` about its absolute origin onto the inherited
/// `xf`: a point in the box's local space maps through `matrix` (about the box's
/// `transform-origin`) and then the ancestors' transform. Descendants inherit the
/// result, so a translated carousel slide (and its content) all move together.
fn compose_transform(xf: Transform, f: &Fragment, t: &BoxTransform) -> Transform {
    let (ox, oy) = (f.x + t.origin_x, f.y + t.origin_y);
    let [a, b, c, d, e, g] = t.matrix;
    let m = Transform::from_translate(ox, oy)
        .pre_concat(Transform::from_row(a, b, c, d, e, g))
        .pre_concat(Transform::from_translate(-ox, -oy));
    xf.pre_concat(m)
}

fn paint_fragment(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    images: &impl PaintInput,
    xf: Transform,
) {
    paint_scheduled(pm, &PaintNode::new(f), images, xf, 0);
}

fn paint_scheduled(
    pm: &mut impl RasterTarget,
    node: &PaintNode<'_>,
    images: &impl PaintInput,
    xf: Transform,
    index: usize,
) {
    let Some(ancestor) = node.clips.get(index) else {
        paint_node(pm, node, images, xf);
        return;
    };
    if let Some(clip) = ancestor.clip {
        if images.polygon_style(ancestor).is_some() {
            paint_polygon_mask(pm, ancestor, images, xf, |layer, local| {
                paint_ancestor_overflow(layer, node, images, local, index);
            });
            return;
        }
        let region = (
            ancestor.x + clip.x,
            ancestor.y + clip.y,
            clip.width,
            clip.height,
        );
        if let Some(path) = rrect_path(region, &clip.radii) {
            paint_masked(pm, &path, xf, |layer, local| {
                paint_polygon_mask(layer, ancestor, images, local, |layer, local| {
                    paint_ancestor_overflow(layer, node, images, local, index);
                });
            });
        }
    } else {
        paint_ancestor_overflow(pm, node, images, xf, index);
    }
}

fn paint_ancestor_overflow(
    pm: &mut impl RasterTarget,
    node: &PaintNode<'_>,
    images: &impl PaintInput,
    xf: Transform,
    index: usize,
) {
    let ancestor = node.clips[index];
    if let Some(clip) = ancestor.overflow_clip {
        if let Some(path) = rrect_path(overflow_region(ancestor, &clip), &clip.radii) {
            paint_masked(pm, &path, xf, |layer, local| {
                paint_scheduled(layer, node, images, local, index + 1);
            });
        }
    } else {
        paint_scheduled(pm, node, images, xf, index + 1);
    }
}

fn paint_node(
    pm: &mut impl RasterTarget,
    node: &PaintNode<'_>,
    images: &impl PaintInput,
    xf: Transform,
) {
    images.scheduled_fragment();
    let f = node.fragment;
    // CSS `opacity` (miaskiewicz/turbo-dom#206): the box and its subtree paint into
    // one canvas-sized layer composited at that alpha (a transparency group, so
    // overlapping descendants do not compound); `opacity: 0` paints nothing.
    if f.opacity < 1.0 {
        if f.opacity > 0.0 {
            let Some((x0, y0, w, h)) =
                group_layer_with_layers(f, xf, pm.width(), pm.height(), images.layers())
            else {
                return;
            };
            let local = Transform::from_translate(-x0 as f32, -y0 as f32).pre_concat(xf);
            images.opacity_group_begin(f);
            pm.paint_layer(
                tiny_skia::IntRect::from_xywh(x0, y0, w, h).unwrap(),
                images.opacity_group_alpha(f),
                tiny_skia::BlendMode::SourceOver,
                |layer| {
                    paint_opaque_node(layer, node, images, local);
                },
            );
            images.opacity_group_composited(f);
        }
        return;
    }
    paint_opaque_node(pm, node, images, xf);
}

/// The device-pixel rectangle `(x, y, width, height)` an opacity group's layer covers on
/// a `w x h` canvas: a conservative bound on the subtree's ink, clamped to the canvas
/// (miaskiewicz/turbo-dom#211). `None` when nothing of it can show; the whole canvas when
/// the bound does not resolve (a degenerate transform), as before.
#[cfg(test)]
fn group_layer(f: &Fragment, xf: Transform, w: u32, h: u32) -> Option<(i32, i32, u32, u32)> {
    group_layer_with_layers(f, xf, w, h, None)
}

fn group_layer_with_layers(
    f: &Fragment,
    xf: Transform,
    w: u32,
    h: u32,
    layers: Option<&crate::shadow_layers::ShadowLayers>,
) -> Option<(i32, i32, u32, u32)> {
    let Some(ink) = ink_bounds_with_layers(f, xf, layers) else {
        return Some((0, 0, w, h));
    };
    device_span(ink, w, h)
}

/// A device-space rectangle holding every pixel `f` and its subtree can paint under
/// `xf`, or `None` when a transform does not map it to finite bounds.
fn ink_bounds_with_layers(
    f: &Fragment,
    xf: Transform,
    layers: Option<&crate::shadow_layers::ShadowLayers>,
) -> Option<Rect> {
    let xf = match &f.content {
        FragmentContent::Box {
            transform: Some(t), ..
        } => compose_transform(xf, f, t),
        _ => xf,
    };
    let (mut l, mut t, mut r, mut b) = shadow_ink_bounds(f, layers);
    match &f.content {
        FragmentContent::TextLine {
            glyphs,
            font_size,
            vertical,
            ..
        } => {
            // Glyph outlines sit around their pens, within a couple of ems.
            let m = 2.0 * font_size;
            let frame = glyph_frame(f, *vertical);
            for g in glyphs {
                let mut pen = [tiny_skia::Point::from_xy(f.x + g.x, f.y + g.y)];
                frame.map_points(&mut pen);
                let (px, py) = (pen[0].x, pen[0].y);
                l = l.min(px - m);
                t = t.min(py - m);
                r = r.max(px + m);
                b = b.max(py + m);
            }
        }
        // Images paint at their rounded box.
        FragmentContent::Image(_) => (l, t, r, b) = (l - 1.0, t - 1.0, r + 1.0, b + 1.0),
        _ => {}
    }
    // Zero-sized boxes have no ink of their own. Keep their valid empty bounds
    // while unioning descendants, rather than allocating a one-pixel opacity layer.
    let mut ink = Rect::from_ltrb(l, t, r.max(l), b.max(t))?.transform(xf)?;
    for c in &f.children {
        let cb = ink_bounds_with_layers(c, xf, layers)?;
        ink = Rect::from_ltrb(
            ink.left().min(cb.left()),
            ink.top().min(cb.top()),
            ink.right().max(cb.right()),
            ink.bottom().max(cb.bottom()),
        )?;
    }
    Some(ink)
}

fn shadow_ink_bounds(
    f: &Fragment,
    layers: Option<&crate::shadow_layers::ShadowLayers>,
) -> (f32, f32, f32, f32) {
    let (mut l, mut t, mut r, mut b) = (f.x, f.y, f.x + f.width, f.y + f.height);
    for sh in crate::shadow_layers::for_fragment(f, layers) {
        let reach = sh.spread.max(0) as f32 + 3.0 * shadow_blur(sh) + 1.0;
        let (dx, dy) = (sh.offset_x as f32, sh.offset_y as f32);
        l = l.min(f.x + dx - reach);
        t = t.min(f.y + dy - reach);
        r = r.max(f.x + f.width + dx + reach);
        b = b.max(f.y + f.height + dy + reach);
    }
    (l, t, r, b)
}

/// [`paint_fragment`] for a box painted at full opacity.
#[cfg(test)]
fn paint_opaque(pm: &mut impl RasterTarget, f: &Fragment, images: &impl PaintInput, xf: Transform) {
    paint_opaque_node(pm, &PaintNode::new(f), images, xf);
}

fn paint_opaque_node(
    pm: &mut impl RasterTarget,
    node: &PaintNode<'_>,
    images: &impl PaintInput,
    xf: Transform,
) {
    let f = node.fragment;
    // A CSS `transform` on this box applies to it AND its whole subtree.
    let xf = match &f.content {
        FragmentContent::Box {
            transform: Some(t), ..
        } => compose_transform(xf, f, t),
        _ => xf,
    };
    match f.clip {
        Some(clip) => paint_clipped_node(pm, node, clip, images, xf),
        None => paint_subtree_node(pm, node, images, xf),
    }
}

/// Paint a fragment whose box has a `clip: rect()` (miaskiewicz/turbo-dom#52): it and its
/// subtree paint into a layer covering the clip region's device bounds (in the box's own,
/// possibly transformed, space), masked to that region and composited source-over. An
/// empty region paints nothing.
fn paint_clipped_node(
    pm: &mut impl RasterTarget,
    node: &PaintNode<'_>,
    clip: ClipRect,
    images: &impl PaintInput,
    xf: Transform,
) {
    let f = node.fragment;
    if images.polygon_style(f).is_some() {
        paint_polygon_mask(pm, f, images, xf, |layer, local| {
            paint_subtree_node(layer, node, images, local);
        });
        return;
    }
    let Some(region) = Rect::from_xywh(f.x + clip.x, f.y + clip.y, clip.width, clip.height) else {
        return;
    };
    // `region` is a valid rect (positive size), so its outline always builds.
    let path = rrect_path(
        (region.x(), region.y(), region.width(), region.height()),
        &clip.radii,
    )
    .expect("the outline of a valid region");
    paint_masked(pm, &path, xf, |layer, local| {
        paint_polygon_mask(layer, f, images, local, |layer, local| {
            paint_subtree_node(layer, node, images, local);
        });
    });
}

// Polygon provenance is private snapshot state. A present but unresolvable
// polygon fails closed instead of painting its bounding rectangle.
fn paint_polygon_mask<T: RasterTarget>(
    pm: &mut T,
    fragment: &Fragment,
    images: &impl PaintInput,
    xf: Transform,
    paint: impl FnOnce(&mut T, Transform),
) {
    let Some(style) = images.polygon_style(fragment) else {
        paint(pm, xf);
        return;
    };
    let Some(polygon) = style.resolve(fragment.width, fragment.height, 1.0) else {
        return;
    };
    let mut builder = tiny_skia::PathBuilder::new();
    for (contour, &start) in polygon.contour_starts.iter().enumerate() {
        let end = polygon
            .contour_starts
            .get(contour + 1)
            .copied()
            .unwrap_or(polygon.points.len());
        if end.saturating_sub(start) < 2 {
            continue;
        }
        let [x, y] = polygon.points[start];
        builder.move_to(fragment.x + x, fragment.y + y);
        for (&[x, y], &curve) in polygon.points[start..end]
            .iter()
            .zip(&polygon.curves[start..end])
            .skip(1)
        {
            if let Some([a, b]) = curve {
                builder.cubic_to(
                    fragment.x + a[0],
                    fragment.y + a[1],
                    fragment.x + b[0],
                    fragment.y + b[1],
                    fragment.x + x,
                    fragment.y + y,
                );
            } else {
                builder.line_to(fragment.x + x, fragment.y + y);
            }
        }
        builder.close();
    }
    let Some(path) = builder.finish() else {
        return;
    };
    let rule = if polygon.even_odd {
        FillRule::EvenOdd
    } else {
        FillRule::Winding
    };
    paint_masked_with_rule(pm, &path, rule, xf, paint);
}

/// Run `paint` into a layer covering `path`'s device bounds (`path` in the space `xf`
/// maps from), keep only what falls inside `path`, and composite the layer onto `pm`.
/// A path whose bounds miss the canvas paints nothing.
fn paint_masked<T: RasterTarget>(
    pm: &mut T,
    path: &Path,
    xf: Transform,
    paint: impl FnOnce(&mut T, Transform),
) {
    paint_masked_with_rule(pm, path, FillRule::Winding, xf, paint);
}

fn paint_masked_with_rule<T: RasterTarget>(
    pm: &mut T,
    path: &Path,
    rule: FillRule,
    xf: Transform,
    paint: impl FnOnce(&mut T, Transform),
) {
    let span = path
        .clone()
        .transform(xf)
        .and_then(|p| device_span(p.bounds(), pm.width(), pm.height()));
    let Some((x0, y0, w, h)) = span else {
        return;
    };
    let local = Transform::from_translate(-x0 as f32, -y0 as f32).pre_concat(xf);
    pm.paint_layer(
        tiny_skia::IntRect::from_xywh(x0, y0, w, h).unwrap(),
        1.0,
        tiny_skia::BlendMode::SourceOver,
        |layer| {
            paint(layer, local);
            layer.apply_path(path, rule, local, false);
        },
    );
}

/// The device pixels `(x, y, width, height)` of a `w x h` canvas that `bounds` touches:
/// a non-empty sub-rectangle of the canvas (which tiny-skia allocates at any size an
/// existing pixmap already has), or `None` when `bounds` misses the canvas.
fn device_span(bounds: Rect, w: u32, h: u32) -> Option<(i32, i32, u32, u32)> {
    let x0 = bounds.left().floor().max(0.0) as i32;
    let y0 = bounds.top().floor().max(0.0) as i32;
    let x1 = (bounds.right().ceil() as i32).min(w as i32);
    let y1 = (bounds.bottom().ceil() as i32).min(h as i32);
    (x1 > x0 && y1 > y0).then(|| (x0, y0, (x1 - x0) as u32, (y1 - y0) as u32))
}

/// Paint `f`'s children in stacking order, clipped to its `overflow` region
/// (miaskiewicz/turbo-dom#253) when it has one: an empty region paints none of them, and
/// children all inside a square region paint directly.
fn paint_children<T: RasterTarget>(
    pm: &mut T,
    node: &PaintNode<'_>,
    images: &impl PaintInput,
    xf: Transform,
) {
    let f = node.fragment;
    let paint = |pm: &mut T, xf: Transform| {
        // Paint children back-to-front in CSS stacking order (§9.9), not raw DOM
        // order, so `position`/`z-index` boxes (menus, modals) layer correctly.
        for child in &node.children {
            paint_scheduled(pm, child, images, xf, 0);
        }
    };
    let Some(clip) = f.overflow_clip.filter(|_| !f.children.is_empty()) else {
        paint(pm, xf);
        return;
    };
    let region = overflow_region(f, &clip);
    if !clip.radii.is_rounded() && f.children.iter().all(|c| within(c, region)) {
        paint(pm, xf);
        return;
    }
    if let Some(path) = rrect_path(region, &clip.radii) {
        paint_masked(pm, &path, xf, paint);
    }
}

/// `f`'s overflow clip region as an absolute rectangle.
pub(crate) fn overflow_region(f: &Fragment, clip: &OverflowClip) -> rrect::Rect {
    (f.x + clip.x, f.y + clip.y, clip.width, clip.height)
}

/// Whether `f` and its whole subtree paint inside `(x, y, w, h)` (untransformed and
/// unshadowed: anything that could paint past its own box answers `false`, a text line
/// too, since its glyphs' ink is not bounded by the line box: descenders, a small
/// `line-height`, italics; round-1 review of 0.7.0, finding 7).
pub(crate) fn within(f: &Fragment, (x, y, w, h): rrect::Rect) -> bool {
    let plain = match &f.content {
        FragmentContent::Box {
            shadow, transform, ..
        } => shadow.is_none() && transform.is_none(),
        FragmentContent::TextLine { .. } => false,
        _ => true,
    };
    plain
        && f.x >= x
        && f.y >= y
        && f.x + f.width <= x + w
        && f.y + f.height <= y + h
        && f.children.iter().all(|c| within(c, (x, y, w, h)))
}

/// Paint a fragment's own content, then its children in stacking order.
fn paint_subtree(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    images: &impl PaintInput,
    xf: Transform,
) {
    paint_subtree_node(pm, &PaintNode::new(f), images, xf);
}

fn paint_subtree_node<T: RasterTarget>(
    pm: &mut T,
    node: &PaintNode<'_>,
    images: &impl PaintInput,
    xf: Transform,
) {
    let f = node.fragment;
    if !images.paints_own(f) {
        paint_children(pm, node, images, xf);
        return;
    }
    if T::WINDOWED && pm.cull_own_box(f, xf, !images.shadows(f).is_empty()) {
        // This is an own-content certificate. Context-owned descendants still
        // traverse their original schedule even when the parent's fill misses.
        paint_children(pm, node, images, xf);
        return;
    }
    images.own_paint(f);
    paint_own_content(pm, f, images, xf);
    paint_children(pm, node, images, xf);
}

fn paint_own_content(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    images: &impl PaintInput,
    xf: Transform,
) {
    match &f.content {
        FragmentContent::Box {
            background,
            border,
            border_radius,
            gradient,
            ..
        } => {
            // An outer shadow paints behind the box (before its fill/border) so the
            // card sits on it; an inset one paints over the background, under the border.
            paint_outer_layers(pm, f, border_radius, images, xf);
            if border_radius.is_rounded() {
                if let Some(bg) = background {
                    fill_rrect(pm, (f.x, f.y, f.width, f.height), border_radius, *bg, xf);
                }
                if let Some(g) = gradient {
                    paint_gradient(pm, f, border_radius, g, xf);
                }
                paint_inset_layers(pm, f, border, border_radius, images, xf);
                paint_round_border(pm, f, border, border_radius, xf);
            } else {
                if let Some(bg) = background {
                    fill_background(pm, f, *bg, xf);
                }
                if let Some(g) = gradient {
                    paint_gradient(pm, f, &BorderRadii::ZERO, g, xf);
                }
                paint_inset_layers(pm, f, border, &BorderRadii::ZERO, images, xf);
                paint_border(pm, f, border, xf);
            }
        }
        FragmentContent::TextLine {
            glyphs,
            face,
            font_size,
            color,
            vertical,
            upright,
            ..
        } => paint_text(
            pm,
            (f, *vertical && *upright),
            glyphs,
            face,
            (*font_size, *color),
            xf.pre_concat(glyph_frame(f, *vertical)),
        ),
        FragmentContent::Image(placement) => paint_image(pm, f, placement, images.images(), xf),
        FragmentContent::Tiles(pattern) => paint_tiles(pm, f, pattern, &images.tile_input(), xf),
        FragmentContent::ColumnRule { style, color } => {
            paint_column_rule(pm, f, *style, *color, xf);
        }
        FragmentContent::Marker(_) => {}
    }
}

/// Paint a multicol `column-rule` fragment ([`FragmentContent::ColumnRule`];
/// miaskiewicz/turbo-dom#398 PR-D) centred in its box: solid fills the rect,
/// dotted stamps circles of diameter `width` on period `2 * width`, dashed
/// stamps dashes `2 * width` long on period `3 * width`, double paints two
/// bands each `floor(width / 3)` thick at the long edges.
fn paint_column_rule(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    style: ColumnRuleStyle,
    color: Rgba,
    xf: Transform,
) {
    // Geometry admission belongs to each style's primitive; alpha admission
    // also avoids walking a long, wholly invisible dotted or dashed rule.
    if color.a == 0 {
        return;
    }
    match style {
        ColumnRuleStyle::Solid => fill_rect(pm, f.x, f.y, f.width, f.height, color, xf),
        ColumnRuleStyle::Dotted => paint_dotted_rule(pm, f, color, xf),
        ColumnRuleStyle::Dashed => paint_dashed_rule(pm, f, color, xf),
        ColumnRuleStyle::Double => paint_double_rule(pm, f, color, xf),
        ColumnRuleStyle::Groove
        | ColumnRuleStyle::Ridge
        | ColumnRuleStyle::Inset
        | ColumnRuleStyle::Outset => paint_shaded_rule(pm, f, style, color, xf),
    }
}

/// Stamp circular dots of diameter `f.width` down the rule's centerline, period
/// `2 * width` (Blink's `kDottedStroke` with cap-round). The painted diameter
/// is floored to 1 px to match Chrome 156's `kDottedStroke`, which rounds the
/// effective stroke to >= 1 device pixel so a sub-pixel `column-rule-width`
/// (e.g. `0.5px`) still produces visible dots instead of vanishing to
/// antialiased transparent; the rule is kept centred on `f.x + f.width / 2`
/// so gap allocation still reserves the declared width (#424).
///
/// When the declared width is < 1 px, the circle rasterization of a radius-0.5
/// disk spreads anti-aliased across two half-pixel columns (an ~20 % coverage
/// stamp that reads as grey-cyan, not black). Chrome's painter instead goes
/// through `GraphicsContext::StrokePath` with [`LineCap::Round`] and dash
/// `[0, 2 * stroke_width]`, which pixel-snaps the dot column and paints pure
/// black at the rule centre. We mirror that path for the floored case so the
/// probe at the rule centre reads `rgb(0, 0, 0)` like Chrome.
fn paint_dotted_rule(pm: &mut impl RasterTarget, f: &Fragment, color: Rgba, xf: Transform) {
    // Guard `f.width <= 0.0` BEFORE flooring: a zero- or negative-width
    // fragment must paint nothing, and `max(1.0)` would otherwise coerce it
    // into the sub-pixel fallback below. (The outer `paint_column_rule`
    // already guards, but the helper's direct contract keeps the loop
    // protection pinned.) R1 M1: `is_finite()` also rejects `NaN` and
    // `Infinity`, which comparisons never catch.
    if !f.width.is_finite() || !f.height.is_finite() || f.width <= 0.0 {
        return;
    }
    let diameter = f.width.max(1.0);
    let cx = f.x + f.width / 2.0;
    let period = 2.0 * diameter;
    if f.width < 1.0 {
        paint_dotted_rule_stroked(pm, cx, f.y, f.height, color, xf);
        return;
    }
    let radius = diameter / 2.0;
    let (top, xf) = column_rule_space(f.y, period, xf);
    let mut cy = top + radius;
    let end = top + f.height;
    while cy - radius < end {
        if let Some(path) = circle_path(cx, cy, radius) {
            pm.fill_path(&path, &solid(color), FillRule::Winding, xf, None);
        }
        let Some(next) = next_column_rule_step(cy, period) else {
            break;
        };
        cy = next;
    }
}

/// Dotted-rule fallback for sub-pixel declared widths (`column-rule-width` < 1
/// px): Blink clamps `kDottedStroke`'s effective thickness to >= 1 device
/// pixel, then paints `GraphicsContext::DrawLineForBoxSide`'s dotted pattern
/// as pixel-aligned 1-px squares at the rule's centre column — a leading cap
/// at `y_top`, then one square per 2 px of rule length starting at `y_top +
/// 1`, which together matches Chrome 156's observed pattern (first two rows
/// solid, then one square on / one off; #424). An anti-aliased radius-0.5
/// disk would spread to adjacent columns at ~20 % coverage each, so pixel
/// snapping is load-bearing.
fn paint_dotted_rule_stroked(
    pm: &mut impl RasterTarget,
    cx: f32,
    y_top: f32,
    height: f32,
    color: Rgba,
    xf: Transform,
) {
    paint_pixel_dots(pm, cx.floor(), (y_top, height), color, xf);
}

fn paint_pixel_dots(
    pm: &mut impl RasterTarget,
    px_left: f32,
    (y_top, height): (f32, f32),
    color: Rgba,
    xf: Transform,
) {
    // The sole production caller selects the one-pixel subpixel-width fallback.
    let diameter = 1.0;
    let (y_top, xf) = column_rule_space(y_top, 2.0, xf);
    // Use the rasterizer's actual rectangle admission once for the whole
    // series. Localize first: a large finite origin can swallow a short height.
    let Some(bounds) = tiny_skia::NonZeroRect::from_xywh(px_left, y_top, diameter, height) else {
        return;
    };
    let end = bounds.bottom();
    // Leading cap: one px above the first dash (Blink's round line-cap).
    // R1 L3: clamp the cap height to `(end - y_top).min(diameter)` so a
    // fragment shorter than `diameter` (e.g. `height = 0.3`) does not
    // leak past `end` — Blink's round cap collapses with the rule
    // height, and the probe on a 0.3 px rule never paints a full pixel.
    // NonZeroRect admission guarantees end > y_top, including after localization.
    let cap_h = (end - y_top).min(diameter);
    fill_rect(pm, px_left, y_top, diameter, cap_h, color, xf);
    // Dash series: `[dash=diameter, gap=diameter]` starting at `y_top + 1`.
    let mut y = y_top + diameter;
    while fill_admitted_rect(pm, px_left, y, diameter, (end - y).min(diameter), color, xf) {
        // Admission proved y + h > y for h <= 1; adding 2 must advance too.
        y += 2.0;
    }
}

/// Kappa: the cubic control offset that approximates a quarter-circle to
/// within ~0.0003 units.
const CIRCLE_KAPPA: f32 = 0.552_284_8;

/// Build a tiny-skia path for a circle of radius `r` at `(cx, cy)` as four cubic
/// Béziers. `None` when `r < 0.5` pixel (tiny-skia ignores a degenerate path).
fn circle_path(cx: f32, cy: f32, r: f32) -> Option<Path> {
    if r <= 0.0 {
        return None;
    }
    let k = r * CIRCLE_KAPPA;
    let mut p = PathBuilder::new();
    p.move_to(cx + r, cy);
    p.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
    p.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
    p.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
    p.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
    p.close();
    p.finish()
}

/// Stamp dashes of length `2 * width` down the rule, period `3 * width` (Blink's
/// `kDashedStroke`: a `width` gap between each dash).
fn paint_dashed_rule(pm: &mut impl RasterTarget, f: &Fragment, color: Rgba, xf: Transform) {
    // R1 M1: reject non-finite sizes — `period <= 0.0` is false for
    // `NaN` and `Infinity`, which would otherwise step the loop at
    // undefined coordinates (`dash_top += NaN` never terminates
    // `dash_top < end`).
    if !f.width.is_finite() || !f.height.is_finite() {
        return;
    }
    let width = f.width;
    let dash = 2.0 * width;
    let gap = width;
    let period = dash + gap;
    if period <= 0.0 {
        return;
    }
    let (top, xf) = column_rule_space(f.y, period, xf);
    let end = top + f.height;
    let mut dash_top = top;
    while fill_admitted_rect(
        pm,
        f.x,
        dash_top,
        width,
        dash.min(end - dash_top),
        color,
        xf,
    ) {
        // Admitted h <= dash <= period, so monotone float addition advances.
        dash_top += period;
    }
}

/// A rule cursor must move strictly forward; a swallowed period cannot spin.
fn next_column_rule_step(cursor: f32, period: f32) -> Option<f32> {
    let next = cursor + period;
    (next > cursor).then_some(next)
}

/// Keep ordinary coordinates unchanged, but iterate locally when a finite
/// origin swallows the rule's period. Composing that origin into the transform
/// preserves the full visible pattern when an ancestor translates it onscreen.
fn column_rule_space(y: f32, period: f32, xf: Transform) -> (f32, Transform) {
    if !y.is_finite() || y + period > y {
        (y, xf)
    } else {
        (0.0, xf.pre_concat(Transform::from_translate(0.0, y)))
    }
}

/// Paint two bands at the long edges, each `floor(width / 3)` thick, matching
/// the CSS `double` border style (CSS Backgrounds 3 §4.2). Below 3 px the
/// painter falls back to one solid band so a thin double rule still shows.
fn paint_double_rule(pm: &mut impl RasterTarget, f: &Fragment, color: Rgba, xf: Transform) {
    // Finite widths at least three give bands at least one pixel wide.
    // Rectangle admission rejects all invalid derived bounds before painting.
    if f.width < 3.0 {
        fill_rect(pm, f.x, f.y, f.width, f.height, color, xf);
        return;
    }
    let band = (f.width / 3.0).floor();
    fill_rect(pm, f.x, f.y, band, f.height, color, xf);
    fill_rect(pm, f.x + f.width - band, f.y, band, f.height, color, xf);
}

/// Paint a 3-D column rule (`groove` / `ridge` / `inset` / `outset`;
/// miaskiewicz/turbo-dom#419) as two halves of the rule's inline axis,
/// shaded through [`border_style_colour`]. Chrome 156 splits the rule at
/// its inline midpoint: `groove` and `outset` paint the LEFT half with the
/// darkened shade and the RIGHT half with the lightened one; `ridge` and
/// `inset` swap the two (the rule is vertical, so the two "halves" are
/// vertical bands running the rule's full height).
fn paint_shaded_rule(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    style: ColumnRuleStyle,
    color: Rgba,
    xf: Transform,
) {
    // Rectangle admission rejects non-finite and nonpositive derived halves.
    // Chrome 156: left band = darker shade for `groove` / `outset`, lighter
    // shade for `ridge` / `inset`; right band is the other. Split at the
    // rule's inline midpoint (`f.width / 2.0`); the right band takes the
    // trailing pixels so that an odd-pixel rule's extra column lands on the
    // right, mirroring Chrome's floor/ceil split.
    let left_dark = matches!(style, ColumnRuleStyle::Groove | ColumnRuleStyle::Outset);
    let left_color = border_style_colour(color, left_dark);
    let right_color = border_style_colour(color, !left_dark);
    let half = f.width / 2.0;
    fill_rect(pm, f.x, f.y, half, f.height, left_color, xf);
    fill_rect(
        pm,
        f.x + half,
        f.y,
        f.width - half,
        f.height,
        right_color,
        xf,
    );
}

/// Paint a background layer's tiles ([`TilePattern`]; 0.7.0 round-2 review, finding 1)
/// over the part of its box the canvas shows: one [`TileCell`] (a whole-pixel super-period
/// of the snapped tiles) drawn into a pixmap and repeated by a pattern shader, else (one
/// tile, or a cell larger than the canvas: big tiles, few of them) tile by tile.
fn paint_tiles<T: RasterTarget>(
    pm: &mut T,
    f: &Fragment,
    pattern: &TilePattern,
    images: &impl PaintInput,
    xf: Transform,
) {
    if !fragment_finite_positive(f) {
        return;
    }
    let Some(region) = visible_region(f, xf, (pm.width(), pm.height())) else {
        return;
    };
    let mut tiles = pattern.tiles(region);
    let Some(first) = tiles.next() else {
        return;
    };
    // The scratch budget is the authoritative number of pixels in the canvas.
    let canvas = u64::from(pm.width()) * u64::from(pm.height());
    if tiles.next().is_some() {
        if T::WINDOWED && paint_windowed_tiles(pm, pattern, images, (region, first), xf, canvas) {
            return;
        }
        if repeats_tiles(pattern) {
            if let Some(texture) = tile_texture(pattern, images, cell_scale(xf), canvas) {
                fill_texture(pm, &texture, pattern, (region, first), xf);
                return;
            }
        } else {
            let cell = TileCell::new(pattern, first);
            if let Some(tile) = cell_pixmap(pattern, &cell, images, (xf, canvas)) {
                fill_pattern(pm, &tile, (region, first, &cell), xf);
                return;
            }
        }
    }
    for (x, y, w, h) in pattern.tiles(region) {
        let tile = Fragment::new(f.node_id, x, y, w, h, (*pattern.tile).clone());
        paint_subtree(pm, &tile, images, xf);
    }
}

struct WindowTextureGeometry {
    size: (u32, u32),
    at: Transform,
    origin: (f32, f32),
    extent: (f32, f32),
    repeats: (bool, bool),
}
fn repeated_texture_geometry(
    pattern: &TilePattern,
    images: &impl PaintInput,
    xf: Transform,
) -> Option<WindowTextureGeometry> {
    let (tw, th) = (pattern.tile_width, pattern.tile_height);
    let mut size = (
        (tw * cell_scale(xf)).ceil() as u32,
        (th * cell_scale(xf)).ceil() as u32,
    );
    if let FragmentContent::Image(placement) = &*pattern.tile {
        let image = images.images().get(&placement.name)?;
        let (iw, ih) = placement
            .orientation
            .displayed_size(image.width, image.height);
        size = (size.0.min(iw), size.1.min(ih));
    }
    Some(WindowTextureGeometry {
        size,
        at: Transform::from_scale(size.0 as f32 / tw, size.1 as f32 / th),
        origin: (pattern.x, pattern.y),
        extent: (tw, th),
        repeats: (pattern.step_x > 0., pattern.step_y > 0.),
    })
}
fn cell_texture_geometry(
    cell: &TileCell,
    xf: Transform,
    canvas: u64,
) -> Option<WindowTextureGeometry> {
    let (w, h) = cell.size;
    let pixels = |scale: f32| ((w * scale) as u64).saturating_mul((h * scale) as u64);
    let scale = Some(cell_scale(xf))
        .filter(|&v| pixels(v) <= canvas)
        .or_else(|| (pixels(1.0) <= canvas).then_some(1.0))?;
    Some(WindowTextureGeometry {
        size: ((w * scale) as u32, (h * scale) as u32),
        at: Transform::from_scale(scale, scale),
        origin: cell.origin,
        extent: cell.size,
        repeats: cell.repeats,
    })
}
fn pattern_rectangle(
    (region, first): (rrect::Rect, rrect::Rect),
    repeats: (bool, bool),
) -> Option<Rect> {
    let x = if repeats.0 { region.0 } else { first.0 };
    let y = if repeats.1 { region.1 } else { first.1 };
    let w = if repeats.0 { region.2 } else { first.2 };
    let h = if repeats.1 { region.3 } else { first.3 };
    Rect::from_xywh(x, y, w, h)
}
// Reconstruct the full painter's texture geometry; capture real demanded rows.
fn paint_windowed_tiles<T: RasterTarget>(
    pm: &mut T,
    pattern: &TilePattern,
    images: &impl PaintInput,
    region: (rrect::Rect, rrect::Rect),
    xf: Transform,
    canvas: u64,
) -> bool {
    let repeat = repeats_tiles(pattern);
    let cell = TileCell::new(pattern, region.1);
    let geometry = if repeat {
        repeated_texture_geometry(pattern, images, xf)
    } else {
        cell_texture_geometry(&cell, xf, canvas)
    };
    let Some(g) = geometry else {
        return false;
    };
    if g.size.0 == 0 || g.size.1 == 0 || u64::from(g.size.0) * u64::from(g.size.1) > canvas {
        return false;
    }
    let Some(rect) = pattern_rectangle(region, g.repeats) else {
        return true;
    };
    let source_transform = Transform::from_translate(g.origin.0, g.origin.1)
        .pre_scale(g.extent.0 / g.size.0 as f32, g.extent.1 / g.size.1 as f32);
    let quality = if repeat || !only_translates(xf) {
        tiny_skia::FilterQuality::Bilinear
    } else {
        tiny_skia::FilterQuality::Nearest
    };
    let spec = tiny_skia::SparseSourceSpec::Rectangle {
        source: tiny_skia::IntSize::from_wh(g.size.0, g.size.1).unwrap(),
        rect,
        source_transform,
        transform: xf,
        quality,
        spread: SpreadMode::Repeat,
        anti_alias: !only_translates(xf),
    };
    pm.draw_captured_source(spec, |target, capture| {
        capture_texture(target, pattern, images, &cell, &g, repeat, capture)
    })
}
fn capture_texture<T: RasterTarget>(
    target: &mut T,
    pattern: &TilePattern,
    images: &impl PaintInput,
    cell: &TileCell,
    g: &WindowTextureGeometry,
    repeat: bool,
    capture: IntRect,
) -> Option<(Pixmap, T::Reservation)> {
    if repeat {
        if let FragmentContent::Image(placement) = &*pattern.tile {
            return resampled_capture(
                target,
                images.images().get(&placement.name)?,
                placement.orientation,
                g.size,
                (
                    capture.x() as u32,
                    capture.y() as u32,
                    capture.width(),
                    capture.height(),
                ),
                placement.tint,
            );
        }
    }
    target.capture_region(g.size, capture, |child| {
        // Preserve instrumentation but not host shadow maps for synthetic NodeId(0).
        let resources = images.tile_input();
        if repeat {
            let content = Fragment::new(
                turbo_dom_layout::NodeId(0),
                0.,
                0.,
                pattern.tile_width,
                pattern.tile_height,
                (*pattern.tile).clone(),
            );
            paint_subtree(child, &content, &resources, g.at);
        } else {
            for (x, y, w, h) in cell.tiles(pattern) {
                let content = Fragment::new(
                    turbo_dom_layout::NodeId(0),
                    x,
                    y,
                    w,
                    h,
                    (*pattern.tile).clone(),
                );
                paint_subtree(child, &content, &resources, g.at);
            }
        }
    })
}

/// Whether every repeated axis of `pattern` steps by exactly its tile (`repeat`,
/// `round`, not `space`): Chrome then draws one tile image repeated every tile size,
/// fractional or not, bilinear-filtered, so the pixels a tile edge crosses blend
/// (miaskiewicz/turbo-dom#270).
pub(crate) fn repeats_tiles(pattern: &TilePattern) -> bool {
    let axis = |step: f32, tile: f32| step == 0.0 || step == tile;
    axis(pattern.step_x, pattern.tile_width) && axis(pattern.step_y, pattern.tile_height)
}

/// One tile's pixels, as Chrome rasterizes a background tile: `scale` px per CSS px
/// rounded up to whole pixels (a 2.5px gradient tile at 1x: 3px), an image at most at
/// its own (oriented) resolution, stencilled when it is a mask. `None` when the image
/// is missing or did not decode (painted tile by tile: the placeholder), or the tile
/// would be larger than `canvas` pixels.
pub(crate) fn tile_texture(
    pattern: &TilePattern,
    images: &impl PaintInput,
    scale: f32,
    canvas: u64,
) -> Option<Pixmap> {
    let (tw, th) = (pattern.tile_width, pattern.tile_height);
    let size = ((tw * scale).ceil() as u32, (th * scale).ceil() as u32);
    if let FragmentContent::Image(placement) = &*pattern.tile {
        let image = images.images().get(&placement.name)?;
        let (iw, ih) = {
            let oriented = image.oriented(placement.orientation);
            (oriented.width, oriented.height)
        };
        let size = (size.0.min(iw), size.1.min(ih));
        if u64::from(size.0) * u64::from(size.1) > canvas {
            return None;
        }
        let pixels = scaled(image, placement.orientation, size, (0, 0, size.0, size.1))?;
        return Some(match placement.tint {
            Some(tint) => tint_pixmap(&pixels, tint),
            None => (*pixels).clone(),
        });
    }
    if u64::from(size.0) * u64::from(size.1) > canvas {
        return None;
    }
    let mut texture = Pixmap::new(size.0, size.1)?;
    #[cfg(test)]
    TEXTURE_ALLOCATION_WITNESS.with(|trace| {
        trace
            .borrow_mut()
            .push((size.0, size.1, texture.data().len()));
    });
    let content = Fragment::new(
        turbo_dom_layout::NodeId(0),
        0.0,
        0.0,
        tw,
        th,
        (*pattern.tile).clone(),
    );
    let at = Transform::from_scale(size.0 as f32 / tw, size.1 as f32 / th);
    paint_subtree(&mut texture, &content, images, at);
    Some(texture)
}

/// The least length along a repeated axis of a cell [`texture_cell`] draws.
const MIN_EMBEDDED_CELL: f32 = 64.0;

/// One whole-pixel cell of fractional tiles repeated every tile size, at 1x, as the PNG
/// painter fills it ([`tile_texture`] repeated and bilinear-filtered: the pixels a tile
/// edge crosses blend), with its corner: whole px at or before the pattern's origin
/// along a repeated axis (whole [`crate::tile_cell::cell_length`]s, at least
/// [`MIN_EMBEDDED_CELL`] long), the `first` tile's
/// snapped extent along one that does not repeat. `None` as for [`tile_texture`].
pub(crate) fn texture_cell(
    pattern: &TilePattern,
    images: &DecodedAssets,
    first: rrect::Rect,
    cap: u64,
) -> Option<(Pixmap, (f32, f32))> {
    let texture = tile_texture(pattern, images, 1.0, cap)?;
    let along = |step: f32, origin: f32, (at, size): (f32, f32)| {
        if step > 0.0 {
            // Whole cells up to at least MIN_EMBEDDED_CELL px: a viewer drawing the
            // pattern much smaller than 1x clips each cell on whole device pixels.
            let cell = crate::tile_cell::cell_length(step);
            (
                origin.floor(),
                cell * (MIN_EMBEDDED_CELL / cell).ceil().max(1.0),
            )
        } else {
            (at, size)
        }
    };
    let (x, w) = along(pattern.step_x, pattern.x, (first.0, first.2));
    let (y, h) = along(pattern.step_y, pattern.y, (first.1, first.3));
    let mut cell = Pixmap::new(w as u32, h as u32)?;
    let region = (x, y, w, h);
    fill_texture(
        &mut cell,
        &texture,
        pattern,
        (region, region),
        Transform::from_translate(-x, -y),
    );
    Some((cell, (x, y)))
}

/// Fill `region` with `texture` repeated every tile from the pattern's (unsnapped)
/// origin, bilinear-filtered (only the `first` tile's row or column on an axis that
/// does not repeat); the region's edges are anti-aliased under a scale, rotation or
/// skew.
fn fill_texture(
    pm: &mut impl RasterTarget,
    texture: &Pixmap,
    pattern: &TilePattern,
    (region, first): (rrect::Rect, rrect::Rect),
    xf: Transform,
) {
    let span = |repeats: bool, (from, len): (f32, f32), (at, size): (f32, f32)| {
        if repeats {
            (from, len)
        } else {
            (at, size)
        }
    };
    let (x, w) = span(
        pattern.step_x > 0.0,
        (region.0, region.2),
        (first.0, first.2),
    );
    let (y, h) = span(
        pattern.step_y > 0.0,
        (region.1, region.3),
        (first.1, first.3),
    );
    let to_layer = Transform::from_translate(pattern.x, pattern.y).pre_scale(
        pattern.tile_width / texture.width() as f32,
        pattern.tile_height / texture.height() as f32,
    );
    let paint = Paint {
        shader: tiny_skia::Pattern::new(
            texture.as_ref(),
            SpreadMode::Repeat,
            tiny_skia::FilterQuality::Bilinear,
            1.0,
            to_layer,
        ),
        anti_alias: !only_translates(xf),
        ..Paint::default()
    };
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        #[cfg(test)]
        TEXTURE_PLAN_WITNESS.with(|trace| {
            trace
                .borrow_mut()
                .push((rect, to_layer, xf, paint.anti_alias));
        });
        pm.fill_rect(rect, &paint, xf, None);
    }
}

/// The part of `f`'s box a `canvas`-sized pixmap can show through `xf`, in `f`'s space
/// (whole px around it), or `None` when none of it can.
fn visible_region(f: &Fragment, xf: Transform, canvas: (u32, u32)) -> Option<rrect::Rect> {
    let device = Rect::from_xywh(0.0, 0.0, canvas.0 as f32, canvas.1 as f32)?;
    let local = PathBuilder::from_rect(device)
        .transform(xf.invert()?)?
        .bounds();
    let x0 = local.left().floor().max(f.x);
    let y0 = local.top().floor().max(f.y);
    let x1 = local.right().ceil().min(f.x + f.width);
    let y1 = local.bottom().ceil().min(f.y + f.height);
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1 - x0, y1 - y0))
}

/// Whether `xf` only moves (no scale, rotation or skew): a tile pattern then paints its
/// pixels 1:1, unfiltered (0.7.0 round-3 review, finding 3).
fn only_translates(xf: Transform) -> bool {
    xf.sx == 1.0 && xf.sy == 1.0 && xf.kx == 0.0 && xf.ky == 0.0
}

/// The most device pixels per CSS px a cell is drawn at.
const MAX_CELL_SCALE: f32 = 16.0;

/// How many pixmap pixels per CSS px a cell is drawn at under `xf`: the whole number at
/// or above the device scale (so the tiles' snapped edges stay on pixmap pixels and the
/// pattern shader only ever shrinks it), 1 when `xf` only moves or shrinks.
fn cell_scale(xf: Transform) -> f32 {
    let x = xf.sx.hypot(xf.ky);
    let y = xf.kx.hypot(xf.sy);
    x.max(y).ceil().clamp(1.0, MAX_CELL_SCALE)
}

/// One cell of the pattern drawn at `cell_scale` (or 1x when that would not fit the
/// canvas's pixel count): its tiles' content at their snapped places. `None` when even a
/// 1x cell would be larger than the canvas (big tiles: walked).
fn cell_pixmap(
    pattern: &TilePattern,
    cell: &TileCell,
    images: &impl PaintInput,
    (xf, canvas): (Transform, u64),
) -> Option<Pixmap> {
    let (w, h) = cell.size;
    let pixels = |s: f32| ((w * s) as u64).saturating_mul((h * s) as u64);
    let scale = Some(cell_scale(xf))
        .filter(|&s| pixels(s) <= canvas)
        .or_else(|| (pixels(1.0) <= canvas).then_some(1.0))?;
    let mut pixmap = Pixmap::new((w * scale) as u32, (h * scale) as u32)?;
    let at = Transform::from_scale(scale, scale);
    for (x, y, tw, th) in cell.tiles(pattern) {
        let content = Fragment::new(
            turbo_dom_layout::NodeId(0),
            x,
            y,
            tw,
            th,
            (*pattern.tile).clone(),
        );
        paint_subtree(&mut pixmap, &content, images, at);
    }
    Some(pixmap)
}

/// Fill `region` with the `cell` pixmap `tile` repeated from the cell's corner (only the
/// `first` tile's row or column on an axis that does not repeat). Under a transform that
/// only moves, the cell's pixels land 1:1 (nearest, no anti-aliasing); under a scale,
/// rotation or skew they are filtered and the region's edges anti-aliased, as Chrome
/// draws a scaled or rotated background (0.7.0 round-3 review, finding 3).
fn fill_pattern(
    pm: &mut impl RasterTarget,
    tile: &Pixmap,
    (region, first, cell): (rrect::Rect, rrect::Rect, &TileCell),
    xf: Transform,
) {
    let span = |repeats: bool, (from, len): (f32, f32), (at, size): (f32, f32)| {
        if repeats {
            (from, len)
        } else {
            (at, size)
        }
    };
    let (x, w) = span(cell.repeats.0, (region.0, region.2), (first.0, first.2));
    let (y, h) = span(cell.repeats.1, (region.1, region.3), (first.1, first.3));
    let smooth = !only_translates(xf);
    let quality = if smooth {
        tiny_skia::FilterQuality::Bilinear
    } else {
        tiny_skia::FilterQuality::Nearest
    };
    let to_layer = Transform::from_translate(cell.origin.0, cell.origin.1).pre_scale(
        cell.size.0 / tile.width() as f32,
        cell.size.1 / tile.height() as f32,
    );
    let paint = Paint {
        shader: tiny_skia::Pattern::new(tile.as_ref(), SpreadMode::Repeat, quality, 1.0, to_layer),
        anti_alias: smooth,
        ..Paint::default()
    };
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        pm.fill_rect(rect, &paint, xf, None);
    }
}

/// Draw an image into its layout box: resample the decoded pixels to the box (one
/// kernel, [`DecodedImage::scaled_window`](crate::image_paint::DecodedImage::scaled_window),
/// over the part of the box the canvas can show) and blit them. An image
/// laid out at its size whose pixels did not decode paints nothing, as in Chrome
/// (miaskiewicz/turbo-dom#107); the neutral placeholder stands for an image the caller did
/// not supply or this build cannot decode (`DecodedImage::placeholder`).
/// A `mask-image` placement (`tint` set) is stencilled: the source's alpha selects
/// where the tint colour paints (Wikipedia's monochrome SVG UI glyphs).
fn paint_image<T: RasterTarget>(
    pm: &mut T,
    f: &Fragment,
    placement: &turbo_dom_layout::ImagePlacement,
    images: &DecodedAssets,
    xf: Transform,
) {
    if !fragment_finite_positive(f) {
        return;
    }
    let (w, h) = (f.width.round() as u32, f.height.round() as u32);
    // Fold the box's top-left into the transform so a transformed image (a rotated
    // thumbnail, a translated slide) maps correctly.
    let place = xf.pre_concat(Transform::from_translate(f.x.round(), f.y.round()));
    let Some(decoded) = images.get(&placement.name) else {
        if placement.tint.is_none() {
            fill_rect(pm, f.x, f.y, f.width, f.height, IMAGE_PLACEHOLDER, xf);
        }
        return;
    };
    // Under a scale the source is resampled at (at least) the device resolution, a whole
    // number of pixels per box px, and drawn back down through `1/scale`: Chrome samples
    // a scaled image's source, not a 1x copy (miaskiewicz/turbo-dom#269).
    let scale = cell_scale(xf);
    let place = place.pre_scale(scale.recip(), scale.recip());
    let size = ((w as f32 * scale) as u32, (h as f32 * scale) as u32);
    let Some(window) = visible_window(place, size, (pm.width(), pm.height())) else {
        return;
    };
    #[cfg(test)]
    IMAGE_PLAN_WITNESS.with(|trace| {
        trace.borrow_mut().push((
            size,
            window,
            place.pre_concat(Transform::from_translate(window.0 as f32, window.1 as f32)),
            only_translates(xf),
        ));
    });
    if T::WINDOWED {
        paint_windowed_image(pm, f, placement, decoded, (size, window), place, xf);
        return;
    }
    if let Some(src) = scaled(decoded, placement.orientation, size, window) {
        let stencilled = placement.tint.map(|tint| tint_pixmap(&src, tint));
        let quality = if only_translates(xf) {
            tiny_skia::FilterQuality::Nearest
        } else {
            tiny_skia::FilterQuality::Bilinear
        };
        let paint = PixmapPaint {
            quality,
            ..PixmapPaint::default()
        };
        let src = stencilled.as_ref().unwrap_or(&src);
        let at = Transform::from_translate(window.0 as f32, window.1 as f32);
        pm.draw_image(0, 0, src.as_ref(), paint, place.pre_concat(at), None);
    } else if placement.tint.is_none() && decoded.placeholder {
        // Missing masks and undecodable images paint nothing; only a missing
        // real image uses the neutral placeholder.
        fill_rect(pm, f.x, f.y, f.width, f.height, IMAGE_PLACEHOLDER, xf);
    }
}

fn paint_windowed_image<T: RasterTarget>(
    pm: &mut T,
    f: &Fragment,
    placement: &turbo_dom_layout::ImagePlacement,
    decoded: &crate::image_paint::DecodedImage,
    (size, window): ((u32, u32), (u32, u32, u32, u32)),
    place: Transform,
    xf: Transform,
) {
    let quality = if only_translates(xf) {
        tiny_skia::FilterQuality::Nearest
    } else {
        tiny_skia::FilterQuality::Bilinear
    };
    let source_transform =
        place.pre_concat(Transform::from_translate(window.0 as f32, window.1 as f32));
    let Ok(spec) = tiny_skia::ImageWindowSpec::new(
        tiny_skia::IntSize::from_wh(window.2, window.3).unwrap(),
        (0, 0),
        source_transform,
        quality,
    ) else {
        pm.refuse("canonical image source geometry is unsupported");
        return;
    };
    let handled = pm.draw_captured_source(
        tiny_skia::SparseSourceSpec::Image(spec),
        |target, capture| {
            let capture = (
                window.0 + capture.x() as u32,
                window.1 + capture.y() as u32,
                capture.width(),
                capture.height(),
            );
            resampled_capture(
                target,
                decoded,
                placement.orientation,
                size,
                capture,
                placement.tint,
            )
        },
    );
    if !handled && placement.tint.is_none() && decoded.placeholder {
        fill_rect(pm, f.x, f.y, f.width, f.height, IMAGE_PLACEHOLDER, xf);
    }
}

fn resampled_capture<T: RasterTarget>(
    target: &mut T,
    image: &crate::image_paint::DecodedImage,
    orientation: turbo_dom_layout::image::Orientation,
    size: (u32, u32),
    window: (u32, u32, u32, u32),
    tint: Option<Rgba>,
) -> Option<(Pixmap, T::Reservation)> {
    if image.width == 0 || image.height == 0 {
        return None;
    }
    let source = orientation.displayed_size(image.width, image.height);
    let Some(payload) = crate::image_paint::scaled_window_payload(source, size, window) else {
        target.refuse("image resample payload overflows its admitted source geometry");
        return None;
    };
    let storage = target.reserve_scratch(
        payload.pixels,
        crate::raster_target::AllocationStage::ImageSource,
    )?;
    let _scratch = target.reserve_scratch(
        payload.scratch,
        crate::raster_target::AllocationStage::ImageScratch,
    )?;
    let Some(mut pixels) = image.scaled_window_oriented(size, window, orientation) else {
        target.refuse("admitted image resampling failed");
        return None;
    };
    target.record_extra_requested(
        payload.cumulative_scratch - payload.scratch,
        crate::raster_target::AllocationStage::ImageScratch,
    );
    if let Some(tint) = tint {
        for pixel in pixels.pixels_mut() {
            *pixel = tinted_pixel(*pixel, tint);
        }
    }
    #[cfg(test)]
    IMAGE_ALLOCATION_WITNESS
        .with(|trace| trace.borrow_mut().push((size, window, pixels.data().len())));
    Some((pixels, storage))
}

fn tinted_pixel(
    source: tiny_skia::PremultipliedColorU8,
    tint: Rgba,
) -> tiny_skia::PremultipliedColorU8 {
    let scale = |channel: u8, alpha: u8| ((u32::from(channel) * u32::from(alpha)) / 255) as u8;
    let alpha = scale(source.alpha(), tint.a);
    tiny_skia::PremultipliedColorU8::from_rgba(
        scale(tint.r, alpha),
        scale(tint.g, alpha),
        scale(tint.b, alpha),
        alpha,
    )
    .expect("premultiplied")
}

/// Stencil `tint` through a mask pixmap: each output pixel is `tint` with its alpha
/// scaled by the source pixel's alpha, premultiplied. Where the mask is transparent
/// nothing paints; where opaque the full tint shows.
fn tint_pixmap(src: &Pixmap, tint: Rgba) -> Pixmap {
    let mut out = Pixmap::new(src.width(), src.height()).expect("mask pixmap");
    for (out, source) in out.pixels_mut().iter_mut().zip(src.pixels()) {
        *out = tinted_pixel(*source, tint);
    }
    out
}

fn solid(c: Rgba) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(c.r, c.g, c.b, c.a);
    // Avoid low-precision SourceOver bias across translucent solid layers.
    paint.force_hq_pipeline = c.a > 0 && c.a < 255;
    paint.anti_alias = true;
    paint
}

/// Axis-aligned CSS backgrounds snap their paint edges to device pixels. Keep
/// layout fractional; transformed shapes retain their antialiased coverage.
fn fill_background(pm: &mut impl RasterTarget, f: &Fragment, color: Rgba, xf: Transform) {
    let (x, y, width, height) = if xf.is_identity() {
        let x = f.x.round();
        let y = f.y.round();
        (
            x,
            y,
            (f.x + f.width).round() - x,
            (f.y + f.height).round() - y,
        )
    } else {
        (f.x, f.y, f.width, f.height)
    };
    fill_rect(pm, x, y, width, height, color, xf);
}

fn fill_rect(pm: &mut impl RasterTarget, x: f32, y: f32, w: f32, h: f32, c: Rgba, xf: Transform) {
    fill_admitted_rect(pm, x, y, w, h, c, xf);
}

/// Paint a finite nonempty rectangle and report whether it was admitted.
fn fill_admitted_rect(
    pm: &mut impl RasterTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    c: Rgba,
    xf: Transform,
) -> bool {
    if c.a == 0 {
        return false;
    }
    let Some(bounds) = tiny_skia::NonZeroRect::from_xywh(x, y, w, h) else {
        return false;
    };
    let rect = bounds.to_rect();
    // The optimized AA rectangle scan assumes a full interior pixel between
    // fractional edges. A narrow border can cover two partial columns with
    // none between them; use the general path scan for that valid geometry.
    if xf.is_identity() && rect.width() < 2.0 {
        pm.fill_path(
            &PathBuilder::from_rect(rect),
            &solid(c),
            FillRule::Winding,
            xf,
            None,
        );
    } else {
        pm.fill_rect(rect, &solid(c), xf, None);
    }
    true
}

/// Paint one border ring; differently coloured square sides share pixel coverage.
fn paint_border(pm: &mut impl RasterTarget, f: &Fragment, b: &BorderEdges, xf: Transform) {
    if !fragment_finite_positive(f) {
        return;
    }
    if rrect::mixed_colours(b) {
        crate::border_pixels::paint(pm, f, b, xf);
    } else {
        paint_round_border(pm, f, b, &BorderRadii::ZERO, xf);
    }
}

/// Append outline steps to a path.
fn trace(p: &mut PathBuilder, segs: &[Seg]) {
    for seg in segs {
        match *seg {
            Seg::Move(x, y) => p.move_to(x, y),
            Seg::Line(x, y) => p.line_to(x, y),
            Seg::Cubic(a, b, c, d, x, y) => p.cubic_to(a, b, c, d, x, y),
            Seg::Close => p.close(),
        }
    }
}

/// A rectangle with elliptical corner radii (miaskiewicz/turbo-dom#253) as a path.
pub(crate) fn rrect_path(rect: rrect::Rect, radii: &BorderRadii) -> Option<Path> {
    let mut p = PathBuilder::new();
    trace(&mut p, &rrect::outline(rect, radii));
    p.finish()
}

/// Fill a rectangle with elliptical corner radii.
fn fill_rrect(
    pm: &mut impl RasterTarget,
    rect: rrect::Rect,
    radii: &BorderRadii,
    c: Rgba,
    xf: Transform,
) {
    if rect.2 <= 0.0 || rect.3 <= 0.0 || c.a == 0 {
        return;
    }
    if let Some(path) = rrect_path(rect, radii) {
        pm.fill_path(&path, &solid(c), FillRule::Winding, xf, None);
    }
}

/// Fill a rounded rectangle with one circular radius `r`.
#[cfg(test)]
#[allow(clippy::too_many_arguments)] // geometry + colour + the inherited transform
fn fill_round_rect(
    pm: &mut impl RasterTarget,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    c: Rgba,
    xf: Transform,
) {
    fill_rrect(pm, (x, y, w, h), &BorderRadii::uniform(r.max(0.0)), c, xf);
}

/// Multiple outer shadows share the border-box knockout, including a transparent
/// box. The bounded group never erases pixels already painted behind this element.
fn paint_outer_layers(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    radii: &BorderRadii,
    input: &impl PaintInput,
    xf: Transform,
) {
    let shadows = input.shadows(f);
    if !input.multiple(f) {
        for sh in shadows.iter().rev().filter(|s| !s.inset && s.color.a > 0) {
            paint_box_shadow(pm, f, radii, sh, xf);
        }
        return;
    }
    let Some((x, y, w, h)) = crate::shadow_layers::outer_bounds(f, shadows) else {
        return;
    };
    let Some(bounds) = Rect::from_xywh(x, y, w, h).and_then(|r| r.transform(xf)) else {
        return;
    };
    let Some((x, y, w, h)) = device_span(bounds, pm.width(), pm.height()) else {
        return;
    };
    let Some(hole) = rrect_path((f.x, f.y, f.width, f.height), radii) else {
        return;
    };
    let local = Transform::from_translate(-x as f32, -y as f32).pre_concat(xf);
    pm.paint_layer(
        tiny_skia::IntRect::from_xywh(x, y, w, h).unwrap(),
        1.0,
        tiny_skia::BlendMode::SourceOver,
        |layer| {
            for sh in shadows.iter().rev().filter(|s| !s.inset && s.color.a != 0) {
                paint_box_shadow(layer, f, radii, sh, local);
            }
            layer.apply_path(&hole, FillRule::Winding, local, true);
        },
    );
}

/// Paint an outer `box-shadow` behind the box: stamp its rounded-rect silhouette
/// (the border box, offset by `(offset_x, offset_y)` and grown by `spread`) in the
/// shadow colour onto a scratch pixmap, box-blur it by `blur`, and composite it
/// under the box. A `blur` of 0 fills the silhouette directly. This is what makes
/// an overlay card/modal read as raised chrome rather than a flat rectangle.
fn paint_box_shadow(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    border_radius: &BorderRadii,
    sh: &BoxShadow,
    xf: Transform,
) {
    if !fragment_finite_positive(f) {
        return;
    }
    let spread = sh.spread as f32;
    let sx = f.x + sh.offset_x as f32 - spread;
    let sy = f.y + sh.offset_y as f32 - spread;
    let sw = f.width + 2.0 * spread;
    let sh_h = f.height + 2.0 * spread;
    if sw < 0.5 || sh_h < 0.5 {
        return;
    }
    let radii = rrect::shadow_radii(border_radius, spread);
    let blur = shadow_blur(sh);
    // shadow_blur is a capped integer radius; only zero is a hard shadow.
    if blur == 0.0 {
        fill_rrect(pm, (sx, sy, sw, sh_h), &radii, sh.color, xf);
        return;
    }
    let silhouette = Silhouette {
        x: sx,
        y: sy,
        width: sw,
        height: sh_h,
        radii,
        color: sh.color,
    };
    blurred_shadow(pm, &silhouette, blur, xf, SHADOW_TILE, MAX_SHADOW_SCRATCH);
}

fn paint_inset_layers(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    border: &BorderEdges,
    radii: &BorderRadii,
    input: &impl PaintInput,
    xf: Transform,
) {
    for shadow in input.shadows(f).iter().rev() {
        paint_inset_shadow(pm, f, border, radii, Some(shadow), xf);
    }
}

/// Paint an inset `box-shadow` (miaskiewicz/turbo-dom#192): the padding box in the shadow
/// colour with a hole cut out of it — the padding box offset by `(offset_x, offset_y)`,
/// shrunk by `spread` (its radius shrunk with it) and blurred by `blur`. Like Chrome it
/// paints over the background and under the border, never outside the padding box.
fn paint_inset_shadow(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    border: &BorderEdges,
    border_radius: &BorderRadii,
    shadow: Option<&BoxShadow>,
    xf: Transform,
) {
    if !fragment_finite_positive(f) {
        return;
    }
    let Some(sh) = shadow.filter(|s| s.inset && s.color.a > 0) else {
        return;
    };
    let ((px, py, pw, ph), pr) = rrect::padding_box(f, border, border_radius);
    // The shadow never paints outside the padding box, so its scratch layers cover only
    // the padding box's device bounds on the canvas (round-1 review of 0.7.0, finding 5:
    // they were canvas-sized, two per shadow).
    let Some((x0, y0, w, h)) = rrect_path((px, py, pw, ph), &pr)
        .and_then(|p| p.transform(xf))
        .and_then(|p| device_span(p.bounds(), pm.width(), pm.height()))
    else {
        return;
    };
    let xf = Transform::from_translate(-x0 as f32, -y0 as f32).pre_concat(xf);
    pm.paint_layer(
        tiny_skia::IntRect::from_xywh(x0, y0, w, h).unwrap(),
        1.0,
        tiny_skia::BlendMode::SourceOver,
        |layer| {
            fill_rrect(layer, (px, py, pw, ph), &pr, sh.color, xf);
            let spread = sh.spread as f32;
            let hole = Silhouette {
                x: px + sh.offset_x as f32 + spread,
                y: py + sh.offset_y as f32 + spread,
                width: pw - 2.0 * spread,
                height: ph - 2.0 * spread,
                radii: pr.inset(spread, spread, spread, spread),
                color: Rgba { a: 255, ..sh.color },
            };
            if hole.width >= 0.5 && hole.height >= 0.5 {
                layer.paint_layer(
                    tiny_skia::IntRect::from_xywh(0, 0, w, h).unwrap(),
                    1.0,
                    tiny_skia::BlendMode::DestinationOut,
                    |cut| {
                        let blur = shadow_blur(sh);
                        if blur == 0.0 {
                            fill_rrect(
                                cut,
                                (hole.x, hole.y, hole.width, hole.height),
                                &hole.radii,
                                hole.color,
                                xf,
                            );
                        } else {
                            blurred_shadow(cut, &hole, blur, xf, SHADOW_TILE, MAX_SHADOW_SCRATCH);
                        }
                    },
                );
            }
        },
    );
}

/// The blur radius Chrome paints a shadow with: every `blur` from 256px up paints the same
/// pixels in Chrome 156 (measured; miaskiewicz/turbo-dom#95).
pub(crate) const MAX_SHADOW_BLUR: u32 = 256;

/// A shadow's blur radius in px, capped like Chrome's ([`MAX_SHADOW_BLUR`]).
pub(crate) fn shadow_blur(sh: &BoxShadow) -> f32 {
    sh.blur.min(MAX_SHADOW_BLUR) as f32
}

/// The largest side (px) of one blurred-shadow scratch tile, before the blur's reach is
/// added on each side.
const SHADOW_TILE: i32 = 2048;

/// The largest side (px) of the one scratch a rotated or skewed shadow's visible part is
/// blurred in before it is tiled too.
const MAX_SHADOW_SCRATCH: i32 = 8192;

/// A shadow's rounded-rect silhouette, in the box's (local) space.
struct Silhouette {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radii: BorderRadii,
    color: Rgba,
}

/// Stamp `s` onto scratch pixmaps padded by the blur radius (so the feathered edge isn't
/// clipped), box-blur them by `blur`, and composite them under the box through `xf`. Only
/// the part of the padded silhouette whose blurred pixels can land on the canvas is drawn
/// (the canvas mapped back into the box's space; nothing under a singular transform), in
/// tiles of at most `tile` px a side, each rendered with the blur's reach of neighbours
/// (clamped to the padded silhouette) so every painted pixel is the one a single whole
/// scratch would give. A box far wider or taller than the canvas casts its shadow with
/// bounded memory (miaskiewicz/turbo-dom#95). Tiles meet exactly only along axis-aligned
/// edges, so under a rotation or skew the visible part is blurred in one scratch while it
/// is at most `max_scratch` px a side (beyond that it is tiled, the seams' pixels sampled
/// and covered per tile).
fn blurred_shadow<T: RasterTarget>(
    pm: &mut T,
    s: &Silhouette,
    blur: f32,
    xf: Transform,
    tile: i32,
    max_scratch: i32,
) {
    let Some(inv) = xf.invert() else {
        return;
    };
    let margin = blur.ceil() as i32;
    let (tw, th) = (
        s.width.ceil() as i32 + 2 * margin,
        s.height.ceil() as i32 + 2 * margin,
    );
    // The padded silhouette's origin in the box's space.
    let (ox, oy) = (s.x as i32 - margin, s.y as i32 - margin);
    // CSS blur radius ≈ 2σ; a 3-pass box blur of radius ≈ blur/2 approximates it. Three
    // passes reach `3 * r` pixels away.
    let r = (blur / 2.0).round().max(1.0) as usize;
    let reach = 3 * r as i32 + 1;
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let mut corners = [
        Point::from_xy(0.0, 0.0),
        Point::from_xy(w, 0.0),
        Point::from_xy(0.0, h),
        Point::from_xy(w, h),
    ];
    inv.map_points(&mut corners);
    // The visible span along one axis, in padded-silhouette pixels, grown by the reach.
    let span = |lo: f32, hi: f32, origin: i32, len: i32| {
        let lo = (f64::from(lo).floor() - f64::from(reach) - f64::from(origin)).max(0.0);
        let hi = (f64::from(hi).ceil() + f64::from(reach) - f64::from(origin)).min(f64::from(len));
        (lo as i32, hi as i32)
    };
    let fold = |pick: fn(&Point) -> f32| {
        corners
            .iter()
            .map(pick)
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            })
    };
    let ((lx0, lx1), (ly0, ly1)) = (fold(|p| p.x), fold(|p| p.y));
    let (x0, x1) = span(lx0, lx1, ox, tw);
    let (y0, y1) = span(ly0, ly1, oy, th);
    let whole = !xf.is_scale_translate() && x1 - x0 <= max_scratch && y1 - y0 <= max_scratch;
    let tile = if whole { max_scratch } else { tile };
    let step = usize::try_from(tile).expect("a positive tile size");
    for ty in (y0..y1).step_by(step) {
        for tx in (x0..x1).step_by(step) {
            let (cx1, cy1) = ((tx + tile).min(x1), (ty + tile).min(y1));
            // The tile plus the blur's reach on every side, within the padded silhouette.
            let (gx0, gy0) = ((tx - reach).max(0), (ty - reach).max(0));
            let (gx1, gy1) = ((cx1 + reach).min(tw), (cy1 + reach).min(th));
            if T::WINDOWED {
                paint_windowed_shadow(
                    pm,
                    s,
                    r,
                    xf,
                    (ox, oy, margin, reach),
                    (tx, ty, cx1, cy1),
                    (gx0, gy0, gx1, gy1),
                );
                continue;
            }
            // At most `tile + 2 * reach` (< 3000) px a side: within tiny-skia's limits.
            let mut scratch =
                Pixmap::new((gx1 - gx0) as u32, (gy1 - gy0) as u32).expect("bounded shadow tile");
            fill_rrect(
                &mut scratch,
                (
                    (margin - gx0) as f32,
                    (margin - gy0) as f32,
                    s.width,
                    s.height,
                ),
                &s.radii,
                s.color,
                Transform::identity(),
            );
            box_blur(&mut scratch, r);
            // The existing scratch already contains every real neighbour needed
            // by the core. Sample it directly instead of copying an apron.
            let paint = Paint {
                shader: tiny_skia::Pattern::new(
                    scratch.as_ref(),
                    SpreadMode::Pad,
                    tiny_skia::FilterQuality::Nearest,
                    1.0,
                    Transform::identity(),
                ),
                anti_alias: false,
                ..Paint::default()
            };
            let core = Rect::from_xywh(
                (tx - gx0) as f32,
                (ty - gy0) as f32,
                (cx1 - tx) as f32,
                (cy1 - ty) as f32,
            )
            .expect("a non-empty core");
            // `PixmapMut::draw_pixmap` is this fill over the whole pixmap: one tile covering
            // the whole padded silhouette paints exactly what drawing it in one piece did.
            let place = xf.pre_concat(Transform::from_translate(
                (ox + gx0) as f32,
                (oy + gy0) as f32,
            ));
            pm.fill_rect(core, &paint, place, None);
        }
    }
}

/// Paint a `linear-gradient(...)` background into the box (clipped to its rounded
/// rect when `border_radius > 0`). The CSS gradient-line angle (0 = to top, 90 = to
/// right, clockwise) maps to start/end points across the box: the line runs through
/// the centre, its half-length the CSS `|w·sinθ| + |h·cosθ|` projection so the 0%
/// and 100% stops land at the box's extreme corners along the line.
fn paint_gradient(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    border_radius: &BorderRadii,
    g: &CssGradient,
    xf: Transform,
) {
    if !fragment_finite_positive(f)
        || f.width < 0.5
        || f.height < 0.5
        || g.stops.len() < 2
        || g.stops.iter().any(|s| !s.pos.is_finite())
    {
        return;
    }
    let (w, h) = (f.width, f.height);
    let theta = g.angle_deg.to_radians();
    let (dx, dy) = (theta.sin(), -theta.cos()); // 0°→(0,-1) up; 90°→(1,0) right
    let half = (w * theta.sin().abs() + h * theta.cos().abs()) / 2.0;
    let (cx, cy) = (f.x + w / 2.0, f.y + h / 2.0);
    let start = Point::from_xy(cx - dx * half, cy - dy * half);
    let end = Point::from_xy(cx + dx * half, cy + dy * half);
    let stops: Vec<GradientStop> = g
        .stops
        .iter()
        .map(|s| {
            GradientStop::new(
                s.pos.clamp(0.0, 1.0),
                tiny_skia::Color::from_rgba8(s.color.r, s.color.g, s.color.b, s.color.a),
            )
        })
        .collect();
    let Some(shader) =
        LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity())
    else {
        return;
    };
    let paint = Paint {
        shader,
        ..Paint::default()
    };
    if border_radius.is_rounded() {
        if let Some(path) = rrect_path((f.x, f.y, w, h), border_radius) {
            pm.fill_path(&path, &paint, FillRule::Winding, xf, None);
        }
    } else if let Some(rect) = Rect::from_xywh(f.x, f.y, w, h) {
        pm.fill_rect(rect, &paint, xf, None);
    }
}

/// Approximate a Gaussian blur with three passes of a separable box blur over the
/// pixmap's premultiplied RGBA (edges clamp-extended). Only shadow scratch buffers
/// pass through here, so the O(passes·w·h) cost is bounded by the shadow's size.
/// `radius` is at least 1 (a radius of 0 would be the identity) and a `Pixmap` is never
/// empty, so both passes see a non-empty row and column.
fn box_blur(pm: &mut Pixmap, radius: usize) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let data = pm.data_mut();
    for _ in 0..3 {
        box_blur_horizontal(data, w, h, radius);
        box_blur_vertical(data, w, h, radius);
    }
}

fn paint_windowed_shadow<T: RasterTarget>(
    pm: &mut T,
    s: &Silhouette,
    r: usize,
    xf: Transform,
    (ox, oy, margin, reach): (i32, i32, i32, i32),
    (tx, ty, cx1, cy1): (i32, i32, i32, i32),
    (gx0, gy0, gx1, gy1): (i32, i32, i32, i32),
) {
    let size = ((gx1 - gx0) as u32, (gy1 - gy0) as u32);
    let core = Rect::from_xywh(
        (tx - gx0) as f32,
        (ty - gy0) as f32,
        (cx1 - tx) as f32,
        (cy1 - ty) as f32,
    )
    .unwrap();
    let place = xf.pre_concat(Transform::from_translate(
        (ox + gx0) as f32,
        (oy + gy0) as f32,
    ));
    let spec = tiny_skia::SparseSourceSpec::Rectangle {
        source: tiny_skia::IntSize::from_wh(size.0, size.1).unwrap(),
        rect: core,
        source_transform: Transform::identity(),
        transform: place,
        quality: tiny_skia::FilterQuality::Nearest,
        spread: SpreadMode::Pad,
        anti_alias: false,
    };
    pm.draw_captured_source(spec, |target, capture| {
        // Three H/V box passes have Chebyshev dependency radius 3*r. Clamp
        // only at the ORIGINAL scratch edges; the additional +1 is conservative.
        let left = (capture.left() - reach).max(0);
        let top = (capture.top() - reach).max(0);
        let right = (capture.right() + reach).min(size.0 as i32);
        let bottom = (capture.bottom() + reach).min(size.1 as i32);
        let expanded = IntRect::from_ltrb(left, top, right, bottom).unwrap();
        let (mut scratch, _storage) = target.capture_region(size, expanded, |child| {
            fill_rrect(
                child,
                (
                    (margin - gx0) as f32,
                    (margin - gy0) as f32,
                    s.width,
                    s.height,
                ),
                &s.radii,
                s.color,
                Transform::identity(),
            );
        })?;
        let bytes = (scratch.width().max(scratch.height()) as usize).checked_mul(4)?;
        let _blur =
            target.reserve_scratch(bytes, crate::raster_target::AllocationStage::ImageScratch)?;
        box_blur(&mut scratch, r);
        target.record_extra_requested(
            (scratch.width() as usize + scratch.height() as usize) * 4 * 3 - bytes,
            crate::raster_target::AllocationStage::ImageScratch,
        );
        let bytes = capture.width() as usize * 4;
        let (mut pixels, output) = shadow_capture_row(target, capture.width())?;
        let from = ((capture.top() - top) as usize * scratch.width() as usize
            + (capture.left() - left) as usize)
            * 4;
        pixels
            .data_mut()
            .copy_from_slice(&scratch.data()[from..from + bytes]);
        Some((pixels, output))
    });
}

fn shadow_capture_row<T: RasterTarget>(
    target: &mut T,
    width: u32,
) -> Option<(Pixmap, T::Reservation)> {
    let output = target.reserve_scratch(
        width as usize * 4,
        crate::raster_target::AllocationStage::ImageSource,
    )?;
    let Some(pixels) = Pixmap::new(width, 1) else {
        target.refuse("shadow capture allocation failed");
        return None;
    };
    Some((pixels, output))
}

/// One horizontal box-blur pass with a running window sum (clamp-extended edges).
fn box_blur_horizontal(data: &mut [u8], w: usize, h: usize, r: usize) {
    let win = (2 * r + 1) as u32;
    let mut src = vec![0u8; w * 4];
    for y in 0..h {
        let row = &mut data[y * w * 4..(y + 1) * w * 4];
        src.copy_from_slice(row);
        let get = |x: isize, c: usize| u32::from(src[x.clamp(0, w as isize - 1) as usize * 4 + c]);
        for c in 0..4 {
            let mut sum: u32 = (0..=r as isize).map(|x| get(x, c)).sum::<u32>()
                + (1..=r as isize).map(|_| get(0, c)).sum::<u32>();
            for x in 0..w {
                row[x * 4 + c] = (sum / win) as u8;
                sum = sum - get(x as isize - r as isize, c) + get(x as isize + r as isize + 1, c);
            }
        }
    }
}

/// One vertical box-blur pass, mirror of [`box_blur_horizontal`] over columns.
fn box_blur_vertical(data: &mut [u8], w: usize, h: usize, r: usize) {
    let win = (2 * r + 1) as u32;
    let mut src = vec![0u8; h * 4];
    for x in 0..w {
        for y in 0..h {
            let s = (y * w + x) * 4;
            src[y * 4..y * 4 + 4].copy_from_slice(&data[s..s + 4]);
        }
        let get = |y: isize, c: usize| u32::from(src[y.clamp(0, h as isize - 1) as usize * 4 + c]);
        for c in 0..4 {
            let mut sum: u32 = (0..=r as isize).map(|y| get(y, c)).sum::<u32>()
                + (1..=r as isize).map(|_| get(0, c)).sum::<u32>();
            for y in 0..h {
                data[(y * w + x) * 4 + c] = (sum / win) as u8;
                sum = sum - get(y as isize - r as isize, c) + get(y as isize + r as isize + 1, c);
            }
        }
    }
}

/// Paint a rounded box's border (miaskiewicz/turbo-dom#253): the ring between the
/// border-box outline and the padding-box outline (its inner radii), in one fill when every
/// painted side has one colour, else each side's part of the ring in its colour, the sides
/// meeting on each corner's diagonal ([`rrect::side_region`]).
fn paint_round_border(
    pm: &mut impl RasterTarget,
    f: &Fragment,
    b: &BorderEdges,
    radii: &BorderRadii,
    xf: Transform,
) {
    if !fragment_finite_positive(f) {
        return;
    }
    let rect = (f.x, f.y, f.width, f.height);
    let (inner, inner_radii) = rrect::padding_box(f, b, radii);
    let mut ring = PathBuilder::new();
    trace(&mut ring, &rrect::outline(rect, radii));
    // Only a positive representable area cuts a hole. Keep the original tuple
    // for its radii and outline: rebuilding widths from bounds would round again.
    if tiny_skia::NonZeroRect::from_xywh(inner.0, inner.1, inner.2, inner.3).is_some() {
        trace(&mut ring, &rrect::outline(inner, &inner_radii));
    }
    let Some(ring) = ring.finish() else {
        return;
    };
    let sides = [&b.top, &b.right, &b.bottom, &b.left];
    let painted: Vec<(usize, Rgba)> = sides
        .iter()
        .enumerate()
        // A zero-width side paints nothing whatever its colour, and `paint_ring` paints a
        // single colour exactly as the one fill does, so this split is only a fast path.
        // `!= 0` on the unsigned width leaves no equivalent `>=` mutant (turbo-dom#487).
        .filter(|(_, s)| s.width != 0)
        .filter_map(|(i, s)| s.color.map(|c| (i, c)))
        .collect();
    let widths = rrect::widths(b);
    let all = widths.iter().filter(|w| **w > 0.0).count();
    if painted.len() == all && painted.windows(2).all(|p| p[0].1 == p[1].1) {
        if let Some(&(_, c)) = painted.first() {
            pm.fill_path(&ring, &solid(c), FillRule::EvenOdd, xf, None);
        }
        return;
    }
    crate::border_pixels::paint_ring(pm, f, b, xf, &ring);
}

/// Fill a line's glyph outlines in `color` (a transparent colour paints nothing). The
/// face's `units_per_em` is non-zero: `ttf-parser` rejects a `head` outside 16..=16384.
/// Where a line's glyph pens land: as positioned, or for a line laid out in a vertical
/// writing mode turned a quarter clockwise about the fragment, a pen at `(f.x + x,
/// f.y + y)` landing at `(f.x + f.width - y, f.y + x)` (miaskiewicz/turbo-dom#234).
pub(crate) fn glyph_frame(f: &Fragment, vertical: bool) -> Transform {
    if vertical {
        Transform::from_row(0.0, 1.0, -1.0, 0.0, f.x + f.width + f.y, f.y - f.x)
    } else {
        Transform::identity()
    }
}

/// An upright glyph of a turned (vertical) run turns back a quarter about its pen
/// `(x, y)`, so it paints unturned (miaskiewicz/turbo-dom#239).
pub(crate) fn upright_turn(upright: bool, (x, y): (f32, f32)) -> Transform {
    if upright {
        Transform::from_rotate_at(-90.0, x, y)
    } else {
        Transform::identity()
    }
}

fn paint_text(
    pm: &mut impl RasterTarget,
    (f, upright): (&Fragment, bool),
    glyphs: &[PositionedGlyph],
    face: &FontFace,
    (font_size, color): (f32, Rgba),
    xf: Transform,
) {
    if color.a == 0 {
        return;
    }
    let run = crate::glyph_raster::run_outline((f, upright), glyphs, face, font_size, xf);
    crate::glyph_raster::fill(pm, &run, color, font_size);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_polygon_mask_preserves_contours_and_fragment_offset() {
        fn certify(
            nodes: &mut [turbo_dom_layout::StyledNode],
            path: &mut Vec<usize>,
            identities: &mut Vec<turbo_dom_layout::layout_snapshot::SourceIdentity>,
        ) {
            use turbo_dom_layout::layout_snapshot::{SourceId, SourceIdentity};
            for (index, node) in nodes.iter_mut().enumerate() {
                path.push(index);
                identities.push(SourceIdentity {
                    id: SourceId(identities.len() as u64 + 1),
                    path: path.clone(),
                });
                if let turbo_dom_layout::StyledNode::Element(element) = node {
                    element.style = element
                        .style
                        .clone()
                        .with_native_clip_context_from(&element.style, 1.0);
                    certify(&mut element.children, path, identities);
                }
                path.pop();
            }
        }

        // Both cubics have linear x(t), so their y boundary is analytic.
        // A fixed child exercises the ancestor mask without an own-box clip.
        let html = r#"<style>html,body{margin:0}#a{position:absolute;
            left:17px;top:23px;width:120px;height:70px;
            clip-path:path("M0 60 C20 0 40 0 60 60 Z
                            M80 50 C90 10 100 10 110 50 Z")}
            #b{position:fixed;left:0;top:0;width:160px;height:110px;
            background:red;z-index:10}</style><div id=a><div id=b></div></div>"#;
        let tree = turbo_dom_layout::parse_html_tree(html);
        let mut styled = turbo_dom_layout::style_html_tree(
            &tree,
            "",
            160.0,
            &turbo_dom_layout::HtmlOptions::default(),
        );
        let mut identities = Vec::new();
        certify(&mut styled, &mut Vec::new(), &mut identities);
        let fonts = turbo_dom_layout::FontRegistry::new();
        let decoded = crate::PaintImages::default();
        let resolver = crate::PaintImageResolver(&decoded);
        let images = turbo_dom_layout::ImageCtx {
            resolver: &resolver,
            body_height: None,
        };
        let inputs = turbo_dom_layout::layout_snapshot::SnapshotInputs {
            width: 160.0,
            height: 110.0,
            fonts: &fonts,
            images: &images,
        };
        let scene = crate::PreparedPaintScene::from_styled(
            &styled,
            &identities,
            &inputs,
            std::collections::HashMap::default(),
        )
        .unwrap();
        let png = scene
            .screenshot(160, 110, Rgba::new(0, 255, 255, 255), 1.0)
            .unwrap()
            .png()
            .unwrap();
        let pixels = Pixmap::decode_png(&png).unwrap();
        let mut checked = 0;
        for (start, width, bottom, rise) in [(0.0, 60.0, 60.0, 180.0), (80.0, 30.0, 50.0, 120.0)] {
            // Avoid antialias edges; these pixels have exact solid colors.
            for x in (start as u32 + 3)..((start + width) as u32 - 3) {
                let t = (x as f32 + 0.5 - start) / width;
                let boundary = bottom - rise * t * (1.0 - t);
                for y in 3..67 {
                    let center = y as f32 + 0.5;
                    if (center - boundary).abs() < 3.0 || (center - bottom).abs() < 3.0 {
                        continue;
                    }
                    let inside = center > boundary && center < bottom;
                    let pixel = pixels.pixel(x + 17, y + 23).unwrap();
                    assert_eq!(
                        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                        if inside {
                            [255, 0, 0, 255]
                        } else {
                            [0, 255, 255, 255]
                        },
                        "local ({x}, {y}), contour starts at {start}",
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 3000);
        // The contours must not acquire a bridge when a contour start is lost.
        for y in 27..80 {
            let pixel = pixels.pixel(87, y).unwrap();
            assert_eq!([pixel.red(), pixel.green(), pixel.blue()], [0, 255, 255]);
        }
    }

    #[test]
    fn fractional_border_clips_to_the_viewport_and_ignores_empty_boxes() {
        let mut pixmap = Pixmap::new(4, 4).unwrap();
        for x in [-0.5, 3.5] {
            fill_rect(
                &mut pixmap,
                x,
                0.0,
                1.0,
                4.0,
                Rgba::BLACK,
                Transform::identity(),
            );
        }
        fill_rect(
            &mut pixmap,
            1.0,
            0.0,
            0.0,
            4.0,
            Rgba::BLACK,
            Transform::identity(),
        );
        fill_rect(
            &mut pixmap,
            1.0,
            0.0,
            1.0,
            0.0,
            Rgba::BLACK,
            Transform::identity(),
        );
        for y in 0..4 {
            for x in [0, 3] {
                let alpha = pixmap.pixel(x, y).unwrap().alpha();
                assert!((120..=135).contains(&alpha), "edge coverage {alpha}");
            }
            for x in [1, 2] {
                assert_eq!(pixmap.pixel(x, y).unwrap().alpha(), 0);
            }
        }
    }

    #[test]
    fn fractional_single_pixel_border_preserves_partial_coverage() {
        let mut pixmap = Pixmap::new(4, 4).unwrap();
        fill_rect(
            &mut pixmap,
            0.5,
            0.0,
            1.0,
            4.0,
            Rgba::BLACK,
            Transform::identity(),
        );
        for y in 0..4 {
            let left = pixmap.pixel(0, y).unwrap().alpha();
            let right = pixmap.pixel(1, y).unwrap().alpha();
            assert!((120..=135).contains(&left), "left coverage {left}");
            assert!((120..=135).contains(&right), "right coverage {right}");
            assert_eq!(pixmap.pixel(2, y).unwrap().alpha(), 0);
        }
    }

    use std::collections::HashMap;
    use turbo_dom_layout::image::Orientation;
    use turbo_dom_layout::{
        GradientStop, ImagePlacement, LinearGradient, MarkerKind, NodeId, Transform2D,
    };

    const RED: Rgba = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };

    /// A plain box fragment (no border, radius, shadow, gradient or transform).
    fn plain(x: f32, y: f32, w: f32, h: f32, background: Option<Rgba>) -> Fragment {
        Fragment::new(
            NodeId(0),
            x,
            y,
            w,
            h,
            FragmentContent::Box {
                background,
                border: BorderEdges::default(),
                border_radius: BorderRadii::ZERO,
                shadow: None,
                gradient: None,
                transform: None,
            },
        )
    }

    #[test]
    fn ordinary_children_keep_their_parent_overflow_clip() {
        let mut root = plain(10.0, 10.0, 20.0, 20.0, None);
        root.overflow_clip = Some(OverflowClip {
            x: 3.0,
            y: 5.0,
            width: 7.0,
            height: 9.0,
            radii: BorderRadii::ZERO,
        });
        root.children.push(plain(0.0, 0.0, 40.0, 40.0, Some(RED)));
        let got = render(&root, 40, 40, &HashMap::new());
        for y in 0..40 {
            for x in 0..40 {
                let expected = if (13..20).contains(&x) && (15..24).contains(&y) {
                    [255, 0, 0, 255]
                } else {
                    [255; 4]
                };
                let pixel = got.pixel(x, y).unwrap();
                assert_eq!(
                    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                    expected,
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn multiple_outer_shadows_keep_canvas_offsets_and_exclude_inset_layers() {
        use crate::shadow_layers::{PaintContext, ShadowLayers};

        let blue = Rgba {
            r: 0,
            g: 0,
            b: 255,
            a: 255,
        };
        let green = Rgba {
            r: 0,
            g: 255,
            b: 0,
            a: 255,
        };
        let shadow = |offset_x, offset_y, color, inset| BoxShadow {
            offset_x,
            offset_y,
            blur: 0,
            spread: 0,
            color,
            inset,
        };
        let root = plain(10.0, 12.0, 4.0, 3.0, None);
        let images = DecodedAssets::new();
        let layers = ShadowLayers::from([(
            NodeId(0),
            vec![
                shadow(4, 1, blue, false),
                shadow(1, 5, green, false),
                shadow(6, 6, RED, true),
                shadow(9, 9, Rgba { a: 0, ..RED }, false),
            ],
        )]);
        let input = PaintContext {
            images: &images,
            layers: &layers,
            polygons: None,
        };
        let mut actual = Pixmap::new(30, 30).unwrap();
        actual.fill(tiny_skia::Color::WHITE);
        let mut expected = actual.clone();
        fill_rect(
            &mut expected,
            14.0,
            13.0,
            4.0,
            3.0,
            blue,
            Transform::identity(),
        );
        fill_rect(
            &mut expected,
            11.0,
            17.0,
            4.0,
            3.0,
            green,
            Transform::identity(),
        );
        paint_outer_layers(
            &mut actual,
            &root,
            &BorderRadii::ZERO,
            &input,
            Transform::identity(),
        );
        assert_eq!(actual.data(), expected.data());
    }

    /// `f` with its box content's fields changed by `edit`.
    fn with_box(
        mut f: Fragment,
        edit: impl FnOnce(
            &mut f32,
            &mut Option<BoxShadow>,
            &mut Option<CssGradient>,
            &mut Option<BoxTransform>,
        ),
    ) -> Fragment {
        if let FragmentContent::Box {
            border_radius,
            shadow,
            gradient,
            transform,
            ..
        } = &mut f.content
        {
            let mut r = border_radius.as_uniform().unwrap_or(0.0);
            edit(&mut r, shadow, gradient, transform);
            *border_radius = r.into();
        }
        f
    }

    /// Paint `galley` over white at `w x h` and decode the PNG.
    fn render(galley: &Fragment, w: u32, h: u32, images: &DecodedAssets) -> Pixmap {
        let png = paint(galley, w, h, Rgba::new(255, 255, 255, 255), images).unwrap();
        Pixmap::decode_png(&png).unwrap()
    }

    fn rgb(pm: &Pixmap, x: u32, y: u32) -> [u8; 3] {
        let p = pm.pixel(x, y).unwrap();
        [p.red(), p.green(), p.blue()]
    }

    fn all_white(pm: &Pixmap) -> bool {
        pm.pixels()
            .iter()
            .all(|p| [p.red(), p.green(), p.blue()] == [255, 255, 255])
    }

    #[test]
    fn opacity_composites_the_box_and_its_subtree_as_one_group() {
        // miaskiewicz/turbo-dom#206: an `opacity:.5` red box with a red child over white
        // paints one half-transparent layer (where they overlap, still 50%, not 75%), as
        // Chrome's transparency group does; `opacity:0` paints nothing.
        let mut half = plain(0.0, 0.0, 8.0, 8.0, Some(RED));
        half.children.push(plain(0.0, 0.0, 4.0, 4.0, Some(RED)));
        half.opacity = 0.5;
        let pm = render(&half, 10, 10, &HashMap::new());
        assert_eq!(rgb(&pm, 2, 2), [255, 128, 128]);
        assert_eq!(rgb(&pm, 6, 6), [255, 128, 128]);
        assert_eq!(rgb(&pm, 9, 9), [255, 255, 255]);
        let mut gone = plain(0.0, 0.0, 8.0, 8.0, Some(RED));
        gone.opacity = 0.0;
        assert!(all_white(&render(&gone, 10, 10, &HashMap::new())));
        // An opacity group wholly off the canvas has no layer and paints nothing (#211).
        let mut away = plain(20.0, 20.0, 8.0, 8.0, Some(RED));
        away.opacity = 0.5;
        assert!(all_white(&render(&away, 10, 10, &HashMap::new())));
    }

    /// `f` (an opacity group) painted the pre-#206-follow-up way: one canvas-sized layer.
    fn full_layer_reference(f: &Fragment, w: u32, h: u32, images: &DecodedAssets) -> Pixmap {
        let mut pm = Pixmap::new(w, h).unwrap();
        pm.fill(tiny_skia::Color::WHITE);
        let mut layer = Pixmap::new(w, h).unwrap();
        paint_opaque(&mut layer, f, images, Transform::identity());
        let paint = PixmapPaint {
            opacity: f.opacity,
            ..PixmapPaint::default()
        };
        pm.draw_pixmap(0, 0, layer.as_ref(), &paint, Transform::identity(), None);
        pm
    }

    #[test]
    fn column_rule_steps_require_strictly_forward_coordinates() {
        for (cursor, period, expected) in [
            (0.0, 3.0, Some(3.0)),
            (-3.0, 2.0, Some(-1.0)),
            (1_000_000_000.0, 3.0, None),
            (1.0, 0.0, None),
            (1.0, -1.0, None),
            (f32::NAN, 1.0, None),
            (f32::INFINITY, 1.0, None),
            (1.0, f32::NAN, None),
        ] {
            assert_eq!(next_column_rule_step(cursor, period), expected);
        }
        let transform = Transform::from_translate(7.0, 11.0);
        assert_eq!(column_rule_space(5.0, 3.0, transform), (5.0, transform));
        let (top, local) = column_rule_space(
            1_000_000_000.0,
            3.0,
            Transform::from_translate(0.0, -1_000_000_000.0),
        );
        assert_eq!(top, 0.0);
        assert_eq!(local, Transform::identity());
    }

    #[test]
    fn an_image_touching_the_canvas_edge_has_no_visible_resampling_window() {
        for (x, y) in [
            (12.0, 0.0),
            (0.0, 12.0),
            (12.0, 12.0),
            (-4.0, 0.0),
            (0.0, -4.0),
        ] {
            assert_eq!(
                visible_window(Transform::from_translate(x, y), (4, 4), (12, 12)),
                None,
                "an edge-only intersection at ({x}, {y}) contains no image pixels",
            );
        }
    }

    #[test]
    fn opacity_groups_keep_hard_shadow_spread_at_fractional_scaled_edges() {
        let mut groups = Vec::new();
        for (dx, dy) in [(6, 6), (-6, 6), (6, -6), (-6, -6)] {
            groups.push(with_box(
                plain(6.0, 6.0, 5.0, 5.0, None),
                |_, shadow, _, _| {
                    *shadow = Some(BoxShadow {
                        offset_x: dx,
                        offset_y: dy,
                        blur: 0,
                        spread: 4,
                        color: RED,
                        inset: false,
                    });
                },
            ));
        }
        // The silhouette width rounds up when its large spread is added. Its
        // actual right edge reaches device x=4; summing the box's right edge and
        // spread separately only reaches x=3. The conservative margin must keep
        // that real shadow pixel rather than trusting associative f32 addition.
        groups.push(with_box(
            plain(0.0, 0.0, 3.0 / 32.0, 1.0, None),
            |_, shadow, _, transform| {
                *shadow = Some(BoxShadow {
                    offset_x: 0,
                    offset_y: 0,
                    blur: 0,
                    spread: 262_144,
                    color: RED,
                    inset: false,
                });
                *transform = Some(BoxTransform {
                    matrix: [32.0, 0.0, 0.0, 32.0, -8_388_608.0, 0.0],
                    origin_x: 0.0,
                    origin_y: 0.0,
                });
            },
        ));
        for (index, mut group) in groups.into_iter().enumerate() {
            group.opacity = 0.5;
            let expected = full_layer_reference(&group, 24, 24, &HashMap::new());
            assert!(
                !all_white(&expected),
                "reference case {index} must actually paint"
            );
            if index == 4 {
                assert_ne!(
                    rgb(&expected, 3, 8),
                    [255; 3],
                    "the rounded shadow edge paints x=3"
                );
            }
            let actual = render(&group, 24, 24, &HashMap::new());
            assert_eq!(actual.data(), expected.data(), "shadow group {index}");
        }
    }

    fn check_opacity_ink(mut group: Fragment, images: &DecodedAssets, label: &str) {
        group.opacity = 0.5;
        let expected = full_layer_reference(&group, 256, 256, images);
        assert!(
            !all_white(&expected),
            "{label}: the independent reference paints"
        );
        let actual = render(&group, 256, 256, images);
        let first_difference = actual
            .pixels()
            .iter()
            .zip(expected.pixels())
            .position(|(a, b)| a != b);
        assert!(
            first_difference.is_none(),
            "{label}: first differing pixel {first_difference:?}"
        );
    }

    #[test]
    fn public_large_spread_blur_preserves_rounded_visible_shadow_edge() {
        if !super::exact_tests::rule_probe_child(
            "paint_png::tests::public_large_spread_blur_preserves_rounded_visible_shadow_edge",
        ) {
            return;
        }
        let mut group = with_box(
            plain(0.0, 0.0, 4.0, 4.0, None),
            |_, shadow, _, transform| {
                *shadow = Some(BoxShadow {
                    offset_x: 0,
                    offset_y: 0,
                    blur: 3,
                    spread: 67_108_860,
                    color: RED,
                    inset: false,
                });
                *transform = Some(BoxTransform {
                    matrix: [1.0, 0.0, 0.0, 1.0, -67_108_832.0, 0.0],
                    origin_x: 0.0,
                    origin_y: 0.0,
                });
            },
        );
        group.opacity = 0.5;
        let expected = full_layer_reference(&group, 128, 64, &HashMap::new());
        assert_ne!(
            rgb(&expected, 35, 16),
            [255; 3],
            "real blurred shadow ink reaches beyond x=32"
        );
        let html = "<!doctype html><body style='margin:0;background:white'><div style='position:absolute;left:0;top:0;width:4px;height:4px;opacity:0.5;box-shadow:0 0 3px 67108860px red;transform:translateX(-67108832px);transform-origin:0 0'></div>";
        let png = crate::screenshot_png_with_opts(
            html,
            "",
            crate::Viewport {
                width: 128,
                height: 64,
            },
            &HashMap::new(),
            false,
            false,
        )
        .unwrap();
        let actual = Pixmap::decode_png(&png).unwrap();
        let first_difference = actual
            .pixels()
            .iter()
            .zip(expected.pixels())
            .position(|(a, b)| a != b);
        assert!(
            first_difference.is_none(),
            "public shadow edge differs from independent full-canvas paint at {first_difference:?}"
        );
    }

    #[test]
    fn opacity_groups_keep_signed_shadow_offsets_and_spreads() {
        for position in [-8.0, 0.0, 6.0] {
            for dx in [-6, 0, 6] {
                for dy in [-6, 0, 6] {
                    for spread in [0, 4, 10] {
                        let group = with_box(
                            plain(position, position, 5.0, 5.0, None),
                            |_, shadow, _, transform| {
                                *shadow = Some(BoxShadow {
                                    offset_x: dx,
                                    offset_y: dy,
                                    blur: 0,
                                    spread,
                                    color: RED,
                                    inset: false,
                                });
                                *transform = Some(BoxTransform {
                                    matrix: [1.0, 0.0, 0.0, 1.0, 32.0, 32.0],
                                    origin_x: 0.0,
                                    origin_y: 0.0,
                                });
                            },
                        );
                        check_opacity_ink(
                            group,
                            &HashMap::new(),
                            &format!("shadow {position}/{dx}/{dy}/{spread}"),
                        );
                    }
                }
            }
        }
    }

    fn ink_test_line(
        face: &FontFace,
        character: char,
        origin: (f32, f32),
        pen: (f32, f32),
        font_size: f32,
    ) -> Fragment {
        Fragment::new(
            NodeId(0),
            origin.0,
            origin.1,
            1.0,
            1.0,
            FragmentContent::TextLine {
                glyphs: vec![PositionedGlyph {
                    glyph_id: face.glyph_index(character).unwrap(),
                    x: pen.0,
                    y: pen.1,
                    text_start: 0,
                    text_end: 0,
                }],
                text: character.to_string(),
                face: face.clone(),
                font_size,
                color: RED,
                vertical: false,
                upright: false,
            },
        )
    }

    #[test]
    fn opacity_groups_keep_real_mark_overhangs_and_remote_glyph_pens() {
        let arabic = FontFace::from_bytes(
            include_bytes!(
                "../../turbo-dom-layout/assets/fonts/noto-sans-arabic/NotoSansArabic-Regular.ttf"
            )
            .to_vec(),
            "Noto Sans Arabic",
            400,
            false,
        )
        .unwrap();
        let italic = FontFace::from_bytes(
            include_bytes!("../../turbo-dom-layout/assets/fonts/inter/Inter-Italic.otf").to_vec(),
            "Inter",
            400,
            true,
        )
        .unwrap();
        let mark = '\u{0898}';
        assert_eq!(
            arabic.glyph_advance(arabic.glyph_index(mark).unwrap()),
            0,
            "a real combining mark has no advance width"
        );
        check_opacity_ink(
            ink_test_line(&arabic, mark, (80.0, 80.0), (0.0, 0.0), 64.0),
            &HashMap::new(),
            "high Arabic mark",
        );
        check_opacity_ink(
            ink_test_line(&italic, 'M', (0.0, 0.0), (80.0, 80.0), 16.0),
            &HashMap::new(),
            "remote glyph pen",
        );
        let mut translated = with_box(plain(-80.0, -80.0, 1.0, 1.0, None), |_, _, _, transform| {
            *transform = Some(BoxTransform {
                matrix: [1.0, 0.0, 0.0, 1.0, 100.0, 100.0],
                origin_x: 0.0,
                origin_y: 0.0,
            });
        });
        translated.children.push(ink_test_line(
            &italic,
            'j',
            (-80.0, -80.0),
            (0.0, 0.0),
            32.0,
        ));
        check_opacity_ink(
            translated,
            &HashMap::new(),
            "negative pen with real italic overhang and descender",
        );
        let mut translated_mark =
            with_box(plain(80.0, -80.0, 1.0, 1.0, None), |_, _, _, transform| {
                *transform = Some(BoxTransform {
                    matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 100.0],
                    origin_x: 0.0,
                    origin_y: 0.0,
                });
            });
        translated_mark.children.push(ink_test_line(
            &arabic,
            mark,
            (80.0, -80.0),
            (0.0, 0.0),
            16.0,
        ));
        check_opacity_ink(translated_mark, &HashMap::new(), "negative mark baseline");
    }

    #[test]
    fn nonpositive_opacity_ancestors_keep_visible_descendant_ink() {
        for (width, height) in [(0.0, 4.0), (4.0, 0.0), (0.0, 0.0), (-4.0, 4.0), (4.0, -4.0)] {
            let mut group = plain(7.0, 9.0, width, height, None);
            group.children.push(plain(11.0, 13.0, 8.0, 6.0, Some(RED)));
            check_opacity_ink(group, &HashMap::new(), "nonpositive opacity ancestor");
        }
    }

    #[test]
    fn opacity_groups_keep_image_pixels_rounded_before_scaled_placement() {
        let mut images = HashMap::new();
        images.insert(
            "pic".to_string(),
            crate::image_paint::DecodedImage {
                width: 1,
                height: 1,
                rgba: vec![255, 0, 0, 255],
                intrinsic: turbo_dom_layout::image::Intrinsic::new(1, 1, false),
                placeholder: false,
            },
        );
        for (position, size) in [(7.0, 6.0), (7.25, 6.25), (7.75, 6.75)] {
            let mut group = with_box(
                plain(position, position, 1.0, 1.0, None),
                |_, _, _, transform| {
                    *transform = Some(BoxTransform {
                        matrix: [4.0, 0.0, 0.0, 4.0, 0.0, 0.0],
                        origin_x: 0.0,
                        origin_y: 0.0,
                    });
                },
            );
            let mut picture = image("pic", None);
            (picture.x, picture.y, picture.width, picture.height) =
                (position, position, size, size);
            group.children.push(picture);
            check_opacity_ink(group, &images, &format!("rounded image {position}/{size}"));
        }
    }

    #[test]
    fn an_opacity_layer_covers_only_its_subtree_ink() {
        // miaskiewicz/turbo-dom#206 follow-up: a canvas-sized layer per opacity box made
        // 2000 one-pixel `opacity:.5` divs take 14 s at 1280x800.
        let id = Transform::identity();
        let mut dot = plain(5.0, 6.0, 1.0, 1.0, Some(RED));
        dot.opacity = 0.5;
        assert_eq!(group_layer(&dot, id, 1280, 800), Some((5, 6, 1, 1)));
        // A child outside the parent box widens the layer; the canvas clamps it.
        dot.children.push(plain(1270.0, 2.0, 40.0, 3.0, Some(RED)));
        assert_eq!(group_layer(&dot, id, 1280, 800), Some((5, 2, 1275, 5)));
        // The device transform moves it; off-canvas ink has no layer.
        let shifted = Transform::from_translate(10.0, 20.0);
        let mut lone = plain(5.0, 6.0, 2.0, 2.0, Some(RED));
        lone.opacity = 0.5;
        assert_eq!(group_layer(&lone, shifted, 100, 100), Some((15, 26, 2, 2)));
        let off = Transform::from_translate(500.0, 0.0);
        assert_eq!(group_layer(&lone, off, 100, 100), None);
        // A transform with no finite bounds keeps the canvas-sized layer.
        let huge = with_box(plain(5.0, 6.0, 2.0, 2.0, Some(RED)), |_, _, _, t| {
            *t = Some(BoxTransform {
                matrix: [f32::MAX, 0.0, 0.0, f32::MAX, 0.0, 0.0],
                origin_x: 0.0,
                origin_y: 0.0,
            });
        });
        assert_eq!(group_layer(&huge, id, 100, 100), Some((0, 0, 100, 100)));
        let mut parent = plain(0.0, 0.0, 2.0, 2.0, None);
        parent.children.push(huge);
        assert_eq!(group_layer(&parent, id, 100, 100), Some((0, 0, 100, 100)));
    }

    #[test]
    fn a_bounded_opacity_layer_paints_what_a_canvas_layer_does() {
        // The tight layer must still hold every pixel the group paints: a blurred,
        // offset shadow, a transformed child, and glyph ink outside its line box.
        let reg = turbo_dom_layout::FontRegistry::new();
        let face = reg.select(&["Inter"], 400, false).unwrap().clone();
        let glyphs: Vec<PositionedGlyph> = face
            .shape("Ag")
            .iter()
            .enumerate()
            .map(|(i, g)| PositionedGlyph {
                glyph_id: g.glyph_id,
                x: i as f32 * 20.0,
                y: 30.0,
                text_start: 0,
                text_end: 0,
            })
            .collect();
        let line = Fragment::new(
            NodeId(0),
            20.0,
            10.0,
            1.0,
            1.0,
            FragmentContent::TextLine {
                glyphs,
                text: String::new(),
                face,
                font_size: 30.0,
                color: RED,
                vertical: false,
                upright: false,
            },
        );
        let shadowed = with_box(plain(30.0, 30.0, 20.0, 20.0, Some(RED)), |_, s, _, _| {
            *s = Some(BoxShadow {
                offset_x: 12,
                offset_y: -9,
                blur: 6,
                spread: 3,
                color: RED,
                inset: false,
            });
        });
        let rotated = with_box(plain(60.0, 60.0, 20.0, 10.0, Some(RED)), |_, _, _, t| {
            *t = Some(BoxTransform {
                matrix: [0.0, 1.0, -1.0, 0.0, 0.0, 0.0],
                origin_x: 0.0,
                origin_y: 0.0,
            });
        });
        // A decoded image at a fractional box paints at its rounded box (8..15 here).
        let mut pic = image("pic", None);
        (pic.x, pic.y, pic.width, pic.height) = (7.5, 7.5, 6.5, 6.5);
        let mut images = HashMap::new();
        images.insert(
            "pic".to_string(),
            crate::image_paint::DecodedImage {
                width: 1,
                height: 1,
                rgba: vec![255, 0, 0, 255],
                intrinsic: turbo_dom_layout::image::Intrinsic::new(1, 1, false),
                placeholder: false,
            },
        );
        // A vertical writing-mode line paints its glyphs turned a quarter clockwise
        // about the line box (miaskiewicz/turbo-dom#234): its ink is where they land.
        let mut vertical_line = line.clone();
        vertical_line.x = 60.0;
        if let FragmentContent::TextLine { vertical, .. } = &mut vertical_line.content {
            *vertical = true;
        }
        // Each group alone, so one feature's margin cannot hide another's.
        let groups = [shadowed, line, rotated, pic, vertical_line];
        for (i, mut group) in groups.into_iter().enumerate() {
            group.opacity = 0.5;
            let got = render(&group, 120, 120, &images);
            let want = full_layer_reference(&group, 120, 120, &images);
            assert!(!all_white(&got), "group {i} paints");
            assert_eq!(got.data(), want.data(), "group {i}");
        }
    }

    fn image(name: &str, tint: Option<Rgba>) -> Fragment {
        Fragment::new(
            NodeId(0),
            2.0,
            2.0,
            6.0,
            6.0,
            FragmentContent::Image(ImagePlacement {
                name: name.to_string(),
                intrinsic_w: 6,
                intrinsic_h: 6,
                has_alpha: true,
                tint,
                orientation: Orientation::IDENTITY,
            }),
        )
    }

    #[test]
    fn a_repeated_tile_shares_one_scaled_pixmap() {
        // A background layer draws one image many times: every hit of the memo is the
        // same pixmap, not a copy of it (round-1 review of 0.7.0, finding 6).
        let img = crate::image_paint::DecodedImage {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255],
            intrinsic: turbo_dom_layout::image::Intrinsic::new(1, 1, false),
            placeholder: false,
        };
        SCALED.with(|memo| memo.borrow_mut().take());
        let first = scaled(&img, Orientation::IDENTITY, (4, 3), (0, 0, 4, 3)).unwrap();
        let again = scaled(&img, Orientation::IDENTITY, (4, 3), (0, 0, 4, 3)).unwrap();
        assert!(std::rc::Rc::ptr_eq(&first, &again));
        assert_eq!((again.width(), again.height()), (4, 3));
        let other = scaled(&img, Orientation::IDENTITY, (2, 3), (0, 0, 2, 3)).unwrap();
        assert!(!std::rc::Rc::ptr_eq(&first, &other));
    }

    #[test]
    fn a_tile_texture_is_the_tiles_pixels_within_a_budget() {
        // miaskiewicz/turbo-dom#270: one tile's pixels at the scale rounded up to whole
        // pixels; an image at most at its own resolution, stencilled when it is a mask.
        let red = crate::image_paint::DecodedImage {
            width: 2,
            height: 2,
            rgba: [255, 0, 0, 255].repeat(4),
            intrinsic: turbo_dom_layout::image::Intrinsic::new(2, 2, false),
            placeholder: false,
        };
        let images: DecodedAssets = [("a.png".to_string(), red)].into_iter().collect();
        let pattern = |content: FragmentContent, size: f32| TilePattern {
            tile: Box::new(content),
            x: 0.0,
            y: 0.0,
            tile_width: size,
            tile_height: size,
            step_x: size,
            step_y: size,
        };
        let mask = pattern(image("a.png", Some(Rgba::new(0, 0, 255, 255))).content, 1.5);
        let texture = tile_texture(&mask, &images, 4.0, 100).unwrap();
        assert_eq!(
            (texture.width(), texture.height()),
            (2, 2),
            "the image's own 2px"
        );
        assert_eq!(rgb(&texture, 1, 1), [0, 0, 255], "the mask's tint");
        let plain_image = pattern(image("a.png", None).content, 1.5);
        let texture = tile_texture(&plain_image, &images, 1.0, 100).unwrap();
        assert_eq!(rgb(&texture, 0, 0), [255, 0, 0]);
        // Over the budget: none (painted tile by tile).
        assert!(tile_texture(&plain_image, &images, 1.0, 3).is_none());
        let gradient = pattern(plain(0.0, 0.0, 1.0, 1.0, Some(RED)).content, 2.5);
        let texture = tile_texture(&gradient, &images, 2.0, 25).unwrap();
        assert_eq!((texture.width(), texture.height()), (5, 5));
        assert!(tile_texture(&gradient, &images, 2.0, 24).is_none());
    }

    #[test]
    fn png45_fractional_texture_budget_preserves_an_opaque_repeated_fill() {
        if !super::exact_tests::rule_probe_child(
            "paint_png::tests::png45_fractional_texture_budget_preserves_an_opaque_repeated_fill",
        ) {
            return;
        }
        let f = tiles(
            (0.0, 0.0, 12.0, 12.0),
            RED,
            (0.25, 0.25),
            (8.5, 8.5),
            (8.5, 8.5),
        );
        let pm = render(&f, 12, 12, &HashMap::new());
        for y in 0..12 {
            for x in 0..12 {
                assert_eq!(
                    rgb(&pm, x, y),
                    [255, 0, 0],
                    "opaque repeated tile at{x},{y}"
                );
            }
        }
    }

    #[test]
    fn fractional_tiles_too_big_for_a_texture_paint_tile_by_tile() {
        if !super::exact_tests::rule_probe_child(
            "paint_png::tests::fractional_tiles_too_big_for_a_texture_paint_tile_by_tile",
        ) {
            return;
        }
        // 250.5px tiles under scale(0.5) on a 200px canvas: two tiles show, a 251px
        // texture would outgrow the canvas, so the tiles are walked.
        let grid = tiles(
            (0.0, 0.0, 600.0, 600.0),
            RED,
            (0.0, 0.0),
            (250.5, 250.5),
            (250.5, 250.5),
        );
        let mut pm = Pixmap::new(200, 200).unwrap();
        pm.fill(tiny_skia::Color::WHITE);
        paint_subtree(
            &mut pm,
            &grid,
            &HashMap::new(),
            Transform::from_scale(0.5, 0.5),
        );
        assert_eq!(rgb(&pm, 10, 10), [255, 0, 0]);
        assert_eq!(rgb(&pm, 199, 199), [255, 0, 0], "the second tile");
    }

    #[test]
    fn a_zero_or_oversized_canvas_is_an_error() {
        let root = plain(0.0, 0.0, 1.0, 1.0, None);
        let images = HashMap::new();
        let bg = Rgba::new(255, 255, 255, 255);
        assert_eq!(
            paint(&root, 0, 10, bg, &images),
            Err("bad canvas 0x10".into())
        );
        assert!(paint(&root, u32::MAX, u32::MAX, bg, &images).is_err());
    }

    #[test]
    fn a_marker_paints_nothing_but_its_children_do() {
        let mut marker = Fragment::new(
            NodeId(0),
            0.0,
            0.0,
            10.0,
            10.0,
            FragmentContent::Marker(MarkerKind {
                id: 1,
                inline: false,
            }),
        );
        marker.children.push(plain(5.0, 0.0, 5.0, 10.0, Some(RED)));
        let pm = render(&marker, 10, 10, &HashMap::new());
        assert_eq!(rgb(&pm, 2, 5), [255, 255, 255], "the marker itself");
        assert_eq!(rgb(&pm, 7, 5), [255, 0, 0], "its child");
    }

    fn four_color_texture() -> Pixmap {
        let mut texture = Pixmap::new(4, 6).unwrap();
        for y in 0..6 {
            for x in 0..4 {
                let color = Rgba::new((x * 70) as u8, (y * 40) as u8, 180, 255);
                fill_rect(
                    &mut texture,
                    x as f32,
                    y as f32,
                    1.0,
                    1.0,
                    color,
                    Transform::identity(),
                );
            }
        }
        texture
    }

    #[test]
    fn fractional_texture_sampling_keeps_phase_repeat_axes_and_transformed_edges() {
        let texture = four_color_texture();
        for (steps, expected_rect) in [
            ((0.0, 0.0), (5.25, 7.25, 8.0, 12.0)),
            ((8.0, 0.0), (2.25, 7.25, 24.5, 12.0)),
            ((0.0, 12.0), (5.25, 3.5, 8.0, 24.25)),
            ((8.0, 12.0), (2.25, 3.5, 24.5, 24.25)),
        ] {
            let f = tiles(
                (2.25, 3.5, 24.5, 24.25),
                RED,
                (5.25, 7.25),
                (8.0, 12.0),
                steps,
            );
            let FragmentContent::Tiles(pattern) = &f.content else {
                unreachable!()
            };
            for (xf, antialias) in [
                (Transform::identity(), false),
                (Transform::from_row(1.25, 0.0, 0.25, 1.5, 0.25, 0.5), true),
            ] {
                let mut got = Pixmap::new(48, 48).unwrap();
                fill_texture(
                    &mut got,
                    &texture,
                    pattern,
                    ((2.25, 3.5, 24.5, 24.25), (5.25, 7.25, 8.0, 12.0)),
                    xf,
                );
                let mut expected = Pixmap::new(48, 48).unwrap();
                let paint = Paint {
                    shader: tiny_skia::Pattern::new(
                        texture.as_ref(),
                        SpreadMode::Repeat,
                        tiny_skia::FilterQuality::Bilinear,
                        1.0,
                        Transform::from_row(2.0, 0.0, 0.0, 2.0, 5.25, 7.25),
                    ),
                    anti_alias: antialias,
                    ..Paint::default()
                };
                expected.fill_rect(
                    Rect::from_xywh(
                        expected_rect.0,
                        expected_rect.1,
                        expected_rect.2,
                        expected_rect.3,
                    )
                    .unwrap(),
                    &paint,
                    xf,
                    None,
                );
                assert!(expected.pixels().iter().any(|p| p.alpha() > 0));
                assert_eq!(got.data(), expected.data(), "steps={steps:?}, xf={xf:?}");
            }
        }
    }

    #[test]
    fn embedded_texture_cells_move_their_positive_origin_to_zero() {
        let f = tiles(
            (0.0, 0.0, 100.0, 100.0),
            RED,
            (5.25, 7.25),
            (8.0, 12.0),
            (0.0, 0.0),
        );
        let FragmentContent::Tiles(pattern) = &f.content else {
            unreachable!()
        };
        let (cell, origin) =
            texture_cell(pattern, &HashMap::new(), (5.0, 7.0, 8.0, 12.0), 1000).unwrap();
        assert_eq!(origin, (5.0, 7.0));
        assert_eq!((cell.width(), cell.height()), (8, 12));
        assert!(cell
            .pixels()
            .iter()
            .all(|p| [p.red(), p.green(), p.blue(), p.alpha()] == [255, 0, 0, 255]));
    }

    #[test]
    fn tile_textures_scale_box_borders_to_their_device_pixel_size() {
        let mut tile = plain(0.0, 0.0, 8.0, 12.0, Some(RED));
        if let FragmentContent::Box { border, .. } = &mut tile.content {
            border.top.width = 1;
            border.top.color = Some(Rgba::new(0, 0, 255, 255));
            let side = border.top;
            *border = BorderEdges {
                top: side,
                right: side,
                bottom: side,
                left: side,
            };
        }
        let pattern = TilePattern {
            tile: Box::new(tile.content.clone()),
            x: 0.0,
            y: 0.0,
            tile_width: 8.0,
            tile_height: 12.0,
            step_x: 8.0,
            step_y: 12.0,
        };
        let got = tile_texture(&pattern, &HashMap::new(), 2.0, 384).unwrap();
        let mut expected = Pixmap::new(16, 24).unwrap();
        paint_subtree(
            &mut expected,
            &tile,
            &HashMap::new(),
            Transform::from_scale(2.0, 2.0),
        );
        assert_eq!((got.width(), got.height()), (16, 24));
        assert_eq!(rgb(&expected, 1, 1), [0, 0, 255]);
        assert_eq!(rgb(&expected, 8, 12), [255, 0, 0]);
        assert_eq!(got.data(), expected.data());
    }

    #[test]
    fn translation_classification_excludes_each_linear_transform_component() {
        assert!(only_translates(Transform::identity()));
        assert!(only_translates(Transform::from_translate(3.5, -7.25)));
        for xf in [
            Transform::from_row(2.0, 0.0, 0.0, 1.0, 3.0, 4.0),
            Transform::from_row(1.0, 0.0, 0.0, 2.0, 3.0, 4.0),
            Transform::from_row(1.0, 0.5, 0.0, 1.0, 3.0, 4.0),
            Transform::from_row(1.0, 0.0, 0.5, 1.0, 3.0, 4.0),
        ] {
            assert!(!only_translates(xf), "{xf:?}");
        }
    }

    #[test]
    fn visible_tile_regions_exclude_empty_and_disjoint_intersections() {
        for (x, y, w, h) in [
            (10.0, 2.0, 1.0, 3.0),
            (2.0, 10.0, 3.0, 1.0),
            (11.0, 11.0, 2.0, 2.0),
        ] {
            assert_eq!(
                visible_region(&plain(x, y, w, h, None), Transform::identity(), (10, 10)),
                None
            );
        }
        assert_eq!(
            visible_region(
                &plain(9.0, 8.0, 4.0, 5.0, None),
                Transform::identity(),
                (10, 10)
            ),
            Some((9.0, 8.0, 1.0, 2.0))
        );
    }

    #[test]
    fn cell_pixmaps_use_device_resolution_only_within_the_pixel_budget() {
        let f = tiles(
            (0.0, 0.0, 30.0, 30.0),
            RED,
            (0.0, 0.0),
            (3.0, 5.0),
            (3.0, 5.0),
        );
        let FragmentContent::Tiles(pattern) = &f.content else {
            unreachable!()
        };
        let cell = TileCell::new(pattern, (0.0, 0.0, 3.0, 5.0));
        let images = HashMap::new();
        let xf = Transform::from_scale(3.0, 3.0);
        for (budget, expected) in [
            (135, Some((9, 15))),
            (134, Some((3, 5))),
            (15, Some((3, 5))),
            (14, None),
        ] {
            let got = cell_pixmap(pattern, &cell, &images, (xf, budget));
            assert_eq!(
                got.as_ref().map(|p| (p.width(), p.height())),
                expected,
                "budget {budget}"
            );
            if let Some(p) = got {
                assert!(p
                    .pixels()
                    .iter()
                    .all(|p| [p.red(), p.green(), p.blue(), p.alpha()] == [255, 0, 0, 255]));
            }
        }
    }

    /// A tile pattern fragment over `(x, y, w, h)`: solid `colour` tiles of
    /// `tile` px every `step` px from `at`.
    fn tiles(
        (x, y, w, h): rrect::Rect,
        colour: Rgba,
        at: (f32, f32),
        tile: (f32, f32),
        step: (f32, f32),
    ) -> Fragment {
        let content = plain(0.0, 0.0, 1.0, 1.0, Some(colour)).content;
        Fragment::new(
            NodeId(0),
            x,
            y,
            w,
            h,
            FragmentContent::Tiles(TilePattern {
                tile: Box::new(content),
                x: at.0,
                y: at.1,
                tile_width: tile.0,
                tile_height: tile.1,
                step_x: step.0,
                step_y: step.1,
            }),
        )
    }

    /// Which pixels of a `w x h` canvas are red.
    fn red_mask(pm: &Pixmap) -> Vec<bool> {
        pm.pixels()
            .iter()
            .map(|p| p.red() == 255 && p.green() == 0)
            .collect()
    }

    #[test]
    fn translated_tile_patterns_paint_in_phase() {
        // miaskiewicz/turbo-dom#274: a 100x50 box of 20px tiles every 25px (the shader
        // path) or every 25.5px across (walked one by one), moved by `Fragment::translate`,
        // paints its 8 tiles where the same pattern laid out at the new spot does.
        for step in [(25.0, 25.0), (25.5, 25.0)] {
            let mut moved = tiles((0.0, 0.0, 100.0, 50.0), RED, (0.0, 0.0), (20.0, 20.0), step);
            moved.translate(10.0, 20.0);
            let placed = tiles(
                (10.0, 20.0, 100.0, 50.0),
                RED,
                (10.0, 20.0),
                (20.0, 20.0),
                step,
            );
            let (got, want) = (
                red_mask(&render(&moved, 120, 80, &HashMap::new())),
                red_mask(&render(&placed, 120, 80, &HashMap::new())),
            );
            assert_eq!(got.iter().filter(|&&r| r).count(), 8 * 20 * 20, "{step:?}");
            assert!(got == want, "{step:?}");
        }
    }

    #[test]
    fn tile_patterns_paint_every_tile_by_shader_or_one_by_one() {
        // 0.7.0 round-2 review, finding 1. A 1px grid every 2px over the whole canvas:
        // the shader path; the last tile too.
        let grid = tiles(
            (0.0, 0.0, 40.0, 30.0),
            RED,
            (0.0, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
        );
        let pm = render(&grid, 40, 30, &HashMap::new());
        assert_eq!(rgb(&pm, 38, 28), [255, 0, 0]);
        assert_eq!(rgb(&pm, 39, 28), [255, 255, 255]);
        assert_eq!(rgb(&pm, 38, 29), [255, 255, 255]);
        // The same tiles walked one by one paint the same pixels: a phase off the grid
        // and a 1.5px step (no period) against a 3px step drawn at half scale.
        let walked = tiles(
            (0.0, 0.0, 40.0, 30.0),
            RED,
            (0.25, 0.0),
            (1.0, 1.0),
            (1.5, 2.0),
        );
        let pm = render(&walked, 40, 30, &HashMap::new());
        let xs: Vec<u32> = (0..10).filter(|&x| rgb(&pm, x, 0) == [255, 0, 0]).collect();
        assert_eq!(xs, [0, 2, 3, 5, 6, 8, 9]);
        // A repeat on one axis only: the tile's own row.
        let row = tiles(
            (0.0, 0.0, 40.0, 30.0),
            RED,
            (0.0, 4.0),
            (2.0, 3.0),
            (4.0, 0.0),
        );
        let pm = render(&row, 40, 30, &HashMap::new());
        assert_eq!(rgb(&pm, 37, 5), [255, 0, 0]);
        assert_eq!(rgb(&pm, 37, 8), [255, 255, 255]);
        assert_eq!(rgb(&pm, 1, 2), [255, 255, 255]);
        // A period larger than the canvas, and a lone tile, walk their few tiles.
        let big = tiles(
            (0.0, 0.0, 40.0, 30.0),
            RED,
            (-30.0, 0.0),
            (35.0, 10.0),
            (60.0, 60.0),
        );
        let pm = render(&big, 40, 30, &HashMap::new());
        assert_eq!(
            (rgb(&pm, 4, 5), rgb(&pm, 6, 5)),
            ([255, 0, 0], [255, 255, 255])
        );
        let lone = tiles(
            (0.0, 0.0, 40.0, 30.0),
            RED,
            (10.0, 10.0),
            (3.0, 3.0),
            (0.0, 0.0),
        );
        let pm = render(&lone, 40, 30, &HashMap::new());
        assert_eq!(red_mask(&pm).iter().filter(|&&r| r).count(), 9);
        // Off the canvas, through a transform with no inverse, or with no tile meeting
        // the visible part: nothing.
        let off = tiles(
            (50.0, 0.0, 40.0, 30.0),
            RED,
            (50.0, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
        );
        assert!(all_white(&render(&off, 40, 30, &HashMap::new())));
        let mut flat = plain(0.0, 0.0, 40.0, 30.0, None);
        if let FragmentContent::Box { transform, .. } = &mut flat.content {
            *transform = Some(Transform2D {
                matrix: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                origin_x: 0.0,
                origin_y: 0.0,
            });
        }
        flat.children.push(grid.clone());
        assert!(all_white(&render(&flat, 40, 30, &HashMap::new())));
        let missed = tiles(
            (0.0, 0.0, 40.0, 30.0),
            RED,
            (100.0, 0.0),
            (1.0, 1.0),
            (0.0, 2.0),
        );
        assert!(all_white(&render(&missed, 40, 30, &HashMap::new())));
        // Under a transform the shader follows the box: a 2x scale doubles the grid.
        let mut scaled = plain(0.0, 0.0, 20.0, 15.0, None);
        if let FragmentContent::Box { transform, .. } = &mut scaled.content {
            *transform = Some(Transform2D {
                matrix: [2.0, 0.0, 0.0, 2.0, 0.0, 0.0],
                origin_x: 0.0,
                origin_y: 0.0,
            });
        }
        scaled.children.push(tiles(
            (0.0, 0.0, 20.0, 15.0),
            RED,
            (0.0, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
        ));
        let pm = render(&scaled, 40, 30, &HashMap::new());
        assert_eq!(
            (rgb(&pm, 1, 1), rgb(&pm, 2, 1), rgb(&pm, 37, 25)),
            ([255, 0, 0], [255, 255, 255], [255, 0, 0])
        );
    }

    #[test]
    fn promoted_children_keep_nonzero_ancestor_clip_origins() {
        let mut root = plain(0.0, 0.0, 80.0, 80.0, None);
        let mut ancestor = plain(10.0, 20.0, 40.0, 40.0, None);
        ancestor.clip = Some(ClipRect {
            x: 3.0,
            y: 4.0,
            width: 10.0,
            height: 12.0,
            radii: BorderRadii::ZERO,
        });
        let mut child = plain(0.0, 0.0, 80.0, 80.0, Some(RED));
        child.is_positioned = true;
        child.z_index = Some(1);
        ancestor.children.push(child);
        root.children.push(ancestor);
        let pm = render(&root, 80, 80, &HashMap::new());
        for (x, y) in [(13, 24), (22, 35)] {
            assert_eq!(rgb(&pm, x, y), [255, 0, 0]);
        }
        for (x, y) in [(12, 24), (13, 23), (23, 35), (22, 36)] {
            assert_eq!(rgb(&pm, x, y), [255, 255, 255]);
        }
    }

    #[test]
    fn only_the_part_of_an_image_the_canvas_shows_is_resampled() {
        let red = crate::image_paint::DecodedImage {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255],
            intrinsic: turbo_dom_layout::image::Intrinsic::new(1, 1, false),
            placeholder: false,
        };
        let place = Transform::from_translate(-5.0, 3.0);
        // A 20px box at (-5, 3) on a 10px canvas: its columns 5..15 and rows 0..7.
        assert_eq!(
            visible_window(place, (20, 20), (10, 10)),
            Some((5, 0, 10, 7))
        );
        // Negative offsets on both axes retain only the canvas-sized source
        // window, so resampling scratch cannot grow with the hidden origin.
        assert_eq!(
            visible_window(Transform::from_translate(-7.0, -11.0), (100, 100), (10, 20)),
            Some((7, 11, 10, 20))
        );
        // Wholly off the canvas, or through a transform with no inverse: nothing.
        let off = Transform::from_translate(30.0, 0.0);
        assert_eq!(visible_window(off, (20, 20), (10, 10)), None);
        let flat = Transform::from_scale(0.0, 1.0);
        assert_eq!(visible_window(flat, (20, 20), (10, 10)), None);
        let mut images = HashMap::new();
        images.insert("pic".to_string(), red);
        let mut pic = image("pic", None);
        pic.x = 40.0;
        assert!(all_white(&render(&pic, 10, 10, &images)), "off the canvas");
        let mut pic = image("pic", None);
        pic.x = 2.0;
        let pm = render(&pic, 10, 10, &images);
        assert_eq!(rgb(&pm, 5, 5), [255, 0, 0]);
    }

    #[test]
    fn a_missing_mask_paints_nothing_and_a_missing_image_the_placeholder() {
        let images = HashMap::new();
        let mask = render(&image("absent.svg", Some(RED)), 10, 10, &images);
        assert!(all_white(&mask), "a missing mask-image is not a box");
        let img = render(&image("absent.png", None), 10, 10, &images);
        assert_eq!(rgb(&img, 5, 5), [220, 220, 220], "placeholder");
        assert_eq!(rgb(&img, 0, 0), [255, 255, 255]);
    }

    #[test]
    fn an_undecodable_image_paints_nothing_and_one_without_a_decoder_the_placeholder() {
        // Size-only entries (turbo-dom#107): pixels that did not decode paint nothing, as in
        // Chrome; a format this build has no decoder for paints the placeholder.
        let mut images = HashMap::new();
        for (name, placeholder) in [("undecodable", false), ("no-decoder", true)] {
            images.insert(
                name.to_string(),
                crate::image_paint::DecodedImage {
                    width: 0,
                    height: 0,
                    rgba: Vec::new(),
                    intrinsic: turbo_dom_layout::image::Intrinsic::new(2, 1, true),
                    placeholder,
                },
            );
        }
        let none = render(&image("undecodable", None), 10, 10, &images);
        assert!(all_white(&none), "nothing painted");
        let mask = render(&image("undecodable", Some(RED)), 10, 10, &images);
        assert!(all_white(&mask), "an undecodable mask paints nothing");
        let grey = render(&image("no-decoder", None), 10, 10, &images);
        assert_eq!(rgb(&grey, 5, 5), [220, 220, 220], "placeholder");
    }

    #[test]
    fn clips_with_no_paintable_region_paint_nothing() {
        // A negative-width region (no rect) and one whose transformed bounds overflow f32.
        let mut negative = plain(0.0, 0.0, 10.0, 10.0, Some(RED));
        negative.clip = Some(ClipRect {
            x: 0.0,
            y: 0.0,
            width: -5.0,
            height: 10.0,
            radii: BorderRadii::ZERO,
        });
        assert!(all_white(&render(&negative, 10, 10, &HashMap::new())));
        let mut overflow = with_box(plain(0.0, 0.0, 10.0, 10.0, Some(RED)), |_, _, _, t| {
            *t = Some(Transform2D {
                matrix: [f32::MAX, 0.0, 0.0, f32::MAX, 0.0, 0.0],
                origin_x: 0.0,
                origin_y: 0.0,
            });
        });
        overflow.clip = Some(ClipRect {
            x: 1.0,
            y: 1.0,
            width: 5.0,
            height: 5.0,
            radii: BorderRadii::ZERO,
        });
        assert!(all_white(&render(&overflow, 10, 10, &HashMap::new())));
    }

    #[test]
    fn round_rects_skip_empty_and_transparent_boxes() {
        let mut pm = Pixmap::new(10, 10).unwrap();
        let id = Transform::identity();
        fill_round_rect(&mut pm, 0.0, 0.0, 0.0, 10.0, 3.0, RED, id);
        fill_round_rect(&mut pm, 0.0, 0.0, 10.0, -1.0, 3.0, RED, id);
        fill_round_rect(
            &mut pm,
            0.0,
            0.0,
            10.0,
            10.0,
            3.0,
            Rgba::new(255, 0, 0, 0),
            id,
        );
        assert!(pm.pixels().iter().all(|p| p.alpha() == 0));
        fill_round_rect(&mut pm, 0.0, 0.0, 10.0, 10.0, 5.0, RED, id);
        assert_eq!(pm.pixel(5, 5).unwrap().red(), 255);
        assert!(pm.pixel(0, 0).unwrap().alpha() < 32, "rounded corner");
    }

    #[test]
    fn a_rounded_box_with_a_non_finite_size_paints_nothing() {
        let blue = Rgba::new(0, 0, 255, 255);
        let side = BorderSide {
            width: 2,
            color: Some(blue),
        };
        let mut f = with_box(plain(1.0, 1.0, f32::NAN, 8.0, Some(RED)), |r, _, _, _| {
            *r = 3.0;
        });
        if let FragmentContent::Box { border, .. } = &mut f.content {
            *border = BorderEdges {
                top: side,
                right: side,
                bottom: side,
                left: side,
            };
        }
        assert!(all_white(&render(&f, 10, 10, &HashMap::new())));
    }

    #[test]
    fn a_box_wider_than_8192px_casts_its_blurred_shadow() {
        let shadowed = |w: f32| {
            with_box(plain(10.0, 10.0, w, 20.0, Some(RED)), |_, sh, _, _| {
                *sh = Some(BoxShadow {
                    offset_x: 0,
                    offset_y: 20,
                    blur: 4,
                    spread: 0,
                    color: Rgba::new(0, 0, 255, 255),
                    inset: false,
                });
            })
        };
        let small = render(&shadowed(30.0), 60, 60, &HashMap::new());
        let huge = render(&shadowed(9000.0), 60, 60, &HashMap::new());
        assert_eq!(rgb(&huge, 20, 20), [255, 0, 0], "the box");
        // Away from the narrow box's right end the two shadows are the same pixels.
        for y in 0..60 {
            for x in 0..30 {
                assert_eq!(rgb(&huge, x, y), rgb(&small, x, y), "({x},{y})");
            }
        }
        assert_eq!(rgb(&huge, 25, 40), [0, 0, 255], "shadow core");
        assert_eq!(
            rgb(&huge, 55, 40),
            [0, 0, 255],
            "the wide box's shadow continues"
        );
    }

    fn silhouette(x: f32, y: f32) -> Silhouette {
        Silhouette {
            x,
            y,
            width: 70.0,
            height: 40.0,
            radii: BorderRadii::uniform(6.0),
            color: Rgba::new(0, 0, 255, 200),
        }
    }

    /// `s` blurred by 10px through `xf` onto a white `w x h` canvas in `tile`-px tiles (one
    /// scratch up to `max_scratch` px a side under a rotation or skew).
    fn shadow_in(
        w: u32,
        h: u32,
        s: &Silhouette,
        xf: Transform,
        tile: i32,
        max_scratch: i32,
    ) -> Pixmap {
        let mut pm = Pixmap::new(w, h).unwrap();
        pm.fill(tiny_skia::Color::WHITE);
        blurred_shadow(&mut pm, s, 10.0, xf, tile, max_scratch);
        pm
    }

    /// [`shadow_in`] at the production tile sizes.
    fn shadow_on(w: u32, h: u32, s: &Silhouette, xf: Transform) -> Pixmap {
        shadow_in(w, h, s, xf, SHADOW_TILE, MAX_SHADOW_SCRATCH)
    }

    /// The pixels where `a` and `b` differ.
    fn differing(a: &Pixmap, b: &Pixmap) -> Vec<(u32, u32)> {
        (0..a.height())
            .flat_map(|y| (0..a.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
            .collect()
    }

    #[test]
    fn axis_aligned_shadow_tiles_paint_the_pixels_of_one_whole_scratch() {
        // Tiles of 7 or 16 px (each with the blur's reach of neighbours) give exactly the
        // pixels one whole scratch does: in place, at a fractional offset, scaled.
        for (s, xf) in [
            (silhouette(15.0, 20.0), Transform::identity()),
            (silhouette(15.3, 20.7), Transform::from_translate(0.4, 0.6)),
            (silhouette(10.0, 10.0), Transform::from_scale(1.5, 0.75)),
        ] {
            let whole = shadow_in(120, 100, &s, xf, 10_000, 10_000);
            assert!(whole
                .pixels()
                .iter()
                .any(|p| p.blue() == 255 && p.red() < 255));
            for tile in [7, 16] {
                let tiled = shadow_in(120, 100, &s, xf, tile, 10_000);
                assert_eq!(differing(&tiled, &whole), [], "tile {tile}, {xf:?}");
            }
        }
    }

    #[test]
    fn rotated_shadows_blur_in_one_scratch_until_it_would_exceed_its_bound() {
        let (s, xf) = (
            silhouette(15.3, 20.7),
            Transform::from_rotate_at(20.0, 60.0, 50.0),
        );
        let whole = shadow_in(120, 100, &s, xf, 10_000, 10_000);
        // Under the bound the tile size does not matter: one scratch.
        assert_eq!(
            differing(&shadow_in(120, 100, &s, xf, 7, 10_000), &whole),
            []
        );
        // Past it the visible part is tiled: only pixels along the rotated seams may be
        // covered or sampled by the neighbouring tile.
        let tiled = shadow_in(120, 100, &s, xf, 16, 16);
        let seams = differing(&tiled, &whole);
        assert!(!seams.is_empty() && seams.len() < 40, "{}", seams.len());
    }

    #[test]
    fn a_shadow_cropped_to_the_canvas_keeps_its_visible_pixels() {
        // Off the left/top edges and past the right/bottom ones: the canvas shows the same
        // pixels as the corresponding region of a canvas large enough for all of it.
        for (x, y, dx, dy) in [
            (-50.0, -30.0, 0, 0),
            (30.0, 25.0, 0, 0),
            (-50.0, 25.0, 0, 0),
        ] {
            let big = shadow_on(
                260,
                220,
                &silhouette(x + 100.0, y + 100.0),
                Transform::identity(),
            );
            let small = shadow_on(60, 50, &silhouette(x, y), Transform::identity());
            for py in 0..50 {
                for px in 0..60 {
                    assert_eq!(
                        small.pixel(px, py),
                        big.pixel(px + 100 + dx, py + 100 + dy),
                        "({x},{y}) at ({px},{py})"
                    );
                }
            }
        }
        // Entirely off the canvas, or under a singular transform: nothing.
        let off = shadow_on(60, 50, &silhouette(500.0, 0.0), Transform::identity());
        assert!(off
            .pixels()
            .iter()
            .all(|p| p.red() == 255 && p.blue() == 255));
        // A zero scale and a singular skew (rows 1 2 / 2 4) have no inverse: nothing.
        for flat in [
            Transform::from_scale(0.0, 1.0),
            Transform::from_row(1.0, 2.0, 2.0, 4.0, 0.0, 0.0),
        ] {
            assert!(
                flat.invert().is_none() || flat.is_scale_translate(),
                "{flat:?}"
            );
            let pm = shadow_on(60, 50, &silhouette(5.0, 5.0), flat);
            assert!(
                pm.pixels()
                    .iter()
                    .all(|p| p.red() == 255 && p.green() == 255),
                "{flat:?}"
            );
        }
        assert!(Transform::from_row(1.0, 2.0, 2.0, 4.0, 0.0, 0.0)
            .invert()
            .is_none());
    }

    #[test]
    fn shadow_radii_grow_by_the_spread_scaled_below_it() {
        let cases = [
            ((0.0, 8.0), 0.0),
            ((2.0, 8.0), 6.625),
            ((4.0, 8.0), 11.0),
            ((3.0, 3.0), 6.0),
            ((10.0, 6.0), 16.0),
            ((4.0, 3.0), 7.0),
            ((5.0, -2.0), 3.0),
            ((1.0, -3.0), 0.0),
            ((0.0, 0.0), 0.0),
            ((6.0, 0.0), 6.0),
        ];
        for ((r, spread), want) in cases {
            assert!(
                (crate::rrect::shadow_radius(r, spread) - want).abs() < 1e-5,
                "{r} + {spread}"
            );
        }
    }

    #[test]
    fn shadow_blur_caps_at_256px() {
        let blur = |b: u32| {
            shadow_blur(&BoxShadow {
                offset_x: 0,
                offset_y: 0,
                blur: b,
                spread: 0,
                color: RED,
                inset: false,
            })
        };
        assert_eq!(
            [
                blur(0),
                blur(10),
                blur(255),
                blur(256),
                blur(257),
                blur(u32::MAX)
            ],
            [0.0, 10.0, 255.0, 256.0, 256.0, 256.0]
        );
    }

    #[test]
    fn inset_and_transparent_shadows_paint_nothing_around_the_box() {
        // An inset shadow paints only inside the box (here its hole is offset wholly out of
        // it, so the box is the shadow colour), and a transparent one is nothing; an opaque
        // outer one shows below the box.
        let with_shadow = |inset: bool, a: u8| {
            with_box(plain(10.0, 10.0, 20.0, 10.0, Some(RED)), |_, sh, _, _| {
                *sh = Some(BoxShadow {
                    offset_x: 0,
                    offset_y: 10,
                    blur: 0,
                    spread: 0,
                    color: Rgba::new(0, 0, 255, a),
                    inset,
                });
            })
        };
        let images = HashMap::new();
        assert_eq!(
            rgb(&render(&with_shadow(false, 255), 40, 40, &images), 20, 25),
            [0, 0, 255]
        );
        for (inset, a, inside) in [
            (true, 255, [0, 0, 255]),
            (false, 0, [255, 0, 0]),
            (true, 0, [255, 0, 0]),
        ] {
            let pm = render(&with_shadow(inset, a), 40, 40, &images);
            assert_eq!(
                rgb(&pm, 20, 25),
                [255, 255, 255],
                "inset {inset}, alpha {a}"
            );
            assert_eq!(rgb(&pm, 20, 15), inside, "the box");
        }
        // Its layers cover the padding box's part of the canvas: a box partly off the
        // canvas paints its visible part, one wholly off it (or with no padding box)
        // paints nothing.
        let mut partly = with_shadow(true, 255);
        partly.x = -15.0;
        let pm = render(&partly, 40, 40, &images);
        assert_eq!(rgb(&pm, 2, 15), [0, 0, 255]);
        assert_eq!(rgb(&pm, 6, 15), [255, 255, 255]);
        for (x, w) in [(50.0, 20.0), (10.0, 0.0)] {
            let mut off = with_shadow(true, 255);
            (off.x, off.width) = (x, w);
            assert!(
                all_white(&render(&off, 40, 40, &images)),
                "x {x}, width {w}"
            );
        }
    }

    #[test]
    fn a_radius_of_half_a_pixel_or_less_paints_square_corners() {
        let corner = |radius: f32| {
            let f = with_box(plain(0.0, 0.0, 10.0, 10.0, Some(RED)), |r, _, _, _| {
                *r = radius;
            });
            render(&f, 10, 10, &HashMap::new()).pixel(0, 0).unwrap()
        };
        for square in [0.0, 0.5] {
            let p = corner(square);
            assert_eq!([p.red(), p.green(), p.blue()], [255, 0, 0], "{square}");
        }
        let round = corner(0.6);
        assert!(
            round.green() > 0 && round.green() < 255,
            "a rounded corner is anti-aliased"
        );
    }

    #[test]
    fn rects_two_pixels_wide_or_more_keep_exact_edge_coverage() {
        // From 2px wide (an interior pixel exists) the optimized AA rect scan runs: its edge
        // coverage is the exact area (0.7 and 0.3 of a pixel here), where the general path
        // scan would quantize it to quarters (192 / 64).
        let row = |x: f32, w: f32| {
            let mut pm = Pixmap::new(10, 3).unwrap();
            fill_rect(&mut pm, x, 0.0, w, 3.0, Rgba::BLACK, Transform::identity());
            (0..5)
                .map(|i| pm.pixel(i, 1).unwrap().alpha())
                .collect::<Vec<_>>()
        };
        assert_eq!(row(0.3, 2.0), [179, 255, 77, 0, 0]);
        assert_eq!(row(1.25, 3.5), [0, 192, 255, 255, 192]);
        assert_eq!(row(0.0, 2.0), [255, 255, 0, 0, 0]);
    }

    #[test]
    fn rounded_rects_follow_their_corner_circles() {
        // A 60 x 40 box at (5, 3) with 15px corners: on each corner's 45-degree diagonal a
        // point 2px inside the arc is filled and one 2px outside is not; the straight edges
        // are full and just outside them is empty.
        let mut pm = Pixmap::new(70, 50).unwrap();
        let id = Transform::identity();
        fill_round_rect(&mut pm, 5.0, 3.0, 60.0, 40.0, 15.0, RED, id);
        let alpha = |x: f32, y: f32| pm.pixel(x as u32, y as u32).unwrap().alpha();
        let d = std::f32::consts::FRAC_1_SQRT_2;
        for (cx, cy, sx, sy) in [
            (20.0, 18.0, -1.0, -1.0),
            (50.0, 18.0, 1.0, -1.0),
            (50.0, 28.0, 1.0, 1.0),
            (20.0, 28.0, -1.0, 1.0),
        ] {
            let at = |r: f32| (cx + sx * r * d, cy + sy * r * d);
            let (ix, iy) = at(13.0);
            let (ox, oy) = at(17.0);
            assert_eq!(alpha(ix, iy), 255, "inside the ({cx},{cy}) corner");
            assert_eq!(alpha(ox, oy), 0, "outside the ({cx},{cy}) corner");
        }
        for (x, y) in [
            (35.0, 3.0),
            (35.0, 42.0),
            (5.0, 23.0),
            (64.0, 23.0),
            (35.0, 23.0),
        ] {
            assert_eq!(alpha(x, y), 255, "edge ({x},{y})");
        }
        for (x, y) in [
            (35.0, 2.0),
            (35.0, 43.0),
            (4.0, 23.0),
            (65.0, 23.0),
            (6.0, 4.0),
        ] {
            assert_eq!(alpha(x, y), 0, "outside ({x},{y})");
        }
        // A radius past half the shorter side is clamped to it: a 20px-high pill.
        let mut pill = Pixmap::new(40, 20).unwrap();
        fill_round_rect(
            &mut pill,
            0.0,
            0.0,
            40.0,
            20.0,
            100.0,
            RED,
            Transform::identity(),
        );
        let a = |x: u32, y: u32| pill.pixel(x, y).unwrap().alpha();
        assert_eq!(
            (a(20, 0), a(20, 19), a(0, 10), a(39, 10)),
            (255, 255, 255, 255)
        );
        assert_eq!((a(0, 0), a(39, 0), a(0, 19), a(39, 19)), (0, 0, 0, 0));
        assert_eq!((a(1, 2), a(38, 17)), (0, 0), "outside the end caps");
    }

    #[test]
    fn gradients_without_a_paintable_line_paint_nothing() {
        let stops = |n: usize| {
            [RED, Rgba::new(0, 0, 255, 255)]
                .into_iter()
                .take(n)
                .enumerate()
                .map(|(i, color)| GradientStop {
                    color,
                    pos: i as f32,
                })
                .collect()
        };
        let boxed = |w: f32, angle_deg: f32, n: usize| {
            with_box(plain(0.0, 0.0, w, 10.0, None), |_, _, g, _| {
                *g = Some(LinearGradient {
                    angle_deg,
                    stops: stops(n),
                });
            })
        };
        let images = HashMap::new();
        assert!(
            all_white(&render(&boxed(0.4, 90.0, 2), 10, 10, &images)),
            "too narrow"
        );
        assert!(
            all_white(&render(&boxed(10.0, 90.0, 1), 10, 10, &images)),
            "one stop"
        );
        assert!(
            all_white(&render(&boxed(10.0, f32::NAN, 2), 10, 10, &images)),
            "no angle"
        );
        let painted = render(&boxed(10.0, 90.0, 2), 10, 10, &images);
        assert!(rgb(&painted, 0, 5)[0] > 200 && rgb(&painted, 9, 5)[2] > 200);
    }
    #[test]
    fn rectangle_admission_reports_nonempty_paint_requests() {
        let mut pm = Pixmap::new(8, 8).unwrap();
        pm.fill(tiny_skia::Color::WHITE);
        for (width, height) in [
            (0.0, 2.0),
            (-1.0, 2.0),
            (2.0, 0.0),
            (2.0, -1.0),
            (f32::NAN, 2.0),
            (2.0, f32::INFINITY),
        ] {
            assert!(!fill_admitted_rect(
                &mut pm,
                2.0,
                2.0,
                width,
                height,
                RED,
                Transform::identity()
            ));
        }
        assert!(all_white(&pm));
        assert!(fill_admitted_rect(
            &mut pm,
            2.0,
            2.0,
            3.0,
            2.0,
            RED,
            Transform::identity()
        ));
        assert_eq!(rgb(&pm, 2, 2), [255, 0, 0]);
        assert_eq!(rgb(&pm, 4, 3), [255, 0, 0]);
        assert_eq!(rgb(&pm, 5, 3), [255, 255, 255]);
        assert!(!fill_admitted_rect(
            &mut pm,
            2.0,
            2.0,
            3.0,
            2.0,
            Rgba::new(0, 0, 255, 0),
            Transform::identity()
        ));
        assert_eq!(rgb(&pm, 2, 2), [255, 0, 0]);
    }
    #[test]
    fn scaled_tile_cells_keep_both_device_axes_and_edge_pixels() {
        let grid = tiles(
            (0.0, 0.0, 2.0, 3.0),
            RED,
            (0.0, 0.0),
            (2.0, 3.0),
            (2.0, 3.0),
        );
        let FragmentContent::Tiles(pattern) = grid.content else {
            panic!("tile fixture");
        };
        let cell = TileCell::new(&pattern, (0.0, 0.0, 2.0, 3.0));
        let pixels = cell_pixmap(
            &pattern,
            &cell,
            &HashMap::new(),
            (Transform::from_scale(4.0, 4.0), 1000),
        )
        .unwrap();
        assert_eq!((pixels.width(), pixels.height()), (8, 12));
        assert_eq!(rgb(&pixels, 0, 0), [255, 0, 0]);
        assert_eq!(rgb(&pixels, 7, 11), [255, 0, 0]);
    }

    #[test]
    fn mask_tint_combines_source_and_colour_opacity() {
        let mut source = Pixmap::new(1, 1).unwrap();
        source.pixels_mut()[0] = tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, 128).unwrap();
        let actual = tint_pixmap(&source, Rgba::new(255, 128, 64, 128));
        assert_eq!(actual.data(), &[64, 32, 16, 64]);
    }

    #[test]
    fn unequal_square_border_widths_keep_the_declared_outer_edges() {
        let side = |width| BorderSide {
            width,
            color: Some(RED),
        };
        let border = BorderEdges {
            top: side(1),
            right: side(4),
            bottom: side(3),
            left: side(2),
        };
        let f = plain(5.0, 4.0, 12.0, 13.0, None);
        let mut actual = Pixmap::new(24, 24).unwrap();
        actual.fill(tiny_skia::Color::WHITE);
        paint_border(&mut actual, &f, &border, Transform::identity());
        let mut expected = Pixmap::new(24, 24).unwrap();
        expected.fill(tiny_skia::Color::WHITE);
        for (x, y, width, height) in [
            (5.0, 4.0, 12.0, 1.0),
            (5.0, 14.0, 12.0, 3.0),
            (5.0, 4.0, 2.0, 13.0),
            (13.0, 4.0, 4.0, 13.0),
        ] {
            expected.fill_rect(
                Rect::from_xywh(x, y, width, height).unwrap(),
                &solid(RED),
                Transform::identity(),
                None,
            );
        }
        assert_eq!(actual.data(), expected.data());
    }

    #[test]
    fn mixed_border_colours_keep_top_bottom_and_vertical_bands() {
        let blue = Rgba::new(0, 0, 255, 255);
        let green = Rgba::new(0, 255, 0, 255);
        let yellow = Rgba::new(255, 255, 0, 255);
        let side = |width, color| BorderSide {
            width,
            color: Some(color),
        };
        let border = BorderEdges {
            top: side(1, RED),
            right: side(4, green),
            bottom: side(3, yellow),
            left: side(2, blue),
        };
        let f = plain(5.0, 4.0, 12.0, 13.0, None);
        let mut actual = Pixmap::new(24, 24).unwrap();
        actual.fill(tiny_skia::Color::WHITE);
        paint_border(&mut actual, &f, &border, Transform::identity());
        assert_eq!(rgb(&actual, 11, 4), [255, 0, 0]);
        assert_eq!(rgb(&actual, 11, 16), [255, 255, 0]);
        assert_eq!(rgb(&actual, 5, 10), [0, 0, 255]);
        assert_eq!(rgb(&actual, 16, 10), [0, 255, 0]);
        assert_eq!(rgb(&actual, 11, 10), [255, 255, 255]);
    }

    #[test]
    fn untranslated_tile_edges_keep_nearest_pixel_coverage() {
        let mut tile = Pixmap::new(2, 2).unwrap();
        tile.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 255));
        let cell = TileCell {
            origin: (0.0, 0.0),
            size: (2.0, 2.0),
            repeats: (true, true),
        };
        let rect = (0.25, 0.25, 2.0, 2.0);
        let mut actual = Pixmap::new(4, 4).unwrap();
        actual.fill(tiny_skia::Color::WHITE);
        fill_pattern(
            &mut actual,
            &tile,
            (rect, rect, &cell),
            Transform::identity(),
        );
        assert_eq!(rgb(&actual, 0, 0), [255, 0, 0]);
        assert_eq!(rgb(&actual, 1, 1), [255, 0, 0]);
        assert_eq!(rgb(&actual, 2, 1), [255, 255, 255]);
        assert_eq!(rgb(&actual, 1, 2), [255, 255, 255]);
    }

    fn sampled_square_image(pixels: Vec<u8>, matrix: [f32; 6]) -> (Fragment, DecodedAssets) {
        let decoded = crate::image_paint::DecodedImage {
            width: 2,
            height: 2,
            rgba: pixels,
            intrinsic: turbo_dom_layout::image::Intrinsic::new(2, 2, false),
            placeholder: false,
        };
        let mut picture = image("samples", None);
        (picture.x, picture.y, picture.width, picture.height) = (0.0, 0.0, 2.0, 2.0);
        let mut group = with_box(plain(0.0, 0.0, 8.0, 8.0, None), |_, _, _, transform| {
            *transform = Some(Transform2D {
                matrix,
                origin_x: 0.0,
                origin_y: 0.0,
            });
        });
        group.children.push(picture);
        (group, [("samples".into(), decoded)].into_iter().collect())
    }

    #[test]
    fn zoomed_images_cover_the_full_device_resolution() {
        let (group, images) =
            sampled_square_image([255, 0, 0, 255].repeat(4), [3.0, 0.0, 0.0, 3.0, 0.0, 0.0]);
        let actual = render(&group, 10, 10, &images);
        assert_eq!(rgb(&actual, 0, 0), [255, 0, 0]);
        assert_eq!(rgb(&actual, 5, 5), [255, 0, 0]);
        assert_eq!(rgb(&actual, 6, 5), [255, 255, 255]);
        assert_eq!(rgb(&actual, 5, 6), [255, 255, 255]);
    }

    #[test]
    fn shrunk_images_use_bilinear_filtering_at_fractional_placement() {
        let rgba = vec![
            255, 0, 0, 255, 0, 0, 255, 255, 0, 255, 0, 255, 255, 255, 255, 255,
        ];
        let matrix = [0.6, 0.4, -0.4, 0.6, 3.0, 2.0];
        let (group, images) = sampled_square_image(rgba.clone(), matrix);
        let actual = render(&group, 8, 8, &images);
        let mut source = Pixmap::new(2, 2).unwrap();
        source.data_mut().copy_from_slice(&rgba);
        let xf = Transform::from_row(0.6, 0.4, -0.4, 0.6, 3.0, 2.0);
        let expected = |quality| {
            let mut result = Pixmap::new(8, 8).unwrap();
            result.fill(tiny_skia::Color::WHITE);
            result.draw_pixmap(
                0,
                0,
                source.as_ref(),
                &PixmapPaint {
                    quality,
                    ..PixmapPaint::default()
                },
                xf,
                None,
            );
            result
        };
        let bilinear = expected(tiny_skia::FilterQuality::Bilinear);
        let nearest = expected(tiny_skia::FilterQuality::Nearest);
        assert_ne!(
            bilinear.data(),
            nearest.data(),
            "fixture must observe filtering"
        );
        assert_eq!(actual.data(), bilinear.data());
    }

    #[test]
    fn reversed_rounded_rectangles_paint_no_reflected_pixels() {
        for bounds in [(6.0, 4.0, -3.0, 5.0), (3.0, 8.0, 4.0, -3.0)] {
            let mut actual = Pixmap::new(12, 12).unwrap();
            actual.fill(tiny_skia::Color::WHITE);
            fill_rrect(
                &mut actual,
                bounds,
                &BorderRadii::uniform(1.0),
                RED,
                Transform::identity(),
            );
            assert!(all_white(&actual), "reversed bounds {bounds:?}");
        }
    }
    #[test]
    fn vertical_blur_averages_columns_and_repeats_edge_samples() {
        let mut pixels = vec![
            0, 0, 0, 255, 60, 0, 0, 255, 90, 0, 0, 255, 150, 0, 0, 255, 240, 0, 0, 255, 240, 0, 0,
            255,
        ];
        box_blur_vertical(&mut pixels, 2, 3, 1);
        // Each column's three-sample window repeats its nearest edge pixel.
        assert_eq!(
            pixels,
            [
                30, 0, 0, 255, 90, 0, 0, 255, 110, 0, 0, 255, 150, 0, 0, 255, 190, 0, 0, 255, 210,
                0, 0, 255,
            ]
        );
    }
    #[test]
    fn image_texture_fitting_the_pixel_budget_preserves_every_source_pixel() {
        let rgba = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255, 255, 0, 255, 255, 0,
            255, 255, 255,
        ];
        let image = crate::image_paint::DecodedImage {
            width: 3,
            height: 2,
            rgba: rgba.clone(),
            intrinsic: turbo_dom_layout::image::Intrinsic::new(3, 2, false),
            placeholder: false,
        };
        let images: DecodedAssets = [("budget".into(), image)].into_iter().collect();
        let pattern = TilePattern {
            tile: Box::new(FragmentContent::Image(ImagePlacement {
                name: "budget".into(),
                intrinsic_w: 3,
                intrinsic_h: 2,
                has_alpha: false,
                tint: None,
                orientation: Orientation::IDENTITY,
            })),
            x: 0.0,
            y: 0.0,
            tile_width: 3.0,
            tile_height: 2.0,
            step_x: 3.0,
            step_y: 2.0,
        };
        let actual = tile_texture(&pattern, &images, 1.0, 6).expect("a bounded image texture");
        assert_eq!((actual.width(), actual.height()), (3, 2));
        assert_eq!(actual.data(), rgba);
    }
}

/// Exact-output checks of the painters against independent references (P5-cov mutation
/// pass): each reference draws the expected result with tiny-skia primitives directly.
#[cfg(test)]
mod exact_tests {
    use super::*;
    use std::collections::HashMap;
    use turbo_dom_layout::{FontRegistry, GradientStop, NodeId};

    const BLUE: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };
    const RED: Rgba = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };

    fn white(w: u32, h: u32) -> Pixmap {
        let mut pm = Pixmap::new(w, h).unwrap();
        pm.fill(tiny_skia::Color::WHITE);
        pm
    }

    fn boxed(x: f32, y: f32, w: f32, h: f32, radius: f32, shadow: Option<BoxShadow>) -> Fragment {
        Fragment::new(
            NodeId(0),
            x,
            y,
            w,
            h,
            FragmentContent::Box {
                background: Some(RED),
                border: BorderEdges::default(),
                border_radius: radius.into(),
                shadow,
                gradient: None,
                transform: None,
            },
        )
    }

    fn drawn(f: &Fragment, w: u32, h: u32) -> Pixmap {
        let mut pm = white(w, h);
        paint_fragment(&mut pm, f, &HashMap::new(), Transform::identity());
        pm
    }

    fn hard(offset_x: i32, offset_y: i32, spread: i32) -> BoxShadow {
        BoxShadow {
            offset_x,
            offset_y,
            blur: 0,
            spread,
            color: BLUE,
            inset: false,
        }
    }

    #[test]
    fn multi_shadow_scratch_rejects_nonpainting_geometry_without_erasing_background() {
        use crate::shadow_layers::{PaintContext, ShadowLayers};
        let images = DecodedAssets::new();
        let shadows = vec![hard(1, 1, 0), hard(2, 2, 0)];
        let layers = ShadowLayers::from([(NodeId(0), shadows)]);
        let input = PaintContext {
            images: &images,
            layers: &layers,
            polygons: None,
        };
        let normal = boxed(2.0, 2.0, 4.0, 4.0, 0.0, Some(hard(1, 1, 0)));
        let offscreen = boxed(100.0, 100.0, 4.0, 4.0, 0.0, Some(hard(1, 1, 0)));
        // Each rejection is a different scratch-allocation boundary: invalid
        // transform, no canvas intersection, and an unrepresentable knockout.
        let (x, y, w, h) =
            crate::shadow_layers::outer_bounds(&normal, input.shadows(&normal)).unwrap();
        assert!(Rect::from_xywh(x, y, w, h)
            .unwrap()
            .transform(Transform::from_scale(f32::INFINITY, 1.0))
            .is_none());
        let (x, y, w, h) =
            crate::shadow_layers::outer_bounds(&offscreen, input.shadows(&offscreen)).unwrap();
        assert!(device_span(Rect::from_xywh(x, y, w, h).unwrap(), 20, 20).is_none());
        assert!(rrect_path(
            (normal.x, normal.y, normal.width, normal.height),
            &BorderRadii::uniform(f32::INFINITY)
        )
        .is_none());
        for (f, radii, xf) in [
            (
                &normal,
                BorderRadii::ZERO,
                Transform::from_scale(f32::INFINITY, 1.0),
            ),
            (&offscreen, BorderRadii::ZERO, Transform::identity()),
            (
                &normal,
                BorderRadii::uniform(f32::INFINITY),
                Transform::identity(),
            ),
        ] {
            let mut actual = white(20, 20);
            let before = actual.data().to_vec();
            paint_outer_layers(&mut actual, f, &radii, &input, xf);
            assert_eq!(actual.data(), before);
        }
    }

    #[test]
    fn unblurred_shadows_are_the_offset_spread_silhouette() {
        let id = Transform::identity();
        // Offset (5, 7), spread 3: the shadow is (10+5-3, 10+7-3) sized (20+6) x (10+6).
        let mut want = white(50, 40);
        fill_round_rect(&mut want, 12.0, 14.0, 26.0, 16.0, 0.0, BLUE, id);
        fill_rect(&mut want, 10.0, 10.0, 20.0, 10.0, RED, id);
        let got = drawn(
            &boxed(10.0, 10.0, 20.0, 10.0, 0.0, Some(hard(5, 7, 3))),
            50,
            40,
        );
        for y in 0..40 {
            for x in 0..50 {
                if got.pixel(x, y) != want.pixel(x, y) {
                    eprintln!("ZZ {x} {y} {:?} {:?}", got.pixel(x, y), want.pixel(x, y));
                }
            }
        }
        assert_eq!(got.data(), want.data());
        // A negative spread shrinks it; a rounded box's shadow radius grows by the spread.
        let mut want = white(50, 40);
        fill_round_rect(&mut want, 17.0, 19.0, 16.0, 6.0, 0.0, BLUE, id);
        fill_rect(&mut want, 10.0, 10.0, 20.0, 10.0, RED, id);
        assert_eq!(
            drawn(
                &boxed(10.0, 10.0, 20.0, 10.0, 0.0, Some(hard(5, 7, -2))),
                50,
                40
            )
            .data(),
            want.data()
        );
        let mut want = white(50, 40);
        fill_round_rect(&mut want, 7.0, 7.0, 26.0, 16.0, 7.0, BLUE, id);
        fill_round_rect(&mut want, 10.0, 10.0, 20.0, 10.0, 4.0, RED, id);
        assert_eq!(
            drawn(
                &boxed(10.0, 10.0, 20.0, 10.0, 4.0, Some(hard(0, 0, 3))),
                50,
                40
            )
            .data(),
            want.data()
        );
    }

    #[test]
    fn a_half_pixel_wide_or_high_shadow_still_paints() {
        let id = Transform::identity();
        for (w, h) in [(0.5, 10.0), (10.0, 0.5)] {
            let mut f = boxed(10.0, 10.0, w, h, 0.0, Some(hard(0, 15, 0)));
            if let FragmentContent::Box { background, .. } = &mut f.content {
                *background = None;
            }
            let mut want = white(40, 40);
            fill_round_rect(&mut want, 10.0, 25.0, w, h, 0.0, BLUE, id);
            let got = drawn(&f, 40, 40);
            assert_eq!(got.data(), want.data(), "{w} x {h}");
            assert!(got.pixels().iter().any(|p| p.red() < 255), "{w} x {h}");
        }
    }

    /// The shadow algorithm before tiling: one scratch padded by the blur, filled, blurred
    /// and drawn whole.
    fn reference_shadow(pm: &mut Pixmap, s: &Silhouette, blur: f32, xf: Transform) {
        let margin = blur.ceil() as i32;
        let tw = s.width.ceil() as i32 + 2 * margin;
        let th = s.height.ceil() as i32 + 2 * margin;
        let mut tmp = Pixmap::new(tw as u32, th as u32).unwrap();
        let m = margin as f32;
        fill_round_rect(
            &mut tmp,
            m,
            m,
            s.width,
            s.height,
            s.radii.top_left.h,
            s.color,
            Transform::identity(),
        );
        box_blur(&mut tmp, (blur / 2.0).round().max(1.0) as usize);
        let place = xf.pre_concat(Transform::from_translate(
            (s.x as i32 - margin) as f32,
            (s.y as i32 - margin) as f32,
        ));
        pm.draw_pixmap(0, 0, tmp.as_ref(), &PixmapPaint::default(), place, None);
    }

    #[test]
    fn inset_shadow_holes_follow_offsets_spread_and_opaque_cut_alpha() {
        let f = boxed(10.0, 12.0, 20.0, 24.0, 0.0, None);
        let color = Rgba::new(0, 0, 255, 128);
        for (offset_x, offset_y, spread, hole, radius) in [
            (3, 5, 2, (5.0, 7.0, 16.0, 20.0), 0.0),
            (-3, -5, 2, (-1.0, -3.0, 16.0, 20.0), 0.0),
            (3, 5, -2, (1.0, 3.0, 24.0, 28.0), 2.0),
        ] {
            for blur in [0, 1, 3] {
                let sh = BoxShadow {
                    offset_x,
                    offset_y,
                    spread,
                    blur,
                    color,
                    inset: true,
                };
                let mut got = white(50, 50);
                paint_inset_shadow(
                    &mut got,
                    &f,
                    &BorderEdges::default(),
                    &BorderRadii::ZERO,
                    Some(&sh),
                    Transform::identity(),
                );
                let mut layer = Pixmap::new(20, 24).unwrap();
                layer.fill(tiny_skia::Color::from_rgba8(0, 0, 255, 128));
                let mut cut = Pixmap::new(20, 24).unwrap();
                if blur == 0 {
                    fill_round_rect(
                        &mut cut,
                        hole.0,
                        hole.1,
                        hole.2,
                        hole.3,
                        radius,
                        BLUE,
                        Transform::identity(),
                    );
                } else {
                    reference_shadow(
                        &mut cut,
                        &Silhouette {
                            x: hole.0,
                            y: hole.1,
                            width: hole.2,
                            height: hole.3,
                            radii: BorderRadii::uniform(radius),
                            color: BLUE,
                        },
                        blur as f32,
                        Transform::identity(),
                    );
                }
                layer.draw_pixmap(
                    0,
                    0,
                    cut.as_ref(),
                    &PixmapPaint {
                        blend_mode: tiny_skia::BlendMode::DestinationOut,
                        ..PixmapPaint::default()
                    },
                    Transform::identity(),
                    None,
                );
                let mut expected = white(50, 50);
                expected.draw_pixmap(
                    10,
                    12,
                    layer.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
                assert!(!is_blank(&expected));
                assert_eq!(
                    got.data(),
                    expected.data(),
                    "offset={offset_x},{offset_y},spread={spread},blur={blur}"
                );
            }
        }
    }

    #[test]
    fn a_shadow_silhouette_or_inset_hole_below_half_a_pixel_on_one_axis_is_empty() {
        for (width, height) in [(0.25, 8.0), (8.0, 0.25)] {
            let f = boxed(5.0, 7.0, width, height, 0.0, None);
            let mut got = white(40, 40);
            paint_box_shadow(
                &mut got,
                &f,
                &BorderRadii::ZERO,
                &hard(0, 0, 0),
                Transform::identity(),
            );
            assert!(is_blank(&got));
        }
        for (width, height) in [(20.25, 24.0), (24.0, 20.25)] {
            let f = boxed(5.0, 7.0, width, height, 0.0, None);
            let sh = BoxShadow {
                offset_x: -10,
                offset_y: -10,
                spread: 10,
                blur: 0,
                color: BLUE,
                inset: true,
            };
            let mut got = white(40, 40);
            paint_inset_shadow(
                &mut got,
                &f,
                &BorderEdges::default(),
                &BorderRadii::ZERO,
                Some(&sh),
                Transform::identity(),
            );
            let mut expected = white(40, 40);
            fill_rect(
                &mut expected,
                5.0,
                7.0,
                width,
                height,
                BLUE,
                Transform::identity(),
            );
            assert_eq!(got.data(), expected.data());
        }
    }

    #[test]
    fn blurred_shadows_equal_one_whole_scratch_on_and_off_the_canvas() {
        if !rule_probe_child("blurred_shadows_equal_one_whole_scratch_on_and_off_the_canvas") {
            return;
        }
        let shadow = |x: f32, y: f32, width: f32, height: f32| Silhouette {
            x,
            y,
            width,
            height,
            radii: BorderRadii::uniform(5.0),
            color: Rgba::new(0, 0, 255, 220),
        };
        for (s, xf, blur) in [
            (shadow(20.0, 15.0, 40.0, 25.0), Transform::identity(), 8.0),
            (shadow(20.6, 15.4, 40.0, 25.0), Transform::identity(), 9.0),
            (shadow(-30.0, -20.0, 60.0, 50.0), Transform::identity(), 8.0),
            (shadow(50.0, 40.0, 90.0, 70.0), Transform::identity(), 6.0),
            (shadow(-80.0, 30.0, 300.0, 20.0), Transform::identity(), 4.0),
            (
                shadow(-180.0, -120.0, 90.0, 70.0),
                Transform::from_translate(150.0, 100.0),
                8.0,
            ),
            (
                shadow(10.0, 5.0, 30.0, 20.0),
                Transform::from_row(1.5, 0.0, 0.0, 0.75, 3.0, -2.0),
                8.0,
            ),
            (
                shadow(10.0, 5.0, 30.0, 20.0),
                Transform::from_rotate_at(15.0, 40.0, 30.0),
                8.0,
            ),
        ] {
            let mut want = white(100, 80);
            reference_shadow(&mut want, &s, blur, xf);
            for (tile, max_scratch) in [(SHADOW_TILE, MAX_SHADOW_SCRATCH), (9, 10_000)] {
                let mut got = white(100, 80);
                blurred_shadow(&mut got, &s, blur, xf, tile, max_scratch);
                let diff = (0..80u32)
                    .flat_map(|y| (0..100u32).map(move |x| (x, y)))
                    .filter(|&(x, y)| got.pixel(x, y) != want.pixel(x, y))
                    .count();
                assert_eq!(diff, 0, "({}, {}) {xf:?} blur {blur} tile {tile}", s.x, s.y);
            }
        }
    }

    #[test]
    fn blurred_shadows_tiled_square_aprons_keep_real_blur_neighbours() {
        // This finite pixel oracle renders 24 shadows; it is not a timing gate.
        // Debug runs can exceed three seconds. Keep invalid-input guards at three.
        if !rule_probe_child_with_timeout(
            "blurred_shadows_tiled_square_aprons_keep_real_blur_neighbours",
            std::time::Duration::from_secs(10),
        ) {
            return;
        }
        for (x, y, width, height) in [(3.0, 7.0, 40.0, 25.0), (-20.0, -10.0, 70.0, 40.0)] {
            let s = Silhouette {
                x,
                y,
                width,
                height,
                radii: BorderRadii::ZERO,
                color: Rgba::new(0, 0, 255, 220),
            };
            for blur in [4.0, 8.0, 10.0] {
                for xf in [
                    Transform::from_translate(1.0, 2.0),
                    Transform::from_scale(1.25, 0.75),
                ] {
                    let mut expected = white(100, 80);
                    reference_shadow(&mut expected, &s, blur, xf);
                    let mut got = white(100, 80);
                    blurred_shadow(&mut got, &s, blur, xf, 9, 1);
                    let diff = got
                        .pixels()
                        .iter()
                        .zip(expected.pixels())
                        .filter(|(a, b)| a != b)
                        .count();
                    assert_eq!(diff, 0, "x{x},y{y},blur{blur},xf{xf:?}");
                }
            }
        }
    }

    #[test]
    fn curved_visible_shadow_spans_stay_whole_within_the_scratch_limit() {
        for (s, size) in [
            (
                Silhouette {
                    x: -50.0,
                    y: 10.0,
                    width: 100.0,
                    height: 80.0,
                    radii: BorderRadii::uniform(40.0),
                    color: BLUE,
                },
                (100, 40),
            ),
            (
                Silhouette {
                    x: 10.0,
                    y: -50.0,
                    width: 80.0,
                    height: 100.0,
                    radii: BorderRadii::uniform(40.0),
                    color: BLUE,
                },
                (40, 100),
            ),
        ] {
            let xf = Transform::from_row(1.0, 0.01, 0.01, 1.0, 0.0, 0.0);
            let mut expected = white(size.0, size.1);
            reference_shadow(&mut expected, &s, 8.0, xf);
            let mut got = white(size.0, size.1);
            blurred_shadow(&mut got, &s, 8.0, xf, 9, 80);
            let diff = got
                .pixels()
                .iter()
                .zip(expected.pixels())
                .filter(|(a, b)| a != b)
                .count();
            assert_eq!(diff, 0, "shadow {},{}; {}x{}", s.x, s.y, size.0, size.1);
        }
    }

    fn gradient_box(x: f32, y: f32, w: f32, h: f32, angle_deg: f32, radius: f32) -> Fragment {
        let mut f = boxed(x, y, w, h, radius, None);
        if let FragmentContent::Box {
            background,
            gradient,
            ..
        } = &mut f.content
        {
            *background = None;
            *gradient = Some(CssGradient {
                angle_deg,
                stops: vec![
                    GradientStop {
                        color: Rgba::new(0, 0, 0, 255),
                        pos: 0.0,
                    },
                    GradientStop {
                        color: Rgba::new(255, 255, 255, 255),
                        pos: 1.0,
                    },
                ],
            });
        }
        f
    }

    #[test]
    fn gradients_follow_the_css_gradient_line() {
        // CSS Images 3 §3.1: for angle θ the line runs through the box centre along
        // (sin θ, -cos θ), half its length |w sin θ| + |h cos θ| over 2; a point's position is
        // its projection. Black -> white, so the grey level is the position.
        for (angle, x, y) in [
            (30.0_f32, 8.0_f32, 6.0_f32),
            (200.0, 3.0, 2.0),
            (90.0, 5.0, 9.0),
        ] {
            let (w, h) = (60.0_f32, 30.0_f32);
            let pm = drawn(&gradient_box(x, y, w, h, angle, 0.0), 80, 50);
            let t = angle.to_radians();
            let (dx, dy) = (t.sin(), -t.cos());
            let half = (w * t.sin().abs() + h * t.cos().abs()) / 2.0;
            let (cx, cy) = (x + w / 2.0, y + h / 2.0);
            for (px, py) in [
                (x + 2.0, y + 2.0),
                (x + w - 3.0, y + h - 3.0),
                (x + 17.0, y + 11.0),
                (x + 45.0, y + 4.0),
            ] {
                let (sx, sy) = (px.floor() + 0.5, py.floor() + 0.5);
                let pos = (((sx - cx) * dx + (sy - cy) * dy) / (2.0 * half) + 0.5).clamp(0.0, 1.0);
                let want = (pos * 255.0).round();
                let got = f32::from(pm.pixel(px as u32, py as u32).unwrap().red());
                assert!(
                    (got - want).abs() <= 2.0,
                    "{angle} deg at ({px},{py}): {got} vs {want}"
                );
            }
        }
        // Half a pixel wide or high is still painted; rounded gradients clip to the radius.
        // (The line runs along the long side, so the half-covered pixels are mid-grey.)
        for (w, h, angle) in [(0.5, 10.0, 180.0), (10.0, 0.5, 90.0)] {
            let pm = drawn(&gradient_box(2.0, 2.0, w, h, angle, 0.0), 20, 20);
            assert!(pm.pixels().iter().any(|p| p.red() < 200), "{w} x {h}");
        }
        let round = drawn(&gradient_box(0.0, 0.0, 40.0, 40.0, 180.0, 20.0), 40, 40);
        assert_eq!(
            round.pixel(1, 1).unwrap().red(),
            255,
            "outside the circle: white"
        );
        assert!(round.pixel(20, 20).unwrap().red() < 200, "inside");
        let corner = |radius: f32| {
            drawn(&gradient_box(0.0, 0.0, 40.0, 40.0, 180.0, radius), 40, 40)
                .pixel(0, 0)
                .unwrap()
                .red()
        };
        assert!(corner(0.5) < 30, "a 0.5 radius is a square gradient");
        assert_eq!(corner(0.6), corner(0.6));
    }

    #[test]
    fn rounded_borders_paint_each_side_in_its_own_width_and_colour() {
        let side = |width: u16, color: Option<Rgba>| BorderSide { width, color };
        let mut f = boxed(10.0, 10.0, 40.0, 30.0, 8.0, None);
        if let FragmentContent::Box {
            border, background, ..
        } = &mut f.content
        {
            *background = Some(Rgba::new(0, 255, 0, 255));
            *border = BorderEdges {
                top: side(2, Some(RED)),
                right: side(4, Some(BLUE)),
                bottom: side(1, Some(RED)),
                left: side(0, Some(RED)),
            };
        }
        let pm = drawn(&f, 60, 50);
        let rgb = |x: u32, y: u32| {
            let p = pm.pixel(x, y).unwrap();
            [p.red(), p.green(), p.blue()]
        };
        // Each straight edge is its own side's band (miaskiewicz/turbo-dom#253); the
        // zero-width left side paints nothing over the fill.
        for (x, y) in [(30, 10), (30, 11), (30, 39)] {
            assert_eq!(rgb(x, y), [255, 0, 0], "red band ({x},{y})");
        }
        for (x, y) in [(49, 25), (46, 25)] {
            assert_eq!(rgb(x, y), [0, 0, 255], "blue band ({x},{y})");
        }
        for (x, y) in [(10, 25), (45, 25), (30, 12), (30, 38)] {
            assert_eq!(rgb(x, y), [0, 255, 0], "fill ({x},{y})");
        }
        for (x, y) in [(9, 25), (50, 25), (30, 9), (30, 40), (10, 10), (49, 39)] {
            assert_eq!(rgb(x, y), [255, 255, 255], "outside ({x},{y})");
        }
        // Around the top-right corner the inner edge follows the inner radii (8 less the
        // 4px right and 2px top sides): fill just inside it, the blue band on the
        // right half of the corner and red on the top half.
        assert_eq!(rgb(43, 13), [0, 255, 0]);
        assert_eq!(rgb(47, 15), [0, 0, 255]);
        assert_eq!(rgb(41, 11), [255, 0, 0]);
        // Zero-width sides draw no hairline.
        let mut none = boxed(10.0, 10.0, 40.0, 30.0, 8.0, None);
        if let FragmentContent::Box { border, .. } = &mut none.content {
            *border = BorderEdges {
                top: side(0, Some(BLUE)),
                right: side(0, Some(BLUE)),
                bottom: side(0, Some(BLUE)),
                left: side(0, Some(BLUE)),
            };
        }
        let mut want = white(60, 50);
        fill_round_rect(
            &mut want,
            10.0,
            10.0,
            40.0,
            30.0,
            8.0,
            RED,
            Transform::identity(),
        );
        assert_eq!(drawn(&none, 60, 50).data(), want.data());
    }

    /// The glyph outlines filled straight from ttf-parser into a tiny-skia path.
    struct Direct(PathBuilder, f32, f32, f32);

    impl ttf_parser::OutlineBuilder for Direct {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.move_to(self.1 + x * self.3, self.2 - y * self.3);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.line_to(self.1 + x * self.3, self.2 - y * self.3);
        }
        fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
            let (o, b, s) = (self.1, self.2, self.3);
            self.0.quad_to(o + cx * s, b - cy * s, o + x * s, b - y * s);
        }
        fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
            let (o, b, s) = (self.1, self.2, self.3);
            self.0.cubic_to(
                o + ax * s,
                b - ay * s,
                o + bx * s,
                b - by * s,
                o + x * s,
                b - y * s,
            );
        }
        fn close(&mut self) {
            self.0.close();
        }
    }

    #[test]
    fn text_lines_fill_each_glyph_outline_at_its_pen_position() {
        let reg = FontRegistry::new();
        for family in ["Inter", "Liberation Serif"] {
            let face = reg.select(&[family], 400, false).unwrap().clone();
            let ttf = crate::glyph::outline_face(&face);
            let size = 30.0;
            let scale = size / f32::from(face.units_per_em());
            let mut x = 0.0;
            let glyphs: Vec<PositionedGlyph> = face
                .shape("Ag%")
                .iter()
                .map(|g| {
                    let pg = PositionedGlyph {
                        glyph_id: g.glyph_id,
                        x,
                        y: 25.0,
                        text_start: 0,
                        text_end: 0,
                    };
                    x += g.x_advance as f32 * scale;
                    pg
                })
                .collect();
            let line = Fragment::new(
                NodeId(0),
                7.0,
                4.0,
                x,
                30.0,
                FragmentContent::TextLine {
                    glyphs: glyphs.clone(),
                    text: String::new(),
                    face: face.clone(),
                    font_size: size,
                    color: BLUE,
                    vertical: false,
                    upright: false,
                },
            );
            let got = drawn(&line, 90, 45);
            let mut want = white(90, 45);
            for g in &glyphs {
                let mut d = Direct(PathBuilder::new(), 7.0 + g.x, 4.0 + g.y, scale);
                ttf.outline_glyph(ttf_parser::GlyphId(g.glyph_id), &mut d);
                if let Some(path) = d.0.finish() {
                    want.fill_path(
                        &path,
                        &solid(BLUE),
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }
            assert!(
                got.pixels().iter().filter(|p| p.red() < 128).count() > 100,
                "{family}"
            );
            // Chrome's glyphs are the outline grown a fraction of a pixel (#266): every
            // pixel a full pixel inside the bare outline is solid ink, and every pixel a
            // full pixel clear of it stays white.
            let ink = |pm: &Pixmap, x: i32, y: i32| {
                pm.pixel(x.clamp(0, 89) as u32, y.clamp(0, 44) as u32)
                    .map_or(0, |p| 255 - p.red())
            };
            for y in 0..45 {
                for x in 0..90 {
                    let got_ink = ink(&got, x, y);
                    let around = || (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
                    if around().all(|(dx, dy)| ink(&want, x + dx, y + dy) == 255) {
                        assert!(got_ink >= 250, "{family} ({x},{y}) {got_ink}");
                    }
                    if around().all(|(dx, dy)| ink(&want, x + dx, y + dy) == 0) {
                        assert_eq!(got_ink, 0, "{family} ({x},{y})");
                    }
                }
            }
        }
    }

    /// A 20x20 box at (10, 10) clipping its children to `clip` (relative region).
    fn clipping(clip: turbo_dom_layout::OverflowClip, children: Vec<Fragment>) -> Fragment {
        let mut f = boxed(10.0, 10.0, 20.0, 20.0, 0.0, None);
        if let FragmentContent::Box { background, .. } = &mut f.content {
            *background = None;
        }
        f.overflow_clip = Some(clip);
        f.children = children;
        f
    }

    fn region(x: f32, y: f32, w: f32, h: f32, r: f32) -> turbo_dom_layout::OverflowClip {
        turbo_dom_layout::OverflowClip {
            x,
            y,
            width: w,
            height: h,
            radii: r.into(),
        }
    }

    #[test]
    fn overflow_clips_children_to_the_rounded_padding_box() {
        let id = Transform::identity();
        // A child overflowing a square region is cut at it (miaskiewicz/turbo-dom#253).
        let got = drawn(
            &clipping(
                region(0.0, 0.0, 20.0, 20.0, 0.0),
                vec![boxed(0.0, 0.0, 50.0, 50.0, 0.0, None)],
            ),
            50,
            50,
        );
        let mut want = white(50, 50);
        fill_rect(&mut want, 10.0, 10.0, 20.0, 20.0, RED, id);
        assert_eq!(got.data(), want.data());
        // A rounded region cuts the corners: the child paints the region's rounded shape.
        let got = drawn(
            &clipping(
                region(0.0, 0.0, 20.0, 20.0, 10.0),
                vec![boxed(0.0, 0.0, 50.0, 50.0, 0.0, None)],
            ),
            50,
            50,
        );
        assert_eq!(got.pixel(11, 11).unwrap().red(), 255, "corner cut");
        assert_eq!(got.pixel(11, 11).unwrap().green(), 255, "corner cut");
        assert_eq!(got.pixel(20, 20).unwrap().green(), 0, "inside");
        // An empty region paints no child.
        let got = drawn(
            &clipping(
                region(0.0, 0.0, 0.0, 20.0, 0.0),
                vec![boxed(0.0, 0.0, 50.0, 50.0, 0.0, None)],
            ),
            50,
            50,
        );
        assert_eq!(got.data(), white(50, 50).data());
        // A rounded region off the canvas paints nothing.
        let got = drawn(
            &clipping(
                region(0.0, 0.0, 20.0, 20.0, 5.0),
                vec![boxed(0.0, 0.0, 50.0, 50.0, 0.0, None)],
            ),
            8,
            8,
        );
        assert_eq!(got.data(), white(8, 8).data());
        // Children inside a square region paint directly, whatever their content (a
        // marker child too), exactly as unclipped.
        let inside = vec![
            boxed(12.0, 12.0, 5.0, 5.0, 0.0, None),
            Fragment::new(
                NodeId(1),
                12.0,
                20.0,
                5.0,
                5.0,
                FragmentContent::Marker(turbo_dom_layout::MarkerKind {
                    id: 1,
                    inline: false,
                }),
            ),
        ];
        let mut unclipped = clipping(region(0.0, 0.0, 20.0, 20.0, 0.0), inside.clone());
        unclipped.overflow_clip = None;
        assert_eq!(
            drawn(&clipping(region(0.0, 0.0, 20.0, 20.0, 0.0), inside), 50, 50).data(),
            drawn(&unclipped, 50, 50).data()
        );
        // A shadowed or transformed child may paint past its box: it is clipped.
        let shadowed = boxed(12.0, 12.0, 5.0, 5.0, 0.0, Some(hard(30, 0, 0)));
        let got = drawn(
            &clipping(region(0.0, 0.0, 20.0, 20.0, 0.0), vec![shadowed]),
            50,
            50,
        );
        assert_eq!(
            got.pixel(44, 14).unwrap().blue(),
            255,
            "shadow clipped away"
        );
        assert_eq!(got.pixel(44, 14).unwrap().red(), 255, "shadow clipped away");
    }

    /// A `ColumnRule` fragment with `(style, color)` at `(x, y) size (w, h)`.
    fn rule(x: f32, y: f32, w: f32, h: f32, style: ColumnRuleStyle, color: Rgba) -> Fragment {
        Fragment::new(
            NodeId(0),
            x,
            y,
            w,
            h,
            FragmentContent::ColumnRule { style, color },
        )
    }

    /// Returns whether `pm` is a white rectangle (the canvas `white` fills).
    fn is_blank(pm: &Pixmap) -> bool {
        pm.pixels()
            .iter()
            .all(|p| [p.red(), p.green(), p.blue(), p.alpha()] == [255, 255, 255, 255])
    }

    // miaskiewicz/turbo-dom#398 PR-D: `paint_column_rule` must early-return on
    // a transparent colour or a zero-sized rect — without the guard the Dotted
    // and Dashed helpers would loop forever on a zero width. Each sub-case
    // paints over white and asserts the pixmap is unchanged.
    #[test]
    fn paint_column_rule_is_a_no_op_on_degenerate_fragments() {
        if !rule_probe_child("paint_column_rule_is_a_no_op_on_degenerate_fragments") {
            return;
        }
        for style in [
            ColumnRuleStyle::Solid,
            ColumnRuleStyle::Dotted,
            ColumnRuleStyle::Dashed,
            ColumnRuleStyle::Double,
        ] {
            // Transparent colour: every opaque style skips painting.
            let transparent = Rgba {
                r: 255,
                g: 0,
                b: 0,
                a: 0,
            };
            assert!(
                is_blank(&drawn(
                    &rule(1.0, 1.0, 4.0, 8.0, style, transparent),
                    10,
                    10
                )),
                "alpha 0 must paint nothing ({style:?})"
            );
            // Zero width.
            assert!(
                is_blank(&drawn(&rule(1.0, 1.0, 0.0, 8.0, style, RED), 10, 10)),
                "zero width must paint nothing ({style:?})"
            );
            // Zero height.
            assert!(
                is_blank(&drawn(&rule(1.0, 1.0, 4.0, 0.0, style, RED), 10, 10)),
                "zero height must paint nothing ({style:?})"
            );
        }
    }

    // `Double` below 3 px wide collapses to a single solid band (CSS Backgrounds
    // 3 §4.2: a thin double still shows). A mutation that flipped `< 3.0` to
    // `>= 3.0` or dropped the `return` would paint the two-band version, which
    // leaves a hollow centre a `band = 1` thick (so the middle column at a 2 px
    // rule would be blank) — the test asserts the full rect is filled.
    #[test]
    fn paint_column_rule_thin_double_paints_a_single_solid_band() {
        let got = drawn(
            &rule(1.0, 1.0, 2.0, 6.0, ColumnRuleStyle::Double, RED),
            10,
            10,
        );
        for y in 1..7 {
            for x in 1..3 {
                let c = got.pixel(x, y).unwrap();
                assert_eq!(
                    [c.red(), c.green(), c.blue()],
                    [255, 0, 0],
                    "rule pixel ({x}, {y}) stays red"
                );
            }
        }
        // The band stays inside its box: outside it stays white.
        for (x, y) in [(0, 2), (3, 2), (2, 0), (2, 7)] {
            let c = got.pixel(x, y).unwrap();
            assert_eq!([c.red(), c.green(), c.blue()], [255, 255, 255]);
        }
    }

    // `circle_path` returns `None` for a non-positive radius; a mutation that
    // dropped the guard would produce a degenerate cubic path that tiny-skia
    // either rejects or renders as a single filled pixel at the centre — which
    // paint_dotted_rule would then stamp at every y step on the centerline.
    // The direct test keeps the contract pinned without touching the raster
    // walk.
    #[test]
    fn png11_unrepresentable_inner_area_preserves_outer_border_pixels() {
        let red = Rgba::new(255, 0, 0, 128);
        let side = |width| BorderSide {
            width,
            color: Some(red),
        };
        for (x, width, height, left, right, top, bottom, xf) in [
            (2.0, 20.0, 10.0, 10, 10, 1, 1, Transform::identity()),
            (2.0, 20.0, 10.0, 1, 1, 5, 5, Transform::identity()),
            (
                16_777_216.0,
                6.0,
                14.0,
                3,
                2,
                1,
                1,
                Transform::from_translate(-16_777_216.0, 0.0),
            ),
        ] {
            let f = boxed(x, 3.0, width, height, 0.0, None);
            let b = BorderEdges {
                left: side(left),
                right: side(right),
                top: side(top),
                bottom: side(bottom),
            };
            let radii = 4.0.into();
            let mut actual = white(30, 20);
            let mut expected = white(30, 20);
            paint_round_border(&mut actual, &f, &b, &radii, xf);
            fill_rrect(&mut expected, (x, 3.0, width, height), &radii, red, xf);
            assert!(!is_blank(&expected), "outer silhouette must paint");
            assert_eq!(actual.data(), expected.data(), "collapsed inner area at{x}");
        }
        let b = BorderEdges {
            left: side(1),
            right: side(1),
            top: side(1),
            bottom: side(1),
        };
        for f in [
            boxed(f32::MAX, 3.0, f32::MAX, 14.0, 0.0, None),
            boxed(2.0, f32::MAX, 20.0, f32::MAX, 0.0, None),
        ] {
            let mut actual = white(30, 20);
            paint_round_border(&mut actual, &f, &b, &4.0.into(), Transform::identity());
            assert!(is_blank(&actual), "overflowing outline must not paint");
        }
    }

    #[test]
    fn png11_uniform_translucent_border_has_no_diagonal_seam() {
        let red = Rgba::new(255, 0, 0, 128);
        let side = |width| BorderSide {
            width,
            color: Some(red),
        };
        let borders = BorderEdges {
            top: side(0),
            right: side(3),
            bottom: side(3),
            left: side(3),
        };
        let f = boxed(2.0, 3.0, 20.0, 10.0, 0.0, None);
        let mut pm = white(26, 17);
        paint_round_border(&mut pm, &f, &borders, &4.0.into(), Transform::identity());
        // This pixel lies wholly within the bottom-left ring, where the two
        // side regions meet. A uniform border composites its color only once.
        let pixel = pm.pixel(4, 10).unwrap();
        assert_eq!(
            [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
            [255, 127, 127, 255]
        );
        let hole = pm.pixel(12, 6).unwrap();
        assert_eq!(
            [hole.red(), hole.green(), hole.blue(), hole.alpha()],
            [255; 4]
        );
    }

    /// A zero-width side paints nothing, so its colour cannot change a rounded border: the
    /// three painted sides keep their single translucent fill (no per-side diagonal seams)
    /// whether the hidden side carries a colour or none (miaskiewicz/turbo-dom#487).
    #[test]
    fn png11_a_zero_width_sides_colour_never_changes_a_rounded_border() {
        let red = Rgba::new(255, 0, 0, 128);
        let paint = |hidden: Option<Rgba>| {
            let side = |width| BorderSide {
                width,
                color: Some(red),
            };
            let borders = BorderEdges {
                top: BorderSide {
                    width: 0,
                    color: hidden,
                },
                right: side(3),
                bottom: side(3),
                left: side(3),
            };
            let f = boxed(2.0, 3.0, 20.0, 10.0, 0.0, None);
            let mut pm = white(26, 17);
            paint_round_border(&mut pm, &f, &borders, &4.0.into(), Transform::identity());
            pm.data().to_vec()
        };
        let uncoloured = paint(None);
        assert_ne!(uncoloured, white(26, 17).data(), "the border paints");
        assert_eq!(paint(Some(red)), uncoloured, "same colour");
        assert_eq!(paint(Some(RED)), uncoloured, "opaque colour");
    }

    #[test]
    fn png11_collapsed_single_padding_axis_does_not_punch_an_inverted_hole() {
        let side = |width| BorderSide {
            width,
            color: Some(RED),
        };
        let f = boxed(2.0, 3.0, 20.0, 10.0, 0.0, None);
        for (left, right, top, bottom, x, y) in [(11, 10, 1, 1, 12, 7), (1, 1, 6, 5, 12, 8)] {
            let borders = BorderEdges {
                top: side(top),
                right: side(right),
                bottom: side(bottom),
                left: side(left),
            };
            let mut pm = white(26, 17);
            paint_round_border(&mut pm, &f, &borders, &4.0.into(), Transform::identity());
            let pixel = pm.pixel(x, y).unwrap();
            assert_eq!(
                [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                [255, 0, 0, 255],
                "inner collapse {left},{right},{top},{bottom}"
            );
        }
    }

    #[test]
    fn png45_circle_paths_keep_analytic_interior_and_exterior_pixels() {
        for (cx, cy, radius) in [(43.5, 51.25, 27.25), (51.25, 43.5, 31.0)] {
            let path = circle_path(cx, cy, radius).unwrap();
            let mut actual = white(104, 104);
            actual.fill_path(
                &path,
                &solid(RED),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
            let mut checked = 0;
            for y in 0..104 {
                for x in 0..104 {
                    let dx = (x as f32 + 0.5 - cx).abs();
                    let dy = (y as f32 + 0.5 - cy).abs();
                    let far = (dx + 0.5).hypot(dy + 0.5);
                    let near = (dx - 0.5).max(0.0).hypot((dy - 0.5).max(0.0));
                    // Ignore boundary pixels: the circle's cubic approximation and
                    // the rasterizer's AA can legitimately differ there. Entire
                    // pixel squares safely inside/outside the analytic disk agree.
                    let expected = if far < radius - 0.25 {
                        Some([255, 0, 0, 255])
                    } else if near > radius + 0.25 {
                        Some([255; 4])
                    } else {
                        None
                    };
                    if let Some(expected) = expected {
                        let pixel = actual.pixel(x, y).unwrap();
                        assert_eq!(
                            [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                            expected,
                            "circle {cx},{cy},r{radius}, pixel{x},{y}"
                        );
                        checked += 1;
                    }
                }
            }
            assert!(checked > 10_000, "circle oracle must inspect most pixels");
        }
    }

    #[test]
    fn png45_subpixel_dots_keep_cap_spacing_and_partial_last_pixel() {
        if !rule_probe_child("png45_subpixel_dots_keep_cap_spacing_and_partial_last_pixel") {
            return;
        }
        let mut expected = white(12, 12);
        for (top, height) in [(0.0, 1.0), (1.0, 1.0), (3.0, 0.5)] {
            expected.fill_path(
                &PathBuilder::from_rect(Rect::from_xywh(3.0, top, 1.0, height).unwrap()),
                &solid(RED),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        for (top, xf) in [
            (0.0, Transform::identity()),
            (33_554_432.0, Transform::from_translate(0.0, -33_554_432.0)),
        ] {
            let mut actual = white(12, 12);
            paint_dotted_rule_stroked(&mut actual, 3.25, top, 3.5, RED, xf);
            assert_eq!(actual.data(), expected.data(), "origin {top}");
        }
    }

    #[test]
    fn subpixel_dotted_rules_do_not_paint_before_the_fragment() {
        if !rule_probe_child("subpixel_dotted_rules_do_not_paint_before_the_fragment") {
            return;
        }
        let mut actual = white(10, 12);
        paint_dotted_rule_stroked(&mut actual, 3.25, 3.0, 4.0, RED, Transform::identity());
        for y in 0..12 {
            for x in 0..10 {
                let ink = x == 3 && [3, 4, 6].contains(&y);
                let expected = if ink { [255, 0, 0, 255] } else { [255; 4] };
                let pixel = actual.pixel(x, y).unwrap();
                assert_eq!(
                    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                    expected,
                    "{x},{y}"
                );
            }
        }
    }

    #[test]
    fn png45_one_pixel_dashes_keep_two_ink_rows_and_one_gap() {
        if !rule_probe_child("png45_one_pixel_dashes_keep_two_ink_rows_and_one_gap") {
            return;
        }
        let f = rule(3.0, 1.0, 1.0, 8.0, ColumnRuleStyle::Dashed, RED);
        let mut actual = white(10, 12);
        paint_dashed_rule(&mut actual, &f, RED, Transform::identity());
        for y in 0..12 {
            for x in 0..10 {
                let ink = x == 3 && [1, 2, 4, 5, 7, 8].contains(&y);
                let expected = if ink { [255, 0, 0, 255] } else { [255; 4] };
                let pixel = actual.pixel(x, y).unwrap();
                assert_eq!(
                    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                    expected,
                    "{x},{y}"
                );
            }
        }
    }

    #[test]
    fn png45_double_boundary_keeps_a_visible_middle_gap() {
        let mut actual = white(12, 12);
        let f = rule(3.0, 2.0, 3.0, 7.0, ColumnRuleStyle::Double, RED);
        paint_double_rule(&mut actual, &f, RED, Transform::identity());
        for y in 0..12 {
            for x in 0..12 {
                let ink = (x == 3 || x == 5) && (2..9).contains(&y);
                let expected = if ink { [255, 0, 0, 255] } else { [255; 4] };
                let pixel = actual.pixel(x, y).unwrap();
                assert_eq!(
                    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                    expected,
                    "{x},{y}"
                );
            }
        }
    }

    #[test]
    fn circle_path_is_none_for_a_non_positive_radius() {
        assert!(circle_path(5.0, 5.0, 0.0).is_none(), "r = 0");
        assert!(circle_path(5.0, 5.0, -0.5).is_none(), "r < 0");
        assert!(circle_path(5.0, 5.0, 0.5).is_some(), "r > 0");
    }

    // Invalid-size mutations must fail a bounded test, not leave the whole
    // mutation runner waiting on a painter loop in the test process.
    pub(super) fn rule_probe_child(name: &str) -> bool {
        rule_probe_child_with_timeout(name, std::time::Duration::from_secs(3))
    }

    fn rule_probe_child_with_timeout(name: &str, timeout: std::time::Duration) -> bool {
        const CHILD: &str = "TURBO_DOM_PNG_INVALID_RULE_CHILD";
        if std::env::var(CHILD).ok().as_deref() == Some(name) {
            return true;
        }
        let filter = if name.starts_with("paint_png::") {
            name.to_owned()
        } else {
            format!("paint_png::exact_tests::{name}")
        };
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &filter, "--nocapture"])
            .env(CHILD, name)
            .stdin(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + timeout;
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(
                    status.success(),
                    "invalid-rule child failed: {name}: {status}"
                );
                return false;
            }
            if std::time::Instant::now() >= deadline {
                let _ = child.kill();
                child.wait().unwrap();
                panic!("pixel helper did not finish within {timeout:?}: {name}");
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn an_overflow_clip_with_children_limits_their_ink() {
        let f = clipping(
            region(3.0, 5.0, 7.0, 9.0, 0.0),
            vec![boxed(0.0, 0.0, 40.0, 40.0, 0.0, None)],
        );
        let got = drawn(&f, 40, 40);
        for y in 0..40 {
            for x in 0..40 {
                let expected = if (13..20).contains(&x) && (15..24).contains(&y) {
                    [255, 0, 0, 255]
                } else {
                    [255; 4]
                };
                let p = got.pixel(x, y).unwrap();
                assert_eq!(
                    [p.red(), p.green(), p.blue(), p.alpha()],
                    expected,
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn clip_offsets_are_relative_to_the_fragment_origin() {
        let mut f = boxed(10.0, 11.0, 24.0, 24.0, 0.0, None);
        f.clip = Some(ClipRect {
            x: 3.0,
            y: 5.0,
            width: 7.0,
            height: 9.0,
            radii: BorderRadii::ZERO,
        });
        let got = drawn(&f, 40, 40);
        for y in 0..40 {
            for x in 0..40 {
                let ink = (13..20).contains(&x) && (16..25).contains(&y);
                let expected = if ink { [255, 0, 0, 255] } else { [255; 4] };
                let p = got.pixel(x, y).unwrap();
                assert_eq!(
                    [p.red(), p.green(), p.blue(), p.alpha()],
                    expected,
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn dotted_rules_keep_circle_spacing_and_exclude_a_dot_starting_at_the_end() {
        if !rule_probe_child(
            "dotted_rules_keep_circle_spacing_and_exclude_a_dot_starting_at_the_end",
        ) {
            return;
        }
        for (width, height, centers) in [
            (1.0, 4.0, vec![1.5, 3.5]),
            (2.0, 8.0, vec![2.0, 6.0]),
            (3.0, 14.0, vec![2.5, 8.5, 14.5]),
        ] {
            let mut got = white(10, 20);
            let f = Fragment::new(
                NodeId(0),
                3.0,
                1.0,
                width,
                height,
                FragmentContent::ColumnRule {
                    style: ColumnRuleStyle::Dotted,
                    color: RED,
                },
            );
            paint_dotted_rule(&mut got, &f, RED, Transform::identity());
            let mut expected = white(10, 20);
            for center in centers {
                let path =
                    PathBuilder::from_circle(3.0 + width / 2.0, center, width / 2.0).unwrap();
                expected.fill_path(
                    &path,
                    &solid(RED),
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
            assert_eq!(
                got.data(),
                expected.data(),
                "width={width}, height={height}"
            );
        }
    }

    #[test]
    fn containment_accounts_for_both_origins_and_both_far_edges() {
        let region = (5.0, 10.0, 10.0, 10.0);
        for (x, y, w, h, expected) in [
            (7.0, 13.0, 3.0, 4.0, true),
            (5.0, 10.0, 10.0, 10.0, true),
            (7.0, 13.0, 9.0, 4.0, false),
            (7.0, 13.0, 3.0, 8.0, false),
            (4.0, 13.0, 3.0, 4.0, false),
            (7.0, 9.0, 3.0, 4.0, false),
            (17.0, 13.0, 3.0, 4.0, false),
            (7.0, 23.0, 3.0, 4.0, false),
        ] {
            let f = boxed(x, y, w, h, 0.0, None);
            assert_eq!(within(&f, region), expected, "box {x},{y},{w},{h}");
        }
    }

    #[test]
    fn device_span_excludes_exact_canvas_edges() {
        for (x, y, w, h) in [(10.0, 2.0, 1.0, 3.0), (2.0, 10.0, 3.0, 1.0)] {
            assert_eq!(
                device_span(Rect::from_xywh(x, y, w, h).unwrap(), 10, 10),
                None
            );
        }
        assert_eq!(
            device_span(Rect::from_xywh(9.0, 9.0, 2.0, 2.0).unwrap(), 10, 10),
            Some((9, 9, 1, 1))
        );
    }

    #[test]
    fn dashed_rules_repeat_two_width_ink_and_one_width_gap() {
        if !rule_probe_child("dashed_rules_repeat_two_width_ink_and_one_width_gap") {
            return;
        }
        let mut pm = white(8, 22);
        let f = Fragment::new(
            NodeId(0),
            2.0,
            1.0,
            2.0,
            20.0,
            FragmentContent::ColumnRule {
                style: ColumnRuleStyle::Dashed,
                color: RED,
            },
        );
        paint_dashed_rule(&mut pm, &f, RED, Transform::identity());
        for y in 0..22 {
            for x in 0..8 {
                let ink = (2..4).contains(&x) && (1..21).contains(&y) && (y - 1) % 6 < 4;
                let expected = if ink { [255, 0, 0, 255] } else { [255; 4] };
                let pixel = pm.pixel(x, y).unwrap();
                assert_eq!(
                    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                    expected,
                    "({x}, {y})"
                );
            }
        }
    }

    // The `paint_dotted_rule` and `paint_dashed_rule` helpers both guard
    // `period <= 0.0` so a zero-width rule can never infinite-loop
    // (`cy += period` of 0, `dash_top += period` of 0). The caller
    // `paint_column_rule` guards `f.width <= 0.0` first, so the guards sit on
    // the function contract rather than a reachable branch via `paint`.
    // Calling the helpers directly with a zero-width fragment keeps that
    // contract — and the loop-protection — pinned against a mutation that
    // flipped the guard's `<=` to `<`.
    #[test]
    fn dotted_and_dashed_helpers_return_on_zero_width_fragments() {
        if !rule_probe_child("dotted_and_dashed_helpers_return_on_zero_width_fragments") {
            return;
        }
        let mut pm = white(10, 10);
        let id = Transform::identity();
        let f = Fragment::new(
            NodeId(0),
            1.0,
            1.0,
            0.0,
            8.0,
            FragmentContent::ColumnRule {
                style: ColumnRuleStyle::Dotted,
                color: RED,
            },
        );
        paint_dotted_rule(&mut pm, &f, RED, id);
        paint_dashed_rule(&mut pm, &f, RED, id);
        assert!(is_blank(&pm), "zero-width helpers must not paint or loop");
    }

    // v0.8.2 R1 adversarial M1 + L1: a `NaN` or `Infinity` width / height
    // slips past the `f.width <= 0.0 || f.height <= 0.0` guard because every
    // comparison with `NaN` is false and `Infinity > 0.0`. Without the
    // non-finite guard the painter would compute `cx = NaN / 2.0 = NaN`,
    // feed NaN coordinates to tiny-skia (undefined output) and — for the
    // dotted / dashed loops — compute `period = 2 * NaN = NaN` so
    // `cy += NaN` leaves `cy < end` undefined, or `period = 2 * Infinity`
    // so the loop body can still run once with NaN/Inf coordinates. The
    // guard must reject both.
    #[test]
    fn paint_column_rule_is_a_no_op_on_non_finite_fragments() {
        if !rule_probe_child("paint_column_rule_is_a_no_op_on_non_finite_fragments") {
            return;
        }
        for &bad in &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for style in [
                ColumnRuleStyle::Solid,
                ColumnRuleStyle::Dotted,
                ColumnRuleStyle::Dashed,
                ColumnRuleStyle::Double,
            ] {
                assert!(
                    is_blank(&drawn(&rule(1.0, 1.0, bad, 8.0, style, RED), 10, 10)),
                    "non-finite width must paint nothing ({style:?}, {bad})"
                );
                assert!(
                    is_blank(&drawn(&rule(1.0, 1.0, 4.0, bad, style, RED), 10, 10)),
                    "non-finite height must paint nothing ({style:?}, {bad})"
                );
            }
        }
    }

    // The rule-painter HELPERS (`paint_dotted_rule`, `paint_dashed_rule`,
    // `paint_double_rule`, `paint_dotted_rule_stroked`) each sit on a direct
    // contract — a mutation that weakens `paint_column_rule`'s guard must
    // not reach into the helper's own math. Call each helper directly with
    // a `NaN` / `Infinity` width to pin that contract.
    #[test]
    fn rule_helpers_are_a_no_op_on_non_finite_fragments() {
        if !rule_probe_child("rule_helpers_are_a_no_op_on_non_finite_fragments") {
            return;
        }
        let id = Transform::identity();
        for &bad in &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut pm = white(10, 10);
            let f = Fragment::new(
                NodeId(0),
                1.0,
                1.0,
                bad,
                8.0,
                FragmentContent::ColumnRule {
                    style: ColumnRuleStyle::Dotted,
                    color: RED,
                },
            );
            paint_dotted_rule(&mut pm, &f, RED, id);
            paint_dashed_rule(&mut pm, &f, RED, id);
            paint_double_rule(&mut pm, &f, RED, id);
            paint_shaded_rule(&mut pm, &f, ColumnRuleStyle::Groove, RED, id);
            paint_dotted_rule_stroked(&mut pm, 5.0, 1.0, bad, RED, id);
            assert!(
                is_blank(&pm),
                "non-finite width/height helpers must not paint or loop ({bad})"
            );
        }
    }

    // v0.8.2 R1 adversarial L3: `paint_dotted_rule_stroked`'s leading cap
    // stamps a `diameter`-tall rect even when the fragment itself is
    // shorter than `diameter` (e.g. `f.height = 0.3`). The cap would then
    // paint pixels past `y_top + f.height`, leaking outside the fragment.
    // The clamped version stamps `(end - y_top).min(diameter)` so the
    // over-paint vanishes. Probe: a cap at integer `y=1` with
    // `height = 0.3` paints pixel (5,1) with ~30% alpha; leaving the pixel
    // mostly white rather than full red.
    #[test]
    fn paint_dotted_rule_stroked_leading_cap_does_not_overpaint_short_fragments() {
        if !rule_probe_child(
            "paint_dotted_rule_stroked_leading_cap_does_not_overpaint_short_fragments",
        ) {
            return;
        }
        let mut pm = white(10, 10);
        let id = Transform::identity();
        // cx=5.5, y_top=1.0, height=0.3, diameter=1.0.
        paint_dotted_rule_stroked(&mut pm, 5.5, 1.0, 0.3, RED, id);
        let c = pm.pixel(5, 1).unwrap();
        assert!(
            c.green() > 100 && c.blue() > 100,
            "pixel (5,1) must stay largely white when f.height < diameter; got rgb=({},{},{})",
            c.red(),
            c.green(),
            c.blue()
        );
        // And no pixel below the fragment (y >= 2) gains any red.
        for y in 2..10 {
            let c = pm.pixel(5, y).unwrap();
            assert_eq!(
                [c.red(), c.green(), c.blue()],
                [255, 255, 255],
                "pixel (5,{y}) must stay white"
            );
        }
    }

    #[test]
    fn glyph_ink_past_its_line_box_is_clipped_by_overflow() {
        // `overflow:hidden; height:10px; line-height:10px; font-size:40px` around "gy": the
        // line box fits the region, its glyphs' ink does not.
        let face = FontRegistry::new()
            .select(&["Inter"], 400, false)
            .unwrap()
            .clone();
        let scale = 40.0 / f32::from(face.units_per_em());
        let mut x = 0.0;
        let glyphs: Vec<PositionedGlyph> = face
            .shape("gy")
            .iter()
            .map(|g| {
                let pg = PositionedGlyph {
                    glyph_id: g.glyph_id,
                    x,
                    y: 20.0,
                    text_start: 0,
                    text_end: 0,
                };
                x += g.x_advance as f32 * scale;
                pg
            })
            .collect();
        let line = Fragment::new(
            NodeId(1),
            10.0,
            10.0,
            x.min(20.0),
            10.0,
            FragmentContent::TextLine {
                glyphs,
                text: String::new(),
                face,
                font_size: 40.0,
                color: BLUE,
                vertical: false,
                upright: false,
            },
        );
        let got = drawn(
            &clipping(region(0.0, 0.0, 20.0, 10.0, 0.0), vec![line]),
            60,
            60,
        );
        for y in 0..60 {
            for x in 0..60 {
                let inside = (10..30).contains(&x) && (10..20).contains(&y);
                let p = got.pixel(x, y).unwrap();
                if !inside {
                    assert_eq!((p.red(), p.green()), (255, 255), "ink at ({x}, {y})");
                }
            }
        }
        assert!(
            (10..30).any(|x| (10..20).any(|y| got.pixel(x, y).unwrap().red() < 128)),
            "the glyphs paint inside the region"
        );
    }

    // v0.8.2 R2 M1: the shared `fragment_finite_positive` guard the non-rule
    // painters all call. A mutation that weakens any of its four clauses
    // (`is_finite` on width / height, `> 0.0` on width / height) would let a
    // non-finite or non-positive fragment through, so pin each clause here
    // independently of the painter tests below.
    #[test]
    fn fragment_finite_positive_rejects_non_finite_and_non_positive_sizes() {
        let ok = Fragment::new(
            NodeId(0),
            0.0,
            0.0,
            4.0,
            8.0,
            FragmentContent::Marker(turbo_dom_layout::MarkerKind {
                id: 1,
                inline: false,
            }),
        );
        assert!(fragment_finite_positive(&ok));
        for &bad in &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut f = ok.clone();
            f.width = bad;
            assert!(!fragment_finite_positive(&f), "non-finite width ({bad})");
            let mut f = ok.clone();
            f.height = bad;
            assert!(!fragment_finite_positive(&f), "non-finite height ({bad})");
        }
        for &non_positive in &[0.0_f32, -1.0_f32, -0.0_f32] {
            let mut f = ok.clone();
            f.width = non_positive;
            assert!(
                !fragment_finite_positive(&f),
                "non-positive width ({non_positive})"
            );
            let mut f = ok.clone();
            f.height = non_positive;
            assert!(
                !fragment_finite_positive(&f),
                "non-positive height ({non_positive})"
            );
        }
    }

    // v0.8.2 R2 M1: every public painter that reads `f.width` / `f.height`
    // must no-op on a non-finite fragment. tiny-skia's own
    // `Rect::from_xywh` / `PathBuilder` silently reject NaN / Inf inputs in
    // most paths, but `paint_box_shadow` computes `sw = f.width + 2 * spread`
    // (`Inf + Inf = Inf`, `-Inf + Inf = NaN`) before any tiny-skia call, and
    // we don't want to lean on a 3rd-party contract. Call each painter
    // directly with NaN / Infinity width (and height) and assert nothing
    // painted.
    #[test]
    fn non_rule_painters_are_a_no_op_on_non_finite_fragments() {
        use turbo_dom_layout::image::Orientation;
        let id = Transform::identity();
        let mk = |w: f32, h: f32| {
            Fragment::new(
                NodeId(0),
                1.0,
                1.0,
                w,
                h,
                FragmentContent::Marker(turbo_dom_layout::MarkerKind {
                    id: 1,
                    inline: false,
                }),
            )
        };
        let placement = turbo_dom_layout::ImagePlacement {
            name: "missing".to_string(),
            intrinsic_w: 4,
            intrinsic_h: 4,
            has_alpha: true,
            tint: None,
            orientation: Orientation::IDENTITY,
        };
        let border = BorderEdges {
            top: BorderSide {
                width: 2,
                color: Some(RED),
            },
            right: BorderSide {
                width: 2,
                color: Some(RED),
            },
            bottom: BorderSide {
                width: 2,
                color: Some(RED),
            },
            left: BorderSide {
                width: 2,
                color: Some(RED),
            },
        };
        let shadow_cfg = BoxShadow {
            offset_x: 0,
            offset_y: 0,
            blur: 0,
            spread: 0,
            color: BLUE,
            inset: false,
        };
        let inset_shadow = BoxShadow {
            inset: true,
            ..shadow_cfg
        };
        let gradient = CssGradient {
            angle_deg: 0.0,
            stops: vec![
                GradientStop {
                    color: RED,
                    pos: 0.0,
                },
                GradientStop {
                    color: BLUE,
                    pos: 1.0,
                },
            ],
        };
        let pattern = TilePattern {
            tile: Box::new(FragmentContent::Marker(turbo_dom_layout::MarkerKind {
                id: 1,
                inline: false,
            })),
            x: 0.0,
            y: 0.0,
            tile_width: 1.0,
            tile_height: 1.0,
            step_x: 1.0,
            step_y: 1.0,
        };
        let radii = BorderRadii::uniform(2.0);
        for &bad in &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for f in [mk(bad, 4.0), mk(4.0, bad)] {
                let mut pm = white(20, 20);
                let images = HashMap::new();
                paint_image(&mut pm, &f, &placement, &images, id);
                paint_border(&mut pm, &f, &border, id);
                paint_box_shadow(&mut pm, &f, &BorderRadii::ZERO, &shadow_cfg, id);
                paint_inset_shadow(
                    &mut pm,
                    &f,
                    &border,
                    &BorderRadii::ZERO,
                    Some(&inset_shadow),
                    id,
                );
                paint_gradient(&mut pm, &f, &BorderRadii::ZERO, &gradient, id);
                paint_round_border(&mut pm, &f, &border, &radii, id);
                paint_tiles(&mut pm, &f, &pattern, &images, id);
                assert!(
                    is_blank(&pm),
                    "non-finite ({bad}) size {}x{} must paint nothing",
                    f.width,
                    f.height
                );
            }
        }
    }

    // v0.8.2 R2 M1: `paint_gradient` additionally rejects a gradient whose
    // stops include a non-finite position, matching the painter's documented
    // contract (a `NaN` / `Infinity` `pos` would round-trip through `clamp`
    // or feed tiny-skia's `GradientStop::new` an undefined offset). The
    // outer finite-size guard is already covered above; this test pins the
    // stop-position clause specifically.
    #[test]
    fn paint_gradient_rejects_non_finite_stop_positions() {
        let id = Transform::identity();
        for &bad in &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut pm = white(20, 20);
            let gradient = CssGradient {
                angle_deg: 0.0,
                stops: vec![
                    GradientStop {
                        color: RED,
                        pos: bad,
                    },
                    GradientStop {
                        color: BLUE,
                        pos: 1.0,
                    },
                ],
            };
            let f = Fragment::new(
                NodeId(0),
                1.0,
                1.0,
                10.0,
                10.0,
                FragmentContent::Marker(turbo_dom_layout::MarkerKind {
                    id: 1,
                    inline: false,
                }),
            );
            paint_gradient(&mut pm, &f, &BorderRadii::ZERO, &gradient, id);
            assert!(
                is_blank(&pm),
                "non-finite ({bad}) stop position must paint nothing"
            );
        }
    }

    // v0.8.2 raster-cov: `paint_round_border` guards `ring.finish()` against
    // returning `None` — tiny-skia's `PathBuilder::finish()` returns `None`
    // when the collected points reject a bounding rect, which happens as
    // soon as any point is non-finite. `fragment_finite_positive` keeps
    // width / height finite, but `f.x` / `f.y` are not checked (every
    // painter but this one feeds them to tiny-skia primitives that silently
    // reject non-finite inputs; the round-border ring runs through
    // `PathBuilder` so the None branch IS reachable on a non-finite
    // position). Assert the painter no-ops: without the `else { return; }`
    // the `pm.fill_path(&ring, …)` below would be fed a path that was
    // never constructed, so this test pins the guard rather than the
    // branch alone.
    #[test]
    fn paint_round_border_is_a_no_op_on_a_non_finite_position() {
        let id = Transform::identity();
        let side = BorderSide {
            width: 2,
            color: Some(RED),
        };
        let border = BorderEdges {
            top: side,
            right: side,
            bottom: side,
            left: side,
        };
        let radii = BorderRadii::ZERO;
        for &bad in &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for f in [
                Fragment::new(
                    NodeId(0),
                    bad,
                    1.0,
                    10.0,
                    10.0,
                    FragmentContent::Marker(turbo_dom_layout::MarkerKind {
                        id: 1,
                        inline: false,
                    }),
                ),
                Fragment::new(
                    NodeId(0),
                    1.0,
                    bad,
                    10.0,
                    10.0,
                    FragmentContent::Marker(turbo_dom_layout::MarkerKind {
                        id: 1,
                        inline: false,
                    }),
                ),
            ] {
                let mut pm = white(20, 20);
                paint_round_border(&mut pm, &f, &border, &radii, id);
                assert!(
                    is_blank(&pm),
                    "non-finite ({bad}) position {},{} must paint nothing",
                    f.x,
                    f.y
                );
            }
        }
    }

    #[test]
    fn invalid_rule_geometry_never_paints_or_stalls() {
        if !rule_probe_child("invalid_rule_geometry_never_paints_or_stalls") {
            return;
        }
        let styles = [
            ColumnRuleStyle::Solid,
            ColumnRuleStyle::Dotted,
            ColumnRuleStyle::Dashed,
            ColumnRuleStyle::Double,
            ColumnRuleStyle::Groove,
            ColumnRuleStyle::Ridge,
            ColumnRuleStyle::Inset,
            ColumnRuleStyle::Outset,
        ];
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -1.0] {
            for style in styles {
                for (width, height) in [(bad, 8.0), (4.0, bad)] {
                    let f = rule(1.0, 1.0, width, height, style, RED);
                    assert!(is_blank(&drawn(&f, 10, 10)), "{style:?}: {width}x{height}");
                }
            }
            let mut pm = white(10, 10);
            let f = rule(1.0, 1.0, 1.0, bad, ColumnRuleStyle::Dotted, RED);
            paint_dotted_rule(&mut pm, &f, RED, Transform::identity());
            assert!(is_blank(&pm), "direct dotted height {bad}");
        }
    }

    fn assert_stroked_rule_blank(cx: f32, top: f32, height: f32) {
        let mut pm = white(10, 10);
        paint_dotted_rule_stroked(&mut pm, cx, top, height, RED, Transform::identity());
        assert!(is_blank(&pm), "stroked input {cx},{top},{height}");
    }

    #[test]
    fn invalid_stroked_geometry_never_paints_or_stalls() {
        if !rule_probe_child("invalid_stroked_geometry_never_paints_or_stalls") {
            return;
        }
        // An invalid center must reject even a long off-canvas series without
        // walking millions of individually rejected rectangles.
        assert_stroked_rule_blank(f32::INFINITY, 1.0, 1.0e9);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_stroked_rule_blank(bad, 1.0, 8.0);
            assert_stroked_rule_blank(5.0, bad, 8.0);
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -1.0] {
            assert_stroked_rule_blank(5.0, 1.0, bad);
            let f = rule(1.0, 1.0, bad, 8.0, ColumnRuleStyle::Dotted, RED);
            let mut pm = white(10, 10);
            paint_dotted_rule(&mut pm, &f, RED, Transform::identity());
            assert!(is_blank(&pm), "invalid declared dotted width {bad}");
        }
    }

    #[test]
    fn short_subpixel_dots_survive_large_origin_localization() {
        if !rule_probe_child("short_subpixel_dots_survive_large_origin_localization") {
            return;
        }
        let mut expected = white(10, 10);
        paint_dotted_rule_stroked(&mut expected, 5.0, 0.0, 0.3, RED, Transform::identity());
        assert!(!is_blank(&expected), "the short cap must remain visible");
        let mut actual = white(10, 10);
        paint_dotted_rule_stroked(
            &mut actual,
            5.0,
            1.0e9,
            0.3,
            RED,
            Transform::from_translate(0.0, -1.0e9),
        );
        assert_eq!(actual.data(), expected.data());
    }
}

pub(crate) fn window_pixels_with_stats(
    galley: &Fragment,
    canvas: (u32, u32),
    bounds: crate::DevicePixelRect,
    bg: Rgba,
    images: &impl PaintInput,
    scale: f64,
    masks: &[crate::ScreenshotMask],
) -> Result<(Vec<u8>, crate::raster_target::WindowAllocations), String> {
    let capture = tiny_skia::IntRect::from_xywh(
        bounds.x as i32,
        bounds.y as i32,
        bounds.width,
        bounds.height,
    )
    .unwrap();
    let mut target =
        crate::raster_target::WindowTarget::new(canvas.0, canvas.1, capture, 256 * 1024 * 1024)?;
    images.painted_canvas(canvas.0, canvas.1);
    let color = tiny_skia::Color::from_rgba8(bg.r, bg.g, bg.b, bg.a)
        .premultiply()
        .to_color_u8();
    for pixel in target.data_mut().as_chunks_mut::<4>().0 {
        pixel.copy_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
    }
    SCALED.with(|memo| memo.borrow_mut().take());
    paint_fragment(
        &mut target,
        galley,
        images,
        Transform::from_scale(scale as f32, scale as f32),
    );
    crate::masks::paint_png(&mut target, masks, scale as f32);
    let stats = target.allocations();
    Ok((target.finish()?, stats))
}
#[cfg(test)]
pub(crate) fn window_pixels_for_test(
    galley: &Fragment,
    canvas: (u32, u32),
    bounds: crate::DevicePixelRect,
    bg: Rgba,
    images: &impl PaintInput,
    scale: f64,
    masks: &[crate::ScreenshotMask],
) -> Result<Vec<u8>, String> {
    window_pixels_with_stats(galley, canvas, bounds, bg, images, scale, masks)
        .map(|result| result.0)
}

#[cfg(test)]
pub(crate) use window_pixels_with_stats as window_pixels_with_stats_for_test;

#[cfg(test)]
mod region_shadow_halo_tests {
    use super::*;
    use crate::raster_target::WindowTarget;
    fn extract(p: &Pixmap, area: IntRect) -> Vec<u8> {
        let mut bytes = Vec::new();
        for y in area.top()..area.bottom() {
            let from = (y as usize * p.width() as usize + area.left() as usize) * 4;
            bytes.extend_from_slice(&p.data()[from..from + area.width() as usize * 4]);
        }
        bytes
    }
    #[test]
    fn sparse_shadow_keeps_original_whole_tiled_clamp_and_halo() {
        for (x, y) in [(18.5, 15.25), (-10.5, -9.25)] {
            let s = Silhouette {
                x,
                y,
                width: 51.25,
                height: 43.75,
                radii: BorderRadii::uniform(17.),
                color: Rgba {
                    r: 93,
                    g: 71,
                    b: 209,
                    a: 197,
                },
            };
            for transform in [
                Transform::identity(),
                Transform::from_rotate_at(17., 40., 40.),
            ] {
                for (tile, max) in [(7, 1), (2048, 8192)] {
                    let mut reference = Pixmap::new(120, 100).unwrap();
                    blurred_shadow(&mut reference, &s, 9., transform, tile, max);
                    for area in [
                        IntRect::from_xywh(10, 11, 17, 19).unwrap(),
                        IntRect::from_xywh(39, 40, 12, 8).unwrap(),
                    ] {
                        let mut target =
                            WindowTarget::new(120, 100, area, 4 * 1024 * 1024).unwrap();
                        blurred_shadow(&mut target, &s, 9., transform, tile, max);
                        assert_eq!(
                            target.finish().unwrap(),
                            extract(&reference, area),
                            "{x}/{y}/{transform:?}/{tile}/{area:?}"
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn insufficient_shadow_halo_changes_real_pixels() {
        let s = Silhouette {
            x: 18.,
            y: 15.,
            width: 51.,
            height: 43.,
            radii: BorderRadii::uniform(17.),
            color: Rgba {
                r: 93,
                g: 71,
                b: 209,
                a: 197,
            },
        };
        let area = IntRect::from_xywh(18, 15, 10, 10).unwrap();
        let mut full = Pixmap::new(120, 100).unwrap();
        blurred_shadow(&mut full, &s, 9., Transform::identity(), 2048, 8192);
        let mut target = WindowTarget::new(120, 100, area, 4 * 1024 * 1024).unwrap();
        // Original single scratch is 69x61 at (9,6). An apron of zero wrongly
        // clamp-extends each demanded row before three vertical blur passes.
        paint_windowed_shadow(
            &mut target,
            &s,
            5,
            Transform::identity(),
            (9, 6, 9, 0),
            (0, 0, 69, 61),
            (0, 0, 69, 61),
        );
        assert_ne!(target.finish().unwrap(), extract(&full, area));
    }
}

#[cfg(test)]
#[path = "paint_region_coverage_tests.rs"]
mod region_coverage_tests;

#[cfg(test)]
mod scheduled_polygon_contracts {
    use super::*;
    use crate::shadow_layers::PaintContext;
    use turbo_dom_layout::NodeId;

    fn polygon(value: &str) -> turbo_dom_layout::layout::value::PolygonSpec {
        fn find(
            nodes: &[turbo_dom_layout::StyledNode],
        ) -> Option<turbo_dom_layout::layout::value::PolygonSpec> {
            for node in nodes {
                if let turbo_dom_layout::StyledNode::Element(element) = node {
                    let style = element
                        .style
                        .clone()
                        .with_native_clip_context_from(&element.style, 1.0);
                    if let Some(spec) = turbo_dom_layout::layout::value::polygon_spec(&style) {
                        return Some(spec);
                    }
                    if let Some(spec) = find(&element.children) {
                        return Some(spec);
                    }
                }
            }
            None
        }
        let tree =
            turbo_dom_layout::parse_html_tree(&format!("<div style='clip-path:{value}'></div>"));
        let styled = turbo_dom_layout::style_html_tree(
            &tree,
            "",
            10.0,
            &turbo_dom_layout::HtmlOptions::default(),
        );
        find(&styled).unwrap()
    }

    #[test]
    fn promoted_polygon_uses_mask_and_invalid_polygon_paints_nothing() {
        let plain = |id| {
            Fragment::new(
                NodeId(id),
                0.0,
                0.0,
                10.0,
                10.0,
                FragmentContent::Box {
                    background: Some(Rgba::BLACK),
                    border: BorderEdges::default(),
                    border_radius: BorderRadii::ZERO,
                    shadow: None,
                    gradient: None,
                    transform: None,
                },
            )
        };
        let mut ancestor = plain(1);
        ancestor.clip = Some(ClipRect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
            radii: BorderRadii::ZERO,
        });
        let child = plain(2);
        let images = DecodedAssets::default();
        let layers = crate::shadow_layers::ShadowLayers::default();
        let mut polygons = crate::shadow_layers::PolygonStyles::from([(
            NodeId(1),
            polygon("polygon(0 0,10px 0,0 10px)"),
        )]);
        let mut node = PaintNode::new(&child);
        node.clips.push(&ancestor);
        let paint = |polygons: &crate::shadow_layers::PolygonStyles| {
            let mut pm = Pixmap::new(10, 10).unwrap();
            paint_scheduled(
                &mut pm,
                &node,
                &PaintContext {
                    images: &images,
                    layers: &layers,
                    polygons: Some(polygons),
                },
                Transform::identity(),
                0,
            );
            pm
        };
        let valid = paint(&polygons);
        assert_eq!(valid.pixel(1, 1).unwrap().alpha(), 255);
        assert_eq!(valid.pixel(8, 8).unwrap().alpha(), 0);
        polygons.insert(NodeId(1), polygon("path(\"M0 0 M2 2 L8 2 L2 8 Z\")"));
        let isolated_move = paint(&polygons);
        assert_eq!(isolated_move.pixel(3, 3).unwrap().alpha(), 255);
        assert_eq!(isolated_move.pixel(0, 0).unwrap().alpha(), 0);
        assert_eq!(isolated_move.pixel(8, 8).unwrap().alpha(), 0);
        polygons.insert(
            NodeId(1),
            turbo_dom_layout::layout::value::PolygonSpec::unavailable(),
        );
        assert!(paint(&polygons).data().iter().all(|byte| *byte == 0));
        polygons.insert(NodeId(1), polygon("polygon(0 0,0 0,0 0)"));
        assert!(paint(&polygons).data().iter().all(|byte| *byte == 0));
        // Move-only contours enclose nothing, even with nonempty combined bounds.
        polygons.insert(NodeId(1), polygon("path(\"M0 0 M2 2\")"));
        assert!(paint(&polygons).data().iter().all(|byte| *byte == 0));
    }
}

#[cfg(test)]
mod png11_solid_precision_contracts {
    use super::*;

    fn composited(paint: &Paint<'_>, background: [u8; 3]) -> [u8; 4] {
        let mut pixels = Pixmap::new(1, 1).unwrap();
        pixels.fill(tiny_skia::Color::from_rgba8(
            background[0],
            background[1],
            background[2],
            255,
        ));
        pixels.fill_rect(
            tiny_skia::Rect::from_xywh(0.0, 0.0, 1.0, 1.0).unwrap(),
            paint,
            Transform::identity(),
            None,
        );
        let pixel = pixels.pixel(0, 0).unwrap();
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
    }

    #[test]
    fn endpoint_alpha_keeps_automatic_pipeline_and_exact_pixels() {
        // Endpoint paints need no precision override; partial alpha does.
        for (alpha, high_precision, pixel) in [
            (0, false, [71, 29, 143, 255]),
            (1, true, [71, 29, 143, 255]),
            (128, true, [62, 65, 170, 255]),
            (254, true, [53, 101, 197, 255]),
            (255, false, [53, 101, 197, 255]),
        ] {
            let paint = solid(Rgba::new(53, 101, 197, alpha));
            assert_eq!(
                paint.force_hq_pipeline, high_precision,
                "alpha {alpha}: preserve automatic endpoint selection"
            );
            assert_eq!(paint.blend_mode, tiny_skia::BlendMode::SourceOver);
            assert!(paint.anti_alias);
            assert_eq!(composited(&paint, [71, 29, 143]), pixel, "alpha {alpha}");
        }
    }

    #[test]
    fn partial_alpha_uses_one_precise_source_over_rounding() {
        let paint = solid(Rgba::new(1, 1, 1, 128));
        // Round((1*128 + 2*127)/255) = 1 for every RGB channel.
        assert_eq!(composited(&paint, [2, 2, 2]), [1, 1, 1, 255]);
        // This negative control exercises the backend's integer fast path.
        let mut automatic = paint;
        automatic.force_hq_pipeline = false;
        assert_eq!(composited(&automatic, [2, 2, 2]), [2, 2, 2, 255]);
    }
}

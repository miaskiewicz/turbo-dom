//! Complete immutable-scene comparison; caller mutation hints never prune this walk.
use crate::retained::{
    FullRepaintReason as Reason, PreparedScene, RenderError, RenderWorkStats, RetainedRenderConfig,
};
use crate::{DevicePixelRect, Fragment, FragmentContent};

pub(crate) enum Damage {
    Full(Reason),
    Rects(Vec<DevicePixelRect>),
}

pub(crate) fn items(
    scene: &PreparedScene,
    config: RetainedRenderConfig,
) -> Result<Vec<&Fragment>, RenderError> {
    let mut bytes = admit_images(scene, config.max_resource_bytes)?;
    admit_polygons(scene, &mut bytes, config.max_resource_bytes)?;
    let mut fonts = std::collections::HashSet::new();
    let mut output = Vec::new();
    let mut stack = vec![(scene.scene.snapshot.galley(), 0usize)];
    while let Some((fragment, depth)) = stack.pop() {
        admit_structure(fragment, depth, output.len(), config.max_scene_items)?;
        output
            .try_reserve(1)
            .map_err(|_| RenderError::BudgetExceeded)?;
        stack
            .try_reserve(fragment.children.len())
            .map_err(|_| RenderError::BudgetExceeded)?;
        add_payload(
            &mut bytes,
            std::mem::size_of::<Fragment>(),
            config.max_resource_bytes,
        )?;
        admit_content(
            &fragment.content,
            &mut fonts,
            &mut bytes,
            config.max_resource_bytes,
        )?;
        output.push(fragment);
        stack.extend(fragment.children.iter().rev().map(|f| (f, depth + 1)));
    }
    Ok(output)
}

fn admit_polygons(
    scene: &PreparedScene,
    bytes: &mut usize,
    limit: usize,
) -> Result<(), RenderError> {
    if let Some(metadata) = scene.scene.snapshot.paint_metadata() {
        for polygon in metadata.polygon_styles().values() {
            let payload = polygon
                .point_count()
                .checked_mul(std::mem::size_of::<
                    [turbo_dom_layout::layout::value::LengthPct; 2],
                >())
                .ok_or(RenderError::BudgetExceeded)?;
            add_payload(bytes, payload, limit)?;
            let contours = polygon
                .contour_count()
                .checked_mul(std::mem::size_of::<usize>())
                .ok_or(RenderError::BudgetExceeded)?;
            add_payload(bytes, contours, limit)?;
            let curves = polygon
                .curve_slot_count()
                .checked_mul(std::mem::size_of::<Option<[[f32; 2]; 2]>>())
                .ok_or(RenderError::BudgetExceeded)?;
            add_payload(bytes, curves, limit)?;
        }
    }
    Ok(())
}

fn admit_structure(
    f: &Fragment,
    depth: usize,
    seen: usize,
    limit: usize,
) -> Result<(), RenderError> {
    if seen >= limit || depth >= 256 || f.children.len() > limit - seen - 1 {
        return Err(RenderError::BudgetExceeded);
    }
    Ok(())
}

pub(crate) fn compare(
    old: &PreparedScene,
    previous: &[&Fragment],
    next: &PreparedScene,
    new: &[&Fragment],
    stats: &mut RenderWorkStats,
) -> Result<Damage, RenderError> {
    stats.examined_items = (previous.len() + new.len()) as u64;
    let old_polygons = old
        .scene
        .snapshot
        .paint_metadata()
        .map(turbo_dom_layout::layout_snapshot::SnapshotPaintMetadata::polygon_styles);
    let new_polygons = next
        .scene
        .snapshot
        .paint_metadata()
        .map(turbo_dom_layout::layout_snapshot::SnapshotPaintMetadata::polygon_styles);
    if !images_equal(old, next) || old.layers != next.layers || old_polygons != new_polygons {
        return Ok(Damage::Full(Reason::ResourcesChanged));
    }
    if !same_topology(previous, new) {
        return Ok(Damage::Full(Reason::TopologyChanged));
    }
    if previous.iter().zip(new).all(|(a, b)| same_item(a, b)) {
        return Ok(Damage::Rects(Vec::new()));
    }
    if let Some(reason) = context_fallback(old, previous, next, new) {
        return Ok(Damage::Full(reason));
    }
    changed_bounds(previous, new, next)
}
fn same_topology(a: &[&Fragment], b: &[&Fragment]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.children.len() == b.children.len())
}
fn context_fallback(
    old: &PreparedScene,
    previous: &[&Fragment],
    next: &PreparedScene,
    new: &[&Fragment],
) -> Option<Reason> {
    if !effects_known(old) || !effects_known(next) {
        return Some(Reason::UnknownEffects);
    }
    if previous.iter().chain(new).any(|f| complex_context(f)) {
        return Some(Reason::ContextChanged);
    }
    None
}
fn changed_bounds(
    previous: &[&Fragment],
    new: &[&Fragment],
    scene: &PreparedScene,
) -> Result<Damage, RenderError> {
    let mut rects = Vec::new();
    rects
        .try_reserve_exact(previous.len() * 2)
        .map_err(|_| RenderError::BudgetExceeded)?;
    for (a, b) in previous.iter().zip(new) {
        if same_item(a, b) {
            continue;
        }
        if context_key(a) != context_key(b) {
            return Ok(Damage::Full(Reason::ContextChanged));
        }
        for f in [*a, *b] {
            let Ok(bounds) = local_bounds(f, scene) else {
                return Ok(Damage::Full(Reason::UnboundedContent));
            };
            if let Some(bounds) = bounds {
                rects.push(bounds);
            }
        }
    }
    Ok(Damage::Rects(rects))
}
fn context_key(f: &Fragment) -> (Option<i32>, bool, bool) {
    (f.z_index, f.is_positioned, f.establishes_stacking_context)
}
fn admit_images(scene: &PreparedScene, limit: usize) -> Result<usize, RenderError> {
    let mut bytes = 0usize;
    for image in scene.scene.resources.images.values() {
        bytes = bytes
            .checked_add(image.rgba.len())
            .ok_or(RenderError::BudgetExceeded)?;
    }
    for layers in scene.layers.values() {
        bytes = bytes
            .checked_add(std::mem::size_of_val(layers.as_slice()))
            .ok_or(RenderError::BudgetExceeded)?;
    }
    if bytes > limit {
        return Err(RenderError::BudgetExceeded);
    }
    Ok(bytes)
}
fn admit_font(
    content: &FragmentContent,
    fonts: &mut std::collections::HashSet<(usize, usize)>,
    bytes: &mut usize,
    limit: usize,
) -> Result<(), RenderError> {
    let FragmentContent::TextLine { face, .. } = content else {
        return Ok(());
    };
    let key = (face.data().as_ptr() as usize, face.data().len());
    fonts
        .try_reserve(1)
        .map_err(|_| RenderError::BudgetExceeded)?;
    if fonts.insert(key) {
        *bytes = bytes
            .checked_add(key.1)
            .ok_or(RenderError::BudgetExceeded)?;
    }
    if *bytes > limit {
        return Err(RenderError::BudgetExceeded);
    }
    Ok(())
}

fn add_payload(bytes: &mut usize, amount: usize, limit: usize) -> Result<(), RenderError> {
    *bytes = bytes
        .checked_add(amount)
        .ok_or(RenderError::BudgetExceeded)?;
    if *bytes > limit {
        return Err(RenderError::BudgetExceeded);
    }
    Ok(())
}
fn admit_content(
    mut content: &FragmentContent,
    fonts: &mut std::collections::HashSet<(usize, usize)>,
    bytes: &mut usize,
    limit: usize,
) -> Result<(), RenderError> {
    let mut depth = 0;
    while let FragmentContent::Tiles(tile) = content {
        depth += 1;
        if depth >= 256 {
            return Err(RenderError::BudgetExceeded);
        }
        add_payload(bytes, std::mem::size_of::<FragmentContent>(), limit)?;
        content = &tile.tile;
    }
    add_payload(bytes, content_bytes(content)?, limit)?;
    admit_font(content, fonts, bytes, limit)
}
fn content_bytes(content: &FragmentContent) -> Result<usize, RenderError> {
    match content {
        FragmentContent::Box { gradient, .. } => Ok(gradient
            .as_ref()
            .map_or(0, |g| std::mem::size_of_val(g.stops.as_slice()))),
        FragmentContent::TextLine { glyphs, text, .. } => std::mem::size_of_val(glyphs.as_slice())
            .checked_add(text.len())
            .ok_or(RenderError::BudgetExceeded),
        FragmentContent::Image(image) => Ok(image.name.len()),
        FragmentContent::ColumnRule { .. } | FragmentContent::Marker(_) => Ok(0),
        FragmentContent::Tiles(_) => {
            unreachable!("admit_content unwraps bounded tile chains before measuring the leaf")
        }
    }
}

fn effects_known(scene: &PreparedScene) -> bool {
    scene.scene.snapshot.paint_metadata().is_some_and(
        turbo_dom_layout::layout_snapshot::SnapshotPaintMetadata::supports_component_paint,
    )
}
fn complex_context(f: &Fragment) -> bool {
    f.opacity != 1.0
        || f.clip.is_some()
        || f.overflow_clip.is_some()
        || matches!(
            f.content,
            FragmentContent::Box {
                transform: Some(_),
                ..
            }
        )
}
fn images_equal(a: &PreparedScene, b: &PreparedScene) -> bool {
    let a = &a.scene.resources.images;
    let b = &b.scene.resources.images;
    a.len() == b.len()
        && a.iter().all(|(key, a)| {
            b.get(key).is_some_and(|b| {
                a.width == b.width
                    && a.height == b.height
                    && a.placeholder == b.placeholder
                    && a.rgba == b.rgba
            })
        })
}
fn same_item(a: &Fragment, b: &Fragment) -> bool {
    (a.node_id, a.x, a.y, a.width, a.height) == (b.node_id, b.x, b.y, b.width, b.height)
        && (context_key(a), a.clip, a.overflow_clip, a.opacity)
            == (context_key(b), b.clip, b.overflow_clip, b.opacity)
        && same_content(&a.content, &b.content)
}

fn same_content(a: &FragmentContent, b: &FragmentContent) -> bool {
    match (a, b) {
        (
            FragmentContent::Box {
                background: a,
                border: ab,
                border_radius: ar,
                shadow: as_,
                gradient: ag,
                transform: at,
            },
            FragmentContent::Box {
                background: b,
                border: bb,
                border_radius: br,
                shadow: bs,
                gradient: bg,
                transform: bt,
            },
        ) => (a, ab, ar, as_, ag, at) == (b, bb, br, bs, bg, bt),
        (
            FragmentContent::TextLine {
                glyphs: a,
                face: af,
                font_size: asz,
                color: ac,
                vertical: av,
                upright: au,
                ..
            },
            FragmentContent::TextLine {
                glyphs: b,
                face: bf,
                font_size: bsz,
                color: bc,
                vertical: bv,
                upright: bu,
                ..
            },
        ) => {
            (a, asz, ac, av, au, af.index(), af.data())
                == (b, bsz, bc, bv, bu, bf.index(), bf.data())
        }
        (FragmentContent::Image(a), FragmentContent::Image(b)) => a == b,
        (
            FragmentContent::ColumnRule {
                style: a,
                color: ac,
            },
            FragmentContent::ColumnRule {
                style: b,
                color: bc,
            },
        ) => (a, ac) == (b, bc),
        (FragmentContent::Marker(_), FragmentContent::Marker(_)) => true,
        (FragmentContent::Tiles(a), FragmentContent::Tiles(b)) => {
            (a.x, a.y, a.tile_width, a.tile_height, a.step_x, a.step_y)
                == (b.x, b.y, b.tile_width, b.tile_height, b.step_x, b.step_y)
                && same_content(&a.tile, &b.tile)
        }
        _ => false,
    }
}

// Only bounded box/image paint can seed local damage. Changed glyph ink and
// repeating/column-rule content require full replay until exact ink bounds exist.
fn local_bounds(f: &Fragment, scene: &PreparedScene) -> Result<Option<DevicePixelRect>, ()> {
    if !matches!(
        f.content,
        FragmentContent::Box { .. } | FragmentContent::Image(_)
    ) {
        return Err(());
    }
    if ![f.x, f.y, f.width, f.height].iter().all(|v| v.is_finite()) {
        return Err(());
    }
    let mut bounds = (f.x, f.y, f.x + f.width.max(0.0), f.y + f.height.max(0.0));
    let shadows = crate::shadow_layers::for_fragment(f, Some(&scene.layers));
    if let Some((x, y, w, h)) = crate::shadow_layers::outer_bounds(f, shadows) {
        bounds = (
            bounds.0.min(x),
            bounds.1.min(y),
            bounds.2.max(x + w),
            bounds.3.max(y + h),
        );
    }
    let scale = scene.canvas.scale;
    let canvas = scene.canvas.pixel_size().map_err(|_| ())?;
    // Two device pixels cover primitive edge antialiasing and image sampling.
    let edges = [
        f64::from(bounds.0) * scale - 2.0,
        f64::from(bounds.1) * scale - 2.0,
        f64::from(bounds.2) * scale + 2.0,
        f64::from(bounds.3) * scale + 2.0,
    ];
    if !edges.iter().all(|v| v.is_finite()) {
        return Err(());
    }
    let (left, top) = (
        edges[0].floor().clamp(0.0, f64::from(canvas.0)) as u32,
        edges[1].floor().clamp(0.0, f64::from(canvas.1)) as u32,
    );
    let (right, bottom) = (
        edges[2].ceil().clamp(0.0, f64::from(canvas.0)) as u32,
        edges[3].ceil().clamp(0.0, f64::from(canvas.1)) as u32,
    );
    Ok((right > left && bottom > top).then_some(DevicePixelRect {
        x: left,
        y: top,
        width: right.saturating_sub(left),
        height: bottom.saturating_sub(top),
    }))
}

pub(crate) fn tiles(
    rects: &[DevicePixelRect],
    canvas: (u32, u32),
    size: u32,
) -> Result<Vec<DevicePixelRect>, RenderError> {
    let (cols, rows) = (canvas.0.div_ceil(size), canvas.1.div_ceil(size));
    let count = cols as usize * rows as usize;
    let mut dirty = Vec::new();
    dirty
        .try_reserve_exact(count)
        .map_err(|_| RenderError::BudgetExceeded)?;
    dirty.resize(count, false);
    for rect in rects {
        for y in rect.y / size..(rect.y + rect.height).div_ceil(size) {
            for x in rect.x / size..(rect.x + rect.width).div_ceil(size) {
                dirty[(y * cols + x) as usize] = true;
            }
        }
    }
    let mut output = Vec::new();
    output
        .try_reserve_exact(count)
        .map_err(|_| RenderError::BudgetExceeded)?;
    for (i, dirty) in dirty.into_iter().enumerate() {
        if dirty {
            let (x, y) = (i as u32 % cols * size, i as u32 / cols * size);
            output.push(DevicePixelRect {
                x,
                y,
                width: size.min(canvas.0 - x),
                height: size.min(canvas.1 - y),
            });
        }
    }
    Ok(output)
}

#[cfg(test)]
#[path = "retained_damage_tests.rs"]
mod tests;

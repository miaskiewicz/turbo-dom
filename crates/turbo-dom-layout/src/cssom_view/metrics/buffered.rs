//! Geometry from an admitted immutable snapshot into caller-owned space.
use super::{ClientMetrics, OffsetSize};
use crate::layout_snapshot::{
    GeometryKind, LayoutSnapshot, Rect, SnapshotError, SnapshotFragment, SnapshotSource, SourceId,
    SourceKind, UsedBoxMetrics,
};

/// The same native-coordinate values as `ElementGeometry`, without owned rects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElementGeometrySummary {
    pub bounds: Rect,
    pub client: ClientMetrics,
    pub offset: OffsetSize,
    pub rect_count: usize,
}

/// No error owns an allocated message or clones snapshot provenance.
#[derive(Debug, PartialEq)]
pub enum GeometryReadError<'a> {
    MissingSource,
    NotElement,
    UnsupportedSvg,
    UnsupportedInline(&'a SnapshotError),
    MissingBorderFragments,
    MissingUsedBox,
    InvalidMetric,
    BufferTooSmall { required: usize },
}

/// Read genuine border geometry without allocating or resolving live layout.
///
/// The snapshot and source must come from the host's same admitted view. Values
/// precede host zoom, viewport-client and scroll adjustments. Unsupported plain
/// inline provenance stays an error for the host's existing fallback.
///
/// On success only `rects[..summary.rect_count]` is written. On any error the
/// entire buffer stays unchanged. `BufferTooSmall` gives the exact required size;
/// this query never grows a buffer, fills a cache or formats an error.
pub fn element_geometry_into<'a>(
    snapshot: &'a LayoutSnapshot,
    id: SourceId,
    rects: &mut [Rect],
) -> Result<ElementGeometrySummary, GeometryReadError<'a>> {
    let source = geometry_source(snapshot, id)?;
    if source.excluded_from_layout {
        return Ok(empty_summary());
    }
    if snapshot.unsupported_svg_source_geometry(id) {
        return Err(GeometryReadError::UnsupportedSvg);
    }
    if let Some(error) = snapshot.unsupported_inline_geometry(id) {
        return Err(GeometryReadError::UnsupportedInline(error));
    }
    let boxes = source
        .fragment_indices
        .iter()
        .map(|&index| &snapshot.fragments()[index])
        .filter(|fragment| fragment.kind == GeometryKind::BorderBox);
    let first = boxes
        .clone()
        .next()
        .ok_or(GeometryReadError::MissingBorderFragments)?;
    let mut summary = summarize(first, boxes.clone())?;
    summary.rect_count = boxes.clone().count();
    if rects.len() < summary.rect_count {
        return Err(GeometryReadError::BufferTooSmall {
            required: summary.rect_count,
        });
    }
    for (out, fragment) in rects.iter_mut().zip(boxes) {
        *out = fragment.transformed_bounds;
    }
    Ok(summary)
}

fn geometry_source(
    snapshot: &LayoutSnapshot,
    id: SourceId,
) -> Result<&SnapshotSource, GeometryReadError<'_>> {
    let source = snapshot
        .source(id)
        .ok_or(GeometryReadError::MissingSource)?;
    if source.kind != SourceKind::Element {
        return Err(GeometryReadError::NotElement);
    }
    Ok(source)
}

fn summarize<'a>(
    first: &'a SnapshotFragment,
    boxes: impl Iterator<Item = &'a SnapshotFragment> + Clone,
) -> Result<ElementGeometrySummary, GeometryReadError<'a>> {
    let used = first.used_box.ok_or(GeometryReadError::MissingUsedBox)?;
    let bounds = fragment_bounds(
        first.transformed_bounds,
        boxes.clone().map(|fragment| fragment.transformed_bounds),
        false,
    );
    let (client, offset) = if used.inline_fragment {
        let local = fragment_bounds(first.rect, boxes.map(|fragment| fragment.rect), true);
        (
            zero_client(),
            OffsetSize {
                width: metric(local.width)?,
                height: metric(local.height)?,
            },
        )
    } else {
        block_metrics(first, used)?
    };
    Ok(ElementGeometrySummary {
        bounds,
        client,
        offset,
        rect_count: 0,
    })
}

fn block_metrics(
    first: &SnapshotFragment,
    used: UsedBoxMetrics,
) -> Result<(ClientMetrics, OffsetSize), GeometryReadError<'_>> {
    let padding = used.padding_rect(first.rect);
    Ok((
        ClientMetrics {
            left: metric(used.border.left)?,
            top: metric(used.border.top)?,
            width: metric(padding.width)?,
            height: metric(padding.height)?,
        },
        OffsetSize {
            width: metric(first.rect.width)?,
            height: metric(first.rect.height)?,
        },
    ))
}

// Inline offsets keep zero-width lines; bounding rects need both dimensions.
fn fragment_bounds(first: Rect, rects: impl Iterator<Item = Rect>, inline: bool) -> Rect {
    let mut visible = rects.filter(|rect| {
        if inline {
            rect.width != 0.0 || rect.height != 0.0
        } else {
            rect.width != 0.0 && rect.height != 0.0
        }
    });
    let Some(initial) = visible.next() else {
        return first;
    };
    let mut left = initial.x;
    let mut top = initial.y;
    let mut right = initial.x + initial.width;
    let mut bottom = initial.y + initial.height;
    for rect in visible {
        left = left.min(rect.x);
        top = top.min(rect.y);
        right = right.max(rect.x + rect.width);
        bottom = bottom.max(rect.y + rect.height);
    }
    Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

fn metric<'a>(value: f32) -> Result<i32, GeometryReadError<'a>> {
    if !value.is_finite() || value < 0.0 || f64::from(value) > f64::from(i32::MAX) {
        return Err(GeometryReadError::InvalidMetric);
    }
    Ok(value.round() as i32)
}

fn zero_client() -> ClientMetrics {
    ClientMetrics {
        left: 0,
        top: 0,
        width: 0,
        height: 0,
    }
}

fn empty_summary() -> ElementGeometrySummary {
    ElementGeometrySummary {
        bounds: Rect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        },
        client: zero_client(),
        offset: OffsetSize {
            width: 0,
            height: 0,
        },
        rect_count: 0,
    }
}

#[cfg(test)]
mod tests;

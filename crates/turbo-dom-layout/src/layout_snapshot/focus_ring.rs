//! `:focus-visible` focus-ring geometry for a caller-owned source identity
//! (miaskiewicz/turbo-dom#670). CSS UI 4 §5: the outline paints outside the
//! border edge at [`outline-offset`], with its own [`outline-width`]. A ring's
//! outer rectangle is therefore the source's border-box grown by `offset +
//! width` on each side.
//!
//! This probe is additive and read at query time: each identity's outline
//! longhands are captured during `capture_styled_with_plan` and the border-box
//! is looked up on the finished galley in [`LayoutSnapshot::focus_ring_geometry`].
//! `outline-style: auto` is rejected (Chrome paints a UA-styled ring whose
//! geometry is not CSS-observable); the eight paintable styles
//! (`solid`/`dashed`/`dotted`/`double`/`groove`/`ridge`/`inset`/`outset`) are
//! admitted and a source without a border-box fragment yields `None`.

use super::geometry::Rect;
use super::sources::BuildSources;
use super::{GeometryKind, SourceId};
use crate::layout::value::{parse_color, parse_px, Rgba, DEFAULT_FONT_SIZE};
use crate::{ComputedStyle, StyledElement, StyledNode};
use std::collections::BTreeMap;

/// The admitted `<line-style>` values for an outline (CSS Backgrounds and Borders 3,
/// §5.3). `none`/`hidden`/`auto` do not produce a geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BorderStyle {
    Solid,
    Dashed,
    Dotted,
    Double,
    Groove,
    Ridge,
    Inset,
    Outset,
}

/// A focus-ring rectangle and the outline longhands it was expanded from.
#[derive(Debug, Clone, PartialEq)]
pub struct FocusRingGeometry {
    /// The source's border-box grown by `offset + width` on each side.
    pub bounds: Rect,
    pub offset: f32,
    pub width: f32,
    /// `#rrggbbaa`, lowercase; `currentcolor` resolves to the element's own `color`.
    pub color_hex: String,
    pub style: BorderStyle,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct OutlineInfo {
    offset: f32,
    width: f32,
    color: Rgba,
    style: BorderStyle,
}

fn parse_border_style(value: &str) -> Option<BorderStyle> {
    let token = value.trim();
    if token.eq_ignore_ascii_case("solid") {
        Some(BorderStyle::Solid)
    } else if token.eq_ignore_ascii_case("dashed") {
        Some(BorderStyle::Dashed)
    } else if token.eq_ignore_ascii_case("dotted") {
        Some(BorderStyle::Dotted)
    } else if token.eq_ignore_ascii_case("double") {
        Some(BorderStyle::Double)
    } else if token.eq_ignore_ascii_case("groove") {
        Some(BorderStyle::Groove)
    } else if token.eq_ignore_ascii_case("ridge") {
        Some(BorderStyle::Ridge)
    } else if token.eq_ignore_ascii_case("inset") {
        Some(BorderStyle::Inset)
    } else if token.eq_ignore_ascii_case("outset") {
        Some(BorderStyle::Outset)
    } else {
        None
    }
}

fn outline_width_px(value: &str, font_px: f32) -> f32 {
    let token = value.trim();
    if token.eq_ignore_ascii_case("thin") {
        1.0
    } else if token.eq_ignore_ascii_case("medium") {
        3.0
    } else if token.eq_ignore_ascii_case("thick") {
        5.0
    } else {
        parse_px(token, font_px).unwrap_or(0.0)
    }
}

fn element_outline(element: &StyledElement) -> Option<OutlineInfo> {
    let style = &element.style;
    let longhands = outline_longhands(style);
    let border_style = parse_border_style(&longhands.style)?;
    let font_px = font_size_or_default(style);
    let width = outline_width_px(&longhands.width, font_px);
    let offset = style
        .get("outline-offset")
        .and_then(|value| parse_px(value, font_px))
        .unwrap_or(0.0);
    let color = resolve_outline_color(&longhands.color, style);
    Some(OutlineInfo {
        offset,
        width,
        color,
        style: border_style,
    })
}

struct OutlineLonghands {
    style: String,
    width: String,
    color: String,
}

impl Default for OutlineLonghands {
    fn default() -> Self {
        Self {
            style: "none".into(),
            width: "medium".into(),
            color: "currentcolor".into(),
        }
    }
}

/// Read outline-* longhands, expanding the [`outline`] shorthand when the layout
/// cascade kept it unexpanded (`outline-*` aren't in its initials map, so an
/// inline-style shorthand stays under its own key).
fn outline_longhands(style: &ComputedStyle) -> OutlineLonghands {
    let mut out = OutlineLonghands::default();
    let mut any_longhand = false;
    if let Some(value) = style.get("outline-style") {
        out.style = value.into();
        any_longhand = true;
    }
    if let Some(value) = style.get("outline-width") {
        out.width = value.into();
        any_longhand = true;
    }
    if let Some(value) = style.get("outline-color") {
        out.color = value.into();
        any_longhand = true;
    }
    if any_longhand {
        return out;
    }
    let Some(shorthand) = style.get("outline") else {
        return out;
    };
    let Some(longhands) = turbo_dom::rtdom::css_shorthand::expand("outline", shorthand) else {
        return out;
    };
    for longhand in longhands {
        match longhand.name {
            "outline-style" => out.style = longhand.value,
            "outline-width" => out.width = longhand.value,
            "outline-color" => out.color = longhand.value,
            _ => {}
        }
    }
    out
}

fn resolve_outline_color(value: &str, style: &ComputedStyle) -> Rgba {
    if value.trim().eq_ignore_ascii_case("currentcolor") {
        let own = style.get("color").unwrap_or("rgb(0, 0, 0)");
        return parse_color(own).unwrap_or(Rgba::BLACK);
    }
    parse_color(value).unwrap_or(Rgba::BLACK)
}

fn font_size_or_default(style: &ComputedStyle) -> f32 {
    // Outline longhands take lengths; `em`/`rem`/keywords resolve against the
    // element's own font-size. A styled element without a computed `font-size`
    // falls back to Chrome's 16 px initial (CSS Values 4 §6.1.1).
    style
        .get("font-size")
        .and_then(|value| parse_px(value, DEFAULT_FONT_SIZE))
        .unwrap_or(DEFAULT_FONT_SIZE)
}

fn visit(node: &StyledNode, build: &BuildSources, out: &mut BTreeMap<SourceId, OutlineInfo>) {
    let StyledNode::Element(element) = node else {
        return;
    };
    if let Some(id) = build.element_id(element) {
        if let Some(info) = element_outline(element) {
            out.insert(id, info);
        }
    }
    for child in &element.children {
        visit(child, build, out);
    }
}

pub(crate) fn capture(
    styled: &[StyledNode],
    build: &BuildSources,
) -> BTreeMap<SourceId, OutlineInfo> {
    let mut out = BTreeMap::new();
    for node in styled {
        visit(node, build, &mut out);
    }
    out
}

fn style_label(style: BorderStyle) -> &'static str {
    match style {
        BorderStyle::Solid => "solid",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
        BorderStyle::Double => "double",
        BorderStyle::Groove => "groove",
        BorderStyle::Ridge => "ridge",
        BorderStyle::Inset => "inset",
        BorderStyle::Outset => "outset",
    }
}

impl BorderStyle {
    /// The lowercase CSS keyword a focus-ring `BorderStyle` serializes as.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        style_label(self)
    }
}

fn rgba_to_hex(color: Rgba) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        color.r, color.g, color.b, color.a
    )
}

pub(super) fn geometry(outline: OutlineInfo, border: Rect) -> FocusRingGeometry {
    let expand = outline.offset + outline.width;
    let bounds = Rect {
        x: border.x - expand,
        y: border.y - expand,
        width: border.width + 2.0 * expand,
        height: border.height + 2.0 * expand,
    };
    FocusRingGeometry {
        bounds,
        offset: outline.offset,
        width: outline.width,
        color_hex: rgba_to_hex(outline.color),
        style: outline.style,
    }
}

impl super::LayoutSnapshot {
    /// The `:focus-visible` ring rectangle for `source`, grown from its
    /// border-box by `outline-offset + outline-width` (CSS UI 4 §5). Returns
    /// `None` for sources whose `outline-style` is `none`/`hidden`/`auto`, for
    /// sources without a border-box fragment, and for ones the snapshot never
    /// mapped (miaskiewicz/turbo-dom#670).
    #[must_use]
    pub fn focus_ring_geometry(&self, source: SourceId) -> Option<FocusRingGeometry> {
        let outline = *self.focus_rings.get(&source)?;
        let snap_source = self.source(source)?;
        let border = snap_source
            .fragment_indices
            .iter()
            .map(|&i| &self.fragments()[i])
            .find(|fragment| {
                fragment.kind == GeometryKind::BorderBox && fragment.source_id == Some(source)
            })?;
        Some(geometry(outline, border.rect))
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_border_style, BorderStyle};

    #[test]
    fn admitted_styles_parse_case_insensitively() {
        for (input, expected) in [
            ("solid", BorderStyle::Solid),
            ("DASHED", BorderStyle::Dashed),
            ("Dotted", BorderStyle::Dotted),
            ("double", BorderStyle::Double),
            ("groove", BorderStyle::Groove),
            ("ridge", BorderStyle::Ridge),
            ("inset", BorderStyle::Inset),
            ("outset", BorderStyle::Outset),
        ] {
            assert_eq!(parse_border_style(input), Some(expected));
            assert_eq!(expected.as_str(), input.to_ascii_lowercase());
        }
    }

    #[test]
    fn rejected_styles_return_none() {
        for input in ["auto", "none", "hidden", "", "wavy"] {
            assert_eq!(parse_border_style(input), None);
        }
    }
}

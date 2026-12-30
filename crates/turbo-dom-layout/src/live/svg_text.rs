//! Conservative live SVG text evidence. Unsupported cases are omitted.
//!
//! The admission covers plain-text `<text>` runs plus the bounded single-font
//! `<text>AB<tspan>CD</tspan></text>` shape (turbo-dom#667): each direct text
//! child and each certified `<tspan>` becomes one shaped segment, and the
//! cursor resyncs at the exact 1/64 end of each segment, matching Chrome 158.
use super::{source_id, LiveCapture, LiveStyle};
use crate::layout_snapshot::SourceId;
use crate::style::ComputedStyle;
use crate::svg_text_sources::{
    SvgTextSimpleCharacter, SvgTextSimpleGeometry, SvgTextSimpleTspan, SvgTextSource,
    SvgTextSourceMap,
};
use crate::{FontRegistry, StyledElement, StyledNode};
use std::collections::BTreeMap;

// Exact font bytes used by the pinned Chrome 158 web-font controls. Other faces
// need their own parity evidence before they can certify geometry.
const CERTIFIED_FONT: &[u8] =
    include_bytes!("../../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
const MAX_RUNS: usize = 128;
const MAX_RUN_UNITS: usize = 512;
const MAX_TOTAL_UNITS: usize = 8192;
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

pub(super) fn collect(
    style: &LiveStyle,
    capture: &LiveCapture,
    styled: &[StyledNode],
    fonts: &FontRegistry,
    layout_scale: f32,
) -> BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)> {
    let mut out = BTreeMap::new();
    if !matches!(layout_scale, 1.0 | 2.0) || !fonts.has_web_font_bytes(CERTIFIED_FONT) {
        return out;
    }
    let mut total_units = 0usize;
    let mut pending: Vec<_> = styled
        .iter()
        .rev()
        .map(|node| (node, true, false))
        .collect();
    while let Some((node, ancestors_visible, in_svg)) = pending.pop() {
        let StyledNode::Element(element) = node else {
            continue;
        };
        let Some(handle) = element.source else {
            continue;
        };
        let namespace = style.tree.tree.namespace_uri(handle);
        let local = style.tree.tree.local_name(handle).unwrap_or("");
        let is_svg = namespace == Some(SVG_NAMESPACE);
        let visible = element_visible(element, ancestors_visible, is_svg, local, in_svg);
        let svg = svg_scope(is_svg, local, in_svg);
        if eligible_text(visible, svg, is_svg, local, out.len())
            && !collect_run(
                style,
                element,
                source_id(capture.document, handle),
                capture,
                fonts,
                &mut out,
                &mut total_units,
            )
        {
            break;
        }
        pending.extend(
            element
                .children
                .iter()
                .rev()
                .map(|child| (child, visible, svg)),
        );
    }
    out
}

fn element_visible(
    element: &StyledElement,
    ancestors_visible: bool,
    is_svg: bool,
    local: &str,
    nested: bool,
) -> bool {
    ancestors_visible
        && visible_style(&element.style)
        && supported_attributes(element, is_svg, local)
        && supported_container(is_svg, local, nested)
}
fn svg_scope(is_svg: bool, local: &str, nested: bool) -> bool {
    is_svg && (local == "svg" || nested && matches!(local, "g" | "text"))
}

fn supported_attributes(element: &StyledElement, is_svg: bool, local: &str) -> bool {
    !element
        .attrs
        .iter()
        .any(|a| a.name == "transform" || (is_svg && local == "svg" && a.name == "viewBox"))
}
fn supported_container(is_svg: bool, local: &str, nested: bool) -> bool {
    !(is_svg && local == "foreignObject" || is_svg && local == "svg" && nested)
}
fn eligible_text(visible: bool, svg: bool, is_svg: bool, local: &str, count: usize) -> bool {
    visible && svg && is_svg && local == "text" && count < MAX_RUNS
}
fn collect_run(
    style: &LiveStyle,
    element: &StyledElement,
    id: SourceId,
    capture: &LiveCapture,
    fonts: &FontRegistry,
    out: &mut BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)>,
    total_units: &mut usize,
) -> bool {
    if let Some(run) = simple_run(style, element, capture, fonts) {
        *total_units = total_units.saturating_add(run.0.characters.len());
        if *total_units > MAX_TOTAL_UNITS {
            return false;
        }
        out.insert(id, run);
    }
    true
}

fn visible_style(style: &ComputedStyle) -> bool {
    !matches!(style.get("display"), Some("none" | "contents"))
        && !matches!(style.get("content-visibility"), Some("hidden" | "auto"))
        && normal(style, "transform", &["none"])
        && normal(style, "translate", &["none"])
        && normal(style, "rotate", &["none"])
        && normal(style, "scale", &["none"])
        && normal(style, "zoom", &["normal", "1", "1.0", "100%"])
}
fn normal(style: &ComputedStyle, name: &str, values: &[&str]) -> bool {
    style
        .get(name)
        .is_none_or(|value| values.contains(&value.trim()))
}
fn supported_run_style(style: &ComputedStyle) -> bool {
    let normal_properties: &[(&str, &[&str])] = &[
        ("text-transform", &["none"]),
        ("direction", &["ltr"]),
        ("writing-mode", &["horizontal-tb"]),
        ("font-style", &["normal"]),
        ("font-weight", &["normal", "400"]),
        ("font-stretch", &["normal", "100%"]),
        ("font-variant", &["normal"]),
        ("font-variant-caps", &["normal"]),
        ("font-variant-ligatures", &["normal"]),
        ("font-variant-numeric", &["normal"]),
        ("font-variant-east-asian", &["normal"]),
        ("font-language-override", &["normal"]),
        ("font-optical-sizing", &["auto"]),
        ("font-synthesis", &["weight style small-caps", "auto"]),
        ("font-size-adjust", &["none"]),
        ("dominant-baseline", &["auto"]),
        ("alignment-baseline", &["auto", "baseline"]),
        ("baseline-shift", &["baseline", "0", "0px"]),
        ("text-orientation", &["mixed"]),
        ("unicode-bidi", &["normal"]),
        ("text-rendering", &["auto"]),
        ("text-decoration-line", &["none"]),
        ("font-feature-settings", &["normal"]),
        ("font-variation-settings", &["normal"]),
        ("font-kerning", &["auto", "normal"]),
        ("letter-spacing", &["normal", "0", "0px"]),
        ("word-spacing", &["normal", "0", "0px"]),
        ("text-anchor", &["start"]),
        ("transform", &["none"]),
        ("filter", &["none"]),
    ];
    normal_properties
        .iter()
        .all(|(name, values)| normal(style, name, values))
        && ["x", "y", "dx", "dy", "rotate"]
            .iter()
            .all(|name| style.get(name).is_none())
}

fn run_font_size(style: &ComputedStyle) -> Option<f32> {
    match style.get("font-size") {
        Some(v) => v.strip_suffix("px")?.parse::<f32>().ok(),
        None => Some(16.0),
    }
}
fn certified_run_face<'a>(
    style: &ComputedStyle,
    fonts: &'a FontRegistry,
) -> Option<&'a crate::FontFace> {
    let family = style.get("font-family")?.trim().trim_matches(['\'', '"']);
    if family.contains(',') {
        return None;
    }
    if !fonts.has_single_family_face(family) {
        return None;
    }
    let face = fonts.select(&[family], 400, false)?;
    if !certified_face_matches(face, family) {
        return None;
    }
    Some(face)
}

fn certified_face_matches(face: &crate::FontFace, family: &str) -> bool {
    face.is_web_font()
        && face.svg_text_metrics_certified()
        && face.index() == 0
        && face.weight() == 400
        && !face.is_italic()
        && face.family().eq_ignore_ascii_case(family)
        && face.data() == CERTIFIED_FONT
}

fn text_source<'a>(
    text: &crate::style::StyledText,
    capture: &'a LiveCapture,
) -> Option<SvgTextSource<'a>> {
    let handle = text.source?;
    let id = source_id(capture.document, handle);
    let units = capture.original_text.get(&id)?;
    Some(SvgTextSource { id, units })
}

/// One shaped piece of the parent `<text>`: a direct-text child, or an
/// admitted `<tspan>` whose own text children shape together.
struct Segment<'a> {
    kind: SegmentKind,
    sources: Vec<SvgTextSource<'a>>,
}

enum SegmentKind {
    Direct,
    Tspan(SourceId),
}

/// Attributes that are allowed to appear on `<text>` or `<tspan>` without
/// knocking the element out of the simple-run admission (turbo-dom#667).
fn permitted_structural_attr(name: &str) -> bool {
    matches!(name, "id" | "class" | "style" | "fill" | "stroke")
}

fn run_coordinates(element: &StyledElement) -> Option<(f32, f32)> {
    if element
        .attrs
        .iter()
        .any(|a| !permitted_structural_attr(&a.name) && a.name != "x" && a.name != "y")
    {
        return None;
    }
    let coordinate = |name| -> Option<f32> {
        element
            .attrs
            .iter()
            .find(|a| a.name == name)
            .map_or(Some(0.0), |a| a.value.parse::<f32>().ok())
    };
    let x = coordinate("x")?;
    let y = coordinate("y")?;
    Some((x, y))
}

/// A certified `<tspan>` inherits the parent text's font / size / style in full
/// and carries no positional, structural or visual override of its own.
fn tspan_admits(
    style: &LiveStyle,
    tspan: &StyledElement,
    parent_style: &ComputedStyle,
    parent_face: &crate::FontFace,
    parent_size: f32,
    fonts: &FontRegistry,
) -> bool {
    let Some(handle) = tspan.source else {
        return false;
    };
    if style.tree.tree.namespace_uri(handle) != Some(SVG_NAMESPACE) {
        return false;
    }
    if style.tree.tree.local_name(handle) != Some("tspan") {
        return false;
    }
    if tspan.attrs.iter().any(|a| !permitted_structural_attr(&a.name)) {
        return false;
    }
    if !supported_run_style(&tspan.style) {
        return false;
    }
    if run_font_size(&tspan.style) != Some(parent_size) {
        return false;
    }
    if !same_font_family(&tspan.style, parent_style) {
        return false;
    }
    let Some(tspan_face) = certified_run_face(&tspan.style, fonts) else {
        return false;
    };
    if !std::ptr::eq(
        std::ptr::from_ref::<crate::FontFace>(tspan_face),
        std::ptr::from_ref::<crate::FontFace>(parent_face),
    ) {
        return false;
    }
    tspan.children.iter().all(|child| matches!(child, StyledNode::Text(_)))
}

fn same_font_family(child: &ComputedStyle, parent: &ComputedStyle) -> bool {
    let normalize = |value: Option<&str>| {
        value.map(|v| {
            v.trim()
                .trim_matches(['\'', '"'])
                .to_ascii_lowercase()
        })
    };
    normalize(child.get("font-family")) == normalize(parent.get("font-family"))
}

fn run_segments<'a>(
    style: &LiveStyle,
    element: &'a StyledElement,
    parent_face: &crate::FontFace,
    parent_size: f32,
    capture: &'a LiveCapture,
    fonts: &FontRegistry,
) -> Option<Vec<Segment<'a>>> {
    let mut segments: Vec<Segment<'a>> = Vec::with_capacity(element.children.len());
    let mut total_units = 0usize;
    for child in &element.children {
        match child {
            StyledNode::Text(text) => {
                let source = text_source(text, capture)?;
                total_units = total_units.saturating_add(source.units.len());
                segments.push(Segment {
                    kind: SegmentKind::Direct,
                    sources: vec![source],
                });
            }
            StyledNode::Element(tspan) => {
                if !tspan_admits(style, tspan, &element.style, parent_face, parent_size, fonts) {
                    return None;
                }
                let tspan_id =
                    source_id(capture.document, tspan.source?);
                let mut sources = Vec::with_capacity(tspan.children.len());
                for grandchild in &tspan.children {
                    let StyledNode::Text(text) = grandchild else {
                        return None;
                    };
                    let source = text_source(text, capture)?;
                    total_units = total_units.saturating_add(source.units.len());
                    sources.push(source);
                }
                segments.push(Segment {
                    kind: SegmentKind::Tspan(tspan_id),
                    sources,
                });
            }
        }
    }
    (total_units <= MAX_RUN_UNITS).then_some(segments)
}

fn simple_run(
    style: &LiveStyle,
    element: &StyledElement,
    capture: &LiveCapture,
    fonts: &FontRegistry,
) -> Option<(SvgTextSimpleGeometry, Vec<f64>)> {
    let text_style = &element.style;
    if !supported_run_style(text_style) {
        return None;
    }
    let (x, y) = run_coordinates(element)?;
    let size = run_font_size(text_style)?;
    let face = certified_run_face(text_style, fonts)?;
    let segments = run_segments(style, element, face, size, capture, fonts)?;
    build_segmented_geometry(face, size, x, y, &segments)
}

fn build_segmented_geometry(
    face: &crate::FontFace,
    size: f32,
    x: f32,
    y: f32,
    segments: &[Segment<'_>],
) -> Option<(SvgTextSimpleGeometry, Vec<f64>)> {
    let mut characters: Vec<SvgTextSimpleCharacter> = Vec::new();
    let mut hit_ends: Vec<f64> = Vec::new();
    let mut tspans: Vec<SvgTextSimpleTspan> = Vec::new();
    let mut union: Option<[f64; 4]> = None;
    let mut cursor_x: f32 = x;
    for segment in segments {
        let map = SvgTextSourceMap::new(&segment.sources).ok()?;
        let (geometry, segment_ends) = map
            .simple_geometry_and_hit_ends(face, size, cursor_x, y)
            .ok()??;
        let start_index = characters.len();
        characters.extend(geometry.characters.iter().cloned());
        hit_ends.extend(segment_ends);
        let end_index = characters.len();
        if let SegmentKind::Tspan(source) = segment.kind {
            tspans.push(SvgTextSimpleTspan {
                source,
                start_character: start_index,
                end_character: end_index,
                bbox: geometry.bbox,
            });
        }
        if end_index > start_index {
            union = Some(union_bbox(union, geometry.bbox));
            cursor_x = characters[end_index - 1].end_x as f32;
            if !cursor_x.is_finite() {
                return None;
            }
        }
    }
    let length = f64::from(cursor_x) - f64::from(x);
    let bbox = union.unwrap_or([0.0; 4]);
    Some((
        SvgTextSimpleGeometry {
            length,
            bbox,
            characters,
            tspans,
        },
        hit_ends,
    ))
}

fn union_bbox(current: Option<[f64; 4]>, added: [f64; 4]) -> [f64; 4] {
    let Some(existing) = current else {
        return added;
    };
    let left = existing[0].min(added[0]);
    let top = existing[1].min(added[1]);
    let right = (existing[0] + existing[2]).max(added[0] + added[2]);
    let bottom = (existing[1] + existing[3]).max(added[1] + added[3]);
    [left, top, right - left, bottom - top]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::testing::{capture_light, light_children, DOCUMENT};
    use crate::live::{LiveStyle, LiveTree};
    use turbo_dom::Tree;

    fn captured(html: &str) -> (Tree, BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)>) {
        captured_with(html, |_, _| {})
    }

    fn captured_with(
        html: &str,
        edit: impl FnOnce(&mut Vec<StyledNode>, &mut FontRegistry),
    ) -> (Tree, BTreeMap<SourceId, (SvgTextSimpleGeometry, Vec<f64>)>) {
        let tree = Tree::parse(html);
        let children = light_children(&tree);
        let capture = capture_light(&tree, &children);
        let provider = |node| children.get(&node).map_or(&[][..], Vec::as_slice);
        let live = LiveTree {
            tree: &tree,
            document: DOCUMENT,
            children: &provider,
        };
        let style = LiveStyle {
            tree: live,
            origins: &[],
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
        };
        let mut styled = super::super::style::style(&style, &capture).unwrap();
        let mut fonts = FontRegistry::new();
        fonts.add(
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
                .with_certified_svg_text_metrics(),
        );
        edit(&mut styled, &mut fonts);
        let output = collect(&style, &capture, &styled, &fonts, 1.0);
        (tree, output)
    }

    fn text_element(nodes: &mut [StyledNode]) -> &mut StyledElement {
        for node in nodes {
            if let StyledNode::Element(element) = node {
                if element
                    .attrs
                    .iter()
                    .any(|attr| attr.name == "id" && attr.value == "t")
                {
                    return element;
                }
                if contains_text_element(&element.children) {
                    return text_element(&mut element.children);
                }
            }
        }
        panic!("fixture has text element t");
    }

    fn contains_text_element(nodes: &[StyledNode]) -> bool {
        nodes.iter().any(|node| match node {
            StyledNode::Element(element) => {
                element
                    .attrs
                    .iter()
                    .any(|attr| attr.name == "id" && attr.value == "t")
                    || contains_text_element(&element.children)
            }
            StyledNode::Text(_) => false,
        })
    }

    #[test]
    fn extracted_run_style_guard_keeps_each_certification_exclusion() {
        assert!(supported_run_style(&ComputedStyle::default()));
        for property in [
            "text-transform",
            "direction",
            "writing-mode",
            "font-style",
            "font-weight",
            "font-stretch",
            "font-variant",
            "font-variant-caps",
            "font-variant-ligatures",
            "font-variant-numeric",
            "font-variant-east-asian",
            "font-language-override",
            "font-optical-sizing",
            "font-synthesis",
            "font-size-adjust",
            "dominant-baseline",
            "alignment-baseline",
            "baseline-shift",
            "text-orientation",
            "unicode-bidi",
            "text-rendering",
            "text-decoration-line",
            "font-feature-settings",
            "font-variation-settings",
            "font-kerning",
            "letter-spacing",
            "word-spacing",
            "text-anchor",
            "transform",
            "filter",
            "x",
            "y",
            "dx",
            "dy",
            "rotate",
        ] {
            let style = ComputedStyle::from_pairs([(property, "unsupported")]);
            assert!(!supported_run_style(&style), "{property}");
        }
        assert!(supported_run_style(&ComputedStyle::from_pairs([
            ("font-synthesis", "auto"),
            ("font-kerning", "normal"),
            ("letter-spacing", "0px"),
            ("font-weight", "400"),
            ("font-stretch", "100%"),
            ("baseline-shift", "0px"),
            ("filter", "none"),
        ])));
    }

    #[test]
    fn extracted_svg_scope_keeps_namespace_and_container_boundaries() {
        assert!(svg_scope(true, "svg", false));
        assert!(svg_scope(true, "g", true));
        assert!(svg_scope(true, "text", true));
        assert!(!svg_scope(false, "svg", false));
        assert!(!svg_scope(true, "text", false));
        assert!(!svg_scope(true, "foreignObject", true));
        assert!(!supported_container(true, "foreignObject", false));
        assert!(!supported_container(true, "svg", true));
        assert!(supported_container(false, "foreignObject", true));
        assert!(supported_container(true, "g", true));
    }

    #[test]
    fn synthetic_nodes_cannot_claim_live_svg_text_sources() {
        let (_, runs) = captured_with(
            "<svg><text id=t style='font-family:Probe'>ABC</text></svg>",
            |nodes, _| {
                *nodes = nodes.iter().map(StyledNode::without_sources).collect();
            },
        );
        assert!(runs.is_empty());
    }

    #[test]
    fn absent_font_size_uses_the_certified_initial_size() {
        let markup = "<svg><text id=t style='font-family:Probe;font-size:16px'>ABC</text></svg>";
        let (_, expected) = captured(markup);
        let (_, actual) = captured_with(markup, |nodes, _| {
            text_element(nodes).style.remove("font-size");
        });
        assert_eq!(actual, expected);
        assert_eq!(actual.len(), 1);
    }

    #[test]
    fn uncertain_attributes_family_lists_and_faces_omit_geometry() {
        for markup in [
            "<svg><text id=t dx=1 style='font-family:Probe'>ABC</text></svg>",
            "<svg><text id=t style='font-family:Probe,serif'>ABC</text></svg>",
        ] {
            assert!(captured(markup).1.is_empty(), "{markup}");
        }
        let (_, runs) = captured_with(
            "<svg><text id=t style='font-family:Probe'>ABC</text></svg>",
            |_, fonts| {
                *fonts = FontRegistry::new();
                fonts.add(
                    crate::FontFace::from_web_font_bytes(
                        CERTIFIED_FONT.to_vec(),
                        "Probe",
                        400,
                        false,
                    )
                    .unwrap(),
                );
            },
        );
        assert!(runs.is_empty());
    }

    #[test]
    fn run_and_capture_unit_budgets_keep_only_certified_prefixes() {
        use std::fmt::Write as _;
        for (units, expected) in [(512, 1), (513, 0)] {
            let markup = format!(
                "<svg><text id=t style='font-family:Probe'>{}</text></svg>",
                "A".repeat(units),
            );
            assert_eq!(captured(&markup).1.len(), expected, "{units}");
        }
        let mut markup = String::from("<svg>");
        for index in 0..17 {
            write!(
                markup,
                "<text id=t{index} style='font-family:Probe'>{}</text>",
                "A".repeat(512),
            )
            .unwrap();
        }
        markup.push_str("</svg>");
        let (tree, runs) = captured(&markup);
        assert_eq!(runs.len(), 16);
        for index in 0..17 {
            let handle = tree.get_element_by_id(&format!("t{index}")).unwrap();
            assert_eq!(runs.contains_key(&source_id(DOCUMENT, handle)), index < 16);
        }
    }

    #[test]
    fn captures_direct_text_source_and_glyph_geometry() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        let run = &runs[&source_id(DOCUMENT, text)].0;
        assert_eq!(run.length, 41.125);
        assert_eq!(
            (run.characters[0].start_x, run.characters[0].end_x),
            (10.0, 24.453_125)
        );
        assert_eq!(
            run.characters[0].source.id,
            source_id(DOCUMENT, tree.children(text)[0])
        );
        assert!(run.tspans.is_empty());
    }

    #[test]
    fn live_snapshot_exposes_source_mapped_text_geometry() {
        let mut fonts = FontRegistry::new();
        fonts.add(
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
                .with_certified_svg_text_metrics(),
        );
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>",
            "",
            (800.0, 600.0),
            Some(1.0),
            |_| {},
            &fonts,
        );
        let text = tree.get_element_by_id("t").unwrap();
        let run = snapshot
            .svg_text_simple(source_id(DOCUMENT, text))
            .expect("certified run");
        assert_eq!(run.length, 41.125);
        let ends = snapshot
            .svg_text_hit_ends(source_id(DOCUMENT, text))
            .unwrap();
        assert_eq!(ends.len(), run.characters.len());
        assert!(ends[0] >= run.characters[0].start_x && ends[0] <= run.characters[0].end_x);
        assert_eq!(
            run.characters[0].source.id,
            source_id(DOCUMENT, tree.children(text)[0])
        );
    }

    #[test]
    fn omits_uncertified_and_ambiguous_faces() {
        let markup =
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>";
        let make = || {
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
        };
        let mut fonts = FontRegistry::new();
        fonts.add(make());
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            markup,
            "",
            (800.0, 600.0),
            Some(1.0),
            |_| {},
            &fonts,
        );
        assert!(snapshot
            .svg_text_simple(source_id(DOCUMENT, tree.get_element_by_id("t").unwrap()))
            .is_none());
        let mut fonts = FontRegistry::new();
        fonts.add(make().with_certified_svg_text_metrics());
        fonts.add(make());
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            markup,
            "",
            (800.0, 600.0),
            Some(1.0),
            |_| {},
            &fonts,
        );
        assert!(snapshot
            .svg_text_simple(source_id(DOCUMENT, tree.get_element_by_id("t").unwrap()))
            .is_none());
    }

    #[test]
    fn certified_family_does_not_certify_another_loaded_web_face() {
        let mut fonts = FontRegistry::new();
        let face = |family| {
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), family, 400, false)
                .unwrap()
        };
        fonts.add(face("Certified").with_certified_svg_text_metrics());
        fonts.add(face("Uncertified"));
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            "<svg><text id=good x=10 y=30 style='font-family:Certified;font-size:20px'>ABC</text>\
             <text id=bad x=10 y=60 style='font-family:Uncertified;font-size:20px'>ABC</text></svg>",
            "",
            (800.0, 600.0),
            Some(1.0),
            |_| {},
            &fonts,
        );
        let geometry =
            |id| snapshot.svg_text_simple(source_id(DOCUMENT, tree.get_element_by_id(id).unwrap()));
        assert!(geometry("good").is_some());
        assert!(geometry("bad").is_none());
    }

    #[test]
    fn omits_uncertified_device_scale() {
        let mut fonts = FontRegistry::new();
        fonts.add(
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
                .with_certified_svg_text_metrics(),
        );
        let (tree, snapshot, _) = super::super::testing::layout_with_fonts(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>",
            "",
            (800.0, 600.0),
            Some(3.0),
            |_| {},
            &fonts,
        );
        assert!(snapshot
            .svg_text_simple(source_id(DOCUMENT, tree.get_element_by_id("t").unwrap()))
            .is_none());
    }

    #[test]
    fn omits_unverified_fonts_styles_and_nested_text() {
        for markup in [
            "<svg><text id=t x=10 y=30 style='font-family:serif;font-size:20px'>ABC</text></svg>",
            "<svg><text id=t x=10 y=30 style='font-family:Missing;font-size:20px'>ABC</text></svg>",
            "<svg viewBox='0 0 100 100'><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg>",
            "<div style='transform:scale(2)'><svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg></div>",
            "<svg><svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg></svg>",
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px;letter-spacing:1px'>ABC</text></svg>",
            "<div style='display:none'><svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABC</text></svg></div>",
        ] {
            let (tree, runs) = captured(markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(!runs.contains_key(&source_id(DOCUMENT, text)), "{markup}");
        }
    }

    #[test]
    fn live_attribute_guards_reject_transforms_and_preserve_html_namespace() {
        assert!(captured(
            "<svg transform='translate(1)'><text id=t style='font-family:Probe'>A</text></svg>"
        )
        .1
        .is_empty());
        assert_eq!(captured("<div data-host=ordinary><svg><text id=t style='font-family:Probe'>A</text></svg></div>").1.len(), 1);
        assert!(!eligible_text(true, true, false, "text", 0));
    }

    #[test]
    fn certified_face_guard_rejects_real_descriptor_and_byte_mismatches() {
        let make = |weight, italic| {
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", weight, italic)
                .unwrap()
                .with_certified_svg_text_metrics()
        };
        let valid = make(400, false);
        assert!(certified_face_matches(&valid, "pRoBe"));
        assert!(!certified_face_matches(&valid, "Other"));
        assert!(!certified_face_matches(&make(700, false), "Probe"));
        assert!(!certified_face_matches(&make(400, true), "Probe"));
        let installed = crate::FontFace::from_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
            .unwrap()
            .with_certified_svg_text_metrics();
        assert!(!certified_face_matches(&installed, "Probe"));
        let different = crate::FontFace::from_web_font_bytes(
            include_bytes!("../../assets/fonts/inter/Inter-Regular.otf").to_vec(),
            "Probe",
            400,
            false,
        )
        .unwrap()
        .with_certified_svg_text_metrics();
        assert!(!certified_face_matches(&different, "Probe"));
    }

    #[test]
    fn public_web_faces_have_zero_index_and_collections_stay_installed() {
        let web =
            crate::FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "Probe", 400, false)
                .unwrap()
                .with_certified_svg_text_metrics();
        assert!(web.is_web_font());
        assert_eq!(web.index(), 0);
        let faces = crate::FontFace::collection_fixture_faces();
        assert_eq!(faces[1].index(), 1);
        assert!(!faces[1].is_web_font());
        assert!(!certified_face_matches(
            &faces[1].clone().with_certified_svg_text_metrics(),
            faces[1].family()
        ));
    }

    /// Chrome 158 same-font `<text>AB<tspan>CD</tspan></text>` cases
    /// (turbo-dom#667, see `svg_tspan_source_mapping_chrome158.json`).
    const FIXTURE: &str =
        include_str!("../../tests/fixtures/svg_tspan_source_mapping_chrome158.json");

    fn fixture_case(name: &str) -> serde_json::Value {
        let root: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
        for case in root["cases"].as_array().unwrap() {
            if case["name"].as_str() == Some(name) {
                return case.clone();
            }
        }
        panic!("case not found: {name}");
    }

    fn admit_markup(markup: &str) -> (Tree, SvgTextSimpleGeometry) {
        let (tree, runs) = captured(markup);
        let text = tree.get_element_by_id("t").unwrap();
        let geometry = runs
            .get(&source_id(DOCUMENT, text))
            .map(|(geometry, _)| geometry.clone())
            .expect("certified run");
        (tree, geometry)
    }

    fn assert_matches_fixture(
        markup: &str,
        case_name: &str,
        tspan_ids: &[&str],
    ) {
        let case = fixture_case(case_name);
        let (tree, geometry) = admit_markup(markup);
        let chars = case["chars"].as_array().unwrap();
        assert_eq!(geometry.characters.len(), chars.len(), "{case_name} count");
        for (i, (actual, expected)) in geometry.characters.iter().zip(chars).enumerate() {
            assert_eq!(
                actual.start_x,
                expected["startX"].as_f64().unwrap(),
                "{case_name} char {i} startX"
            );
            assert_eq!(
                actual.end_x,
                expected["endX"].as_f64().unwrap(),
                "{case_name} char {i} endX"
            );
            assert_eq!(
                actual.baseline_y,
                expected["startY"].as_f64().unwrap(),
                "{case_name} char {i} baselineY"
            );
            assert_eq!(
                actual.extent_y,
                expected["extentY"].as_f64().unwrap(),
                "{case_name} char {i} extentY"
            );
            assert_eq!(
                actual.extent_height,
                expected["extentHeight"].as_f64().unwrap(),
                "{case_name} char {i} extentHeight"
            );
        }
        assert_eq!(
            geometry.length,
            case["computedTextLength"].as_f64().unwrap(),
            "{case_name} computedTextLength",
        );
        let expected_bbox = case["bbox"].as_array().unwrap();
        for (axis, (actual, expected)) in
            geometry.bbox.iter().zip(expected_bbox.iter()).enumerate()
        {
            assert_eq!(
                *actual,
                expected.as_f64().unwrap(),
                "{case_name} bbox[{axis}]"
            );
        }
        let fixture_tspans = case["tspans"].as_array().unwrap();
        assert_eq!(
            geometry.tspans.len(),
            fixture_tspans.len(),
            "{case_name} tspan count"
        );
        for ((expected, actual), id) in
            fixture_tspans.iter().zip(&geometry.tspans).zip(tspan_ids)
        {
            let handle = tree.get_element_by_id(id).unwrap();
            assert_eq!(
                actual.source,
                source_id(DOCUMENT, handle),
                "{case_name} tspan {id} source"
            );
            let expected_bbox = expected["bbox"].as_array().unwrap();
            for (axis, (got, want)) in
                actual.bbox.iter().zip(expected_bbox.iter()).enumerate()
            {
                assert_eq!(
                    *got,
                    want.as_f64().unwrap(),
                    "{case_name} tspan {id} bbox[{axis}]"
                );
            }
            assert_eq!(
                actual.end_character - actual.start_character,
                expected["numChars"].as_u64().unwrap() as usize,
                "{case_name} tspan {id} char span"
            );
        }
    }

    #[test]
    fn admits_single_tspan_under_text_with_chrome158_positions() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>AB<tspan id=s1>CD</tspan></text></svg>",
            "baseline-ab-tspan-cd",
            &["s1"],
        );
    }

    #[test]
    fn admits_shifted_origin_tspan_with_matching_character_positions() {
        assert_matches_fixture(
            "<svg><text id=t x=50 y=100 style='font-family:Probe;font-size:20px'>AB<tspan id=s1>CD</tspan></text></svg>",
            "text-origin-shift",
            &["s1"],
        );
    }

    #[test]
    fn admits_tspan_at_a_smaller_font_size_from_chrome_control() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:16px'>AB<tspan id=s1>CD</tspan></text></svg>",
            "font-size-16",
            &["s1"],
        );
    }

    #[test]
    fn admits_interleaved_tspans_and_direct_text_with_cursor_resync() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B</tspan>C<tspan id=s2>D</tspan></text></svg>",
            "multi-tspan",
            &["s1", "s2"],
        );
    }

    #[test]
    fn admits_single_tspan_wrapping_the_whole_content() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'><tspan id=s1>ABCD</tspan></text></svg>",
            "tspan-only-single-child",
            &["s1"],
        );
    }

    #[test]
    fn admits_direct_tspan_direct_order_with_two_cursor_resyncs() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B</tspan>CD</text></svg>",
            "trailing-text-after-tspan",
            &["s1"],
        );
    }

    #[test]
    fn admits_tspan_direct_order_with_single_cursor_resync() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'><tspan id=s1>AB</tspan>CD</text></svg>",
            "leading-tspan-trailing-text",
            &["s1"],
        );
    }

    #[test]
    fn admits_plain_text_and_populates_no_tspan_entries() {
        assert_matches_fixture(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>ABCD</text></svg>",
            "text-only-no-tspan",
            &[],
        );
    }

    #[test]
    fn rejects_tspan_overriding_font_family() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1 style='font-family:Courier'>B</tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_tspan_overriding_font_size() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1 style='font-size:14px'>B</tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_tspan_with_positional_attributes() {
        for attr in ["x", "y", "dx", "dy", "rotate", "textLength", "lengthAdjust", "pathLength"] {
            let markup = format!(
                "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1 {attr}='5'>B</tspan></text></svg>",
            );
            let (tree, runs) = captured(&markup);
            let text = tree.get_element_by_id("t").unwrap();
            assert!(
                !runs.contains_key(&source_id(DOCUMENT, text)),
                "tspan with `{attr}` must be rejected",
            );
        }
    }

    #[test]
    fn rejects_nested_tspan_inside_tspan() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<tspan id=s1>B<tspan>C</tspan></tspan></text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn rejects_text_with_non_tspan_element_child() {
        let (tree, runs) = captured(
            "<svg><text id=t x=10 y=30 style='font-family:Probe;font-size:20px'>A<title>Caption</title>B</text></svg>",
        );
        let text = tree.get_element_by_id("t").unwrap();
        assert!(!runs.contains_key(&source_id(DOCUMENT, text)));
    }

    #[test]
    fn union_bbox_takes_the_outer_envelope_across_segments() {
        let combined = union_bbox(Some([0.0, 0.0, 10.0, 5.0]), [8.0, 2.0, 20.0, 10.0]);
        assert_eq!(combined, [0.0, 0.0, 28.0, 12.0]);
        assert_eq!(union_bbox(None, [1.0, 2.0, 3.0, 4.0]), [1.0, 2.0, 3.0, 4.0]);
    }
}

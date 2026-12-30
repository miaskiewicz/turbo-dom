//! Snapshot-owned paint layers, indexed only by this layout's recorded source ids.
use crate::image_paint::DecodedAssets;
use std::collections::HashMap;
use turbo_dom_layout::layout::value::{box_shadow_layers, resolve_font_size, ResolveCtx};
use turbo_dom_layout::turbo_dom::Handle;
use turbo_dom_layout::{BoxShadow, Fragment, FragmentContent, NodeId, NodeSources, StyledNode};

pub(crate) type ShadowLayers = HashMap<NodeId, Vec<BoxShadow>>;
pub(crate) type SourceLayers = HashMap<Handle, Vec<BoxShadow>>;
pub(crate) type PolygonStyles = HashMap<NodeId, turbo_dom_layout::layout::value::PolygonSpec>;
pub(crate) type SourcePolygons = HashMap<Handle, turbo_dom_layout::layout::value::PolygonSpec>;

#[derive(Clone, Copy, Default)]
pub(crate) struct PaintAdmission {
    pub(crate) unavailable_vector_clips: bool,
    pub(crate) unavailable_3d_transform: bool,
}

fn observe_transform_admission(
    style: &turbo_dom_layout::ComputedStyle,
    displayed: bool,
    admission: &mut PaintAdmission,
) -> bool {
    let displayed = displayed
        && turbo_dom_layout::layout::value::display_of(style)
            != turbo_dom_layout::layout::value::Display::None;
    admission.unavailable_3d_transform |=
        displayed && turbo_dom_layout::layout_snapshot::has_unavailable_3d_transform_paint(style);
    displayed
}

/// Prove unzoomed path coordinates only for this owned static HTML capture.
/// Every styled element must still be the same node under the same Tree parent.
pub(crate) fn certify_static_paths(
    nodes: &mut [StyledNode],
    tree: &turbo_dom_layout::turbo_dom::Tree,
) {
    fn walk(
        nodes: &mut [StyledNode],
        tree: &turbo_dom_layout::turbo_dom::Tree,
        parent: Handle,
        unzoomed: bool,
    ) {
        for node in nodes {
            let StyledNode::Element(element) = node else {
                continue;
            };
            let Some(source) = element.source else {
                continue;
            };
            let valid = tree.parent(source) == Some(parent);
            let unzoomed = unzoomed && valid && element.style.get("zoom").is_none();
            if unzoomed
                && tree.namespace_uri(source) == Some("http://www.w3.org/1999/xhtml")
                && turbo_dom_layout::layout::value::has_path_clip(&element.style)
            {
                element.style = element
                    .style
                    .clone()
                    .with_native_clip_context_from(&element.style, 1.0);
            }
            walk(&mut element.children, tree, source, unzoomed);
        }
    }
    walk(nodes, tree, tree.root(), true);
}

pub(crate) fn collect_polygons(
    nodes: &[StyledNode],
    out: &mut SourcePolygons,
    admission: &mut PaintAdmission,
) {
    fn walk(
        nodes: &[StyledNode],
        out: &mut SourcePolygons,
        admission: &mut PaintAdmission,
        (safe, displayed): (bool, bool),
    ) {
        for node in nodes {
            let StyledNode::Element(element) = node else {
                continue;
            };
            let style = &element.style;
            let displayed = observe_transform_admission(style, displayed, admission);
            let safe = safe
                && style.get("zoom").is_none()
                && [
                    "transform",
                    "perspective",
                    "translate",
                    "rotate",
                    "scale",
                    "offset-path",
                ]
                .iter()
                .all(|property| {
                    style
                        .get(property)
                        .is_none_or(|value| value.trim().eq_ignore_ascii_case("none"))
                });
            let polygon = turbo_dom_layout::layout::value::polygon_spec(style);
            let bounded_arc = safe
                && element.source.is_some()
                && polygon
                    .as_ref()
                    .is_some_and(turbo_dom_layout::layout::value::PolygonSpec::has_approximate_arc);
            admission.unavailable_vector_clips |=
                turbo_dom_layout::layout::value::unsupported_vector_clip(style) && !bounded_arc;
            if let (Some(source), Some(polygon)) = (element.source, polygon) {
                out.insert(source, polygon);
            }
            walk(&element.children, out, admission, (safe, displayed));
        }
    }
    walk(nodes, out, admission, (true, true));
}

pub(crate) fn remap_polygons(
    sources: Option<&NodeSources>,
    input: &SourcePolygons,
    root: &Fragment,
) -> PolygonStyles {
    fn walk(
        fragment: &Fragment,
        sources: &NodeSources,
        input: &SourcePolygons,
        out: &mut PolygonStyles,
        counts: &mut HashMap<Handle, usize>,
    ) {
        if let Some(clip) = fragment.clip {
            if let Some((source, style)) = sources
                .elements
                .get(&fragment.node_id)
                .and_then(|source| input.get(source).map(|style| (*source, style)))
            {
                *counts.entry(source).or_default() += 1;
                let style = if style.matches_clip_bounds(clip, fragment.width, fragment.height) {
                    style.clone()
                } else {
                    turbo_dom_layout::layout::value::PolygonSpec::unavailable()
                };
                out.insert(fragment.node_id, style);
            }
        }
        for child in &fragment.children {
            walk(child, sources, input, out, counts);
        }
    }
    let mut out = PolygonStyles::new();
    if let Some(sources) = sources {
        let mut counts = HashMap::new();
        walk(root, sources, input, &mut out, &mut counts);
        for (node, style) in &mut out {
            if sources.table_grids.contains(node)
                || sources
                    .elements
                    .get(node)
                    .is_some_and(|source| counts.get(source).copied().unwrap_or(0) != 1)
            {
                *style = turbo_dom_layout::layout::value::PolygonSpec::unavailable();
            }
        }
    }
    out
}

pub(crate) fn collect(nodes: &[StyledNode], parent_font: f32, width: f32, out: &mut SourceLayers) {
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        let style = &element.style;
        let font = resolve_font_size(style, parent_font);
        let layers = box_shadow_layers(
            style,
            ResolveCtx {
                parent_font_size: parent_font,
                cb_width: width,
            },
        );
        if layers.len() > 1 {
            if let Some(source) = element.source {
                out.insert(source, layers);
            }
        }
        collect(&element.children, font, width, out);
    }
}

pub(crate) fn remap(
    sources: Option<&NodeSources>,
    layers: &SourceLayers,
    galley: &Fragment,
) -> ShadowLayers {
    let mut output = ShadowLayers::new();
    if let Some(sources) = sources {
        remap_fragment(galley, None, sources, layers, &mut output);
    }
    output
}

fn remap_fragment(
    f: &Fragment,
    inherited: Option<Handle>,
    sources: &NodeSources,
    layers: &SourceLayers,
    output: &mut ShadowLayers,
) {
    let source = sources.elements.get(&f.node_id).copied();
    let owner = if sources.table_grids.contains(&f.node_id) {
        inherited
    } else {
        source
    };
    if matches!(
        f.content,
        FragmentContent::Box {
            shadow: Some(_),
            ..
        }
    ) {
        if let Some(layers) = owner.and_then(|h| layers.get(&h)) {
            output.insert(f.node_id, layers.clone());
        }
    }
    for child in &f.children {
        remap_fragment(child, source.or(inherited), sources, layers, output);
    }
}

pub(crate) fn for_fragment<'a>(
    f: &'a Fragment,
    layers: Option<&'a ShadowLayers>,
) -> &'a [BoxShadow] {
    if let Some(layers) = layers.and_then(|m| m.get(&f.node_id)) {
        return layers;
    }
    match &f.content {
        FragmentContent::Box { shadow, .. } => shadow.as_slice(),
        _ => &[],
    }
}

pub(crate) fn outer_bounds(f: &Fragment, shadows: &[BoxShadow]) -> Option<(f32, f32, f32, f32)> {
    if !crate::paint_png::fragment_finite_positive(f) {
        return None;
    }
    let mut bounds: Option<(f32, f32, f32, f32)> = None;
    for sh in shadows.iter().filter(|s| !s.inset && s.color.a > 0) {
        let reach = sh.spread.max(0) as f32 + 3.0 * crate::paint_png::shadow_blur(sh) + 1.0;
        let (x, y) = (f.x + sh.offset_x as f32, f.y + sh.offset_y as f32);
        let rect = (
            x - reach,
            y - reach,
            x + f.width + reach,
            y + f.height + reach,
        );
        bounds = Some(bounds.map_or(rect, |(l, t, r, b)| {
            (l.min(rect.0), t.min(rect.1), r.max(rect.2), b.max(rect.3))
        }));
    }
    bounds
        .and_then(|(l, t, r, b)| tiny_skia::Rect::from_ltrb(l, t, r, b))
        .map(|r| (r.x(), r.y(), r.width(), r.height()))
}

pub(crate) trait PaintInput {
    /// Generated tile fragments use resources, not source-selection addresses or
    /// source shadow layers. Instrumentation can retain its receipt separately.
    fn tile_input(&self) -> impl PaintInput {
        TileResources(self.images())
    }

    // Default hooks monomorphize to no work on the existing unmeasured APIs.
    fn painted_canvas(&self, _width: u32, _height: u32) {}
    fn scheduled_fragment(&self) {}
    fn own_paint(&self, _fragment: &Fragment) {}
    fn opacity_group_alpha(&self, fragment: &Fragment) -> f32 {
        fragment.opacity
    }
    fn opacity_group_begin(&self, _fragment: &Fragment) {}
    fn opacity_group_composited(&self, _fragment: &Fragment) {}

    /// Suppress own content only; traversal and ancestor contexts remain active.
    fn paints_own(&self, _fragment: &Fragment) -> bool {
        true
    }

    fn polygon_style(
        &self,
        _fragment: &Fragment,
    ) -> Option<&turbo_dom_layout::layout::value::PolygonSpec> {
        None
    }

    fn images(&self) -> &DecodedAssets;
    fn layers(&self) -> Option<&ShadowLayers> {
        None
    }
    fn multiple(&self, fragment: &Fragment) -> bool {
        self.layers()
            .is_some_and(|layers| layers.contains_key(&fragment.node_id))
    }
    fn shadows<'a>(&'a self, fragment: &'a Fragment) -> &'a [BoxShadow] {
        for_fragment(fragment, self.layers())
    }
}

struct TileResources<'a>(&'a DecodedAssets);
impl PaintInput for TileResources<'_> {
    fn images(&self) -> &DecodedAssets {
        self.0
    }
}

impl PaintInput for DecodedAssets {
    fn images(&self) -> &DecodedAssets {
        self
    }
}

pub(crate) struct PaintContext<'a> {
    pub(crate) images: &'a DecodedAssets,
    pub(crate) layers: &'a ShadowLayers,
    pub(crate) polygons: Option<&'a PolygonStyles>,
}

impl PaintInput for PaintContext<'_> {
    fn images(&self) -> &DecodedAssets {
        self.images
    }
    fn layers(&self) -> Option<&ShadowLayers> {
        Some(self.layers)
    }
    fn polygon_style(
        &self,
        fragment: &Fragment,
    ) -> Option<&turbo_dom_layout::layout::value::PolygonSpec> {
        self.polygons
            .and_then(|styles| styles.get(&fragment.node_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbo_dom_layout::layout::value::BorderEdges;
    use turbo_dom_layout::{BorderRadii, ComputedStyle, Rgba, StyledElement, Tag};

    fn shadow(offset: i32) -> BoxShadow {
        BoxShadow {
            offset_x: offset,
            offset_y: offset,
            blur: 0,
            spread: 0,
            color: Rgba::BLACK,
            inset: false,
        }
    }

    fn frame(id: u32, painted: bool) -> Fragment {
        Fragment::new(
            NodeId(id),
            10.0,
            20.0,
            40.0,
            30.0,
            FragmentContent::Box {
                background: None,
                border: BorderEdges::default(),
                border_radius: BorderRadii::default(),
                shadow: painted.then(|| shadow(1)),
                gradient: None,
                transform: None,
            },
        )
    }

    fn styled(source: Option<Handle>, value: &str, children: Vec<StyledNode>) -> StyledNode {
        StyledNode::Element(StyledElement {
            tag: Tag::Html("div".into()),
            attrs: vec![],
            style: ComputedStyle::from_pairs([("box-shadow", value)]),
            children,
            source,
        })
    }

    #[test]
    fn static_path_proof_checks_parent_namespace_and_zoom() {
        fn find_mut(nodes: &mut [StyledNode], source: Handle) -> Option<&mut StyledElement> {
            for node in nodes {
                if let StyledNode::Element(element) = node {
                    if element.source == Some(source) {
                        return Some(element);
                    }
                    if let Some(found) = find_mut(&mut element.children, source) {
                        return Some(found);
                    }
                }
            }
            None
        }
        let html = "<body><div id=p><div id=a style='clip-path:path(&quot;M0 0 L50 0 L0 50 Z&quot;)'></div></div><div id=q><div id=b></div></div><svg id=s style='clip-path:path(&quot;M0 0 L50 0 L0 50 Z&quot;)'></svg></body>";
        let tree = turbo_dom_layout::parse_html_tree(html);
        let a = tree.query_selector("#a").unwrap();
        let b = tree.query_selector("#b").unwrap();
        let svg = tree.query_selector("#s").unwrap();
        let make = || {
            turbo_dom_layout::style_html_tree(
                &tree,
                "",
                200.0,
                &turbo_dom_layout::HtmlOptions::default(),
            )
        };
        let mut normal = make();
        certify_static_paths(&mut normal, &tree);
        assert!(turbo_dom_layout::layout::value::polygon_spec(
            &find_mut(&mut normal, a).unwrap().style
        )
        .is_some());
        assert!(turbo_dom_layout::layout::value::polygon_spec(
            &find_mut(&mut normal, svg).unwrap().style
        )
        .is_none());
        let mut changed_parent = make();
        find_mut(&mut changed_parent, a).unwrap().source = Some(b);
        certify_static_paths(&mut changed_parent, &tree);
        assert!(turbo_dom_layout::layout::value::polygon_spec(
            &find_mut(&mut changed_parent, b).unwrap().style
        )
        .is_none());
        let mut zoomed = make();
        let parent = tree.query_selector("#p").unwrap();
        find_mut(&mut zoomed, parent).unwrap().style = ComputedStyle::from_pairs([("zoom", "2")]);
        certify_static_paths(&mut zoomed, &tree);
        assert!(turbo_dom_layout::layout::value::polygon_spec(
            &find_mut(&mut zoomed, a).unwrap().style
        )
        .is_none());
    }

    #[test]
    fn bounded_arc_without_source_fails_closed() {
        fn lose_source(nodes: &mut [StyledNode], source: Handle) {
            for node in nodes {
                if let StyledNode::Element(element) = node {
                    if element.source == Some(source) {
                        element.source = None;
                    }
                    lose_source(&mut element.children, source);
                }
            }
        }
        let tree = turbo_dom_layout::parse_html_tree(
            "<div id=a style='clip-path:path(&quot;M0 50 A50 50 0 0 1 100 50 Z&quot;)'></div>",
        );
        let source = tree.query_selector("#a").unwrap();
        let mut nodes = turbo_dom_layout::style_html_tree(
            &tree,
            "",
            200.0,
            &turbo_dom_layout::HtmlOptions::default(),
        );
        certify_static_paths(&mut nodes, &tree);
        lose_source(&mut nodes, source);
        let mut found = SourcePolygons::new();
        let mut admission = PaintAdmission::default();
        collect_polygons(&nodes, &mut found, &mut admission);
        assert!(admission.unavailable_vector_clips);
        assert!(found.is_empty());
    }

    #[test]
    fn synthetic_style_ancestors_do_not_hide_owned_descendants() {
        let tree = turbo_dom_layout::turbo_dom::Tree::parse("<div id=a></div><div id=b></div>");
        let a = tree.query_selector("#a").unwrap();
        let b = tree.query_selector("#b").unwrap();
        let nodes = [styled(
            None,
            "1px 1px red,2px 2px blue",
            vec![
                StyledNode::Text("text".into()),
                styled(Some(a), "1em 2em red,3px 4px blue", vec![]),
                styled(Some(b), "1px 1px red", vec![]),
            ],
        )];
        let mut found = SourceLayers::new();
        collect(&nodes, 20.0, 200.0, &mut found);
        assert_eq!(found.len(), 1);
        assert_eq!((found[&a][0].offset_x, found[&a][0].offset_y), (20, 40));
        assert!(!found.contains_key(&b));
    }

    #[test]
    fn only_table_grids_inherit_the_nearest_real_source() {
        let tree =
            turbo_dom_layout::turbo_dom::Tree::parse("<table id=a></table><table id=b></table>");
        let a = tree.query_selector("#a").unwrap();
        let b = tree.query_selector("#b").unwrap();
        let layers = SourceLayers::from([
            (a, vec![shadow(1), shadow(2)]),
            (b, vec![shadow(3), shadow(4)]),
        ]);
        let mut root = frame(0, false);
        let mut nested = frame(3, false);
        let mut anonymous = frame(6, false);
        anonymous.children.push(frame(7, true));
        nested.children = vec![frame(4, true), frame(5, true), anonymous];
        root.children = vec![frame(1, true), frame(2, true), nested];
        let mut sources = NodeSources::default();
        sources
            .elements
            .extend([(NodeId(0), a), (NodeId(3), b), (NodeId(5), a)]);
        sources
            .table_grids
            .extend([NodeId(1), NodeId(4), NodeId(7)]);
        let mapped = remap(Some(&sources), &layers, &root);
        assert_eq!(mapped.len(), 4);
        assert_eq!(mapped[&NodeId(1)], layers[&a]);
        assert_eq!(mapped[&NodeId(5)], layers[&a]);
        assert_eq!(mapped[&NodeId(4)], layers[&b]);
        assert_eq!(mapped[&NodeId(7)], layers[&b]);
        assert!(
            !mapped.contains_key(&NodeId(2)),
            "ordinary anonymous boxes must not duplicate a parent's shadows"
        );
        assert!(remap(None, &layers, &root).is_empty());
        assert!(remap(Some(&sources), &SourceLayers::new(), &root).is_empty());
    }

    #[test]
    fn invisible_layers_do_not_expand_opacity_bounds() {
        let f = frame(0, true);
        let visible = shadow(3);
        let mut transparent = shadow(10000);
        transparent.color.a = 0;
        let mut inset = shadow(-10000);
        inset.inset = true;
        assert_eq!(
            outer_bounds(&f, &[visible, transparent, inset]),
            outer_bounds(&f, &[visible])
        );
        assert_eq!(outer_bounds(&f, &[transparent, inset]), None);
        for width in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let mut invalid = f.clone();
            invalid.width = width;
            assert_eq!(outer_bounds(&invalid, &[visible]), None);
        }
    }

    #[test]
    fn legacy_paint_input_and_unrelated_metadata_keep_the_fragment_shadow() {
        let images = DecodedAssets::new();
        let f = frame(10, true);
        let layers = ShadowLayers::from([(NodeId(11), vec![shadow(5), shadow(6)])]);
        let context = PaintContext {
            images: &images,
            layers: &layers,
            polygons: None,
        };
        assert!(!images.multiple(&f));
        assert!(!context.multiple(&f));
        assert_eq!(images.shadows(&f), &[shadow(1)]);
        assert_eq!(context.shadows(&f), images.shadows(&f));
        assert_eq!(images.shadows(&frame(12, false)), []);
        assert!(context.images().is_empty());
    }
}

#[cfg(test)]
mod percentage_parent_font_regression {
    use super::*;
    use turbo_dom_layout::{ComputedStyle, StyledElement, Tag};
    #[test]
    fn collection_preserves_percentage_font_inheritance() {
        let tree = turbo_dom_layout::turbo_dom::Tree::parse("<div></div>");
        let child = tree.query_selector("div").unwrap();
        let node = |style, source, children| {
            StyledNode::Element(StyledElement {
                tag: Tag::Html("div".into()),
                attrs: vec![],
                style,
                children,
                source,
            })
        };
        let nodes = [node(
            ComputedStyle::from_pairs([("font-size", "200%")]),
            None,
            vec![node(
                ComputedStyle::from_pairs([("box-shadow", "1em 1em red,2em 2em blue")]),
                Some(child),
                vec![],
            )],
        )];
        let mut found = SourceLayers::new();
        collect(&nodes, 16., 100., &mut found);
        assert_eq!(
            (found[&child][0].offset_x, found[&child][1].offset_x),
            (32, 64)
        );
    }
}

#[cfg(test)]
mod static_path_source_contracts {
    use super::*;
    use turbo_dom_layout::{ComputedStyle, StyledElement, Tag};

    #[test]
    fn synthetic_nodes_cannot_gain_native_path_zoom_proof() {
        let tree = turbo_dom_layout::turbo_dom::Tree::parse("<div></div>");
        let mut nodes = [StyledNode::Element(StyledElement {
            tag: Tag::Html("div".into()),
            attrs: vec![],
            style: ComputedStyle::from_pairs([("clip-path", "path(\"M0 0 L10 0 L0 10 Z\")")]),
            children: vec![],
            source: None,
        })];
        certify_static_paths(&mut nodes, &tree);
        let StyledNode::Element(element) = &nodes[0] else {
            panic!("element fixture");
        };
        assert!(turbo_dom_layout::layout::value::polygon_spec(&element.style).is_none());
    }
}

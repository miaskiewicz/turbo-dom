//! Paint evidence must be derived before computed styles disappear into boxes.
use super::{SourceId, SourceIdentity};
use crate::layout::value::{box_shadow_layers, parse_px, ResolveCtx};
use crate::{BoxShadow, Fragment, FragmentContent, NodeId, StyledNode};
use std::collections::{BTreeMap, HashMap};

/// A declaration unsupported by isolated raster component compositing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsupportedPaintEffect {
    pub path: Vec<usize>,
    pub property: String,
    pub value: String,
}

/// Private-construction evidence from one exact styled-tree/layout capture.
/// This certifies only the modeled raster paint effects, never browser parity,
/// closed-shadow access, or the completeness of an embedder's live-tree capture.
/// Partial source maps remain usable for geometry but cannot isolate own paint.
pub struct SnapshotPaintMetadata {
    complete_sources: bool,
    unsupported: Vec<UnsupportedPaintEffect>,
    source_shadows: BTreeMap<SourceId, Vec<BoxShadow>>,
    layers: HashMap<NodeId, Vec<BoxShadow>>,
    complete_layers: bool,
}

impl SnapshotPaintMetadata {
    #[must_use]
    pub fn supports_component_paint(&self) -> bool {
        self.complete_sources && self.complete_layers && self.unsupported.is_empty()
    }
    #[must_use]
    pub fn unsupported_effects(&self) -> &[UnsupportedPaintEffect] {
        &self.unsupported
    }
    #[must_use]
    pub fn shadow_layers(&self) -> &HashMap<NodeId, Vec<BoxShadow>> {
        &self.layers
    }

    pub(super) fn remap(&mut self, f: &Fragment, owners: &HashMap<NodeId, Option<SourceId>>) {
        if let FragmentContent::Box {
            shadow: Some(first),
            ..
        } = &f.content
        {
            let owner = owners.get(&f.node_id).copied().flatten();
            if let Some(layers) = owner.and_then(|id| self.source_shadows.get(&id)) {
                if layers.first() == Some(first) {
                    self.layers.insert(f.node_id, layers.clone());
                } else {
                    self.complete_layers = false;
                }
            } else {
                self.complete_layers = false;
            }
        }
        for child in &f.children {
            self.remap(child, owners);
        }
    }
}

pub(super) fn capture(
    styled: &[StyledNode],
    identities: &[SourceIdentity],
    width: f32,
) -> SnapshotPaintMetadata {
    let ids = identities.iter().map(|i| (i.path.clone(), i.id)).collect();
    let mut metadata = SnapshotPaintMetadata {
        complete_sources: true,
        unsupported: Vec::new(),
        source_shadows: BTreeMap::new(),
        layers: HashMap::new(),
        complete_layers: true,
    };
    visit(styled, &mut Vec::new(), 16.0, width, &ids, &mut metadata);
    metadata
}

fn visit(
    nodes: &[StyledNode],
    path: &mut Vec<usize>,
    parent_font: f32,
    width: f32,
    ids: &BTreeMap<Vec<usize>, SourceId>,
    output: &mut SnapshotPaintMetadata,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        let id = ids.get(path);
        output.complete_sources &= id.is_some();
        if let StyledNode::Element(element) = node {
            let font = element
                .style
                .get("font-size")
                .and_then(|v| parse_px(v, parent_font))
                .unwrap_or(parent_font);
            // A native presentation context can carry effect-class evidence that
            // is not reconstructible from the sampled scalar declarations.
            if element.style.has_stacking_context() {
                output.unsupported.push(UnsupportedPaintEffect {
                    path: path.clone(),
                    property: "-internal-presentation-context".into(),
                    value: "unclassified".into(),
                });
            }
            for (property, value) in element.style.iter() {
                if unsupported(property, value, font) {
                    output.unsupported.push(UnsupportedPaintEffect {
                        path: path.clone(),
                        property: property.into(),
                        value: value.into(),
                    });
                }
            }
            if let Some(id) = id {
                let layers = box_shadow_layers(
                    &element.style,
                    ResolveCtx {
                        parent_font_size: parent_font,
                        cb_width: width,
                    },
                );
                if !layers.is_empty() {
                    output.source_shadows.insert(*id, layers);
                }
            }
            visit(&element.children, path, font, width, ids, output);
        }
        path.pop();
    }
}

fn unsupported(property: &str, value: &str, font: f32) -> bool {
    match property {
        "transform" => return !supported_transform(value, font),
        "transform-origin" => return value.split_whitespace().count() > 2,
        "contain" => {
            return value
                .to_ascii_lowercase()
                .split_ascii_whitespace()
                .any(|token| matches!(token, "paint" | "strict" | "content"))
        }
        "transition-duration" | "transition-delay" | "animation-duration" | "animation-delay" => {
            return !value
                .split(',')
                .all(|token| matches!(token.trim(), "0" | "0s" | "0ms"));
        }
        _ => {}
    }
    let inactive = match property {
        "filter"
        | "backdrop-filter"
        | "-webkit-backdrop-filter"
        | "perspective"
        | "clip-path"
        | "mask"
        | "mask-image"
        | "-webkit-mask"
        | "-webkit-mask-image"
        | "text-shadow"
        | "border-image-source"
        | "animation-name"
        | "animation"
        | "transition"
        | "view-transition-name"
        | "translate"
        | "rotate"
        | "scale"
        | "transition-property" => "none",
        "mix-blend-mode" | "background-blend-mode" => "normal",
        "transform-style" => "flat",
        _ => return false,
    };
    !value.trim().eq_ignore_ascii_case(inactive)
}

// A narrow certificate, not a second permissive transform implementation.
// The legacy layout parser intentionally approximates lists/3D and ignores
// unknown functions. Only fully consumed single 2D functions are certified here.
fn supported_transform(value: &str, font: f32) -> bool {
    let value = value.trim();
    if value.eq_ignore_ascii_case("none") {
        return true;
    }
    let Some((name, rest)) = value.split_once('(') else {
        return false;
    };
    let Some(arguments) = rest.strip_suffix(')') else {
        return false;
    };
    if arguments.contains(['(', ')']) {
        return false;
    }
    let arguments: Vec<_> = arguments.split(',').map(str::trim).collect();
    let name = name.trim().to_ascii_lowercase();
    supported_function(&name, &arguments, font)
}

fn supported_function(name: &str, arguments: &[&str], font: f32) -> bool {
    match name {
        "translate" => {
            (1..=2).contains(&arguments.len()) && arguments.iter().all(|v| finite_length(v, font))
        }
        "translatex" | "translatey" => arguments.len() == 1 && finite_length(arguments[0], font),
        "scale" => (1..=2).contains(&arguments.len()) && arguments.iter().all(|v| finite_number(v)),
        "scalex" | "scaley" => arguments.len() == 1 && finite_number(arguments[0]),
        "matrix" => arguments.len() == 6 && arguments.iter().all(|v| finite_number(v)),
        "rotate" | "rotatez" | "skewx" | "skewy" => {
            arguments.len() == 1 && finite_angle(arguments[0])
        }
        _ => false,
    }
}

fn finite_number(value: &str) -> bool {
    value.parse::<f32>().is_ok_and(f32::is_finite)
}
fn finite_length(value: &str, font: f32) -> bool {
    crate::layout::value::parse_length_pct(value, font)
        .and_then(|length| length.resolve(1.0))
        .is_some_and(f32::is_finite)
}
fn finite_angle(value: &str) -> bool {
    for (unit, factor) in [
        ("deg", 1.0),
        ("grad", 0.9),
        ("turn", 360.0),
        ("rad", 180.0 / std::f32::consts::PI),
    ] {
        if let Some(number) = value.strip_suffix(unit) {
            return number
                .trim()
                .parse::<f32>()
                .is_ok_and(|v| (v * factor).is_finite());
        }
    }
    finite_number(value)
}

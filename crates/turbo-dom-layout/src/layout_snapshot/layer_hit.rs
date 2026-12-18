//! Bounded single-frame native hit observations with conservative admission.
use std::collections::{BTreeMap, BTreeSet};

use turbo_dom::Tree;

use super::{
    GeometryKind, LayerCaptureIdentity, LayerNestedScrollEvidence, LayerStackSnapshot,
    LayoutSnapshot, SourceId, SourceKind,
};
use crate::cssom_view::scroll::SourceStyles;

/// Host-attested complete, clamped scroll state for one exact document revision.
/// Every element style ID must have an entry. HTML/body entries must be zero;
/// the root viewport offset is supplied separately and must belong to `root`.
pub struct LayerNativeHitScroll {
    pub identity: LayerCaptureIdentity,
    pub root: SourceId,
    pub viewport: [f64; 2],
    pub element_offsets: BTreeMap<SourceId, [f64; 2]>,
}

/// One native front-to-back hit observation. This is not browser parity or an action guarantee.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerNativeHitObservation {
    pub identity: LayerCaptureIdentity,
    pub point_css_px: [f64; 2],
    /// First native hit before the output limit; not an interactability guarantee.
    pub native_top_source_id: Option<u64>,
    pub source_ids_front_to_back: Vec<u64>,
    pub hits_truncated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LayerNativeHitError {
    #[error("hit observation identity or revision does not match")]
    IdentityMismatch,
    #[error("zero root and nested scroll evidence is unavailable")]
    ScrollUnavailable,
    #[error("hit point is invalid")]
    InvalidPoint,
    #[error("layer capture is incomplete or over budget")]
    CaptureUnavailable,
    #[error("document structure or participant is unsupported")]
    UnsupportedDocument,
    #[error("source style, parent or identity does not match the capture")]
    StyleMismatch,
    #[error("participant style is unsupported for guarded native hit testing")]
    UnsupportedStyle,
    #[error("native hit testing could not resolve the point")]
    NativeHitUnavailable,
    #[error("native hit result could not be joined to the layer capture")]
    InvalidJoin,
}

fn css_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\u{c}'])
}

fn initial_or_absent(style: &crate::ComputedStyle, property: &str, allowed: &[&str]) -> bool {
    style.get(property).is_none_or(|value| {
        allowed
            .iter()
            .any(|allowed| css_trim(value).eq_ignore_ascii_case(allowed))
    })
}

// A narrow canonical 2D profile; geometry still comes from the capture.
fn guarded_matrix_transform(style: &crate::ComputedStyle) -> bool {
    if initial_or_absent(style, "transform", &["none"]) {
        return true;
    }
    let value = css_trim(style.get("transform").unwrap_or(""));
    let Some(inner) = value
        .strip_prefix("matrix(")
        .and_then(|v| v.strip_suffix(')'))
    else {
        return false;
    };
    let mut values = [0.0_f64; 6];
    let mut count = 0;
    for (index, part) in inner.split(',').enumerate() {
        if index >= 6 {
            return false;
        }
        let Some(value) = guarded_matrix_number(part, index) else {
            return false;
        };
        values[index] = value;
        count += 1;
    }
    let determinant = values[0] * values[3] - values[1] * values[2];
    count == 6 && determinant.is_finite() && determinant.abs() >= 1.0 / 4096.0
}

fn guarded_matrix_number(part: &str, index: usize) -> Option<f64> {
    let mut input = cssparser::ParserInput::new(part);
    let mut parser = cssparser::Parser::new(&mut input);
    if !matches!(parser.next(),Ok(cssparser::Token::Number{value,..}) if value.is_finite())
        || parser.expect_exhausted().is_err()
    {
        return None;
    }
    let value = css_trim(part).parse::<f64>().ok()?;
    if !value.is_finite() || value.abs() > if index < 4 { 16.0 } else { 131_072.0 } {
        return None;
    }
    Some(value)
}

#[derive(Clone, Copy)]
enum CaptureProfile {
    Hit { scroll: bool },
    Rounded,
    Affine,
    Vector,
}

impl CaptureProfile {
    fn flags(self) -> (bool, bool, bool, bool) {
        match self {
            Self::Hit { scroll } => (scroll, false, false, false),
            Self::Rounded => (true, true, false, false),
            Self::Affine => (true, true, true, false),
            Self::Vector => (true, true, true, true),
        }
    }
}

fn guarded_style(style: &crate::ComputedStyle, tag: &str, profile: CaptureProfile) -> bool {
    let (allow_scroll, allow_rounded, allow_matrix, allow_vector) = profile.flags();
    if !style.has_html_clip_reference() || style.has_stacking_context() {
        return false;
    }
    guarded_basic_style(style, tag, allow_scroll)
        && guarded_overflow_style(style, tag, allow_scroll)
        && guarded_effects(style, allow_matrix, allow_vector)
        && guarded_clip_margins(style)
        && (allow_rounded || guarded_zero_radii(style))
}

fn guarded_basic_style(style: &crate::ComputedStyle, tag: &str, allow_scroll: bool) -> bool {
    let allowed_display: &[&str] = if tag == "span" {
        &["inline", "none"]
    } else {
        &["block", "none"]
    };
    initial_or_absent(style, "display", allowed_display)
        && [
            ("zoom", &["1", "normal"][..]),
            ("visibility", &["visible", "hidden", "collapse"][..]),
            ("pointer-events", &["auto", "none"][..]),
            ("clip", &["auto"][..]),
            ("transform-style", &["flat"][..]),
            ("content-visibility", &["visible"][..]),
            ("contain", &["none"][..]),
            ("will-change", &["auto"][..]),
        ]
        .iter()
        .all(|(property, allowed)| initial_or_absent(style, property, allowed))
        && (!allow_scroll || initial_or_absent(style, "scrollbar-gutter", &["auto"]))
}

fn guarded_overflow_style(style: &crate::ComputedStyle, tag: &str, allow_scroll: bool) -> bool {
    let allowed: &[&str] = if allow_scroll && tag == "div" {
        &["visible", "hidden"]
    } else {
        &["visible"]
    };
    initial_or_absent(style, "overflow", allowed)
        && ["overflow-x", "overflow-y"].iter().all(|property| {
            style.get(property).is_none_or(|value| {
                allowed
                    .iter()
                    .any(|allowed| value.eq_ignore_ascii_case(allowed))
            })
        })
        && (!allow_scroll || guarded_scroll_style(style))
}

fn guarded_scroll_style(style: &crate::ComputedStyle) -> bool {
    crate::cssom_view::scroll::overflow(style, "overflow-x")
        == crate::cssom_view::scroll::overflow(style, "overflow-y")
        && style
            .get("position")
            .is_none_or(|value| matches!(value, "static" | "relative" | "absolute"))
        && initial_or_absent(style, "direction", &["ltr"])
        && initial_or_absent(style, "writing-mode", &["horizontal-tb"])
}

fn guarded_effects(style: &crate::ComputedStyle, allow_matrix: bool, allow_vector: bool) -> bool {
    for property in [
        "transform",
        "perspective",
        "translate",
        "rotate",
        "scale",
        "offset-path",
        "clip-path",
        "mask",
        "mask-image",
        "-webkit-mask",
        "-webkit-mask-image",
        "filter",
        "backdrop-filter",
        "-webkit-backdrop-filter",
    ] {
        if property == "transform" && allow_matrix {
            if !guarded_matrix_transform(style) {
                return false;
            }
        } else if property == "clip-path" && allow_vector {
            if !guarded_vector_clip(style, property) {
                return false;
            }
        } else if !initial_or_absent(style, property, &["none"]) {
            return false;
        }
    }
    true
}

fn guarded_vector_clip(style: &crate::ComputedStyle, property: &str) -> bool {
    if initial_or_absent(style, property, &["none"]) {
        return true;
    }
    let value = css_trim(style.get(property).unwrap_or(""));
    value.starts_with("polygon(") || value.starts_with("path(")
}

fn guarded_clip_margins(style: &crate::ComputedStyle) -> bool {
    for property in [
        "overflow-clip-margin",
        "overflow-clip-margin-top",
        "overflow-clip-margin-right",
        "overflow-clip-margin-bottom",
        "overflow-clip-margin-left",
        "overflow-clip-margin-block-start",
        "overflow-clip-margin-block-end",
        "overflow-clip-margin-inline-start",
        "overflow-clip-margin-inline-end",
    ] {
        if let Some(value) = style.get(property) {
            let value = css_trim(value);
            let number = value.strip_suffix("px").unwrap_or(value);
            if !number
                .parse::<f32>()
                .is_ok_and(|number| number.is_finite() && number == 0.0)
            {
                return false;
            }
        }
    }
    true
}

fn guarded_zero_radii(style: &crate::ComputedStyle) -> bool {
    for property in [
        "border-radius",
        "border-top-left-radius",
        "border-top-right-radius",
        "border-bottom-right-radius",
        "border-bottom-left-radius",
        "border-start-start-radius",
        "border-start-end-radius",
        "border-end-start-radius",
        "border-end-end-radius",
    ] {
        if let Some(value) = style.get(property) {
            for token in value.split_ascii_whitespace().filter(|token| *token != "/") {
                let number = token
                    .strip_suffix("px")
                    .or_else(|| token.strip_suffix('%'))
                    .unwrap_or(token);
                if !number
                    .parse::<f32>()
                    .is_ok_and(|number| number.is_finite() && number == 0.0)
                {
                    return false;
                }
            }
        }
    }
    true
}

fn native_layer_scroll_offsets(
    tree: &Tree,
    styles: &SourceStyles,
    identity: &LayerCaptureIdentity,
    scroll: &LayerNativeHitScroll,
) -> Result<BTreeMap<SourceId, [f64; 2]>, LayerNativeHitError> {
    use LayerNativeHitError as Error;
    if scroll.identity != *identity {
        return Err(Error::IdentityMismatch);
    }
    validate_scroll_inventory(tree, styles, scroll)?;
    if !valid_scroll_offset(scroll.viewport) {
        return Err(Error::ScrollUnavailable);
    }
    let mut total = scroll.viewport;
    for (id, offset) in &scroll.element_offsets {
        accumulate_scroll_offset(&mut total, *offset)?;
        validate_scroll_entry(styles, *id, *offset)?;
    }
    let mut offsets = scroll.element_offsets.clone();
    offsets.insert(crate::cssom_view::scroll::VIEWPORT, scroll.viewport);
    Ok(offsets)
}

fn validate_scroll_inventory(
    tree: &Tree,
    styles: &SourceStyles,
    scroll: &LayerNativeHitScroll,
) -> Result<(), LayerNativeHitError> {
    use LayerNativeHitError as Error;
    if tree.compat_mode() != "CSS1Compat"
        || styles.len() > 4096
        || scroll.element_offsets.len() != styles.len()
        || styles
            .keys()
            .any(|id| !scroll.element_offsets.contains_key(id))
    {
        return Err(Error::ScrollUnavailable);
    }
    let root = styles.get(&scroll.root).ok_or(Error::ScrollUnavailable)?;
    if root.tag != "html" || root.parent.is_some() {
        return Err(Error::ScrollUnavailable);
    }
    Ok(())
}

fn valid_scroll_offset(offset: [f64; 2]) -> bool {
    offset.into_iter().all(|value| {
        value.is_finite() && (0.0..=131_072.0).contains(&value) && (value * 64.0).fract() == 0.0
    })
}

fn accumulate_scroll_offset(
    total: &mut [f64; 2],
    offset: [f64; 2],
) -> Result<(), LayerNativeHitError> {
    use LayerNativeHitError as Error;
    for axis in 0..2 {
        total[axis] += offset[axis];
        if total[axis] > 131_072.0 {
            return Err(Error::ScrollUnavailable);
        }
    }
    Ok(())
}

fn validate_scroll_entry(
    styles: &SourceStyles,
    id: SourceId,
    offset: [f64; 2],
) -> Result<(), LayerNativeHitError> {
    use LayerNativeHitError as Error;
    let entry = styles.get(&id).ok_or(Error::ScrollUnavailable)?;
    if ["overflow", "overflow-x", "overflow-y"].iter().any(|name| {
        entry
            .style
            .get(name)
            .is_some_and(|value| value.len() > 1024)
    }) {
        return Err(Error::ScrollUnavailable);
    }
    if !valid_scroll_offset(offset)
        || (matches!(entry.tag.as_str(), "html" | "body" | "head" | "span") && offset != [0.0, 0.0])
        || (offset != [0.0, 0.0]
            && crate::cssom_view::scroll::overflow(&entry.style, "overflow-x") == "visible")
    {
        return Err(Error::ScrollUnavailable);
    }
    Ok(())
}

fn capture_layer_source_ids(
    layers: &LayerStackSnapshot,
) -> Result<BTreeSet<SourceId>, LayerNativeHitError> {
    use LayerNativeHitError as Error;
    let mut captured_sources = BTreeSet::new();
    let mut fragment_ids = BTreeSet::new();
    for item in &layers.items {
        if item.fragment_id >= layers.total_items || !fragment_ids.insert(item.fragment_id) {
            return Err(Error::InvalidJoin);
        }
        if let Some(source) = item.source_id {
            captured_sources.insert(SourceId(source));
        }
    }
    Ok(captured_sources)
}

struct NativeCaptureWalk<'a> {
    snapshot: &'a LayoutSnapshot,
    tree: &'a Tree,
    styles: &'a SourceStyles,
    document: u32,
    profile: CaptureProfile,
    tree_nodes: BTreeSet<SourceId>,
    text_nodes: BTreeSet<SourceId>,
    text_bytes: usize,
    style_bytes: usize,
    inline_fragment_scans: usize,
}

impl<'a> NativeCaptureWalk<'a> {
    fn new(
        snapshot: &'a LayoutSnapshot,
        tree: &'a Tree,
        styles: &'a SourceStyles,
        document: u32,
        profile: CaptureProfile,
    ) -> Self {
        Self {
            snapshot,
            tree,
            styles,
            document,
            profile,
            tree_nodes: BTreeSet::new(),
            text_nodes: BTreeSet::new(),
            text_bytes: 0,
            style_bytes: 0,
            inline_fragment_scans: 0,
        }
    }

    fn walk_tree(&mut self) -> Result<(), LayerNativeHitError> {
        let mut pending = vec![(self.tree.root(), 0usize)];
        let mut visited = 0usize;
        while let Some((node, depth)) = pending.pop() {
            visited += 1;
            if visited > 4096 || depth > 64 {
                return Err(LayerNativeHitError::UnsupportedDocument);
            }
            self.validate_node(node)?;
            self.queue_children(node, depth, visited, &mut pending)?;
        }
        Ok(())
    }

    fn queue_children(
        &self,
        node: turbo_dom::Handle,
        depth: usize,
        visited: usize,
        pending: &mut Vec<(turbo_dom::Handle, usize)>,
    ) -> Result<(), LayerNativeHitError> {
        let mut child = self.tree.first_child(node);
        while let Some(current) = child {
            if pending.len() >= 4096usize.saturating_sub(visited) {
                return Err(LayerNativeHitError::UnsupportedDocument);
            }
            pending.push((current, depth + 1));
            child = self.tree.next_sibling(current);
        }
        Ok(())
    }

    fn validate_node(&mut self, node: turbo_dom::Handle) -> Result<(), LayerNativeHitError> {
        match self.tree.node_type_id(node) {
            9 | 10 => Ok(()),
            1 => self.validate_element(node),
            3 => self.validate_text(node),
            _ => Err(LayerNativeHitError::UnsupportedDocument),
        }
    }

    fn validate_element(&mut self, node: turbo_dom::Handle) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        validate_capture_element_kind(self.tree, node)?;
        let id = crate::live::source_id(self.document, node);
        if !self.tree_nodes.insert(id) {
            return Err(Error::UnsupportedDocument);
        }
        let entry = self.styles.get(&id).ok_or(Error::StyleMismatch)?;
        self.validate_element_identity(node, id, entry)?;
        validate_capture_style_budget(&entry.style, &mut self.style_bytes)?;
        if !guarded_style(&entry.style, &entry.tag, self.profile) {
            return Err(Error::UnsupportedStyle);
        }
        if entry.tag == "span" {
            self.validate_inline_source(id)?;
        }
        Ok(())
    }

    fn validate_element_identity(
        &self,
        node: turbo_dom::Handle,
        id: SourceId,
        entry: &crate::cssom_view::scroll::SourceStyle,
    ) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        if entry.tag != self.tree.local_name(node).unwrap_or_default()
            || entry.zoom != 1.0
            || !self.snapshot.matches_native_hit_style(id, &entry.style)
        {
            return Err(Error::StyleMismatch);
        }
        let expected_parent = self.tree.parent(node).and_then(|parent| {
            (self.tree.node_type_id(parent) == 1)
                .then(|| crate::live::source_id(self.document, parent))
        });
        if entry.parent != expected_parent {
            return Err(Error::StyleMismatch);
        }
        Ok(())
    }

    fn validate_inline_source(&mut self, id: SourceId) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        let source = self.snapshot.source(id).ok_or(Error::StyleMismatch)?;
        self.inline_fragment_scans = self
            .inline_fragment_scans
            .saturating_add(source.fragment_indices.len());
        if source.fragment_indices.len() > 256 || self.inline_fragment_scans > 65_536 {
            return Err(Error::UnsupportedDocument);
        }
        let count = source
            .fragment_indices
            .iter()
            .filter(|&&index| {
                self.snapshot
                    .fragments()
                    .get(index)
                    .is_some_and(|fragment| {
                        fragment.kind == GeometryKind::BorderBox && fragment.source_id == Some(id)
                    })
            })
            .take(2)
            .count();
        if count > 1 {
            return Err(Error::UnsupportedDocument);
        }
        Ok(())
    }

    fn validate_text(&mut self, node: turbo_dom::Handle) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        let id = crate::live::source_id(self.document, node);
        let Some(value) = self.tree.node_value_borrowed(node) else {
            return Err(Error::StyleMismatch);
        };
        self.text_bytes = self.text_bytes.saturating_add(value.len());
        if value.len() > 4096 || self.text_bytes > 65_536 {
            return Err(Error::UnsupportedDocument);
        }
        self.validate_text_identity(node, id)?;
        Ok(())
    }

    fn validate_text_identity(
        &mut self,
        node: turbo_dom::Handle,
        id: SourceId,
    ) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        let source = self
            .snapshot
            .source(id)
            .filter(|source| source.kind == SourceKind::Text)
            .ok_or(Error::StyleMismatch)?;
        let parent = self
            .tree
            .parent(node)
            .filter(|parent| self.tree.node_type_id(*parent) == 1)
            .ok_or(Error::StyleMismatch)?;
        let parent_id = crate::live::source_id(self.document, parent);
        let parent_source = self
            .snapshot
            .source(parent_id)
            .ok_or(Error::StyleMismatch)?;
        if !valid_capture_text_provenance(self.snapshot, self.tree, node, id, source, parent_source)
            || !self.text_nodes.insert(id)
        {
            return Err(Error::StyleMismatch);
        }
        Ok(())
    }
}

fn validate_capture_element_kind(
    tree: &Tree,
    node: turbo_dom::Handle,
) -> Result<(), LayerNativeHitError> {
    if tree.namespace_uri(node) != Some("http://www.w3.org/1999/xhtml")
        || !matches!(
            tree.local_name(node),
            Some("html" | "head" | "body" | "div" | "span")
        )
        || tree.shadow_root(node).is_some()
        || tree.local_attributes(node).take(129).count() > 128
        || tree.has_attribute(node, "inert")
        || tree.has_attribute(node, "popover")
        || (tree.local_name(node) == Some("head") && tree.first_child(node).is_some())
    {
        return Err(LayerNativeHitError::UnsupportedDocument);
    }
    Ok(())
}

fn validate_capture_style_budget(
    style: &crate::ComputedStyle,
    total: &mut usize,
) -> Result<(), LayerNativeHitError> {
    let mut properties = 0usize;
    for (name, value) in style.iter() {
        properties += 1;
        *total = total.saturating_add(name.len()).saturating_add(value.len());
        if properties > 256 || value.len() > 1024 || *total > 65_536 {
            return Err(LayerNativeHitError::UnsupportedStyle);
        }
    }
    Ok(())
}

fn valid_capture_text_provenance(
    snapshot: &LayoutSnapshot,
    tree: &Tree,
    node: turbo_dom::Handle,
    id: SourceId,
    source: &super::SnapshotSource,
    parent_source: &super::SnapshotSource,
) -> bool {
    source.path.len() == parent_source.path.len() + 1
        && source.path.starts_with(&parent_source.path)
        && snapshot.text_original_units(id).is_some()
        && snapshot.text_original_units(id) == tree.node_value_utf16(node).as_deref()
}

impl LayoutSnapshot {
    /// Observe the native front-to-back hit order for a deliberately narrow,
    /// complete HTML light-DOM capture. The host must pass the same physical
    /// document, exact source styles, identity and current revision used for the
    /// snapshot, and certify zero root/nested scroll. Matching labels alone cannot
    /// establish freshness. This path rejects unsupported participants and does
    /// not claim browser parity, frame traversal, retargeting or interactability.
    #[allow(clippy::too_many_arguments)]
    pub fn native_layer_hit_observation(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        root_scroll: [f64; 2],
        nested_scroll: LayerNestedScrollEvidence,
        point: [f64; 2],
        max_hits: usize,
    ) -> Result<LayerNativeHitObservation, LayerNativeHitError> {
        if root_scroll != [0.0, 0.0] || nested_scroll != LayerNestedScrollEvidence::AllZero {
            return Err(LayerNativeHitError::ScrollUnavailable);
        }
        self.native_layer_hit_observation_impl(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            &BTreeMap::new(),
            false,
            point,
            max_hits,
        )
    }

    /// Observe native hits with a complete host-attested effective scroll map.
    /// Values must be clamped, current at the same epoch and include every element;
    /// matching labels do not independently verify those host assertions. Only
    /// standards-mode, horizontal LTR, non-fixed/non-sticky and symmetric native
    /// overflow-hidden scrollers are admitted. Offsets must be multiples of 1/64px
    /// and sum to at most 131,072px per axis; unsupported states remain unavailable.
    #[allow(clippy::too_many_arguments)]
    pub fn native_layer_hit_observation_with_scroll(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &LayerNativeHitScroll,
        point: [f64; 2],
        max_hits: usize,
    ) -> Result<LayerNativeHitObservation, LayerNativeHitError> {
        let offsets = native_layer_scroll_offsets(tree, styles, identity, scroll)?;
        self.native_layer_hit_observation_impl(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            &offsets,
            true,
            point,
            max_hits,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn validate_native_layer_capture(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        profile: CaptureProfile,
    ) -> Result<(BTreeSet<SourceId>, BTreeSet<SourceId>), LayerNativeHitError> {
        self.validate_capture_header(layers, tree, document, styles, identity, observed_revision)?;
        let mut walk = NativeCaptureWalk::new(self, tree, styles, document, profile);
        walk.walk_tree()?;
        self.validate_capture_node_inventory(styles, &walk.tree_nodes, &walk.text_nodes)?;
        let text_runs = self.validate_capture_text_runs(&walk.text_nodes)?;
        let captured_sources = capture_layer_source_ids(layers)?;
        self.validate_capture_fragments(&text_runs)?;
        Ok((walk.tree_nodes, captured_sources))
    }

    fn validate_capture_header(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
    ) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        if layers.identity != *identity
            || identity.document_id != u64::from(document)
            || identity.revision != observed_revision
        {
            return Err(Error::IdentityMismatch);
        }
        self.validate_capture_budget(layers, styles)?;
        if *layers != self.capture_layer_stack(identity.clone(), 10_000) {
            return Err(Error::InvalidJoin);
        }
        if tree.fullscreen_element().is_some() {
            return Err(Error::UnsupportedDocument);
        }
        if self.native_hit_style_proofs.len() != styles.len() {
            return Err(Error::StyleMismatch);
        }
        Ok(())
    }

    fn validate_capture_budget(
        &self,
        layers: &LayerStackSnapshot,
        styles: &SourceStyles,
    ) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        if layers.work_budget_exceeded
            || layers.items_truncated
            || layers.items.len() != layers.total_items
            || layers.items.len() > 10_000
            || self.fragments().len() > 10_000
            || self.sources().len() > 4096
            || self.text_runs().len() > 10_000
            || styles.len() > 4096
        {
            return Err(Error::CaptureUnavailable);
        }
        Ok(())
    }

    fn validate_capture_node_inventory(
        &self,
        styles: &SourceStyles,
        tree_nodes: &BTreeSet<SourceId>,
        text_nodes: &BTreeSet<SourceId>,
    ) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        if tree_nodes.len() != styles.len() || styles.keys().any(|id| !tree_nodes.contains(id)) {
            return Err(Error::StyleMismatch);
        }
        if self
            .sources()
            .iter()
            .filter(|source| source.kind == SourceKind::Text)
            .any(|source| !text_nodes.contains(&source.id))
        {
            return Err(Error::StyleMismatch);
        }
        Ok(())
    }

    fn validate_capture_text_runs(
        &self,
        text_nodes: &BTreeSet<SourceId>,
    ) -> Result<BTreeMap<usize, Option<SourceId>>, LayerNativeHitError> {
        use LayerNativeHitError as Error;
        let mut text_runs = BTreeMap::new();
        let mut glyphs = 0usize;
        for run in self.text_runs() {
            glyphs = glyphs.saturating_add(run.glyphs.len());
            if glyphs > 10_000
                || run.source_id.is_none_or(|id| !text_nodes.contains(&id))
                || text_runs
                    .insert(run.fragment_index, run.source_id)
                    .is_some()
            {
                return Err(Error::UnsupportedDocument);
            }
        }
        Ok(text_runs)
    }

    fn validate_capture_fragments(
        &self,
        text_runs: &BTreeMap<usize, Option<SourceId>>,
    ) -> Result<(), LayerNativeHitError> {
        use LayerNativeHitError as Error;
        for fragment in self.fragments() {
            match fragment.kind {
                GeometryKind::BorderBox => {
                    if fragment.source_id.is_none() && fragment.parent.is_some() {
                        return Err(Error::UnsupportedDocument);
                    }
                }
                GeometryKind::TextLineContainer => {
                    if fragment.source_id.is_none()
                        || text_runs.get(&fragment.index) != Some(&fragment.source_id)
                    {
                        return Err(Error::UnsupportedDocument);
                    }
                }
                _ => return Err(Error::UnsupportedDocument),
            }
        }
        Ok(())
    }

    /// Same-capture admission for analytic clip geometry, not native hit results.
    /// Existing hit entry points always use `allow_rounded=false`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn native_layer_rounded_clip_scroll_admission(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &LayerNativeHitScroll,
    ) -> Result<BTreeMap<SourceId, [f64; 2]>, LayerNativeHitError> {
        let offsets = native_layer_scroll_offsets(tree, styles, identity, scroll)?;
        self.validate_native_layer_capture(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            CaptureProfile::Rounded,
        )?;
        Ok(offsets)
    }

    /// Analytic matrix geometry only; no native hit result is constructed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn native_layer_affine_clip_scroll_admission(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &LayerNativeHitScroll,
    ) -> Result<BTreeMap<SourceId, [f64; 2]>, LayerNativeHitError> {
        let offsets = native_layer_scroll_offsets(tree, styles, identity, scroll)?;
        self.validate_native_layer_capture(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            CaptureProfile::Affine,
        )?;
        Ok(offsets)
    }

    /// Vector geometry uses actual private paint sidecars after this admission.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn native_layer_vector_clip_scroll_admission(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        scroll: &LayerNativeHitScroll,
    ) -> Result<BTreeMap<SourceId, [f64; 2]>, LayerNativeHitError> {
        let offsets = native_layer_scroll_offsets(tree, styles, identity, scroll)?;
        self.validate_native_layer_capture(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            CaptureProfile::Vector,
        )?;
        Ok(offsets)
    }

    #[allow(clippy::too_many_arguments)]
    fn native_layer_hit_observation_impl(
        &self,
        layers: &LayerStackSnapshot,
        tree: &Tree,
        document: u32,
        styles: &SourceStyles,
        identity: &LayerCaptureIdentity,
        observed_revision: u64,
        offsets: &BTreeMap<SourceId, [f64; 2]>,
        allow_scroll: bool,
        point: [f64; 2],
        max_hits: usize,
    ) -> Result<LayerNativeHitObservation, LayerNativeHitError> {
        use LayerNativeHitError as Error;
        if layers.identity != *identity
            || identity.document_id != u64::from(document)
            || identity.revision != observed_revision
        {
            return Err(Error::IdentityMismatch);
        }
        if point.into_iter().any(|value| !value.is_finite()) {
            return Err(Error::InvalidPoint);
        }
        let (tree_nodes, captured_sources) = self.validate_native_layer_capture(
            layers,
            tree,
            document,
            styles,
            identity,
            observed_revision,
            CaptureProfile::Hit {
                scroll: allow_scroll,
            },
        )?;
        let hits = crate::cssom_view::hit::elements_at_point(self, styles, offsets, point)
            .map_err(|_| Error::NativeHitUnavailable)?;
        if hits
            .iter()
            .any(|id| !tree_nodes.contains(id) || !captured_sources.contains(id))
        {
            return Err(Error::InvalidJoin);
        }
        let limit = max_hits.min(256);
        let hits_truncated = hits.len() > limit;
        let native_top_source_id = hits.first().map(|id| id.0);
        Ok(LayerNativeHitObservation {
            identity: identity.clone(),
            point_css_px: point,
            native_top_source_id,
            source_ids_front_to_back: hits.into_iter().take(limit).map(|id| id.0).collect(),
            hits_truncated,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::testing;
    use std::fmt::Write as _;

    fn identity() -> LayerCaptureIdentity {
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: u64::from(testing::DOCUMENT),
            revision: 4,
        }
    }

    #[test]
    fn guarded_hits_keep_native_order_and_pointer_opacity_visibility_semantics() {
        let html = "<!doctype html><body style='margin:0'><div id=back style='position:absolute;width:50px;height:50px'></div><div id=front style='position:absolute;width:50px;height:50px;opacity:0'></div><div id=skip style='position:absolute;width:50px;height:50px;pointer-events:none'></div><div id=hidden style='position:absolute;width:50px;height:50px;visibility:hidden'></div></body>";
        let (tree, snapshot, styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let hit = snapshot
            .native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256,
            )
            .unwrap();
        let ids = &hit.source_ids_front_to_back;
        let front = testing::id(&tree, "#front").0;
        let back = testing::id(&tree, "#back").0;
        assert_eq!(*ids, vec![front, back, testing::id(&tree, "html").0]);
        assert!(!ids.contains(&testing::id(&tree, "#skip").0));
        assert!(!ids.contains(&testing::id(&tree, "#hidden").0));
        let limited = snapshot
            .native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                1,
            )
            .unwrap();
        assert_eq!(limited.source_ids_front_to_back.len(), 1);
        assert!(limited.hits_truncated);
        assert_eq!(limited.native_top_source_id, Some(front));
        let zero = snapshot
            .native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                0,
            )
            .unwrap();
        assert!(zero.source_ids_front_to_back.is_empty() && zero.hits_truncated);
        assert_eq!(zero.native_top_source_id, Some(front));
    }
    #[test]
    fn guarded_hits_refuse_unsupported_participants_and_styles() {
        for (markup, expected) in [
            (
                "<div style='transform:rotateX(60deg);width:20px;height:20px'></div>",
                LayerNativeHitError::UnsupportedStyle,
            ),
            (
                "<div style='clip-path:inset(5px);width:20px;height:20px'></div>",
                LayerNativeHitError::UnsupportedStyle,
            ),
            (
                "<div style='border-radius:50%;width:20px;height:20px'></div>",
                LayerNativeHitError::UnsupportedStyle,
            ),
            (
                "<div style='overflow:hidden;width:20px;height:20px'></div>",
                LayerNativeHitError::UnsupportedStyle,
            ),
            (
                "<div inert style='width:20px;height:20px'></div>",
                LayerNativeHitError::UnsupportedDocument,
            ),
            (
                "<div popover style='width:20px;height:20px'></div>",
                LayerNativeHitError::UnsupportedDocument,
            ),
            (
                "<div style='content-visibility:hidden;width:20px;height:20px'></div>",
                LayerNativeHitError::UnsupportedStyle,
            ),
            (
                "<div style='contain:paint;width:20px;height:20px'></div>",
                LayerNativeHitError::UnsupportedStyle,
            ),
            ("<svg></svg>", LayerNativeHitError::UnsupportedDocument),
            (
                "<iframe></iframe>",
                LayerNativeHitError::UnsupportedDocument,
            ),
        ] {
            let html = format!("<!doctype html><body>{markup}</body>");
            let (tree, snapshot, styles) = testing::layout(&html, "", (100.0, 100.0), Some(1.0));
            let layers = snapshot.capture_layer_stack(identity(), 10_000);
            let error = snapshot
                .native_layer_hit_observation(
                    &layers,
                    &tree,
                    testing::DOCUMENT,
                    &styles,
                    &identity(),
                    4,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                    [10.0, 10.0],
                    256,
                )
                .unwrap_err();
            assert_eq!(error, expected, "{markup}");
        }
    }

    #[test]
    fn guarded_hits_refuse_stale_styles_identity_scroll_and_foreign_layers() {
        let html = "<!doctype html><body><div id=a style='width:20px;height:20px'></div></body>";
        let (mut tree, snapshot, mut styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let mut layers = snapshot.capture_layer_stack(identity(), 10_000);
        let call =
            |layers: &LayerStackSnapshot, tree: &Tree, styles: &SourceStyles, revision, scroll| {
                snapshot.native_layer_hit_observation(
                    layers,
                    tree,
                    testing::DOCUMENT,
                    styles,
                    &identity(),
                    revision,
                    scroll,
                    LayerNestedScrollEvidence::AllZero,
                    [10.0, 10.0],
                    256,
                )
            };
        assert_eq!(
            call(&layers, &tree, &styles, 5, [0.0, 0.0]),
            Err(LayerNativeHitError::IdentityMismatch)
        );
        assert_eq!(
            call(&layers, &tree, &styles, 4, [1.0, 0.0]),
            Err(LayerNativeHitError::ScrollUnavailable)
        );
        layers.items[0].document_bounds[0] += 1.0;
        assert_eq!(
            call(&layers, &tree, &styles, 4, [0.0, 0.0]),
            Err(LayerNativeHitError::InvalidJoin)
        );
        layers = snapshot.capture_layer_stack(identity(), 10_000);
        let id = testing::id(&tree, "#a");
        let original = styles[&id].style.clone();
        styles
            .get_mut(&id)
            .unwrap()
            .style
            .set("color", "red".into());
        assert_eq!(
            call(&layers, &tree, &styles, 4, [0.0, 0.0]),
            Err(LayerNativeHitError::StyleMismatch)
        );
        styles.get_mut(&id).unwrap().style = original;
        let parent = tree.parent(crate::live::source_handle(id)).unwrap();
        tree.remove_child(parent, crate::live::source_handle(id));
        assert_eq!(
            call(&layers, &tree, &styles, 4, [0.0, 0.0]),
            Err(LayerNativeHitError::StyleMismatch)
        );
    }
    #[test]
    fn guarded_hits_cover_inherited_pointer_overrides_hidden_and_empty_points() {
        let html = "<!doctype html><body style='margin:0'><div id=p style='pointer-events:none;width:40px;height:40px'><div id=c style='pointer-events:auto;width:20px;height:20px'></div></div><div id=n style='display:none;width:40px;height:40px'></div></body>";
        let (tree, snapshot, styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let call = |point| {
            snapshot
                .native_layer_hit_observation(
                    &layers,
                    &tree,
                    testing::DOCUMENT,
                    &styles,
                    &identity(),
                    4,
                    [0.0, 0.0],
                    LayerNestedScrollEvidence::AllZero,
                    point,
                    256,
                )
                .unwrap()
        };
        let inside = call([10.0, 10.0]);
        assert!(inside
            .source_ids_front_to_back
            .contains(&testing::id(&tree, "#c").0));
        assert!(!inside
            .source_ids_front_to_back
            .contains(&testing::id(&tree, "#p").0));
        assert!(!inside
            .source_ids_front_to_back
            .contains(&testing::id(&tree, "#n").0));
        assert!(call([1e300, 1e300]).source_ids_front_to_back.is_empty());
        assert!(call([-1.0, -1.0]).source_ids_front_to_back.is_empty());
    }

    #[test]
    fn guarded_hits_refuse_missing_styles_and_duplicate_layer_sources() {
        let html = "<!doctype html><body><div id=a style='width:20px;height:20px'></div></body>";
        let (tree, snapshot, mut styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let mut layers = snapshot.capture_layer_stack(identity(), 10_000);
        let id = testing::id(&tree, "#a");
        let entry = styles.remove(&id).unwrap();
        assert_eq!(
            snapshot.native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256
            ),
            Err(LayerNativeHitError::StyleMismatch)
        );
        styles.insert(id, entry);
        layers.items.push(layers.items[0].clone());
        layers.total_items = layers.items.len();
        assert_eq!(
            snapshot.native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256
            ),
            Err(LayerNativeHitError::InvalidJoin)
        );
    }
    #[test]
    fn guarded_hits_refuse_shadow_tree_added_after_capture() {
        let html = "<!doctype html><body><div id=a style='width:20px;height:20px'></div></body>";
        let (mut tree, snapshot, styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let node = crate::live::source_handle(testing::id(&tree, "#a"));
        tree.attach_shadow(node);
        assert_eq!(
            snapshot.native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256
            ),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }
    #[test]
    fn guarded_hits_bind_text_units_and_parent_source() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='width:100px;height:40px'>hello world</div></body>";
        let (mut tree, snapshot, styles) = testing::layout(html, "", (150.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let call = |tree: &Tree| {
            snapshot.native_layer_hit_observation(
                &layers,
                tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256,
            )
        };
        let hit = call(&tree).unwrap();
        let target = testing::id(&tree, "#a").0;
        assert_eq!(hit.native_top_source_id, Some(target));
        assert_eq!(
            hit.source_ids_front_to_back,
            vec![
                target,
                testing::id(&tree, "body").0,
                testing::id(&tree, "html").0
            ]
        );
        let element = crate::live::source_handle(testing::id(&tree, "#a"));
        let text = tree.first_child(element).unwrap();
        tree.set_node_value(text, "changed");
        assert_eq!(call(&tree), Err(LayerNativeHitError::StyleMismatch));
    }
    #[test]
    fn guarded_hits_refuse_reparented_and_over_budget_text() {
        let html = "<!doctype html><body><div id=a>same</div><div id=b></div></body>";
        let (mut tree, snapshot, styles) = testing::layout(html, "", (150.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let a = crate::live::source_handle(testing::id(&tree, "#a"));
        let b = crate::live::source_handle(testing::id(&tree, "#b"));
        let text = tree.first_child(a).unwrap();
        tree.remove_child(a, text);
        tree.append_child(b, text);
        assert_eq!(
            snapshot.native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256
            ),
            Err(LayerNativeHitError::StyleMismatch)
        );
        let html = format!(
            "<!doctype html><body><div>{}</div></body>",
            "x".repeat(4097)
        );
        let (tree, snapshot, styles) = testing::layout(&html, "", (150.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        assert_eq!(
            snapshot.native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256
            ),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }
    #[test]
    fn guarded_hits_preserve_lone_surrogate_text_provenance() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='width:100px;height:40px'></div></body>";
        let (tree, snapshot, styles) =
            testing::layout_with(html, "", (150.0, 100.0), Some(1.0), |tree| {
                let node = tree.query_selector("#a").unwrap();
                let text = tree.create_text_node_utf16(&[u16::from(b'x'), 0xd800]);
                tree.append_child(node, text);
            });
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let hit = snapshot
            .native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [5.0, 5.0],
                256,
            )
            .unwrap();
        assert_eq!(hit.native_top_source_id, Some(testing::id(&tree, "#a").0));
    }
    #[test]
    fn guarded_hits_refuse_over_budget_source_inventory() {
        let html = format!("<!doctype html><body>{}</body>", "<div></div>".repeat(4100));
        let (tree, snapshot, styles) = testing::layout(&html, "", (150.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        assert_eq!(
            snapshot.native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256
            ),
            Err(LayerNativeHitError::CaptureUnavailable)
        );
    }
    #[test]
    fn guarded_hits_include_nested_inline_spans() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='width:100px;height:40px'><span id=p><span id=c>hello</span></span></div></body>";
        let (tree, snapshot, styles) =
            testing::layout_with_fixture_fonts(html, "", (150.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let hit = snapshot
            .native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [5.0, 5.0],
                256,
            )
            .unwrap();
        assert_eq!(
            hit.source_ids_front_to_back,
            vec![
                testing::id(&tree, "#c").0,
                testing::id(&tree, "#p").0,
                testing::id(&tree, "#a").0,
                testing::id(&tree, "body").0,
                testing::id(&tree, "html").0
            ]
        );
    }
    #[test]
    fn guarded_hits_refuse_split_inline_ownership() {
        let html = "<!doctype html><body style='margin:0'><div style='width:30px'><span id=a>hello world again</span></div></body>";
        let (tree, snapshot, styles) =
            testing::layout_with_fixture_fonts(html, "", (150.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        assert_eq!(
            snapshot.native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [5.0, 5.0],
                256
            ),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }

    #[test]
    fn guarded_hits_handle_empty_and_pointer_overridden_spans() {
        let html = "<!doctype html><body style='margin:0'><div id=a style='width:100px;height:40px'><span id=empty></span><span id=p style='pointer-events:none;visibility:hidden'><span id=c style='pointer-events:auto;visibility:visible'>hello</span></span></div></body>";
        let (tree, snapshot, styles) =
            testing::layout_with_fixture_fonts(html, "", (150.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let hit = snapshot
            .native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [5.0, 5.0],
                256,
            )
            .unwrap();
        assert_eq!(hit.native_top_source_id, Some(testing::id(&tree, "#c").0));
        assert_eq!(
            hit.source_ids_front_to_back,
            vec![
                testing::id(&tree, "#c").0,
                testing::id(&tree, "#a").0,
                testing::id(&tree, "body").0,
                testing::id(&tree, "html").0
            ]
        );
        assert!(!hit
            .source_ids_front_to_back
            .contains(&testing::id(&tree, "#p").0));
        assert!(!hit
            .source_ids_front_to_back
            .contains(&testing::id(&tree, "#empty").0));
    }
    #[test]
    fn guarded_hits_use_complete_nested_scroll_and_clip() {
        let html = "<!doctype html><body style='margin:0'><div id=s style='position:relative;left:10px;top:10px;width:40px;height:40px;overflow:hidden'><div style='width:100px;height:100px'><div id=t style='position:absolute;left:30px;top:30px;width:10px;height:10px'></div></div></div></body>";
        let (tree, snapshot, styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let mut offsets = styles
            .keys()
            .map(|id| (*id, [0.0, 0.0]))
            .collect::<BTreeMap<_, _>>();
        offsets.insert(testing::id(&tree, "#s"), [25.0, 25.0]);
        let scroll = LayerNativeHitScroll {
            identity: identity(),
            root: testing::id(&tree, "html"),
            viewport: [0.0, 0.0],
            element_offsets: offsets,
        };
        let hit = snapshot
            .native_layer_hit_observation_with_scroll(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                [20.0, 20.0],
                256,
            )
            .unwrap();
        assert_eq!(hit.native_top_source_id, Some(testing::id(&tree, "#t").0));
        assert_eq!(
            hit.source_ids_front_to_back,
            vec![
                testing::id(&tree, "#t").0,
                testing::id(&tree, "#s > div").0,
                testing::id(&tree, "#s").0,
                testing::id(&tree, "body").0,
                testing::id(&tree, "html").0
            ]
        );
        let outside = snapshot
            .native_layer_hit_observation_with_scroll(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                [60.0, 20.0],
                256,
            )
            .unwrap();
        assert!(!outside
            .source_ids_front_to_back
            .contains(&testing::id(&tree, "#t").0));
    }

    #[test]
    fn guarded_hits_use_host_viewport_scroll() {
        let html = "<!doctype html><body style='margin:0'><div style='height:500px'><div id=t style='position:absolute;left:10px;top:120px;width:20px;height:20px'></div></div></body>";
        let (tree, snapshot, styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let offsets = styles.keys().map(|id| (*id, [0.0, 0.0])).collect();
        let scroll = LayerNativeHitScroll {
            identity: identity(),
            root: testing::id(&tree, "html"),
            viewport: [0.0, 100.0],
            element_offsets: offsets,
        };
        let hit = snapshot
            .native_layer_hit_observation_with_scroll(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                [15.0, 25.0],
                256,
            )
            .unwrap();
        assert_eq!(hit.native_top_source_id, Some(testing::id(&tree, "#t").0));
        assert_eq!(
            hit.source_ids_front_to_back,
            vec![
                testing::id(&tree, "#t").0,
                testing::id(&tree, "body > div").0,
                testing::id(&tree, "body").0,
                testing::id(&tree, "html").0
            ]
        );
    }
    #[test]
    fn guarded_scrolled_hits_refuse_incomplete_or_unrepresentable_maps() {
        let html = "<!doctype html><body><div id=s style='overflow:hidden;width:20px;height:20px'></div></body>";
        let (tree, snapshot, styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let offsets = styles.keys().map(|id| (*id, [0.0, 0.0])).collect();
        let mut scroll = LayerNativeHitScroll {
            identity: identity(),
            root: testing::id(&tree, "html"),
            viewport: [0.0, 0.0],
            element_offsets: offsets,
        };
        let call = |scroll: &LayerNativeHitScroll| {
            snapshot.native_layer_hit_observation_with_scroll(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                scroll,
                [10.0, 10.0],
                256,
            )
        };
        let id = testing::id(&tree, "#s");
        scroll.element_offsets.remove(&id);
        assert_eq!(call(&scroll), Err(LayerNativeHitError::ScrollUnavailable));
        scroll.element_offsets.insert(id, [0.0, 0.0]);
        scroll.viewport = [0.1, 0.0];
        assert_eq!(call(&scroll), Err(LayerNativeHitError::ScrollUnavailable));
        scroll.viewport = [-1.0, 0.0];
        assert_eq!(call(&scroll), Err(LayerNativeHitError::ScrollUnavailable));
        scroll.viewport = [f64::NAN, 0.0];
        assert_eq!(call(&scroll), Err(LayerNativeHitError::ScrollUnavailable));
        scroll.viewport = [0.0, 131_072.0];
        scroll.element_offsets.insert(id, [0.0, 1.0]);
        assert_eq!(call(&scroll), Err(LayerNativeHitError::ScrollUnavailable));
        scroll.element_offsets.insert(id, [0.0, 0.0]);
        scroll.viewport = [0.0, 0.0];
        scroll.root = testing::id(&tree, "body");
        assert_eq!(call(&scroll), Err(LayerNativeHitError::ScrollUnavailable));
    }

    #[test]
    fn guarded_scrolled_hits_refuse_sticky_rtl_and_asymmetric_overflow() {
        for markup in [
            "<div style='position:sticky;top:0;width:10px;height:10px'></div>",
            "<div style='direction:rtl;width:10px;height:10px'></div>",
            "<div style='overflow-x:hidden;overflow-y:visible;width:10px;height:10px'></div>",
            "<div style='overflow:auto;width:10px;height:10px'></div>",
            "<div style='overflow:scroll;width:10px;height:10px'></div>",
            "<div style='overflow:hidden;scrollbar-gutter:stable;width:10px;height:10px'></div>",
        ] {
            let html = format!("<!doctype html><body>{markup}</body>");
            let (tree, snapshot, styles) = testing::layout(&html, "", (100.0, 100.0), Some(1.0));
            let layers = snapshot.capture_layer_stack(identity(), 10_000);
            let offsets = styles.keys().map(|id| (*id, [0.0, 0.0])).collect();
            let scroll = LayerNativeHitScroll {
                identity: identity(),
                root: testing::id(&tree, "html"),
                viewport: [0.0, 0.0],
                element_offsets: offsets,
            };
            assert_eq!(
                snapshot.native_layer_hit_observation_with_scroll(
                    &layers,
                    &tree,
                    testing::DOCUMENT,
                    &styles,
                    &identity(),
                    4,
                    &scroll,
                    [10.0, 10.0],
                    256
                ),
                Err(LayerNativeHitError::UnsupportedStyle),
                "{markup}"
            );
        }
    }
    #[test]
    fn guarded_scroll_overflow_matches_native_longhand_parser() {
        let style = |value| {
            let mut style =
                crate::ComputedStyle::from_pairs([("overflow-x", value), ("overflow-y", value)]);
            style.certify_html_clip_reference();
            style
        };
        assert!(guarded_style(
            &style("hidden"),
            "div",
            CaptureProfile::Hit { scroll: true }
        ));
        assert!(!guarded_style(
            &style(" hidden "),
            "div",
            CaptureProfile::Hit { scroll: true }
        ));
        assert!(!guarded_style(
            &style("hidden\u{a0}"),
            "div",
            CaptureProfile::Hit { scroll: true }
        ));
        assert!(!guarded_style(
            &style("hidden\u{b}"),
            "div",
            CaptureProfile::Hit { scroll: true }
        ));
    }
    #[test]
    fn affine_geometry_accepts_only_bounded_canonical_matrix_numbers() {
        let style = |value| crate::ComputedStyle::from_pairs([("transform", value)]);
        for value in [
            "none",
            "matrix(0.8,0.6,-0.6,0.8,100,0)",
            "matrix(-1,0,0,1,80,0)",
            "matrix(1.25,0.25,0.5,1.5,0,0)",
        ] {
            assert!(guarded_matrix_transform(&style(value)), "{value}");
        }
        for value in [
            "rotate(30deg)",
            "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)",
            "matrix(1,0,0,1,0,0) translate(1px)",
            "matrix(1.,0,0,1,0,0)",
            "matrix(1,0,0,1,0,0,0)",
            "matrix(1,0,0,1,NaN,0)",
            "matrix(0,0,0,1,0,0)",
            "matrix(17,0,0,1,0,0)",
            "matrix(1,0,0,1,131073,0)",
            "matrix(0.00001,0,0,0.00001,0,0)",
        ] {
            assert!(!guarded_matrix_transform(&style(value)), "{value}");
        }
    }

    #[test]
    fn guarded_hits_use_nested_fractional_scroll_like_chrome158() {
        let html = "<!doctype html><body style='margin:0'><div id=o style='position:relative;left:10px;top:10px;width:60px;height:60px;overflow:hidden'><div style='width:100px;height:100px'><div id=i style='position:relative;left:20px;top:20px;width:40px;height:40px;overflow:hidden'><div style='width:100px;height:100px'><div id=t style='position:absolute;left:30px;top:30px;width:10px;height:10px'></div></div></div></div></div></body>";
        let (tree, snapshot, styles) = testing::layout(html, "", (128.0, 256.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let mut offsets = styles
            .keys()
            .map(|id| (*id, [0.0, 0.0]))
            .collect::<BTreeMap<_, _>>();
        offsets.insert(testing::id(&tree, "#o"), [10.5, 10.5]);
        offsets.insert(testing::id(&tree, "#i"), [15.5, 15.5]);
        let scroll = LayerNativeHitScroll {
            identity: identity(),
            root: testing::id(&tree, "html"),
            viewport: [0.0, 0.0],
            element_offsets: offsets,
        };
        let hit = snapshot
            .native_layer_hit_observation_with_scroll(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                &scroll,
                [38.0, 38.0],
                256,
            )
            .unwrap();
        let expected = ["#t", "#i > div", "#i", "#o > div", "#o", "body", "html"]
            .map(|selector| testing::id(&tree, selector).0);
        assert_eq!(hit.source_ids_front_to_back, expected);
    }

    #[test]
    fn guarded_styles_admit_only_zero_clip_margins_and_supported_vector_shapes() {
        let certified = |property, value| {
            let mut style = crate::ComputedStyle::from_pairs([(property, value)]);
            style.certify_html_clip_reference();
            style
        };
        let hit = CaptureProfile::Hit { scroll: false };
        for property in [
            "overflow-clip-margin",
            "overflow-clip-margin-top",
            "overflow-clip-margin-inline-end",
        ] {
            for value in ["0", "-0", " 0px ", "0.0px"] {
                assert!(
                    guarded_style(&certified(property, value), "div", hit),
                    "{property}: {value}"
                );
            }
            for value in ["1px", "NaN", "inf", "0%", "content-box 0px"] {
                assert!(
                    !guarded_style(&certified(property, value), "div", hit),
                    "{property}: {value}"
                );
            }
        }
        for value in ["polygon(0 0,100% 0,0 100%)", "path('M0 0L10 10Z')"] {
            let style = certified("clip-path", value);
            assert!(guarded_style(&style, "div", CaptureProfile::Vector));
            assert!(!guarded_style(&style, "div", CaptureProfile::Affine));
        }
        assert!(!guarded_style(
            &certified("clip-path", "circle(50%)"),
            "div",
            CaptureProfile::Vector
        ));
        assert!(!guarded_style(
            &certified("transform", "rotate(10deg)"),
            "div",
            CaptureProfile::Affine
        ));
        assert!(!guarded_style(&crate::ComputedStyle::default(), "div", hit));
        assert!(!guarded_style(
            &certified("display", "block").with_stacking_context(),
            "div",
            hit
        ));
    }

    #[test]
    fn guarded_scroll_refuses_long_untrusted_overflow_values() {
        let (tree, _, mut styles) = testing::layout(
            "<!doctype html><body><div id=s style='overflow:hidden;width:20px;height:20px'></div></body>",
            "", (100.0, 100.0), Some(1.0),
        );
        let mut scroll = LayerNativeHitScroll {
            identity: identity(),
            root: testing::id(&tree, "html"),
            viewport: [0.0, 0.0],
            element_offsets: styles.keys().map(|id| (*id, [0.0, 0.0])).collect(),
        };
        assert!(native_layer_scroll_offsets(&tree, &styles, &identity(), &scroll).is_ok());
        scroll.identity.revision += 1;
        assert_eq!(
            native_layer_scroll_offsets(&tree, &styles, &identity(), &scroll),
            Err(LayerNativeHitError::IdentityMismatch)
        );
        scroll.identity = identity();
        styles
            .get_mut(&testing::id(&tree, "#s"))
            .unwrap()
            .style
            .set("overflow-x", " ".repeat(1025));
        assert_eq!(
            native_layer_scroll_offsets(&tree, &styles, &identity(), &scroll),
            Err(LayerNativeHitError::ScrollUnavailable)
        );
    }

    #[test]
    fn guarded_hits_refuse_comments_and_invalid_points_without_partial_results() {
        let html = "<!doctype html><body><div id=a style='width:20px;height:20px'><!-- unsupported node --></div></body>";
        let (tree, snapshot, styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let call = |point| {
            snapshot.native_layer_hit_observation(
                &layers,
                &tree,
                testing::DOCUMENT,
                &styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                point,
                256,
            )
        };
        assert_eq!(
            call([10.0, 10.0]),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
        assert_eq!(
            call([f64::INFINITY, 0.0]),
            Err(LayerNativeHitError::InvalidPoint)
        );
        assert_eq!(
            call([0.0, f64::NAN]),
            Err(LayerNativeHitError::InvalidPoint)
        );
    }

    #[test]
    fn guarded_hits_refuse_host_source_metadata_drift_and_fullscreen() {
        let html = "<!doctype html><body><div id=a style='width:20px;height:20px'></div></body>";
        let (mut tree, snapshot, mut styles) = testing::layout(html, "", (100.0, 100.0), Some(1.0));
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        let id = testing::id(&tree, "#a");
        let original_tag = styles[&id].tag.clone();
        let original_parent = styles[&id].parent;
        let call = |tree: &Tree, styles: &SourceStyles| {
            snapshot.native_layer_hit_observation(
                &layers,
                tree,
                testing::DOCUMENT,
                styles,
                &identity(),
                4,
                [0.0, 0.0],
                LayerNestedScrollEvidence::AllZero,
                [10.0, 10.0],
                256,
            )
        };
        styles.get_mut(&id).unwrap().tag = "span".into();
        assert_eq!(
            call(&tree, &styles),
            Err(LayerNativeHitError::StyleMismatch)
        );
        styles.get_mut(&id).unwrap().tag = original_tag;
        styles.get_mut(&id).unwrap().zoom = 2.0;
        assert_eq!(
            call(&tree, &styles),
            Err(LayerNativeHitError::StyleMismatch)
        );
        styles.get_mut(&id).unwrap().zoom = 1.0;
        styles.get_mut(&id).unwrap().parent = None;
        assert_eq!(
            call(&tree, &styles),
            Err(LayerNativeHitError::StyleMismatch)
        );
        styles.get_mut(&id).unwrap().parent = original_parent;
        assert!(tree.set_fullscreen_stack(&[crate::live::source_handle(id)]));
        assert_eq!(
            call(&tree, &styles),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }

    #[test]
    fn guarded_matrix_refuses_comment_wrapped_numbers_without_raw_parse_proof() {
        // CSS tokenization accepts the comment, but this canonical profile does not.
        for value in ["matrix(1/**/,0,0,1,0,0)", "matrix(1,0,0,1,0,0/**/)"] {
            let style = crate::ComputedStyle::from_pairs([("transform", value)]);
            assert!(!guarded_matrix_transform(&style), "{value}");
        }
        assert!(guarded_matrix_transform(&crate::ComputedStyle::from_pairs(
            [("transform", "matrix(1e0,0,0,1,0,0)"),]
        )));
    }

    fn guarded_test_call(
        snapshot: &LayoutSnapshot,
        tree: &Tree,
        styles: &SourceStyles,
    ) -> Result<LayerNativeHitObservation, LayerNativeHitError> {
        let layers = snapshot.capture_layer_stack(identity(), 10_000);
        snapshot.native_layer_hit_observation(
            &layers,
            tree,
            testing::DOCUMENT,
            styles,
            &identity(),
            4,
            [0.0, 0.0],
            LayerNestedScrollEvidence::AllZero,
            [10.0, 10.0],
            256,
        )
    }

    #[test]
    fn guarded_hits_bound_depth_after_host_reparents_captured_elements() {
        let mut flat = String::new();
        for index in 0..65 {
            write!(flat, "<div id=n{index}></div>").unwrap();
        }
        let html = format!("<!doctype html><body>{flat}</body>");
        let (mut tree, snapshot, mut styles) =
            testing::layout(&html, "", (100.0, 100.0), Some(1.0));
        // Keep captured native styles; the host updates its parent metadata after moving nodes.
        for index in 1..65 {
            let id = testing::id(&tree, &format!("#n{index}"));
            let parent_id = testing::id(&tree, &format!("#n{}", index - 1));
            let node = crate::live::source_handle(id);
            let old_parent = tree.parent(node).unwrap();
            tree.remove_child(old_parent, node);
            tree.append_child(crate::live::source_handle(parent_id), node);
            styles.get_mut(&id).unwrap().parent = Some(parent_id);
        }
        assert_eq!(
            guarded_test_call(&snapshot, &tree, &styles),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }

    #[test]
    fn guarded_hits_bound_pending_nonpainting_dom_nodes() {
        let html = format!(
            "<!doctype html><body><div>{}</div></body>",
            "<!-- no layout source -->".repeat(4097)
        );
        let (tree, snapshot, styles) = testing::layout(&html, "", (100.0, 100.0), Some(1.0));
        assert_eq!(
            guarded_test_call(&snapshot, &tree, &styles),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }

    #[test]
    fn guarded_hits_bound_real_custom_property_count_and_value_bytes() {
        let mut many = String::new();
        for index in 0..257 {
            write!(many, "--p{index}:x;").unwrap();
        }
        let long = format!("--long:{};", "x".repeat(1025));
        for declarations in [many, long] {
            let html =
                format!("<!doctype html><body><div id=a style='{declarations}'></div></body>");
            let (tree, snapshot, styles) = testing::layout(&html, "", (100.0, 100.0), Some(1.0));
            let style = &styles[&testing::id(&tree, "#a")].style;
            assert!(
                style.iter().count() > 256 || style.iter().any(|(_, value)| value.len() > 1024)
            );
            assert_eq!(
                guarded_test_call(&snapshot, &tree, &styles),
                Err(LayerNativeHitError::UnsupportedStyle)
            );
        }
    }

    #[test]
    fn guarded_hits_detect_text_removed_after_capture() {
        let (mut tree, snapshot, styles) = testing::layout(
            "<!doctype html><body><div id=a>original text</div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        assert!(guarded_test_call(&snapshot, &tree, &styles).is_ok());
        let element = crate::live::source_handle(testing::id(&tree, "#a"));
        let text = tree.first_child(element).unwrap();
        tree.remove_child(element, text);
        assert_eq!(
            guarded_test_call(&snapshot, &tree, &styles),
            Err(LayerNativeHitError::StyleMismatch)
        );
    }

    #[test]
    fn guarded_hits_bound_glyph_work_across_individually_small_text_nodes() {
        let html = format!(
            "<!doctype html><body>{}</body>",
            format!("<div>{}</div>", "x".repeat(3000)).repeat(4)
        );
        let (tree, snapshot, styles) =
            testing::layout_with_fixture_fonts(&html, "", (100_000.0, 100.0), Some(1.0));
        assert!(
            snapshot
                .text_runs()
                .iter()
                .map(|run| run.glyphs.len())
                .sum::<usize>()
                > 10_000
        );
        assert_eq!(
            guarded_test_call(&snapshot, &tree, &styles),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }

    #[test]
    fn guarded_hits_bound_long_wrapped_inline_fragment_inventory() {
        let html = format!(
            "<!doctype html><body><div style='width:8px'><span id=a>{}</span></div></body>",
            "x ".repeat(300)
        );
        let (tree, snapshot, styles) =
            testing::layout_with_fixture_fonts(&html, "", (100.0, 100.0), Some(1.0));
        let source = snapshot.source(testing::id(&tree, "#a")).unwrap();
        assert!(source.fragment_indices.len() > 256);
        assert_eq!(
            guarded_test_call(&snapshot, &tree, &styles),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }

    #[test]
    fn guarded_hits_refuse_real_anonymous_and_column_rule_fragments() {
        for (markup, kind) in [
            ("<div>before<div>block</div>after</div>", GeometryKind::BorderBox),
            ("<div style='column-count:2;column-gap:20px;column-rule-style:solid;column-rule-width:2px;column-rule-color:red;width:100px;height:40px'><div>one</div><div>two</div></div>", GeometryKind::Marker),
        ] {
            let html = format!("<!doctype html><body>{markup}</body>");
            let (tree, snapshot, styles) = testing::layout_with_fixture_fonts(
                &html, "", (100.0, 100.0), Some(1.0),
            );
            assert!(snapshot.fragments().iter().any(|fragment| {
                fragment.kind == kind && (kind != GeometryKind::BorderBox
                    || (fragment.source_id.is_none() && fragment.parent.is_some()))
            }), "missing expected {kind:?}: {:#?}", snapshot.fragments());
            if kind == GeometryKind::Marker {
                assert!(!snapshot.fragments().iter().any(|fragment| {
                    fragment.kind == GeometryKind::BorderBox
                        && fragment.source_id.is_none()
                        && fragment.parent.is_some()
                }));
            }
            assert_eq!(guarded_test_call(&snapshot, &tree, &styles),
                Err(LayerNativeHitError::UnsupportedDocument), "{markup}");
        }
    }
    #[test]
    fn guarded_profile_scalars_reject_nonzero_radii_display_and_float_overflow() {
        let style = |name, value| crate::ComputedStyle::from_pairs([(name, value)]);
        assert!(guarded_basic_style(
            &style("display", "block"),
            "div",
            false
        ));
        assert!(!guarded_basic_style(
            &style("display", "flex"),
            "div",
            false
        ));
        assert!(guarded_zero_radii(&style("border-radius", "0px")));
        assert!(!guarded_zero_radii(&style("border-radius", "1px")));
        assert!(!guarded_zero_radii(&style("border-radius", "NaN")));
        assert_eq!(guarded_matrix_number("1e39", 0), None);
        assert_eq!(guarded_matrix_number("1e999", 0), None);
        assert_eq!(guarded_matrix_number("16", 0), Some(16.0));
        assert_eq!(guarded_matrix_number("17", 0), None);
    }

    #[test]
    fn scroll_entry_guards_reject_root_and_non_scroller_offsets() {
        let (tree, _, styles) = testing::layout(
            "<!doctype html><body><div id=a style='width:20px;height:20px'></div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        assert_eq!(
            validate_scroll_entry(&styles, testing::id(&tree, "body"), [1.0, 0.0]),
            Err(LayerNativeHitError::ScrollUnavailable)
        );
        assert_eq!(
            validate_scroll_entry(&styles, testing::id(&tree, "#a"), [1.0, 0.0]),
            Err(LayerNativeHitError::ScrollUnavailable)
        );
        assert!(validate_scroll_entry(&styles, testing::id(&tree, "#a"), [0.0, 0.0]).is_ok());
    }

    #[test]
    fn capture_source_join_rejects_out_of_range_and_duplicate_fragment_ids() {
        let (_, snapshot, _) = testing::layout(
            "<!doctype html><body><div style='width:20px;height:20px'></div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let mut layers = snapshot.capture_layer_stack(identity(), 10_000);
        assert!(capture_layer_source_ids(&layers).is_ok());
        let old = layers.items[0].fragment_id;
        layers.items[0].fragment_id = layers.total_items;
        assert_eq!(
            capture_layer_source_ids(&layers),
            Err(LayerNativeHitError::InvalidJoin)
        );
        layers.items[0].fragment_id = old;
        layers.items[1].fragment_id = old;
        assert_eq!(
            capture_layer_source_ids(&layers),
            Err(LayerNativeHitError::InvalidJoin)
        );
    }

    #[test]
    fn capture_walk_rejects_duplicate_element_and_text_identities() {
        let (tree, snapshot, styles) = testing::layout_with_fixture_fonts(
            "<!doctype html><body><div id=a><span id=s>hello</span></div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let element = crate::live::source_handle(testing::id(&tree, "#a"));
        let span = crate::live::source_handle(testing::id(&tree, "#s"));
        let text = tree.first_child(span).unwrap();
        let mut walk = NativeCaptureWalk::new(
            &snapshot,
            &tree,
            &styles,
            testing::DOCUMENT,
            CaptureProfile::Hit { scroll: false },
        );
        assert!(walk.validate_element(element).is_ok());
        assert_eq!(
            walk.validate_element(element),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
        assert!(walk.validate_text(text).is_ok());
        assert_eq!(
            walk.validate_text(text),
            Err(LayerNativeHitError::StyleMismatch)
        );
        assert_eq!(
            walk.validate_text(element),
            Err(LayerNativeHitError::StyleMismatch)
        );
    }

    #[test]
    fn capture_walk_enforces_cumulative_text_and_inline_scan_budgets() {
        let (tree, snapshot, styles) = testing::layout_with_fixture_fonts(
            "<!doctype html><body><span id=s>hello</span></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let span_id = testing::id(&tree, "#s");
        let span = crate::live::source_handle(span_id);
        let text = tree.first_child(span).unwrap();
        let mut walk = NativeCaptureWalk::new(
            &snapshot,
            &tree,
            &styles,
            testing::DOCUMENT,
            CaptureProfile::Hit { scroll: false },
        );
        walk.text_bytes = 65_536;
        assert_eq!(
            walk.validate_text(text),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
        walk.inline_fragment_scans = 65_536;
        assert_eq!(
            walk.validate_inline_source(span_id),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }

    #[test]
    fn capture_inline_count_excludes_foreign_block_and_text_line_fragments() {
        let (tree, mut snapshot, styles) = testing::layout_with_fixture_fonts(
            "<!doctype html><body><div id=a><span id=s>hello</span></div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let span = testing::id(&tree, "#s");
        let block = testing::id(&tree, "#a");
        let foreign = snapshot.source(block).unwrap().fragment_indices[0];
        assert_eq!(snapshot.fragments()[foreign].kind, GeometryKind::BorderBox);
        assert_eq!(snapshot.fragments()[foreign].source_id, Some(block));
        let line = snapshot.text_runs()[0].fragment_index;
        assert_eq!(
            snapshot.fragments()[line].kind,
            GeometryKind::TextLineContainer
        );
        let index = snapshot.source_index[&span];
        snapshot.sources[index].fragment_indices.push(foreign);
        snapshot.sources[index].fragment_indices.push(line);
        let mut walk = NativeCaptureWalk::new(
            &snapshot,
            &tree,
            &styles,
            testing::DOCUMENT,
            CaptureProfile::Hit { scroll: false },
        );
        assert!(walk.validate_inline_source(span).is_ok());
    }

    #[test]
    fn capture_element_kind_guards_real_attribute_and_head_child_limits() {
        let attrs = (0..129).fold(String::new(), |mut attrs, i| {
            std::fmt::Write::write_fmt(&mut attrs, format_args!(" data-a{i}=x")).unwrap();
            attrs
        });
        let tree = Tree::parse(&format!(
            "<!doctype html><head><title>x</title></head><body><div id=a{attrs}></div></body>"
        ));
        let element = tree.query_selector("#a").unwrap();
        let head = tree.query_selector("head").unwrap();
        assert_eq!(
            validate_capture_element_kind(&tree, element),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
        assert_eq!(
            validate_capture_element_kind(&tree, head),
            Err(LayerNativeHitError::UnsupportedDocument)
        );
    }

    #[test]
    fn capture_style_budget_checks_total_bytes_even_for_one_small_style() {
        let style = crate::ComputedStyle::from_pairs([("color", "red")]);
        let mut total = 0;
        assert!(validate_capture_style_budget(&style, &mut total).is_ok());
        assert_eq!(total, "color".len() + "red".len());
        total = 65_536;
        assert_eq!(
            validate_capture_style_budget(&style, &mut total),
            Err(LayerNativeHitError::UnsupportedStyle)
        );
    }

    #[test]
    fn capture_text_provenance_requires_path_length_and_original_units() {
        let (tree, mut snapshot, _) = testing::layout_with_fixture_fonts(
            "<!doctype html><body><div id=a>hello</div></body>",
            "",
            (100.0, 100.0),
            Some(1.0),
        );
        let parent_id = testing::id(&tree, "#a");
        let parent_node = crate::live::source_handle(parent_id);
        let text = tree.first_child(parent_node).unwrap();
        let id = crate::live::source_id(testing::DOCUMENT, text);
        let mut source = snapshot.source(id).unwrap().clone();
        let parent = snapshot.source(parent_id).unwrap().clone();
        assert!(valid_capture_text_provenance(
            &snapshot, &tree, text, id, &source, &parent
        ));
        source.path.push(0);
        assert!(!valid_capture_text_provenance(
            &snapshot, &tree, text, id, &source, &parent
        ));
        assert_eq!(source.path.pop(), Some(0));
        assert!(snapshot.original_text_units.remove(&id).is_some());
        assert!(!valid_capture_text_provenance(
            &snapshot, &tree, text, id, &source, &parent
        ));
    }
}

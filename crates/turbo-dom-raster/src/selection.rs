//! Identities belong to one immutable scene, never to a reusable DOM handle.
use std::rc::Rc;
use turbo_dom_layout::layout_snapshot::{LayoutSnapshot, SourceId};

/// Opaque source identity minted by a prepared scene. Keeping a token alive does
/// not keep decoded pixels alive; the scene owns those resources.
#[derive(Clone, Debug)]
pub struct SceneSource {
    pub(crate) owner: Rc<()>,
    pub(crate) id: SourceId,
}

/// Selection failures never turn an absent source into an empty screenshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneSourceError {
    ForeignScene,
    MissingPath(Vec<usize>),
    NotComposedHost(SourceId),
    MissingSource(SourceId),
    /// Layout fragments do not retain enough CSS to prove component isolation.
    UnknownPaintCapabilities,
    UnsupportedNativeGeometry(SourceId),
    Paint(String),
    Capture(String),
    UnsupportedCaptureOption(&'static str),
}

impl std::fmt::Display for SceneSourceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ForeignScene => {
                formatter.write_str("source belongs to a different immutable scene")
            }
            Self::MissingPath(path) => write!(formatter, "scene source path {path:?} is absent"),
            Self::NotComposedHost(id) => write!(
                formatter,
                "source {id:?} is not a trusted captured composed host"
            ),
            Self::MissingSource(id) => write!(formatter, "scene source {id:?} is absent"),
            Self::UnknownPaintCapabilities => {
                formatter.write_str("component paint capabilities are unknown or unsupported")
            }
            Self::UnsupportedNativeGeometry(id) => write!(
                formatter,
                "native geometry for source {id:?} is unsupported in this capture"
            ),
            Self::Paint(message) => write!(formatter, "scene paint failed: {message}"),
            Self::Capture(message) => write!(formatter, "scene capture failed: {message}"),
            Self::UnsupportedCaptureOption(option) => {
                write!(formatter, "unsupported scene capture option: {option}")
            }
        }
    }
}
impl std::error::Error for SceneSourceError {}

/// Provenance-only selection plan. This is not a detached display list: retained
/// ancestors must still supply transform, clipping and compositing contexts.
/// A plan alone does not authorize isolated component painting.
#[derive(Clone, Debug)]
pub struct SceneSelection {
    pub(crate) source: SceneSource,
    pub(crate) own_fragments: Vec<usize>,
}

impl SceneSelection {
    /// Full-layout fragment indices whose own paint belongs to this source.
    /// Native anonymous and promoted fragments retain their recorded provenance.
    #[must_use]
    pub fn own_fragment_indices(&self) -> &[usize] {
        &self.own_fragments
    }

    pub(crate) fn new(snapshot: &LayoutSnapshot, source: SceneSource) -> Self {
        let record = snapshot.source(source.id).expect("validated scene source");
        let mut own_fragments = Vec::new();
        // Paint ancestry may reset at a top-layer box. Membership follows the
        // captured source subtree, then uses each member's actual native aliases
        // and anonymous descendants rather than assuming layout ancestry.
        for member in snapshot
            .sources()
            .iter()
            .filter(|member| member.path.starts_with(&record.path))
        {
            own_fragments.extend_from_slice(&member.fragment_indices);
            own_fragments.extend_from_slice(&member.descendant_fragment_indices);
        }
        own_fragments.sort_unstable();
        own_fragments.dedup();
        Self {
            source,
            own_fragments,
        }
    }
}

/// Exact addresses distinguish multiple fragments emitted for one layout `NodeId`.
pub(crate) struct SelectedPaint<'a> {
    pub resources: &'a crate::PaintSceneResources,
    pub layers:
        &'a std::collections::HashMap<turbo_dom_layout::NodeId, Vec<turbo_dom_layout::BoxShadow>>,
    pub polygons: Option<&'a crate::shadow_layers::PolygonStyles>,
    pub own: std::collections::HashSet<usize>,
}
impl crate::shadow_layers::PaintInput for SelectedPaint<'_> {
    fn images(&self) -> &crate::PaintImages {
        &self.resources.images
    }
    fn layers(&self) -> Option<&crate::shadow_layers::ShadowLayers> {
        Some(self.layers)
    }
    fn polygon_style(
        &self,
        fragment: &turbo_dom_layout::Fragment,
    ) -> Option<&turbo_dom_layout::layout::value::PolygonSpec> {
        self.polygons
            .and_then(|styles| styles.get(&fragment.node_id))
    }
    fn paints_own(&self, fragment: &turbo_dom_layout::Fragment) -> bool {
        self.own.contains(&(std::ptr::from_ref(fragment) as usize))
    }
}

/// The same full-scene schedule with one source subtree's own paint suppressed.
pub(crate) struct ExcludedPaint<'a> {
    pub selected: SelectedPaint<'a>,
}
impl crate::shadow_layers::PaintInput for ExcludedPaint<'_> {
    fn images(&self) -> &crate::PaintImages {
        &self.selected.resources.images
    }
    fn layers(&self) -> Option<&crate::shadow_layers::ShadowLayers> {
        Some(self.selected.layers)
    }
    fn polygon_style(
        &self,
        fragment: &turbo_dom_layout::Fragment,
    ) -> Option<&turbo_dom_layout::layout::value::PolygonSpec> {
        self.selected
            .polygons
            .and_then(|styles| styles.get(&fragment.node_id))
    }
    fn paints_own(&self, fragment: &turbo_dom_layout::Fragment) -> bool {
        !self
            .selected
            .own
            .contains(&(std::ptr::from_ref(fragment) as usize))
    }
}

pub(crate) fn fragment_addresses(
    fragment: &turbo_dom_layout::Fragment,
    selected: &[usize],
    index: &mut usize,
    out: &mut std::collections::HashSet<usize>,
) {
    if selected.binary_search(index).is_ok() {
        out.insert(std::ptr::from_ref(fragment) as usize);
    }
    *index += 1;
    // Match LayoutSnapshot geometry enumeration, before context promotion.
    for child in fragment.paint_order() {
        fragment_addresses(&fragment.children[child], selected, index, out);
    }
}

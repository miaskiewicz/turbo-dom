//! Fullscreen `::backdrop` fragment identity and paint-order evidence.
//!
//! Wave 3 (`#670`) landed the top-layer stack: every top-layer element produces a
//! `::backdrop` box in boxgen with a `native_top_layer` record whose owner points
//! back at the element. Wave 4 added the modal-dialog subset accessor
//! ([`LayoutSnapshot::modal_dialog_backdrop_pairs`]); this wave adds the
//! fullscreen subset, filtered to `LayerBackdropKind::Fullscreen` and emitted
//! parallel to the modal one.
//!
//! Chrome's document-level fullscreen is strictly zero or one element, so the
//! fullscreen subset has at most one pair. Nothing in this accessor assumes
//! that — a torn or fabricated capture that reports more than one Fullscreen
//! pair is still paired by boxgen ordinal — but a correct capture from
//! turbo-dom's rtdom surface always does.
//!
//! This is a derived view of layer-stack identity. It does not reorder fragments
//! or re-interpret Chrome's `::backdrop` paint rules — the native paint schedule
//! captured in `LayerStackSnapshot.items` is passed through, pair by pair.

use super::{LayerBackdropKind, LayerItem, LayerStackSnapshot, LayoutSnapshot};

/// One fullscreen backdrop/owner pair, in boxgen ordinal order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FullscreenBackdropPair {
    /// Pair position in the fullscreen subset of the top-layer stack. Pairs are
    /// returned in this order and this is their paint-order rank from back to front.
    pub ordinal: usize,
    pub owner_source_id: Option<u64>,
    pub owner_layout_node_id: u32,
    /// Fragment index in the owning `LayerStackSnapshot.items`.
    pub owner_item_index: usize,
    pub owner_fragment_id: usize,
    /// The backdrop is an anonymous box: it has no source id and its own
    /// `layout_node_id` differs from the owner's.
    pub backdrop_layout_node_id: u32,
    pub backdrop_item_index: usize,
    pub backdrop_fragment_id: usize,
    pub host_rank: Option<usize>,
    pub host_ranks_applied: bool,
}

/// Why fullscreen backdrop evidence is unavailable, when that is the case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum FullscreenBackdropUnavailable {
    /// A fullscreen ordinal was missing its backdrop or its owner, or either was duplicated.
    PairingAmbiguous,
    /// Native style provenance was unavailable for a fullscreen top-layer entry, so
    /// its `native_top_layer` record was not populated (see `LayerItem::native_top_layer`).
    NativeContextProvenanceUnavailable,
}

/// Owned fullscreen backdrop/owner paint-order evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FullscreenBackdropEvidence {
    pub pairs: Vec<FullscreenBackdropPair>,
    /// Interleaved fragment-id sequence: `[backdrop_0, owner_0, backdrop_1, owner_1, ...]`.
    /// Empty when `pairs` is empty.
    pub paint_order_fragments: Vec<usize>,
    /// Interleaved item-index sequence into the owning `LayerStackSnapshot.items`.
    pub paint_order_item_indices: Vec<usize>,
    /// Whether at least one non-fullscreen (modal dialog or popover) top-layer
    /// entry was in the layer stack. Those entries are excluded from `pairs`
    /// but noted here so a reader can still tell the top layer carried other kinds.
    pub nonfullscreen_top_layer_present: bool,
    /// Non-empty only when the evidence is incomplete; `pairs` is empty in that case.
    pub unavailable: Option<FullscreenBackdropUnavailable>,
}

/// Build fullscreen backdrop/owner paint-order evidence from the layer stack.
///
/// Pure function of `stack`. Pairs are grouped by ordinal; non-fullscreen
/// top-layer entries do not appear in pairs but set
/// `nonfullscreen_top_layer_present`.
#[must_use]
pub fn evidence_from(stack: &LayerStackSnapshot) -> FullscreenBackdropEvidence {
    let mut nonfullscreen_present = false;
    let mut provenance_missing = false;
    let mut collected: Vec<CollectedEntry> = Vec::new();
    for (index, item) in stack.items.iter().enumerate() {
        match classify(item) {
            Classification::NotTopLayer => {}
            Classification::ProvenanceMissing => provenance_missing = true,
            Classification::Nonfullscreen => nonfullscreen_present = true,
            Classification::Fullscreen(entry) => collected.push(CollectedEntry {
                item_index: index,
                item: entry,
            }),
        }
    }
    if provenance_missing {
        return unavailable(
            nonfullscreen_present,
            FullscreenBackdropUnavailable::NativeContextProvenanceUnavailable,
        );
    }
    pair_collected(&collected, nonfullscreen_present)
}

#[derive(Clone, Copy)]
struct CollectedEntry {
    item_index: usize,
    item: FullscreenEntry,
}

#[derive(Clone, Copy)]
struct FullscreenEntry {
    ordinal: usize,
    owner_layout_node_id: u32,
    is_backdrop: bool,
    layout_node_id: u32,
    fragment_id: usize,
    source_id: Option<u64>,
    host_rank: Option<usize>,
    host_ranks_applied: bool,
}

enum Classification {
    NotTopLayer,
    ProvenanceMissing,
    Nonfullscreen,
    Fullscreen(FullscreenEntry),
}

fn classify(item: &LayerItem) -> Classification {
    let Some(top) = item.native_top_layer else {
        return Classification::NotTopLayer;
    };
    match top.backdrop_kind {
        None => Classification::ProvenanceMissing,
        Some(LayerBackdropKind::Fullscreen) => Classification::Fullscreen(FullscreenEntry {
            ordinal: top.ordinal,
            owner_layout_node_id: top.owner_layout_node_id,
            is_backdrop: top.is_backdrop,
            layout_node_id: item.layout_node_id,
            fragment_id: item.fragment_id,
            source_id: item.source_id,
            host_rank: top.host_rank,
            host_ranks_applied: top.host_ranks_applied,
        }),
        Some(_) => Classification::Nonfullscreen,
    }
}

fn pair_collected(
    collected: &[CollectedEntry],
    nonfullscreen_present: bool,
) -> FullscreenBackdropEvidence {
    let mut by_ordinal: std::collections::BTreeMap<usize, PendingPair> =
        std::collections::BTreeMap::new();
    for entry in collected {
        let bucket = by_ordinal.entry(entry.item.ordinal).or_default();
        if entry.item.is_backdrop {
            if bucket.backdrop.replace(*entry).is_some() {
                return unavailable(
                    nonfullscreen_present,
                    FullscreenBackdropUnavailable::PairingAmbiguous,
                );
            }
        } else if bucket.owner.replace(*entry).is_some() {
            return unavailable(
                nonfullscreen_present,
                FullscreenBackdropUnavailable::PairingAmbiguous,
            );
        }
    }
    let mut pairs = Vec::with_capacity(by_ordinal.len());
    for (ordinal, pending) in by_ordinal {
        let Some(pair) = pending.into_pair(ordinal) else {
            return unavailable(
                nonfullscreen_present,
                FullscreenBackdropUnavailable::PairingAmbiguous,
            );
        };
        pairs.push(pair);
    }
    let (paint_fragments, paint_items) = flatten_paint_order(&pairs);
    FullscreenBackdropEvidence {
        pairs,
        paint_order_fragments: paint_fragments,
        paint_order_item_indices: paint_items,
        nonfullscreen_top_layer_present: nonfullscreen_present,
        unavailable: None,
    }
}

/// Emit each pair's two items in Chrome 158's native paint order: the
/// `::backdrop` paints immediately before its owning element
/// (miaskiewicz/turbo-dom#670). Pairs themselves follow boxgen ordinal order.
/// Any pair whose `backdrop_item_index` is not strictly less than its
/// `owner_item_index` is rejected upstream in [`PendingPair::into_pair`], so
/// this flattener does not need a fallback.
fn flatten_paint_order(pairs: &[FullscreenBackdropPair]) -> (Vec<usize>, Vec<usize>) {
    let mut fragments = Vec::with_capacity(pairs.len() * 2);
    let mut items = Vec::with_capacity(pairs.len() * 2);
    for pair in pairs {
        fragments.extend_from_slice(&[pair.backdrop_fragment_id, pair.owner_fragment_id]);
        items.extend_from_slice(&[pair.backdrop_item_index, pair.owner_item_index]);
    }
    (fragments, items)
}

#[derive(Default)]
struct PendingPair {
    backdrop: Option<CollectedEntry>,
    owner: Option<CollectedEntry>,
}

impl PendingPair {
    fn into_pair(self, ordinal: usize) -> Option<FullscreenBackdropPair> {
        let backdrop = self.backdrop?;
        let owner = self.owner?;
        if backdrop.item.owner_layout_node_id != owner.item.layout_node_id
            || owner.item.owner_layout_node_id != owner.item.layout_node_id
            || backdrop.item.layout_node_id == owner.item.layout_node_id
            || backdrop.item.host_rank != owner.item.host_rank
            || backdrop.item.host_ranks_applied != owner.item.host_ranks_applied
            // Chrome 158's native paint schedule places each `::backdrop`
            // strictly before its owner (miaskiewicz/turbo-dom#670), so a
            // captured pair whose items violate that order is a torn or
            // fabricated capture and is not a valid fullscreen pair.
            || backdrop.item_index >= owner.item_index
        {
            return None;
        }
        Some(FullscreenBackdropPair {
            ordinal,
            owner_source_id: owner.item.source_id,
            owner_layout_node_id: owner.item.layout_node_id,
            owner_item_index: owner.item_index,
            owner_fragment_id: owner.item.fragment_id,
            backdrop_layout_node_id: backdrop.item.layout_node_id,
            backdrop_item_index: backdrop.item_index,
            backdrop_fragment_id: backdrop.item.fragment_id,
            host_rank: owner.item.host_rank,
            host_ranks_applied: owner.item.host_ranks_applied,
        })
    }
}

fn unavailable(
    nonfullscreen_present: bool,
    reason: FullscreenBackdropUnavailable,
) -> FullscreenBackdropEvidence {
    FullscreenBackdropEvidence {
        pairs: Vec::new(),
        paint_order_fragments: Vec::new(),
        paint_order_item_indices: Vec::new(),
        nonfullscreen_top_layer_present: nonfullscreen_present,
        unavailable: Some(reason),
    }
}

impl LayoutSnapshot {
    /// Fullscreen `::backdrop` identity and paint-order evidence, derived from
    /// a layer-stack capture. Pairs are in boxgen ordinal order; the paint-order
    /// sequence interleaves `[backdrop_i, owner_i]` pairs. Non-fullscreen
    /// top-layer entries are excluded from pairs but reported through
    /// `nonfullscreen_top_layer_present`.
    #[must_use]
    pub fn fullscreen_backdrop_pairs(
        &self,
        stack: &LayerStackSnapshot,
    ) -> FullscreenBackdropEvidence {
        evidence_from(stack)
    }
}

#[cfg(test)]
mod tests {
    use super::super::layer_stack::test_only_capabilities;
    use super::super::{LayerCaptureIdentity, LayerFragmentKind, LayerNativeTopLayerBox};
    use super::*;

    const ID: LayerCaptureIdentity = LayerCaptureIdentity {
        snapshot_id: 1,
        frame_id: 2,
        document_id: 3,
        revision: 4,
    };

    fn mark(
        nodes: &mut [crate::StyledNode],
        target: turbo_dom::Handle,
        rank: usize,
        backdrop: crate::NativeTopLayerBackdrop,
        path: &mut Vec<usize>,
    ) -> Option<Vec<usize>> {
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            if let crate::StyledNode::Element(element) = node {
                if element.source == Some(target) {
                    element.style = element
                        .style
                        .clone()
                        .with_native_top_layer_backdrop(rank, backdrop);
                    return Some(path.clone());
                }
                if let Some(found) = mark(&mut element.children, target, rank, backdrop, path) {
                    return Some(found);
                }
            }
            path.pop();
        }
        None
    }

    struct Prepared {
        snapshot: super::super::LayoutSnapshot,
        stack: super::super::LayerStackSnapshot,
        source_ids: Vec<super::super::SourceId>,
    }

    fn prepare(
        html: &str,
        selectors_and_backdrops: &[(&str, crate::NativeTopLayerBackdrop)],
    ) -> Prepared {
        let tree = crate::parse_html_tree(html);
        let mut styled =
            crate::style_html_tree(&tree, "", 400.0, &crate::HtmlOptions::default());
        let mut identities = Vec::new();
        let mut source_ids = Vec::new();
        for (rank, (selector, backdrop)) in selectors_and_backdrops.iter().enumerate() {
            let target = tree.query_selector(selector).unwrap();
            let path = mark(&mut styled, target, rank, *backdrop, &mut Vec::new()).unwrap();
            let id = super::super::SourceId(600 + rank as u64);
            identities.push(super::super::SourceIdentity { id, path });
            source_ids.push(id);
        }
        let fonts = crate::FontRegistry::new();
        let images = crate::layout::ImageCtx::none();
        let inputs = super::super::SnapshotInputs {
            width: 400.0,
            height: 300.0,
            fonts: &fonts,
            images: &images,
        };
        let snapshot = super::super::snapshot_styled_tree(
            &styled,
            &identities,
            &inputs,
            &mut crate::Diagnostics::default(),
        )
        .unwrap();
        let stack = snapshot.capture_layer_stack(ID, 10_000);
        Prepared {
            snapshot,
            stack,
            source_ids,
        }
    }

    #[test]
    fn single_fullscreen_produces_one_pair_backdrop_paints_first() {
        // Chrome's fullscreen UA sets `position: fixed` on the fullscreen
        // element (`fullscreen_user_agent_css`), so the native paint schedule
        // places the backdrop immediately before its owner. The test mirrors
        // that UA on the author style so the pair's paint order matches a
        // real capture.
        let Prepared {
            snapshot,
            stack,
            source_ids,
        } = prepare(
            "<body><div id=f style='position:fixed;width:20px;height:20px'></div></body>",
            &[("#f", crate::NativeTopLayerBackdrop::Fullscreen)],
        );
        let evidence = snapshot.fullscreen_backdrop_pairs(&stack);
        assert!(evidence.unavailable.is_none(), "evidence: {evidence:?}");
        assert!(!evidence.nonfullscreen_top_layer_present);
        assert_eq!(evidence.pairs.len(), 1);
        let pair = &evidence.pairs[0];
        assert_eq!(pair.ordinal, 0);
        assert_eq!(pair.owner_source_id, Some(source_ids[0].0));
        assert_eq!(pair.host_rank, Some(0));
        assert!(pair.host_ranks_applied);
        assert_ne!(pair.owner_layout_node_id, pair.backdrop_layout_node_id);
        assert_eq!(evidence.paint_order_fragments.len(), 2);
        assert_eq!(evidence.paint_order_item_indices.len(), 2);
        // Chrome 158 paints each `::backdrop` immediately before its owner.
        assert!(pair.backdrop_item_index < pair.owner_item_index);
        assert_eq!(
            evidence.paint_order_fragments,
            vec![pair.backdrop_fragment_id, pair.owner_fragment_id]
        );
        assert_eq!(
            evidence.paint_order_item_indices,
            vec![pair.backdrop_item_index, pair.owner_item_index]
        );
        #[cfg(feature = "serde")]
        {
            let json = serde_json::to_value(&evidence).unwrap();
            assert_eq!(json["pairs"].as_array().unwrap().len(), 1);
            assert_eq!(json["unavailable"], serde_json::Value::Null);
        }
    }

    #[test]
    fn modal_entry_is_excluded_but_noted() {
        let Prepared { snapshot, stack, .. } = prepare(
            "<body><div id=f style='position:fixed;width:20px;height:20px'></div><dialog id=d style='width:20px;height:20px'></dialog></body>",
            &[
                ("#f", crate::NativeTopLayerBackdrop::Fullscreen),
                ("#d", crate::NativeTopLayerBackdrop::ModalDialog),
            ],
        );
        let evidence = snapshot.fullscreen_backdrop_pairs(&stack);
        assert!(evidence.unavailable.is_none());
        assert_eq!(evidence.pairs.len(), 1);
        assert!(evidence.nonfullscreen_top_layer_present);
    }

    #[test]
    fn popover_only_is_excluded() {
        let Prepared { snapshot, stack, .. } = prepare(
            "<body><div id=p style='width:20px;height:20px'></div></body>",
            &[("#p", crate::NativeTopLayerBackdrop::Transparent)],
        );
        let evidence = snapshot.fullscreen_backdrop_pairs(&stack);
        assert!(evidence.unavailable.is_none());
        assert!(evidence.pairs.is_empty());
        assert!(evidence.nonfullscreen_top_layer_present);
    }

    fn mark_order_only(
        nodes: &mut [crate::StyledNode],
        target: turbo_dom::Handle,
        path: &mut Vec<usize>,
    ) -> Option<Vec<usize>> {
        for (index, node) in nodes.iter_mut().enumerate() {
            path.push(index);
            if let crate::StyledNode::Element(element) = node {
                if element.source == Some(target) {
                    element.style = element.style.clone().with_native_top_layer_order(0);
                    return Some(path.clone());
                }
                if let Some(found) = mark_order_only(&mut element.children, target, path) {
                    return Some(found);
                }
            }
            path.pop();
        }
        None
    }

    #[test]
    fn missing_backdrop_kind_reports_unavailable() {
        let tree = crate::parse_html_tree(
            "<body><div id=f style='position:fixed;width:20px;height:20px'></div></body>",
        );
        let target = tree.query_selector("#f").unwrap();
        let mut styled =
            crate::style_html_tree(&tree, "", 400.0, &crate::HtmlOptions::default());
        let path = mark_order_only(&mut styled, target, &mut Vec::new()).unwrap();
        let fonts = crate::FontRegistry::new();
        let images = crate::layout::ImageCtx::none();
        let inputs = super::super::SnapshotInputs {
            width: 400.0,
            height: 300.0,
            fonts: &fonts,
            images: &images,
        };
        let snapshot = super::super::snapshot_styled_tree(
            &styled,
            &[super::super::SourceIdentity {
                id: super::super::SourceId(600),
                path,
            }],
            &inputs,
            &mut crate::Diagnostics::default(),
        )
        .unwrap();
        let stack = snapshot.capture_layer_stack(ID, 10_000);
        let evidence = snapshot.fullscreen_backdrop_pairs(&stack);
        assert!(evidence.pairs.is_empty());
        assert_eq!(
            evidence.unavailable,
            Some(FullscreenBackdropUnavailable::NativeContextProvenanceUnavailable)
        );
    }

    #[test]
    fn no_top_layer_produces_empty_evidence() {
        use crate::live::testing;
        let (_, snapshot, _) = testing::layout(
            "<!doctype html><body>plain</body>",
            "",
            (200.0, 200.0),
            Some(1.0),
        );
        let stack = snapshot.capture_layer_stack(ID, 10_000);
        let evidence = snapshot.fullscreen_backdrop_pairs(&stack);
        assert!(evidence.pairs.is_empty());
        assert!(evidence.paint_order_fragments.is_empty());
        assert!(evidence.paint_order_item_indices.is_empty());
        assert!(!evidence.nonfullscreen_top_layer_present);
        assert!(evidence.unavailable.is_none());
    }

    #[test]
    fn hand_crafted_unpaired_ordinal_reports_ambiguous() {
        let stack = LayerStackSnapshot {
            schema_version: 1,
            identity: ID,
            viewport_css_px: [100.0, 100.0],
            capabilities: test_only_capabilities(),
            total_items: 1,
            items_truncated: false,
            work_budget_exceeded: false,
            items: vec![solo_fullscreen_item(false, 0, 11, 11, Some(777))],
        };
        let evidence = evidence_from(&stack);
        assert_eq!(
            evidence.unavailable,
            Some(FullscreenBackdropUnavailable::PairingAmbiguous)
        );
    }

    #[test]
    fn hand_crafted_pair_rejects_owner_before_backdrop() {
        let o = solo_fullscreen_item(false, 0, 11, 11, Some(777));
        let b = solo_fullscreen_item(true, 0, 11, 10, None);
        let stack = LayerStackSnapshot {
            schema_version: 1,
            identity: ID,
            viewport_css_px: [100.0, 100.0],
            capabilities: test_only_capabilities(),
            total_items: 2,
            items_truncated: false,
            work_budget_exceeded: false,
            items: vec![o, b],
        };
        let evidence = evidence_from(&stack);
        assert_eq!(
            evidence.unavailable,
            Some(FullscreenBackdropUnavailable::PairingAmbiguous)
        );
    }

    #[test]
    fn hand_crafted_duplicate_backdrop_reports_ambiguous() {
        let b1 = solo_fullscreen_item(true, 0, 11, 10, None);
        let b2 = solo_fullscreen_item(true, 0, 11, 15, None);
        let owner = solo_fullscreen_item(false, 0, 11, 11, Some(777));
        let stack = LayerStackSnapshot {
            schema_version: 1,
            identity: ID,
            viewport_css_px: [100.0, 100.0],
            capabilities: test_only_capabilities(),
            total_items: 3,
            items_truncated: false,
            work_budget_exceeded: false,
            items: vec![b1, b2, owner],
        };
        let evidence = evidence_from(&stack);
        assert_eq!(
            evidence.unavailable,
            Some(FullscreenBackdropUnavailable::PairingAmbiguous)
        );
    }

    #[test]
    fn hand_crafted_duplicate_owner_reports_ambiguous() {
        let b = solo_fullscreen_item(true, 0, 11, 10, None);
        let o1 = solo_fullscreen_item(false, 0, 11, 11, Some(777));
        let o2 = solo_fullscreen_item(false, 0, 11, 12, Some(777));
        let stack = LayerStackSnapshot {
            schema_version: 1,
            identity: ID,
            viewport_css_px: [100.0, 100.0],
            capabilities: test_only_capabilities(),
            total_items: 3,
            items_truncated: false,
            work_budget_exceeded: false,
            items: vec![b, o1, o2],
        };
        let evidence = evidence_from(&stack);
        assert_eq!(
            evidence.unavailable,
            Some(FullscreenBackdropUnavailable::PairingAmbiguous)
        );
    }

    #[test]
    fn hand_crafted_cross_wired_pair_rejects() {
        let backdrop = solo_fullscreen_item(true, 0, 99, 10, None);
        let owner = solo_fullscreen_item(false, 0, 11, 11, Some(777));
        let stack = LayerStackSnapshot {
            schema_version: 1,
            identity: ID,
            viewport_css_px: [100.0, 100.0],
            capabilities: test_only_capabilities(),
            total_items: 2,
            items_truncated: false,
            work_budget_exceeded: false,
            items: vec![backdrop, owner],
        };
        let evidence = evidence_from(&stack);
        assert_eq!(
            evidence.unavailable,
            Some(FullscreenBackdropUnavailable::PairingAmbiguous)
        );
    }

    fn solo_fullscreen_item(
        is_backdrop: bool,
        ordinal: usize,
        owner_layout_node_id: u32,
        layout_node_id: u32,
        source_id: Option<u64>,
    ) -> LayerItem {
        LayerItem {
            fragment_id: layout_node_id as usize,
            layout_node_id,
            source_id,
            source_ancestors: vec![],
            source_ancestors_truncated: false,
            layout_parent: None,
            paint_parent: None,
            context_id: 0,
            creates_context: true,
            context_reasons: vec![super::super::LayerContextReason::Root],
            native_style_context_reasons_available: true,
            native_positioned: true,
            native_visibility: super::super::LayerNativeVisibility::Visible,
            native_top_layer: Some(LayerNativeTopLayerBox {
                ordinal,
                owner_layout_node_id,
                is_backdrop,
                host_rank: Some(ordinal),
                host_ranks_applied: true,
                backdrop_kind: Some(LayerBackdropKind::Fullscreen),
            }),
            own_opacity: 1.0,
            effective_group_opacity: 1.0,
            native_z_index: None,
            native_z_index_style: super::super::LayerNativeZIndexStyle::Value("0".into()),
            native_z_index_applicability: super::super::LayerNativeZIndexApplicability::Applies,
            kind: LayerFragmentKind::BorderBox,
            border_or_fragment_rect: [0.0, 0.0, 10.0, 10.0],
            content_rect: None,
            document_quad: [[0.0; 2]; 4],
            document_bounds: [0.0, 0.0, 10.0, 10.0],
            world_transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            self_clip: None,
            descendant_overflow_clip: None,
            replayed_clip_fragments: vec![],
            replayed_clips_truncated: false,
        }
    }
}

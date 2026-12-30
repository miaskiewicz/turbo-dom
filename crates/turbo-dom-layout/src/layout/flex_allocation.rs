//! Native-only allocation receipts; not a capture certificate.
use super::super::{Ctx, LayoutBox};
use crate::style::ComputedStyle;
use std::rc::Rc;
use taffy::{FlexAllocationOutcome, Layout, LayoutInput, LayoutOutput, NodeId, RunMode};

/// The exact native boxes consumed by this ephemeral tree, before translation.
/// No caller-supplied support flag or output-based admission is accepted here.
#[derive(Clone, Debug)]
pub(super) struct Source {
    witness: std::sync::Arc<crate::live::flex_witness::Witness>,
    owner: crate::NodeId,
    owner_style: ComputedStyle,
    children: Vec<(NodeId, crate::NodeId, ComputedStyle)>,
}

impl Source {
    pub(super) fn from_native(
        owner: &LayoutBox,
        children: &[LayoutBox],
        child_ids: &[NodeId],
        ctx: &Ctx<'_>,
    ) -> Option<Self> {
        if !native_domain(ctx) || !source_shape(owner, children.len(), child_ids.len()) {
            return None;
        }
        let witness = ctx.flex_allocation_witness.as_ref()?;
        if !witness.matches_style(&owner.style) || !witness.simple_ancestry(&owner.style) {
            return None;
        }
        let sources = collect_sources(owner, children, child_ids, witness)?;
        Some(Self {
            witness: witness.clone(),
            owner: owner.node_id,
            owner_style: owner.style.clone(),
            children: sources,
        })
    }

    // Stored styles and the witness are immutable after exact construction.
    // Fresh native IDs also keep stored child IDs distinct from the owner.
    fn matches_used(&self, used: &[(NodeId, Layout)]) -> bool {
        self.witness.matches_style(&self.owner_style)
            && self.children.len() == used.len()
            && self
                .children
                .iter()
                .zip(used)
                .all(|((taffy, native, style), (used, _))| {
                    *taffy == *used && *native != self.owner && self.witness.matches_style(style)
                })
    }
}

fn collect_sources(
    owner: &LayoutBox,
    children: &[LayoutBox],
    child_ids: &[NodeId],
    witness: &crate::live::flex_witness::Witness,
) -> Option<Vec<(NodeId, crate::NodeId, ComputedStyle)>> {
    let mut sources = Vec::with_capacity(children.len());
    let owner_path = owner.style.native_source_order()?.1;
    let mut previous_path: Option<&[usize]> = None;
    for (child, id) in children.iter().zip(child_ids) {
        if !qualified_child(child) || !witness.matches_style(&child.style) {
            return None;
        }
        let path = child.style.native_source_order()?.1;
        if !direct_child_path(owner_path, path, previous_path) {
            return None;
        }
        previous_path = Some(path);
        // This live caller uses fresh monotonically allocated native box IDs.
        // Copies cannot duplicate an immediate item here; keep the defensive
        // guard. The separate display:contents path refusal remains reachable.
        if !unique_child(owner.node_id, child.node_id, &sources) {
            return None;
        }
        sources.push((*id, child.node_id, child.style.clone()));
    }
    Some(sources)
}

fn source_shape(owner: &LayoutBox, count: usize, ids: usize) -> bool {
    count != 0 && count <= 64 && ids == count && qualified_owner(owner)
}

fn unique_child(
    owner: crate::NodeId,
    child: crate::NodeId,
    previous: &[(NodeId, crate::NodeId, ComputedStyle)],
) -> bool {
    child != owner && previous.iter().all(|(_, id, _)| *id != child)
}

fn native_domain(ctx: &Ctx<'_>) -> bool {
    // Native plan scale, not DPR. At one, length and font-metric units are CSS px.
    ctx.live_geometry
        && ctx.html_font_scale == Some(1.0)
        && ctx.no_generated_content
        && ctx.writing == super::super::super::writing::WritingMode::HorizontalTb
}

fn qualified_owner(owner: &LayoutBox) -> bool {
    plain_source(owner)
        && original_length(owner.style.get("width"), false)
        && source_lengths(&owner.style)
        && no_intrinsic_transfer(&owner.style)
}

fn qualified_child(child: &LayoutBox) -> bool {
    plain_source(child)
        && !child.is_replaced()
        && child.form_control().is_none()
        && original_length(child.style.get("min-width"), false)
        && original_basis(&child.style)
        && source_lengths(&child.style)
        && no_intrinsic_transfer(&child.style)
        && leaf_content(child)
}

fn leaf_content(item: &LayoutBox) -> bool {
    use super::super::{BoxKind, InlineItem};
    match &item.kind {
        BoxKind::Block(children) => children.is_empty(),
        BoxKind::Lines(items) => items.iter().all(|item| {
            matches!(
                item,
                InlineItem::SourceBreak { .. }
                    | InlineItem::Boundary { .. }
                    | InlineItem::Text { .. }
                    | InlineItem::LineBreak
            )
        }),
        _ => false,
    }
}

fn direct_child_path(owner: &[usize], child: &[usize], previous: Option<&[usize]>) -> bool {
    child.len() == owner.len() + 1
        && child.starts_with(owner)
        && previous.is_none_or(|previous| previous < child)
}

/// Only restrictions here; grammar remains with the existing canonical parser.
fn original_length(value: Option<&str>, optional: bool) -> bool {
    let Some(value) = value else { return optional };
    let value = value.trim();
    if value != "0" && !value.ends_with("px") {
        return false;
    }
    matches!(super::super::super::value::parse_length_pct(value, 16.0),
        Some(super::super::super::value::LengthPct::Px(value)) if value.is_finite())
}

fn original_basis(style: &ComputedStyle) -> bool {
    let expanded = style
        .get("flex")
        .and_then(|value| turbo_dom::rtdom::css_shorthand::expand_css("flex", value));
    let value = style.get("flex-basis").or_else(|| {
        expanded
            .as_ref()?
            .iter()
            .find(|value| value.name == "flex-basis")
            .map(|value| value.value.as_str())
    });
    match value.map(str::trim) {
        None | Some("auto") => original_length(style.get("width"), false),
        Some(value) => original_length(Some(value), false),
    }
}

fn no_intrinsic_transfer(style: &ComputedStyle) -> bool {
    style
        .get("aspect-ratio")
        .is_none_or(|value| value.trim() == "auto")
        && crate::live::flex_witness::plain_context(style)
}

fn source_lengths(style: &ComputedStyle) -> bool {
    style.iter().all(|(property, value)| {
        if let Some(expanded) = turbo_dom::rtdom::css_shorthand::expand_css(property, value) {
            expanded
                .iter()
                .all(|value| source_longhand(value.name, &value.value))
        } else {
            source_longhand(property, value)
        }
    })
}

fn source_longhand(property: &str, value: &str) -> bool {
    let value = value.trim();
    match property {
        "flex-grow" | "flex-shrink" => super::super::flex_number(value).is_some(),
        "width" | "height" | "min-width" | "min-height" | "flex-basis" | "inline-size"
        | "block-size" | "min-inline-size" | "min-block-size" => {
            value == "auto" || original_length(Some(value), false)
        }
        "max-width" | "max-height" | "max-inline-size" | "max-block-size" => {
            value == "none" || original_length(Some(value), false)
        }
        "row-gap" | "column-gap" => value == "normal" || original_length(Some(value), false),
        name if frame_length(name) => original_length(Some(value), false),
        _ => true,
    }
}

fn frame_length(property: &str) -> bool {
    property.starts_with("padding-")
        || property.starts_with("margin-")
        || (property.starts_with("border-") && property.ends_with("-width"))
}

// On this live Flex caller, anonymous inline boxes fail provenance first.
// Generated table grids stay nested Table boxes, never Flex owners/items.
// Keep the defensive role checks; the closed producer audit is in evidence.
fn plain_source(item: &LayoutBox) -> bool {
    item.style.has_cascade_provenance()
        && item.style.native_source_order().is_some()
        && !item.anonymous_inline_flow()
        && !item.table_grid()
        && !item.document_root()
        && !item.writing_root
        && !item.out_of_flow()
        && !item.floated()
        && plain_presentation(&item.style)
}

fn plain_presentation(style: &ComputedStyle) -> bool {
    style.get("order").is_none_or(|value| value.trim() == "0")
        && style
            .get("direction")
            .is_none_or(|value| value.trim() == "ltr")
        && style
            .get("visibility")
            .is_none_or(|value| value.trim() == "visible")
}

/// Full original and derived requests, owned only by this tree epoch.
/// Applied is an allocation-stage fact, never proof of missing host CSS evidence.
#[derive(Clone, Debug)]
pub(super) struct Receipt {
    pub(super) source: Rc<Source>,
    pub(super) root_layout: Layout,
    pub(super) epoch: u64,
    pub(super) original: LayoutInput,
    pub(super) derived: LayoutInput,
    pub(super) output: LayoutOutput,
    pub(super) used: Vec<(NodeId, Layout)>,
}

#[derive(Clone, Copy)]
struct Pending {
    original: LayoutInput,
    derived: Option<LayoutInput>,
    applied: bool,
    events: usize,
}

/// One root per fresh native flex tree. No cross-tree/global cache is added.
#[cfg_attr(test, derive(Clone))]
pub(super) struct State {
    pub(super) root: NodeId,
    source: Rc<Source>,
    epoch: u64,
    last_original: Option<LayoutInput>,
    pending: Option<Pending>,
    staged: Option<Receipt>,
    complete: Option<Receipt>,
    enabled: bool,
}

impl State {
    pub(super) fn new(root: NodeId, source: Source) -> Self {
        Self {
            root,
            source: Rc::new(source),
            epoch: 0,
            last_original: None,
            pending: None,
            staged: None,
            complete: None,
            enabled: true,
        }
    }

    pub(super) fn enabled_for(&self, id: NodeId) -> bool {
        self.enabled && self.root == id
    }

    /// Invalidation also disarms the source witness. Rebuild from actual boxes
    /// before opting in again; no style mutation can retain an old proof.
    pub(super) fn invalidate(&mut self) {
        self.enabled = false;
        self.pending = None;
        self.staged = None;
        self.complete = None;
        self.last_original = None;
    }

    pub(super) fn begin_root(&mut self, root: NodeId) {
        if root != self.root {
            self.invalidate();
        }
        drop(self.complete.take());
        self.staged = None;
        self.pending = None;
        if let Some(epoch) = self.epoch.checked_add(1) {
            self.epoch = epoch;
        } else {
            self.invalidate();
        }
        // An epoch changes at each root solve, including unchanged warm calls.
        // The small root cache is cleared by Tree; leaf measure caches may stay.
        self.last_original = None;
    }

    /// Return true when the real Taffy root cache must be cleared. Its ordinary
    /// key omits `parent_size`, `sizing_mode`, requested axis and collapse flags.
    pub(super) fn begin_request(&mut self, original: LayoutInput) -> bool {
        let clear = self.last_original != Some(original);
        self.last_original = Some(original);
        if clear {
            self.staged = None;
        }
        self.pending = Some(Pending {
            original,
            derived: None,
            applied: false,
            events: 0,
        });
        clear
    }

    pub(super) fn record(&mut self, derived: LayoutInput, outcome: FlexAllocationOutcome) {
        // A new refusal must erase prior Applied state even for the same key.
        self.staged = None;
        let Some(pending) = self.pending.as_mut() else {
            return;
        };
        pending.events = pending.events.saturating_add(1);
        pending.derived = Some(derived);
        pending.applied = outcome == FlexAllocationOutcome::Applied && pending.events == 1;
    }

    // Epoch/input changes clear staged data before this point. Applied also
    // implies exactly one event, and the admitted row derivation keeps mode.
    // Defensive checks remain; no synthetic success is used to cover them.
    pub(super) fn end_request(&mut self, output: LayoutOutput, used: Vec<(NodeId, Layout)>) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let Some(derived) = pending.derived else {
            // No callback on an exact cache hit: retain only the same actual
            // completed request/output in this epoch. A shortcut is not Applied.
            if self.staged.as_ref().is_none_or(|receipt| {
                receipt.epoch != self.epoch
                    || receipt.original != pending.original
                    || receipt.output != output
                    || receipt.used != used
            }) {
                self.staged = None;
            }
            return;
        };
        if !pending.applied
            || pending.events != 1
            || pending.original.run_mode != RunMode::PerformLayout
            || derived.run_mode != RunMode::PerformLayout
            || !finite_completion(pending.original, derived, output, &used)
        {
            self.staged = None;
            return;
        }
        self.staged = Some(Receipt {
            source: self.source.clone(),
            root_layout: Layout::default(),
            epoch: self.epoch,
            original: pending.original,
            derived,
            output,
            used,
        });
    }

    /// Called only after `compute_root_layout` and the selected rounding phase
    /// return normally. Unwinding cannot publish staged data.
    pub(super) fn finish_root(&mut self, root_layout: Layout) {
        #[cfg(test)]
        tests::capture_state(self, tests::Phase::BeforeFinish);
        if self.enabled && finite_layout(&root_layout) {
            self.complete = self.staged.take().and_then(|mut receipt| {
                receipt.root_layout = root_layout;
                self.valid_completion(&receipt).then_some(receipt)
            });
        } else {
            self.staged = None;
        }
        #[cfg(test)]
        tests::capture_state(self, tests::Phase::Complete);
    }

    // The sole receipt constructor already checked both requests as finite.
    // Only root_layout changes afterwards. The actual tree's used-ID list
    // stays bound to Source; any tree/style/cache change disarms the state.
    fn valid_completion(&self, receipt: &Receipt) -> bool {
        Rc::ptr_eq(&receipt.source, &self.source)
            && receipt.epoch == self.epoch
            && self.source.matches_used(&receipt.used)
            && finite_request(receipt.original)
            && finite_request(receipt.derived)
            && receipt.root_layout.size == receipt.output.size
    }

    #[cfg(test)]
    pub(super) fn receipt(&self) -> Option<&Receipt> {
        self.complete.as_ref()
    }
}

fn finite_completion(
    original: LayoutInput,
    derived: LayoutInput,
    output: LayoutOutput,
    used: &[(NodeId, Layout)],
) -> bool {
    finite_request(original)
        && finite_request(derived)
        && finite_output(output)
        && used.iter().all(|(_, layout)| finite_layout(layout))
}

fn finite_request(input: LayoutInput) -> bool {
    use taffy::AvailableSpace;
    [
        input.known_dimensions.width,
        input.known_dimensions.height,
        input.parent_size.width,
        input.parent_size.height,
    ]
    .into_iter()
    .all(|value| value.is_none_or(f32::is_finite))
        && [input.available_space.width, input.available_space.height]
            .into_iter()
            .all(|value| match value {
                AvailableSpace::Definite(value) => value.is_finite(),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => true,
            })
}

fn finite_output(output: LayoutOutput) -> bool {
    [
        output.size.width,
        output.size.height,
        output.content_size.width,
        output.content_size.height,
        output.top_margin.resolve(),
        output.bottom_margin.resolve(),
    ]
    .into_iter()
    .all(f32::is_finite)
        && [output.first_baselines.x, output.first_baselines.y]
            .into_iter()
            .all(|value| value.is_none_or(f32::is_finite))
}

fn finite_layout(layout: &Layout) -> bool {
    [
        layout.location.x,
        layout.location.y,
        layout.size.width,
        layout.size.height,
        layout.content_size.width,
        layout.content_size.height,
        layout.scrollbar_size.width,
        layout.scrollbar_size.height,
        layout.border.top,
        layout.border.right,
        layout.border.bottom,
        layout.border.left,
        layout.padding.top,
        layout.padding.right,
        layout.padding.bottom,
        layout.padding.left,
        layout.margin.top,
        layout.margin.right,
        layout.margin.bottom,
        layout.margin.left,
    ]
    .into_iter()
    .all(f32::is_finite)
}

#[cfg(test)]
impl Receipt {
    pub(super) fn record(&self) -> super::super::NativeAllocationRecord {
        let (source, path) = self
            .source
            .owner_style
            .native_source_order()
            .expect("source witness");
        let children = self
            .source
            .children
            .iter()
            .zip(&self.used)
            .map(|((_, _, style), (_, layout))| {
                let (source, path) = style.native_source_order().expect("child source witness");
                (source, path.to_vec(), *layout)
            })
            .collect();
        super::super::NativeAllocationRecord {
            source,
            path: path.to_vec(),
            style: self.source.owner_style.clone(),
            epoch: self.epoch,
            original: self.original,
            derived: self.derived,
            output: self.output,
            root: self.root_layout,
            children,
        }
    }
}

#[cfg(test)]
#[path = "flex_allocation_state_tests.rs"]
pub(super) mod tests;

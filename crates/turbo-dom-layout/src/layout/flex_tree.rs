//! Flat native-measured leaves over Taffy's low-level API. Its high-level tree
//! hardcodes calc resolution to zero, including in leaf sizing.
#[path = "flex_column_intrinsic.rs"]
mod column_intrinsic;
use std::cell::{Cell, RefCell};

#[path = "flex_allocation.rs"]
mod allocation;
#[path = "flex_column_padding.rs"]
mod column_padding;
use taffy::prelude::{TaffyMaxContent, TaffyMinContent};
use taffy::{
    AvailableSpace, Cache, CacheTree, Layout, LayoutFlexboxContainer, LayoutGridContainer,
    LayoutInput, LayoutOutput, LayoutPartialTree, NodeId, RoundTree, RunMode, Size, Style,
    TraversePartialTree, TraverseTree,
};

thread_local! { static CALCS: RefCell<Vec<(f32, f32, f32)>> = const { RefCell::new(Vec::new()) }; }

thread_local! { static SCALE: Cell<f32> = const { Cell::new(1.0) }; }

/// The leaf baseline exchange for Taffy's grid baseline probe (miaskiewicz/turbo-dom#537).
#[derive(Clone, Copy, PartialEq)]
enum BaselineProbe {
    /// No probe is being answered.
    Idle,
    /// The adapter asks the measurement for the item's first baseline.
    Requested,
    /// The measurement's answer: the first baseline, if the item has a text line.
    Answered(Option<f32>),
}

thread_local! {
    static BASELINE: Cell<BaselineProbe> = const { Cell::new(BaselineProbe::Idle) };
}

/// Whether the leaf being measured answers the grid baseline probe. Taking the request
/// keeps it from the nested layouts that measurement runs.
pub(super) fn take_baseline_request() -> bool {
    BASELINE.replace(BaselineProbe::Idle) == BaselineProbe::Requested
}

/// Hand the probed item's first baseline (below its border-box top) back to Taffy.
pub(super) fn report_baseline(baseline: Option<f32>) {
    BASELINE.set(BaselineProbe::Answered(baseline));
}

pub(super) struct CalcScope(usize, f32);
impl CalcScope {
    pub fn new(scale: Option<f32>) -> Self {
        let previous = SCALE.replace(scale.unwrap_or(1.0));
        Self(CALCS.with(|values| values.borrow().len()), previous)
    }
}
impl Drop for CalcScope {
    fn drop(&mut self) {
        CALCS.with(|values| values.borrow_mut().truncate(self.0));
        SCALE.set(self.1);
    }
}

pub(super) fn calc(pct: f32, px: f32) -> *const () {
    CALCS.with(|values| {
        let mut values = values.borrow_mut();
        let index = values.len();
        values.push((pct, px, SCALE.get()));
        // Opaque aligned token, never dereferenced. Taffy preserves this identity.
        std::ptr::without_provenance((index + 1) * 8)
    })
}

pub(super) fn calc_fixed(token: *const ()) -> f32 {
    CALCS.with(|values| values.borrow()[token.addr() / 8 - 1].1)
}

pub(super) fn resolve_calc(token: *const (), basis: f32) -> f32 {
    CALCS.with(|values| {
        let (pct, px, scale) = values.borrow()[token.addr() / 8 - 1];
        let value = f64::from(pct) / 100.0 * f64::from(basis) + f64::from(px);
        // Convert the resolved CSS length once to a LayoutUnit. Rounding each
        // coefficient in f32 can make three exact thirds exceed the container.
        let units = 64.0 * f64::from(scale);
        ((value * units).trunc() / units) as f32
    })
}

struct Node<C> {
    style: Style,
    context: Option<C>,
    children: Vec<NodeId>,
    layout: Layout,
    rounded: Layout,
    cache: Cache,
    details: taffy::DetailedLayoutInfo,
    parent_size: Size<Option<f32>>,
}

pub(super) struct Tree<C> {
    nodes: Vec<Node<C>>,
    rounding: bool,
    dirty: bool,

    allocation: Option<allocation::State>,
}
impl<C> Tree<C> {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            rounding: true,
            dirty: false,

            allocation: None,
        }
    }
    fn add(&mut self, style: Style, context: Option<C>, children: Vec<NodeId>) -> NodeId {
        self.invalidate_allocation();
        let id = NodeId::from(self.nodes.len());
        self.nodes.push(Node {
            style,
            context,
            children,
            layout: Layout::default(),
            rounded: Layout::default(),
            cache: Cache::new(),
            details: taffy::DetailedLayoutInfo::None,
            parent_size: Size::NONE,
        });
        id
    }
    pub fn new_leaf_with_context(&mut self, style: Style, context: C) -> NodeId {
        self.add(style, Some(context), Vec::new())
    }
    pub fn new_with_children(&mut self, style: Style, children: &[NodeId]) -> NodeId {
        self.add(style, None, children.to_vec())
    }
    pub fn style(&self, id: NodeId) -> Option<&Style> {
        self.nodes.get(usize::from(id)).map(|node| &node.style)
    }
    pub fn set_style(&mut self, id: NodeId, style: Style) -> Option<()> {
        self.invalidate_allocation();
        self.nodes.get_mut(usize::from(id))?.style = style;
        self.dirty = true;
        Some(())
    }
    pub fn parent_size(&self, id: NodeId) -> Size<Option<f32>> {
        self.nodes[usize::from(id)].parent_size
    }
    pub fn detailed_layout_info(&self, id: NodeId) -> &taffy::DetailedLayoutInfo {
        &self.nodes[usize::from(id)].details
    }
    pub fn resolve_indefinite_column_percentages(&mut self, root: NodeId) {
        self.invalidate_allocation();
        for child in self.nodes[usize::from(root)].children.clone() {
            let node = &mut self.nodes[usize::from(child)];
            if node.style.position != taffy::Position::Absolute {
                node.style = column_intrinsic::indefinite_style(node.style.clone());
            }
        }
        self.dirty = true;
    }

    pub fn enable_native_css_units(
        &mut self,
        root: NodeId,
        owner: &super::LayoutBox,
        items: &[super::LayoutBox],
        ctx: &super::Ctx<'_>,
    ) {
        // Native admission comes first: static/PDF returns before a cache walk.
        let Some(source) = allocation::Source::from_native(
            owner,
            items,
            &self.nodes[usize::from(root)].children,
            ctx,
        ) else {
            return;
        };
        #[cfg(test)]
        allocation::tests::warm_before_enable(self, root, owner, items, ctx);
        // Must run before the first solve. Root/source policy is then immutable.
        if self.nodes.iter().any(|node| !node.cache.is_empty()) {
            return;
        }
        self.allocation = Some(allocation::State::new(root, source));
    }

    fn invalidate_allocation(&mut self) {
        if let Some(state) = self.allocation.as_mut() {
            state.invalidate();
            // A prior CSS64 result must never survive into Floating fallback.
            for node in &mut self.nodes {
                node.cache.clear();
            }
        }
    }

    pub fn disable_rounding(&mut self) {
        self.rounding = false;
    }
    pub fn layout(&self, id: NodeId) -> Option<&Layout> {
        let node = self.nodes.get(usize::from(id))?;
        Some(if self.rounding {
            &node.rounded
        } else {
            &node.layout
        })
    }
    pub fn compute_layout_with_measure<F>(
        &mut self,
        root: NodeId,
        avail: Size<AvailableSpace>,
        mut measure: F,
    ) where
        F: FnMut(
            Size<Option<f32>>,
            Size<AvailableSpace>,
            NodeId,
            Option<&mut C>,
            &Style,
            Size<Option<f32>>,
        ) -> Size<f32>,
    {
        // A batch of changed leaf styles invalidates the arena once, avoiding
        // a full cache walk for every item in grid's intrinsic/final phases.
        if self.dirty {
            self.invalidate_allocation();
            for node in &mut self.nodes {
                node.cache.clear();
            }
            self.dirty = false;
        }

        if let Some(state) = self.allocation.as_mut() {
            state.begin_root(root);
            self.nodes[usize::from(state.root)].cache.clear();
        }
        let mut view = View {
            tree: self,
            measure: &mut measure,
        };
        taffy::compute_root_layout(&mut view, root, avail);
        if view.tree.rounding {
            taffy::round_layout(&mut view, root);
        }

        if let Some(state) = view.tree.allocation.as_mut() {
            state.finish_root(view.tree.nodes[usize::from(root)].layout);
            #[cfg(test)]
            if let Some(receipt) = state.receipt() {
                super::observe_native_allocation(receipt.record());
            }
        }
        #[cfg(test)]
        allocation::tests::after_tree(view.tree, root);
    }
}

type Measure<'a, C> = dyn FnMut(
        Size<Option<f32>>,
        Size<AvailableSpace>,
        NodeId,
        Option<&mut C>,
        &Style,
        Size<Option<f32>>,
    ) -> Size<f32>
    + 'a;
struct View<'a, C> {
    tree: &'a mut Tree<C>,
    measure: &'a mut Measure<'a, C>,
}

impl<C> TraversePartialTree for View<'_, C> {
    type ChildIter<'a>
        = std::iter::Copied<std::slice::Iter<'a, NodeId>>
    where
        Self: 'a;
    fn child_ids(&self, id: NodeId) -> Self::ChildIter<'_> {
        self.tree.nodes[usize::from(id)].children.iter().copied()
    }
    fn child_count(&self, id: NodeId) -> usize {
        self.tree.nodes[usize::from(id)].children.len()
    }
    fn get_child_id(&self, id: NodeId, index: usize) -> NodeId {
        self.tree.nodes[usize::from(id)].children[index]
    }
}
impl<C> TraverseTree for View<'_, C> {}
impl<C> LayoutPartialTree for View<'_, C> {
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_core_container_style(&self, id: NodeId) -> &Style {
        &self.tree.nodes[usize::from(id)].style
    }
    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        self.tree.nodes[usize::from(id)].layout = *layout;
    }
    fn resolve_calc_value(&self, token: *const (), basis: f32) -> f32 {
        resolve_calc(token, basis)
    }
    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformLayout {
            self.tree.nodes[usize::from(id)].parent_size = inputs.parent_size;
        }
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return taffy::compute_hidden_layout(self, id);
        }

        let tracked = self
            .tree
            .allocation
            .as_ref()
            .is_some_and(|state| state.enabled_for(id));

        if tracked {
            let clear = self.tree.allocation.as_mut().unwrap().begin_request(inputs);
            if clear {
                self.tree.nodes[usize::from(id)].cache.clear();
            }
        }
        let output = taffy::compute_cached_layout(self, id, inputs, |view, id, inputs| {
            view.compute(id, inputs)
        });

        if tracked {
            let used = self.tree.nodes[usize::from(id)]
                .children
                .iter()
                .map(|child| (*child, self.tree.nodes[usize::from(*child)].layout))
                .collect();
            self.tree
                .allocation
                .as_mut()
                .unwrap()
                .end_request(output, used);
        }
        output
    }
}
impl<C> View<'_, C> {
    fn compute(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        let node = &mut self.tree.nodes[usize::from(id)];
        if node.style.display == taffy::Display::None {
            return taffy::compute_hidden_layout(self, id);
        }
        if !node.children.is_empty() {
            return if node.style.display == taffy::Display::Grid {
                taffy::compute_grid_layout(self, id, inputs)
            } else {
                let padding = column_padding::resolve(self, id, inputs);
                let result = column_intrinsic::compute(self, id, inputs)
                    .unwrap_or_else(|| taffy::compute_flexbox_layout(self, id, inputs));
                column_padding::restore(self, padding);
                result
            };
        }
        let (inputs, probe) = baseline_probe_offer(inputs);
        let previous = BASELINE.replace(if probe {
            BaselineProbe::Requested
        } else {
            BaselineProbe::Idle
        });
        let mut output =
            taffy::compute_leaf_layout(inputs, &node.style, resolve_calc, |known, avail| {
                (self.measure)(
                    known,
                    avail,
                    id,
                    node.context.as_mut(),
                    &node.style,
                    inputs.parent_size,
                )
            });
        // Taffy aligns on `first_baselines.y`, else the item's height: a leaf reports
        // its first text line, so a larger neighbour lowers it by the baseline gap.
        if let BaselineProbe::Answered(Some(baseline)) = BASELINE.replace(previous) {
            output.first_baselines.y = Some(baseline);
        }
        output
    }
}
/// Taffy 0.8's grid baseline pass (`resolve_item_baselines`) is the only full layout
/// that offers a leaf min-content in both axes with nothing known. It wants the
/// item's baseline, not its min-content contribution: measured at its min-content
/// width a label wraps word by word (or, under `overflow-wrap: break-word`, letter by
/// letter) and the row shifts down to that tall item's baseline, which Chrome never
/// does (miaskiewicz/turbo-dom#537). Offer it the max-content space instead, so the
/// shared measurement lays the item on its natural lines as before the min-content
/// offers of `54167bbc`; the track-sizing contributions (`ComputeSize`) keep them.
/// Returns the inputs to measure with and whether this is that probe.
fn baseline_probe_offer(inputs: LayoutInput) -> (LayoutInput, bool) {
    let probe = inputs.run_mode == RunMode::PerformLayout
        && inputs.known_dimensions == Size::NONE
        && inputs.available_space == Size::MIN_CONTENT;
    if probe {
        let offer = LayoutInput {
            available_space: Size::MAX_CONTENT,
            ..inputs
        };
        (offer, true)
    } else {
        (inputs, false)
    }
}

impl<C> CacheTree for View<'_, C> {
    fn cache_get(
        &self,
        id: NodeId,
        known: Size<Option<f32>>,
        avail: Size<AvailableSpace>,
        mode: RunMode,
    ) -> Option<LayoutOutput> {
        self.tree.nodes[usize::from(id)]
            .cache
            .get(known, avail, mode)
    }
    fn cache_store(
        &mut self,
        id: NodeId,
        known: Size<Option<f32>>,
        avail: Size<AvailableSpace>,
        mode: RunMode,
        output: LayoutOutput,
    ) {
        self.tree.nodes[usize::from(id)]
            .cache
            .store(known, avail, mode, output);
    }
    fn cache_clear(&mut self, id: NodeId) {
        self.tree.invalidate_allocation();
        self.tree.nodes[usize::from(id)].cache.clear();
    }
}
impl<C> RoundTree for View<'_, C> {
    fn get_unrounded_layout(&self, id: NodeId) -> &Layout {
        &self.tree.nodes[usize::from(id)].layout
    }
    fn set_final_layout(&mut self, id: NodeId, layout: &Layout) {
        self.tree.nodes[usize::from(id)].rounded = *layout;
    }
}
impl<C> LayoutFlexboxContainer for View<'_, C> {
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn get_flexbox_container_style(&self, id: NodeId) -> &Style {
        &self.tree.nodes[usize::from(id)].style
    }
    fn get_flexbox_child_style(&self, id: NodeId) -> &Style {
        &self.tree.nodes[usize::from(id)].style
    }

    fn flex_allocation_policy(&self, id: NodeId) -> taffy::FlexAllocationPolicy {
        if self
            .tree
            .allocation
            .as_ref()
            .is_some_and(|state| state.enabled_for(id))
        {
            taffy::FlexAllocationPolicy::CssPixels64NoWrap
        } else {
            taffy::FlexAllocationPolicy::Floating
        }
    }

    fn record_flex_allocation_outcome(
        &mut self,
        id: NodeId,
        derived: LayoutInput,
        outcome: taffy::FlexAllocationOutcome,
    ) {
        if let Some(state) = self
            .tree
            .allocation
            .as_mut()
            .filter(|state| state.enabled_for(id))
        {
            state.record(derived, outcome);
        }
    }
}
impl<C> LayoutGridContainer for View<'_, C> {
    type GridContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a Style
    where
        Self: 'a;
    fn set_detailed_grid_info(&mut self, id: NodeId, info: taffy::DetailedGridInfo) {
        self.tree.nodes[usize::from(id)].details = taffy::DetailedLayoutInfo::Grid(Box::new(info));
    }
    fn get_grid_container_style(&self, id: NodeId) -> &Style {
        &self.tree.nodes[usize::from(id)].style
    }
    fn get_grid_child_style(&self, id: NodeId) -> &Style {
        &self.tree.nodes[usize::from(id)].style
    }
}

#[cfg(test)]
pub(super) fn resolve_for_test(token: *const (), basis: f32) -> f32 {
    resolve_calc(token, basis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use taffy::prelude::TaffyMaxContent;

    #[test]
    fn nested_calc_scopes_preserve_tokens_and_zoom_policy() {
        let outer = CalcScope::new(Some(2.0));
        let token = calc(50.0, -0.003);
        let expected = resolve_calc(token, 10.0);
        assert_eq!(expected, 4.992_187_5);
        {
            let _inner = CalcScope::new(None);
            let nested = calc(25.0, 0.003);
            assert_eq!(resolve_calc(nested, 10.0), 2.5);
            assert_eq!(resolve_calc(token, 10.0), expected);
        }
        drop(outer);
    }

    #[test]
    fn hidden_nodes_and_rounding_follow_taffy_layout_contract() {
        let mut tree: Tree<usize> = Tree::new();
        let hidden = tree.new_leaf_with_context(
            Style {
                display: taffy::Display::None,
                ..Style::default()
            },
            0,
        );
        let root = tree.new_with_children(
            Style {
                size: Size {
                    width: taffy::Dimension::length(20.4),
                    height: taffy::Dimension::auto(),
                },
                ..Style::default()
            },
            &[hidden],
        );
        tree.compute_layout_with_measure(root, Size::MAX_CONTENT, |_, _, _, _, _, _| {
            panic!("hidden leaf measured")
        });
        assert_eq!(tree.layout(hidden).unwrap().size, Size::ZERO);
        assert_eq!(tree.layout(root).unwrap().size.width, 20.0);
        assert!(tree.layout(NodeId::from(99_usize)).is_none());
        tree.disable_rounding();
        assert_eq!(tree.layout(root).unwrap().size.width, 20.4);
    }
    #[test]
    fn hiding_an_ancestor_clears_and_restores_descendant_geometry() {
        let mut tree: Tree<usize> = Tree::new();
        let leaf = tree.new_leaf_with_context(
            Style {
                size: Size {
                    width: taffy::Dimension::length(20.0),
                    height: taffy::Dimension::length(10.0),
                },
                ..Style::default()
            },
            0,
        );
        let inner = tree.new_with_children(
            Style {
                size: Size {
                    width: taffy::Dimension::length(60.0),
                    height: taffy::Dimension::length(40.0),
                },
                ..Style::default()
            },
            &[leaf],
        );
        let visible = Style {
            justify_content: Some(taffy::JustifyContent::End),
            size: Size {
                width: taffy::Dimension::length(100.0),
                height: taffy::Dimension::length(80.0),
            },
            ..Style::default()
        };
        let root = tree.new_with_children(visible.clone(), &[inner]);
        tree.compute_layout_with_measure(root, Size::MAX_CONTENT, |_, _, _, _, _, _| Size::ZERO);
        let before = *tree.layout(leaf).unwrap();
        assert_eq!(
            before.size,
            Size {
                width: 20.0,
                height: 10.0
            }
        );
        assert_eq!(tree.layout(inner).unwrap().location.x, 40.0);
        tree.set_style(
            root,
            Style {
                display: taffy::Display::None,
                ..visible.clone()
            },
        )
        .unwrap();
        tree.compute_layout_with_measure(root, Size::MAX_CONTENT, |_, _, _, _, _, _| {
            panic!("a hidden ancestor must not measure its visible descendants")
        });
        for id in [root, inner, leaf] {
            let layout = tree.layout(id).unwrap();
            assert_eq!(layout.size, Size::ZERO);
            assert_eq!(layout.location, taffy::Point::ZERO);
        }
        tree.set_style(root, visible).unwrap();
        tree.compute_layout_with_measure(root, Size::MAX_CONTENT, |_, _, _, _, _, _| Size::ZERO);
        assert_eq!(*tree.layout(leaf).unwrap(), before);
        assert_eq!(tree.layout(inner).unwrap().location.x, 40.0);
    }
}

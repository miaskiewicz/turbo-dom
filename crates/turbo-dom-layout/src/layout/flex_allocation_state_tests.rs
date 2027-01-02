//! UNIT contracts for native source-bound allocation.
use super::*;
use std::cell::{Cell, RefCell};
use taffy::prelude::TaffyMaxContent;

#[derive(Clone, Copy)]
pub(super) enum Phase {
    BeforeFinish,
    Complete,
}
#[derive(Clone)]
struct Captured {
    phase: Phase,
    state: State,
}
#[derive(Clone, Copy)]
enum Action {
    SameStyle,
    Repeat,
    ViewPaths,
    WarmBeforeEnable,
    IncomingStyleMismatch,
}
thread_local! {
    static CAPTURE: RefCell<Option<Vec<Captured>>> = const { RefCell::new(None) };
    static ACTION: Cell<Option<Action>> = const { Cell::new(None) };
}
struct Recording;
impl Drop for Recording {
    fn drop(&mut self) {
        CAPTURE.with(|slot| *slot.borrow_mut() = None);
        ACTION.with(|slot| slot.set(None));
    }
}
// These hooks observe copies of actual native execution state only.
// They do not create Source, Witness, Receipt or Applied callbacks.
pub(super) fn capture_state(state: &State, phase: Phase) {
    CAPTURE.with(|slot| {
        if let Some(rows) = slot.borrow_mut().as_mut() {
            rows.push(Captured {
                phase,
                state: state.clone(),
            });
        }
    });
}

pub(in crate::layout::flex::native_tree) fn warm_before_enable<C>(
    tree: &mut super::super::Tree<C>,
    root: NodeId,
    owner: &LayoutBox,
    items: &[LayoutBox],
    ctx: &super::super::super::Ctx<'_>,
) {
    if ACTION.with(|action| matches!(action.get(), Some(Action::IncomingStyleMismatch))) {
        ACTION.with(|action| action.set(None));
        constructor_style_negatives(tree, root, owner, items, ctx);
        return;
    }
    if !ACTION.with(|action| matches!(action.get(), Some(Action::WarmBeforeEnable))) {
        return;
    }
    ACTION.with(|action| action.set(None));
    tree.compute_layout_with_measure(root, taffy::Size::MAX_CONTENT, |_, _, _, _, _, _| {
        taffy::Size::ZERO
    });
    assert!(tree.nodes.iter().any(|node| !node.cache.is_empty()));
}

pub(in crate::layout::flex::native_tree) fn after_tree<C>(
    tree: &mut super::super::Tree<C>,
    root: NodeId,
) {
    if tree.allocation.as_ref().and_then(State::receipt).is_none() {
        return;
    }
    let action = ACTION.with(Cell::take);
    let Some(action) = action else { return };
    let before = tree.allocation.as_ref().expect("actual admitted tree");
    assert!(
        before.receipt().is_some(),
        "actual completed kernel callback required"
    );
    let old_epoch = before.epoch;
    match action {
        Action::WarmBeforeEnable | Action::IncomingStyleMismatch => {
            panic!("pre-enable action must run before admission")
        }
        Action::SameStyle => {
            let style = tree.style(root).unwrap().clone();
            tree.set_style(root, style).unwrap();
            let state = tree.allocation.as_ref().unwrap();
            assert!(!state.enabled_for(root));
            assert!(state.receipt().is_none());
            assert!(tree.nodes.iter().all(|node| node.cache.is_empty()));
        }
        Action::ViewPaths => {
            use taffy::{CacheTree, LayoutFlexboxContainer, LayoutPartialTree};
            let receipt = tree.allocation.as_ref().unwrap().receipt().unwrap().clone();
            let mut measure =
                |_: taffy::Size<Option<f32>>,
                 _: taffy::Size<taffy::AvailableSpace>,
                 _: NodeId,
                 _: Option<&mut C>,
                 _: &taffy::Style,
                 _: taffy::Size<Option<f32>>| taffy::Size::ZERO;
            let mut view = super::super::View {
                tree,
                measure: &mut measure,
            };
            for _ in 0..2 {
                let output = view.compute_child_layout(root, receipt.original);
                assert_eq!(output, receipt.output);
            }
            view.record_flex_allocation_outcome(
                receipt.used[0].0,
                receipt.derived,
                FlexAllocationOutcome::Refused,
            );
            let mut request = receipt.original;
            request.known_dimensions.height = None;
            request.run_mode = RunMode::ComputeSize;
            let output = view.compute_child_layout(root, request);
            assert!(finite_output(output));
            assert!(view.tree.allocation.as_ref().unwrap().staged.is_none());
            request.run_mode = RunMode::PerformLayout;
            request.parent_size.height = Some(f32::NAN);
            let output = view.compute_child_layout(root, request);
            assert!(finite_output(output));
            assert!(view.tree.allocation.as_ref().unwrap().staged.is_none());
            view.cache_clear(root);
            let state = view.tree.allocation.as_mut().unwrap();
            state.finish_root(receipt.root_layout);
            assert!(state.receipt().is_none());
        }
        Action::Repeat => {
            // Every leaf in this owned fixture is empty and explicitly sized.
            // No text/resource fallback or fabricated success is supplied.
            tree.compute_layout_with_measure(root, taffy::Size::MAX_CONTENT, |_, _, _, _, _, _| {
                taffy::Size::ZERO
            });
            let state = tree.allocation.as_ref().unwrap();
            assert!(state.epoch > old_epoch);
            assert!(state.receipt().is_some());
            assert_eq!(state.receipt().unwrap().root_layout.size.width, 101.0);
        }
    }
}

const FIXTURE_HTML: &str = "<!doctype html><style>html,body{margin:0}#container{display:flex;width:101px;height:20px;align-items:flex-start;justify-content:flex-start;gap:0px}#container>div{flex:1 1 0px;min-width:0px;height:10px}</style><div id=container><div></div><div></div><div></div></div>";

fn run_actual_capture(action: Option<Action>) -> Vec<Captured> {
    let _recording = Recording;
    CAPTURE.with(|slot| *slot.borrow_mut() = Some(Vec::new()));
    ACTION.with(|slot| slot.set(action));
    let html = FIXTURE_HTML;
    let html = if matches!(action, Some(Action::ViewPaths)) {
        html.replace("width:101px;height:20px", "width:101px;height:auto")
    } else {
        html.to_owned()
    };
    let tree = crate::parse_html_tree(&html);
    let view = crate::TreeView::new(&tree);
    let css = crate::collect_style_css_tree(&view, &view.children(tree.root()));
    assert!(!css.contains('@') && !css.contains("::") && !css.contains("url("));
    for node in tree.handles() {
        assert!(tree.shadow_root(node).is_none());
        for attribute in ["src", "href", "style"] {
            assert!(tree.get_attribute(node, attribute).is_none());
        }
    }
    let matched = crate::live::testing::prematch(&tree, &css, 800.0);
    let children = crate::live::testing::light_children(&tree);
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let live_tree = crate::live::LiveTree {
        tree: &tree,
        document: crate::live::testing::DOCUMENT,
        children: &provider,
    };
    let capture = crate::live::capture(&live_tree).unwrap();
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| crate::live::OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let style = crate::live::LiveStyle {
        tree: live_tree,
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(crate::style::parse_declarations(text)),
    };
    let fonts = crate::test_support::fixture_fonts();
    let images = crate::ImageCtx::none();
    let inputs = crate::layout_snapshot::SnapshotInputs {
        width: 800.0,
        height: 600.0,
        fonts: &fonts,
        images: &images,
    };
    crate::live::snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &capture,
        &crate::live::LiveOptions { layout_scale: 1.0 },
        &[],
        |_| Ok(()),
        &inputs,
        &mut crate::Diagnostics::default(),
    )
    .unwrap();
    if action.is_some() {
        assert!(
            ACTION.with(Cell::get).is_none(),
            "actual tree action did not run"
        );
    }
    CAPTURE.with(|slot| slot.borrow_mut().take().unwrap())
}

fn actual_states(action: Option<Action>) -> (State, State) {
    let rows = run_actual_capture(action);
    let complete = rows
        .iter()
        .rev()
        .find(|row| matches!(row.phase, Phase::Complete) && row.state.complete.is_some())
        .expect("actual completed receipt")
        .state
        .clone();
    let before = rows
        .iter()
        .rev()
        .find(|row| {
            matches!(row.phase, Phase::BeforeFinish)
                && row.state.staged.is_some()
                && row.state.epoch == complete.epoch
                && Rc::ptr_eq(&row.state.source, &complete.source)
        })
        .expect("actual staged state")
        .state
        .clone();
    assert_eq!(complete.complete.as_ref().unwrap().used.len(), 3);
    (before, complete)
}

#[test]
fn exact_staged_request_reuses_only_actual_completed_output_and_children() {
    let (mut state, complete) = actual_states(None);
    let receipt = complete.complete.as_ref().unwrap();
    assert!(!state.begin_request(receipt.original));
    state.end_request(receipt.output, receipt.used.clone()); // genuine no-callback cache path
    state.finish_root(receipt.root_layout);
    assert!(state.receipt().is_some());
    assert_eq!(state.receipt().unwrap().original, receipt.original);
    assert_eq!(state.receipt().unwrap().derived, receipt.derived);
    assert_eq!(state.receipt().unwrap().used, receipt.used);
}

#[test]
fn changed_original_output_or_children_cannot_reuse_staged_receipt() {
    let (before, complete) = actual_states(None);
    let receipt = complete.complete.as_ref().unwrap();
    let mut changed_request = receipt.original;
    changed_request.parent_size.width = Some(997.0);
    let mut state = before.clone();
    assert!(state.begin_request(changed_request));
    state.end_request(receipt.output, receipt.used.clone());
    state.finish_root(receipt.root_layout);
    assert!(state.receipt().is_none());
    let mut state = before.clone();
    assert!(!state.begin_request(receipt.original));
    let mut changed_output = receipt.output;
    changed_output.size.width += 1.0;
    state.end_request(changed_output, receipt.used.clone());
    state.finish_root(receipt.root_layout);
    assert!(state.receipt().is_none());
    let mut state = before;
    assert!(!state.begin_request(receipt.original));
    let mut changed_used = receipt.used.clone();
    changed_used.reverse();
    assert!(!receipt.source.matches_used(&changed_used));
    assert!(!receipt.source.matches_used(&[]));
    state.end_request(receipt.output, changed_used);
    state.finish_root(receipt.root_layout);
    assert!(state.receipt().is_none());
}

#[test]
fn refusal_absent_pending_invalidation_and_foreign_source_are_not_success() {
    let (mut before, mut complete) = actual_states(None);
    let receipt = complete.complete.as_ref().unwrap().clone();
    complete.record(receipt.derived, FlexAllocationOutcome::Refused); // no pending
    complete.end_request(receipt.output, receipt.used.clone()); // no pending
    assert!(!before.begin_request(receipt.original));
    before.record(receipt.derived, FlexAllocationOutcome::Refused);
    before.record(receipt.derived, FlexAllocationOutcome::Refused);
    before.end_request(receipt.output, receipt.used.clone());
    before.finish_root(receipt.root_layout);
    assert!(before.receipt().is_none());
    let (_, foreign) = actual_states(None);
    assert!(!foreign.valid_completion(&receipt));
    assert!(!complete.enabled_for(receipt.used[0].0));
    assert!(!unique_child(
        receipt.source.owner,
        receipt.source.owner,
        &[]
    ));
    assert!(!unique_child(
        receipt.source.owner,
        receipt.source.children[0].1,
        &receipt.source.children
    ));
    complete.begin_root(complete.root);
    assert!(!complete.valid_completion(&receipt)); // old genuine epoch
    complete.invalidate();
    assert!(!complete.enabled_for(complete.root));
    assert!(complete.receipt().is_none());
    let mut counter = complete.clone();
    counter.epoch = u64::MAX;
    counter.begin_root(counter.root);
    assert!(!counter.enabled_for(counter.root));
    assert!(counter.receipt().is_none());
    complete.begin_root(receipt.used[0].0); // genuine child is not the tracked root
    assert!(!complete.enabled_for(complete.root));
}

#[test]
fn real_tree_same_style_set_disarms_source_and_repeated_root_gets_new_epoch() {
    actual_states(Some(Action::SameStyle));
    actual_states(Some(Action::Repeat));
    actual_states(Some(Action::ViewPaths));
    actual_states(Some(Action::IncomingStyleMismatch));
    assert!(run_actual_capture(Some(Action::WarmBeforeEnable)).is_empty());
}

#[test]
fn nonfinite_public_completion_and_request_values_are_refused() {
    let (mut before, complete) = actual_states(None);
    let receipt = complete.complete.as_ref().unwrap();
    let mut mismatched = before.clone();
    let mut finite_root = receipt.root_layout;
    finite_root.size.width += 1.0;
    mismatched.finish_root(finite_root);
    assert!(mismatched.receipt().is_none());
    let mut invalid_root = receipt.root_layout;
    invalid_root.location.x = f32::NAN;
    before.finish_root(invalid_root);
    assert!(before.receipt().is_none());
    let mut request = receipt.original;
    request.parent_size.height = Some(f32::NAN);
    assert!(!finite_request(request));
    request = receipt.original;
    request.available_space.height = taffy::AvailableSpace::Definite(f32::INFINITY);
    assert!(!finite_request(request));
    let mut output = receipt.output;
    output.first_baselines.x = Some(f32::NAN);
    assert!(!finite_output(output));
    output = receipt.output;
    output.content_size.height = f32::NAN;
    assert!(!finite_output(output));
    assert!(!finite_completion(
        receipt.original,
        request,
        receipt.output,
        &receipt.used
    ));
    assert!(!finite_completion(
        receipt.original,
        receipt.derived,
        output,
        &receipt.used
    ));
    let mut used = receipt.used.clone();
    used[0].1.padding.bottom = f32::INFINITY;
    assert!(!finite_completion(
        receipt.original,
        receipt.derived,
        receipt.output,
        &used
    ));
}

#[test]
fn ordinary_programmatic_styles_use_existing_basis_and_length_grammar() {
    // Public style inputs test helper grammar, never native source capability.
    let style = ComputedStyle::from_pairs([("flex", "2 1 0px"), ("min-width", "0px")]);
    assert!(original_basis(&style));
    assert!(source_lengths(&style));
    let auto = ComputedStyle::from_pairs([("flex-basis", "auto"), ("width", "12px")]);
    assert!(original_basis(&auto));
    let width = ComputedStyle::from_pairs([("width", "12px")]);
    assert!(original_basis(&width));
    assert!(!original_basis(&ComputedStyle::default()));
    assert!(!original_basis(&ComputedStyle::from_pairs([("flex", "2")])));
    assert!(!source_lengths(&ComputedStyle::from_pairs([(
        "margin", "1%"
    )])));
    assert!(source_longhand("max-width", "none"));
    assert!(!source_longhand("max-width", "50%"));
    assert!(!source_longhand("flex-shrink", "1e100"));
    assert!(frame_length("border-left-width"));
    assert!(source_longhand("row-gap", "normal"));
    assert!(!original_length(Some("1e100px"), false));
    assert!(!direct_child_path(&[1], &[0, 0], None));
    let styled = crate::style_html_tree(
        &crate::parse_html_tree("<!doctype html><div></div>"),
        "",
        800.0,
        &crate::HtmlOptions::default(),
    );
    let owner = crate::layout::boxgen::build_box_tree(&styled);
    assert!(!source_shape(&owner, 0, 0));
    assert!(!source_shape(&owner, 65, 65));
    assert!(!source_shape(&owner, 1, 0));
    assert!(!plain_source(&owner));
    let crate::layout::boxgen::BoxKind::Block(children) = &owner.kind else {
        panic!("real document root")
    };
    let ordinary = &children[0];
    assert!(ordinary.style.has_cascade_provenance());
    assert!(ordinary.style.native_source_order().is_none());
    assert!(!plain_source(ordinary));
}

fn constructor_style_negatives<C>(
    tree: &super::super::Tree<C>,
    root: NodeId,
    owner: &LayoutBox,
    items: &[LayoutBox],
    ctx: &super::super::super::Ctx<'_>,
) {
    // Deliberately incoherent capture A/B input must reject. No public mixing
    // contract or accepted layout is claimed by this argument-boundary test.
    let html = FIXTURE_HTML
        .replace("width:101px", "width:102px")
        .replace("height:10px", "height:11px");
    let foreign = crate::parse_html_tree(&html);
    let (_, _, nodes) = crate::live::flex_css64_native_tests::witness_nodes(&foreign, true);
    let other = crate::live::flex_css64_native_tests::actual_element(
        &nodes,
        foreign.get_element_by_id("container").unwrap(),
    );
    let ids = &tree.nodes[usize::from(root)].children;
    assert!(Source::from_native(owner, items, ids, ctx).is_some());
    let mut changed_owner = owner.clone();
    assert_eq!(
        owner.style.native_source_order(),
        other.style.native_source_order()
    );
    assert_ne!(owner.style, other.style);
    changed_owner.style = other.style.clone();
    assert!(Source::from_native(&changed_owner, items, ids, ctx).is_none());
    let child = other
        .children
        .iter()
        .find_map(|node| node.as_element())
        .unwrap();
    let mut changed_items = items.to_vec();
    assert_eq!(
        items[0].style.native_source_order(),
        child.style.native_source_order()
    );
    assert_ne!(items[0].style, child.style);
    changed_items[0].style = child.style.clone();
    assert!(Source::from_native(owner, &changed_items, ids, ctx).is_none());
}

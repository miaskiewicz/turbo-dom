//! Private native dialog state: the is-modal flag in top-layer order, the dialog removing
//! steps, focus delegates, modal focus blocking and `:modal`/`:open` selector state.
use super::*;

#[derive(Default)]
pub(super) struct State {
    /// Modal dialogs in top-layer order; the last connected entry blocks focus elsewhere.
    modal: Vec<Handle>,
}

impl State {
    pub(super) fn host_modal_nodes(&self) -> &[Handle] {
        &self.modal
    }

    pub(super) fn sweep_storage(&mut self, tree: &Tree) {
        self.modal.retain(|node| tree.is_live(*node));
    }
}

fn modal(node: Handle) -> bool {
    DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .is_some_and(|dom| dom.dialog.modal.contains(&node))
    })
}

fn set_modal(node: Handle, value: bool) {
    DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        // `dispatch` resolved `node` in the current DOM.
        let dom = dom.as_mut().expect("set-modal runs inside a DOM scope");
        dom.dialog.modal.retain(|entry| *entry != node);
        if value {
            dom.dialog.modal.push(node);
            // Mirror into the rtdom modal-dialog stack with chronology
            // (miaskiewicz/turbo-dom#670). `push_modal_dialog` is idempotent — a
            // dialog already in the stack keeps its earlier `sequence`, so the
            // observable "dialog B is in front of dialog A" ordering survives a
            // transient retain-and-reinsert of the same node.
            dom.tree.push_modal_dialog(node);
        } else {
            dom.tree.pop_modal_dialog(node);
        }
        dom.reconcile_top_layer();
    });
    bump_style_state();
}

/// Shadow-including inclusive descendant.
fn within(tree: &Tree, node: Handle, ancestor: Handle) -> bool {
    let mut current = Some(node);
    while let Some(node) = current {
        if node == ancestor {
            return true;
        }
        current = tree.parent(node).or_else(|| tree.shadow_host(node));
    }
    false
}

/// The dialog removing steps for every modal dialog leaving the document: leave the top
/// layer and clear the is-modal flag. `include_root` false removes only `root`'s children,
/// so `root` itself and its own shadow tree stay connected.
pub(super) fn disconnect(root: Handle, include_root: bool) {
    DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        // html_popover::disconnect's callers remove a node of the current DOM.
        let dom = dom
            .as_mut()
            .expect("the dialog removing steps run inside a DOM scope");
        let tree = &dom.tree;
        let mut removed: Vec<Handle> = Vec::new();
        dom.dialog.modal.retain(|&entry| {
            let (mut previous, mut current) = (None, Some(entry));
            while let Some(node) = current {
                if node == root {
                    let keep = !(include_root
                        || previous.is_some_and(|child| tree.parent(child) == Some(root)));
                    if !keep {
                        removed.push(entry);
                    }
                    return keep;
                }
                previous = Some(node);
                current = tree.parent(node).or_else(|| tree.shadow_host(node));
            }
            true
        });
        // Mirror the dialog removing steps into rtdom's modal-dialog chronology
        // (miaskiewicz/turbo-dom#670): each dialog that leaves the document leaves
        // the top layer. Later entries keep their original sequences.
        for node in removed {
            dom.tree.pop_modal_dialog(node);
        }
        dom.reconcile_top_layer();
    });
}

pub(super) fn is_modal(node: Handle) -> bool {
    modal(node)
}

/// The topmost connected modal dialog when `node` lies outside it (and so is inert).
pub(super) fn blocking_dialog(node: Handle) -> Option<Handle> {
    DOM.with(|dom| {
        let dom = dom.borrow();
        let dom = dom.as_ref()?;
        let top = dom
            .dialog
            .modal
            .iter()
            .rev()
            .find(|&&entry| is_connected(&dom.tree, entry))
            .copied()?;
        (!within(&dom.tree, node, top)).then_some(top)
    })
}

/// Modal dialogs make everything outside the topmost one inert, so focus() is a no-op there.
pub(super) fn blocks_focus(node: Handle) -> bool {
    DOM.with(|dom| {
        let dom = dom.borrow();
        // focus() resolved `node` in the current DOM.
        let dom = dom.as_ref().expect("focus runs inside a DOM scope");
        dom.dialog
            .modal
            .iter()
            .rev()
            .find(|&&entry| is_connected(&dom.tree, entry))
            .is_some_and(|&top| !within(&dom.tree, node, top))
    })
}

fn html(tree: &Tree, node: Handle, name: &str) -> bool {
    tree.node_type_id(node) == 1
        && tree.namespace_id(node) == 0
        && tree.local_name(node) == Some(name)
}

/// Whether `node`'s own box is suppressed: the UA `[hidden]` rule, or a computed `display:none`
/// / `visibility:hidden` from the native cascade.
fn suppressed(
    tree: &Tree,
    node: Handle,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
) -> bool {
    use turbo_dom_parser::rtdom::cascade::{computed_style_with_policy, get_property_value};
    if tree.namespace_id(node) == 0 && tree.has_attribute(node, "hidden") {
        return true;
    }
    let computed = computed_style_with_policy(tree, node, policy);
    get_property_value(&computed, "display").eq_ignore_ascii_case("none")
}

fn hidden_visibility(
    tree: &Tree,
    node: Handle,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
) -> bool {
    use turbo_dom_parser::rtdom::cascade::{computed_style_with_policy, get_property_value};
    let computed = computed_style_with_policy(tree, node, policy);
    matches!(
        get_property_value(&computed, "visibility")
            .to_ascii_lowercase()
            .as_str(),
        "hidden" | "collapse"
    )
}

/// A focusable area as Chrome's dialog focusing steps measure it: a natively focusable,
/// enabled control or link, a valid tabindex, an editing host, an open dialog or a details
/// summary, which is rendered and not inert. Rendering is the native cascade plus the UA
/// rules for `[hidden]`, closed dialogs and closed details; there is no layout.
pub(super) fn focusable(
    tree: &Tree,
    node: Handle,
    dialog: Handle,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
) -> bool {
    if tree.node_type_id(node) != 1 {
        return false;
    }
    if !focusable_kind(tree, node) || html_invokers::disabled_control(node) {
        return false;
    }
    if hidden_visibility(tree, node, policy) {
        return false;
    }
    rendered_up_to_dialog(tree, node, dialog, policy)
}

/// The sign (+1/-1) and digit text of a syntactically valid HTML `tabindex` integer — ASCII
/// whitespace trimmed, an optional leading `-`/`+`, then one or more ASCII digits — or `None`
/// when the value is not a valid integer. One rule shared by focusability (`focusable`, via
/// `.is_some()`) and sequential ordering (`focus_group::tabindex_value`, which parses the value)
/// so the two can never drift (turbo-dom#605).
pub(super) fn tabindex_integer(raw: &str) -> Option<(i32, &str)> {
    let trimmed = raw.trim_matches(|c: char| c.is_ascii_whitespace());
    let (sign, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some((sign, digits))
}

fn focusable_kind(tree: &Tree, node: Handle) -> bool {
    let attribute = |name: &str| tree.get_attribute(node, name);
    let native = match (tree.namespace_id(node), tree.local_name(node)) {
        (0, Some("a")) => attribute("href").is_some(),
        (0, Some("button" | "select" | "textarea")) => true,
        (0, Some("input")) => {
            !attribute("type").is_some_and(|value| value.eq_ignore_ascii_case("hidden"))
        }
        (0, Some("iframe")) => true,
        (0, Some("audio" | "video")) => attribute("controls").is_some(),
        (0, Some("dialog")) => attribute("open").is_some(),
        (0, Some("summary")) => tree.parent(node).is_some_and(|parent| {
            html(tree, parent, "details")
                && tree
                    .children(parent)
                    .into_iter()
                    .find(|&child| html(tree, child, "summary"))
                    == Some(node)
        }),
        (_, Some("a")) => {
            attribute("href").is_some()
                || tree
                    .get_attribute_ns(node, Some("http://www.w3.org/1999/xlink"), "href")
                    .is_some()
        }
        _ => false,
    };
    let tabindex = attribute("tabindex").is_some_and(|value| tabindex_integer(value).is_some());
    let editable = tree.namespace_id(node) == 0
        && attribute("contenteditable").is_some_and(|value| {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "" | "true" | "plaintext-only"
            )
        });
    native || tabindex || editable
}

/// Walk up to the dialog checking render/inert gates.
fn rendered_up_to_dialog(
    tree: &Tree,
    node: Handle,
    dialog: Handle,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
) -> bool {
    let mut child = None;
    let mut current = Some(node);
    while let Some(element) = current {
        if tree.node_type_id(element) == 1
            && !element_rendered_up_to_dialog(tree, element, node, dialog, child, policy)
        {
            return false;
        }
        if element == dialog {
            break;
        }
        child = Some(element);
        current = tree.parent(element).or_else(|| tree.shadow_host(element));
    }
    true
}

/// Per-element gate for `rendered_up_to_dialog`. Returns false when `element` blocks the walk
/// (inert ancestor, suppressed style, intervening closed modal dialog, closed `<details>` whose
/// walk entered a non-summary child).
fn element_rendered_up_to_dialog(
    tree: &Tree,
    element: Handle,
    node: Handle,
    dialog: Handle,
    child: Option<Handle>,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
) -> bool {
    if tree.namespace_id(element) == 0 && tree.has_attribute(element, "inert") {
        return false;
    }
    if suppressed(tree, element, policy) {
        return false;
    }
    if element != node
        && html(tree, element, "dialog")
        && element != dialog
        && !tree.has_attribute(element, "open")
    {
        return false;
    }
    if html(tree, element, "details") && !tree.has_attribute(element, "open") {
        let summary = tree
            .children(element)
            .into_iter()
            .find(|&candidate| html(tree, candidate, "summary"));
        if child.is_some() && child != summary {
            return false;
        }
    }
    true
}

/// Flat-tree-ish descendants: a shadow host's shadow tree precedes its light children.
fn descendants(tree: &Tree, root: Handle) -> Vec<Handle> {
    let mut out = Vec::new();
    let mut stack = Vec::new();
    let push_children = |stack: &mut Vec<Handle>, node: Handle| {
        let mut children = tree.children(node);
        if let Some(shadow) = tree.shadow_root(node) {
            let mut shadowed = tree.children(shadow);
            shadowed.append(&mut children);
            children = shadowed;
        }
        stack.extend(children.into_iter().rev());
    };
    push_children(&mut stack, root);
    while let Some(node) = stack.pop() {
        out.push(node);
        push_children(&mut stack, node);
    }
    out
}

/// The dialog focusing steps' control: the first focusable autofocus descendant, else the
/// first focusable descendant, else the dialog itself (Chrome ignores autofocus on the dialog).
fn focus_delegate(scope: &mut v8::PinScope, dialog: Handle) -> Handle {
    let policy = css_policy::cascade_policy(scope);
    with_tree(|tree| {
        let candidates = descendants(tree, dialog)
            .into_iter()
            .filter(|&node| tree.node_type_id(node) == 1)
            .collect::<Vec<_>>();
        candidates
            .iter()
            .copied()
            .find(|&node| {
                tree.has_attribute(node, "autofocus") && focusable(tree, node, dialog, &policy)
            })
            .or_else(|| {
                candidates
                    .iter()
                    .copied()
                    .find(|&node| focusable(tree, node, dialog, &policy))
            })
            .unwrap_or(dialog)
    })
    .unwrap_or(dialog)
}

fn focused() -> Option<Handle> {
    ACTIVE
        .with(|active| *active.borrow())
        .filter(|&node| with_tree(|tree| is_connected(tree, node)).unwrap_or(false))
}

fn dispatch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    // html_dialog.js (the only caller; the native is deleted from the global before guest code
    // runs) passes a dialog it brand-checked, or a node of its document, and its own Events.
    let target =
        v8::Local::<v8::Object>::try_from(args.get(1)).expect("the dialog hook passes a node");
    let _dom = DomScope::for_object(scope, target);
    let node = handle_of(scope, target).expect("the dialog hook passes a node");
    match args.get(0).to_rust_string_lossy(scope).as_str() {
        "dispatch" => {
            let event = v8::Local::<v8::Object>::try_from(args.get(2))
                .expect("the dialog hook dispatches an Event it constructed");
            dispatch_host_event(scope, event, target);
            let continued = event_record(scope, event)
                .is_some_and(|record| !get_bool_prop(scope, record, "defaultPrevented"));
            rv.set_bool(continued);
        }
        "modal" => rv.set_bool(modal(node)),
        "set-modal" => set_modal(node, args.get(2).is_true()),
        "popover" => rv.set_bool(html_popover::opened(node)),
        "active" => rv.set_bool(DOM.with(|dom| {
            dom.borrow()
                .as_ref()
                .is_some_and(|dom| dom.browsing_context)
        })),
        "hide-popovers" => html_popover::hide_unrelated(scope, node),
        "opened" => user_activation_gates::dialog_opened(node),
        "closed" => user_activation_gates::dialog_closed(node),
        "schedule" => {
            if let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(2)) {
                html_popover::schedule(scope, callback);
            }
        }
        "microtask" => {
            if let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(2)) {
                scope.enqueue_microtask(callback);
            }
        }
        "focused" => match focused() {
            Some(active) => rv.set(wrap(scope, active).into()),
            None => rv.set(v8::null(scope).into()),
        },
        "focus-within" => {
            let inside = focused().is_some_and(|active| {
                with_tree(|tree| within(tree, active, node)).unwrap_or(false)
            });
            rv.set_bool(inside);
        }
        // The last operation the hook sends: "delegate".
        operation => {
            debug_assert_eq!(operation, "delegate");
            let delegate = focus_delegate(scope, node);
            rv.set(wrap(scope, delegate).into());
        }
    }
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__dialogNative", dispatch);
    run_js(scope, include_str!("html_dialog.js"));
}

#[derive(Clone, Copy, PartialEq)]
enum Pseudo {
    Modal,
    Open,
    /// A complex selector a forgiving `:is()`/`:where()` list drops for an invalid
    /// `:modal()`/`:open()`: it can never match.
    Never,
}

fn pseudo_kind(name: &str) -> Option<Pseudo> {
    if name.eq_ignore_ascii_case("modal") {
        Some(Pseudo::Modal)
    } else if name.eq_ignore_ascii_case("open") {
        Some(Pseudo::Open)
    } else {
        None
    }
}

/// Each comma-separated item of a forgiving list is parsed on its own; an invalid item is
/// replaced rather than invalidating the whole selector.
fn forgiving_list<'i, 't>(
    input: &mut cssparser::Parser<'i, 't>,
    ranges: &mut Vec<(usize, usize, Pseudo)>,
) -> Result<(), cssparser::ParseError<'i, ()>> {
    loop {
        let start = input.position().byte_index();
        let mut item = Vec::new();
        let parsed = input.parse_until_before(cssparser::Delimiter::Comma, |nested| {
            pseudo_ranges(nested, &mut item)
        });
        match parsed {
            Ok(()) => ranges.append(&mut item),
            Err(_) => ranges.push((start, input.position().byte_index(), Pseudo::Never)),
        }
        if input.is_exhausted() {
            return Ok(());
        }
        input.next()?;
    }
}

fn pseudo_ranges<'i, 't>(
    input: &mut cssparser::Parser<'i, 't>,
    ranges: &mut Vec<(usize, usize, Pseudo)>,
) -> Result<(), cssparser::ParseError<'i, ()>> {
    use cssparser::Token;
    let mut colon = None;
    let mut double_colon = false;
    while !input.is_exhausted() {
        let position = input.position().byte_index();
        let token = input.next_including_whitespace_and_comments()?.clone();
        match token {
            Token::Colon => {
                double_colon = colon.is_some();
                colon = if double_colon { None } else { Some(position) };
            }
            Token::Ident(ref name) => {
                if let (false, Some(start), Some(pseudo)) = (double_colon, colon, pseudo_kind(name))
                {
                    ranges.push((start, input.position().byte_index(), pseudo));
                }
                colon = None;
                double_colon = false;
            }
            // `:modal()` / `:open()` are invalid selectors.
            Token::Function(ref name) if colon.is_some() && pseudo_kind(name).is_some() => {
                return Err(input.new_custom_error(()));
            }
            Token::Function(ref name)
                if colon.is_some()
                    && (name.eq_ignore_ascii_case("is") || name.eq_ignore_ascii_case("where")) =>
            {
                colon = None;
                input.parse_nested_block(|nested| forgiving_list(nested, ranges))?;
            }
            Token::Function(_) | Token::ParenthesisBlock => {
                colon = None;
                double_colon = false;
                input.parse_nested_block(|nested| pseudo_ranges(nested, ranges))?;
            }
            Token::Comment(_) => (),
            _ => {
                colon = None;
                double_colon = false;
            }
        }
    }
    Ok(())
}

/// Whether [`selector`] can change `source` or throw on it: a `:modal`/`:open` range, or a
/// parse it rejects (a property of the text, memoized by `selector_argument`).
pub(super) fn applies(source: &str) -> bool {
    let mut input = cssparser::ParserInput::new(source);
    let mut parser = cssparser::Parser::new(&mut input);
    let mut ranges = Vec::new();
    pseudo_ranges(&mut parser, &mut ranges).is_err() || !ranges.is_empty()
}
/// Represent private dialog state as structural selectors within this exact DOM root, as
/// `:popover-open` does. `:open` is the dialog/details open attribute or a control's open picker
/// ([`user_activation_gates::open_picker`]); `:modal` is the is-modal flag, which outlives a removed `open` attribute,
/// and the document's fullscreen element (Chrome 156). `:fullscreen` and its prefixed forms
/// match in the selector engine (`Tree::fullscreen_stack`, miaskiewicz/turbo-dom#58).
pub(super) fn selector(scope: &mut v8::PinScope, anchor: Handle, source: &str) -> Option<String> {
    #[cfg(test)]
    SELECTOR_WORK.with(|work| work.transforms.set(work.transforms.get() + 1));
    let mut input = cssparser::ParserInput::new(source);
    let mut parser = cssparser::Parser::new(&mut input);
    let mut ranges = Vec::new();
    // Only an invalid `:modal()`/`:open()` outside every forgiving list fails the parse.
    if pseudo_ranges(&mut parser, &mut ranges).is_err() {
        throw_dom_error(scope, "SyntaxError", "Invalid selector");
        return None;
    }
    if ranges.is_empty() {
        return Some(source.to_owned());
    }
    let fullscreen_top = user_activation_gates::fullscreen_elements().last().copied();
    let picker = user_activation_gates::open_picker();
    let (modal, open) = DOM.with(|dom| {
        let dom = dom.borrow();
        // invariant: natives run under the DomScope of an installed DOM
        let dom = dom.as_ref().unwrap();
        let tree = &dom.tree;
        let root = html_popover::selector_root(tree, anchor);
        let replacement = |paths: Vec<String>| {
            if paths.is_empty() {
                ":not(*)".to_owned()
            } else {
                format!(":is({})", paths.join(","))
            }
        };
        let modal = dom
            .dialog
            .modal
            .iter()
            .copied()
            .chain(fullscreen_top)
            .filter(|&entry| html_popover::selector_root(tree, entry) == root)
            .map(|entry| html_popover::selector_path(tree, entry))
            .collect::<Vec<_>>();
        let mut open = Vec::new();
        if let Some(picker) = picker.filter(|&picker| {
            is_connected(tree, picker) && html_popover::selector_root(tree, picker) == root
        }) {
            open.push(html_popover::selector_path(tree, picker));
        }
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            if (html(tree, node, "dialog") || html(tree, node, "details"))
                && tree.get_attribute_ns(node, None, "open").is_some()
            {
                open.push(html_popover::selector_path(tree, node));
            }
            stack.extend(tree.children(node));
        }
        (replacement(modal), replacement(open))
    });
    let mut result = String::new();
    let mut start = 0;
    for (from, to, pseudo) in ranges {
        result.push_str(&source[start..from]);
        result.push_str(match pseudo {
            Pseudo::Modal => &modal,
            Pseudo::Open => &open,
            Pseudo::Never => ":not(*)",
        });
        start = to;
    }
    result.push_str(&source[start..]);
    // Validate what the engine will match, after dropping forgiven invalid arguments (blocks
    // left open at EOF close as in CSS: valid_selector already accepts them).
    if !cssom_parser::valid_selector(&result) {
        throw_dom_error(scope, "SyntaxError", "Invalid selector");
        return None;
    }
    Some(result)
}

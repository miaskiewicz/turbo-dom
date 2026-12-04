//! `focusgroup` arrow-key navigation: the default action of an unprevented trusted keydown
//! moves focus among the sequentially focusable items of the focused element's nearest
//! focusgroup, along the behavior's axes (writing-mode and direction aware), with wrapping.
use super::*;

struct FocusGroupHook(v8::Weak<v8::Function>);
fn_slots!([FocusGroupHook]);

const BEHAVIORS: [&str; 6] = [
    "toolbar",
    "tablist",
    "radiogroup",
    "listbox",
    "menu",
    "menubar",
];

#[derive(Clone, Copy)]
struct Group {
    inline: bool,
    block: bool,
    wrap: bool,
}
enum Attribute {
    None,
    OptOut,
    Owner(Group),
}
/// Tokens are ASCII case-insensitive and unknown ones are ignored: `none` anywhere opts out;
/// otherwise the first behavior token makes an owner, refined by axis and wrap modifiers.
fn attribute(tree: &Tree, node: Handle) -> Attribute {
    let Some(value) = tree.get_attribute_ns(node, None, "focusgroup") else {
        return Attribute::None;
    };
    let tokens = value
        .split(|c: char| c.is_ascii_whitespace())
        .filter(|token| !token.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    let has = |name: &str| tokens.iter().any(|token| token == name);
    if has("none") {
        return Attribute::OptOut;
    }
    let Some(behavior) = tokens
        .iter()
        .find(|token| BEHAVIORS.contains(&token.as_str()))
    else {
        return Attribute::None;
    };
    let (mut inline, mut block, mut wrap) = match behavior.as_str() {
        "toolbar" => (true, false, false),
        "tablist" | "menubar" => (true, false, true),
        "radiogroup" => (true, true, true),
        "listbox" => (false, true, false),
        _ => (false, true, true),
    };
    if has("inline") || has("block") {
        inline = has("inline");
        block = has("block");
    }
    if has("nowrap") {
        wrap = false;
    } else if has("wrap") {
        wrap = true;
    }
    Attribute::Owner(Group {
        inline,
        block,
        wrap,
    })
}

fn element_of(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> Option<Handle> {
    if dom_id_of(scope, object) != DOM_ID.with(|id| id.get()) {
        return None;
    }
    handle_of(scope, object)
        .filter(|node| with_tree(|tree| tree.node_type_id(*node) == 1).unwrap_or(false))
}
fn flat_parent(scope: &mut v8::PinScope, node: Handle) -> Option<Handle> {
    let object = wrap(scope, node);
    let parent = shadow_slots::composed_parent(scope, object)?;
    element_of(scope, parent)
}
/// Flat-tree descendants of `owner` in order, skipping opted-out subtrees and the items of
/// nested focusgroups (whose owners themselves remain candidates).
fn candidates(scope: &mut v8::PinScope, owner: Handle) -> Vec<Handle> {
    let mut out = Vec::new();
    let root = wrap(scope, owner);
    let mut stack = shadow_slots::composed_children(scope, root).unwrap_or_default();
    stack.reverse();
    while let Some(object) = stack.pop() {
        let Some(node) = element_of(scope, object) else {
            continue;
        };
        let kind = with_tree(|tree| attribute(tree, node)).unwrap_or(Attribute::None);
        if matches!(kind, Attribute::OptOut) {
            continue;
        }
        out.push(node);
        if matches!(kind, Attribute::Owner(_)) {
            continue;
        }
        let mut children = shadow_slots::composed_children(scope, object).unwrap_or_default();
        children.reverse();
        stack.extend(children);
    }
    out
}
/// Focusable (rendered, enabled, not inert) and in sequential focus order.
fn item(
    tree: &Tree,
    node: Handle,
    owner: Handle,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
) -> bool {
    if !html_dialog::focusable(tree, node, owner, policy) {
        return false;
    }
    let negative = tree.get_attribute(node, "tabindex").is_some_and(|value| {
        let value = value.trim_matches(|c: char| c.is_ascii_whitespace());
        value.starts_with('-')
            && value[1..].bytes().all(|byte| byte.is_ascii_digit())
            && value.len() > 1
    });
    !negative
}
/// Controls that handle arrow/Home/End keys themselves (text entry, selects, ranges, radio
/// groups, editing hosts) keep them.
fn consumes(tree: &Tree, node: Handle) -> bool {
    if tree.namespace_id(node) != 0 {
        return false;
    }
    match tree.local_name(node) {
        Some("textarea" | "select") => true,
        Some("input") => {
            let kind = tree
                .get_attribute(node, "type")
                .unwrap_or_default()
                .to_ascii_lowercase();
            !matches!(
                kind.as_str(),
                "button" | "submit" | "reset" | "image" | "checkbox" | "color" | "file" | "hidden"
            )
        }
        _ => tree
            .get_attribute(node, "contenteditable")
            .is_some_and(|value| {
                matches!(
                    value.to_ascii_lowercase().as_str(),
                    "" | "true" | "plaintext-only"
                )
            }),
    }
}

/// (vertical, block progression reversed) for a computed `writing-mode`.
fn writing_mode(mode: &str) -> (bool, bool) {
    let mode = mode.trim().to_ascii_lowercase();
    let vertical =
        mode.starts_with("vertical") || mode.starts_with("sideways") || mode.starts_with("tb");
    let reversed = matches!(
        mode.as_str(),
        "vertical-rl" | "sideways-rl" | "tb" | "tb-rl"
    );
    (vertical, reversed)
}
/// `dir=auto`: the first strong character of the element's own text, skipping script/style
/// content and descendants that set their own `dir`.
fn auto_rtl(tree: &Tree, element: Handle) -> bool {
    let mut pending = tree.children(element);
    pending.reverse();
    while let Some(node) = pending.pop() {
        match tree.node_type_id(node) {
            3 => {
                for unit in tree.node_value(node).unwrap_or_default().chars() {
                    let code = unit as u32;
                    if matches!(code, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
                    {
                        return true;
                    }
                    if unit.is_alphabetic() {
                        return false;
                    }
                }
            }
            1 if !matches!(tree.local_name(node), Some("script" | "style" | "textarea"))
                && tree.get_attribute_ns(node, None, "dir").is_none() =>
            {
                let mut children = tree.children(node);
                children.reverse();
                pending.extend(children);
            }
            _ => {}
        }
    }
    false
}
/// The focused item's direction: an authored CSS `rtl` from the native cascade, else the
/// nearest flat-tree inclusive ancestor's `dir` attribute (the UA's `[dir]` rules).
fn rtl(
    scope: &mut v8::PinScope,
    node: Handle,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
) -> bool {
    use turbo_dom_parser::rtdom::cascade::{computed_style_with_policy, get_property_value};
    let css = with_tree(|tree| {
        let computed = computed_style_with_policy(tree, node, policy);
        get_property_value(&computed, "direction").eq_ignore_ascii_case("rtl")
    })
    .unwrap_or(false);
    if css {
        return true;
    }
    let mut cursor = Some(node);
    while let Some(element) = cursor {
        let found = with_tree(|tree| {
            let value = tree
                .get_attribute_ns(element, None, "dir")?
                .to_ascii_lowercase();
            match value.as_str() {
                "rtl" => Some(true),
                "ltr" => Some(false),
                "auto" => Some(auto_rtl(tree, element)),
                _ => None,
            }
        })
        .flatten();
        if let Some(found) = found {
            return found;
        }
        cursor = flat_parent(scope, element);
    }
    false
}

fn focused() -> Option<Handle> {
    ACTIVE
        .with(|active| *active.borrow())
        .filter(|node| with_tree(|tree| is_connected(tree, *node)).unwrap_or(false))
}
/// The focused element's nearest focusgroup owner, unless it keeps the keys or opted out.
fn owner(scope: &mut v8::PinScope, focused: Handle) -> Option<(Handle, Group)> {
    if with_tree(|tree| consumes(tree, focused)).unwrap_or(true) {
        return None;
    }
    let mut cursor = flat_parent(scope, focused);
    loop {
        let node = cursor?;
        match with_tree(|tree| attribute(tree, node)).unwrap_or(Attribute::None) {
            Attribute::OptOut => return None,
            Attribute::Owner(group) => return Some((node, group)),
            Attribute::None => cursor = flat_parent(scope, node),
        }
    }
}
/// The next item for `key`, given the focused item's computed `writing-mode`.
fn navigate(scope: &mut v8::PinScope, key: &str, mode: &str) -> Option<Handle> {
    let focused = focused()?;
    let (owner, group) = owner(scope, focused)?;
    let candidates = candidates(scope, owner);
    let policy = css_policy::cascade_policy(scope);
    let items = with_tree(|tree| {
        candidates
            .into_iter()
            .filter(|&node| item(tree, node, owner, &policy))
            .collect::<Vec<_>>()
    })?;
    let (vertical, block_reversed) = writing_mode(mode);
    let index = items.iter().position(|&node| node == focused)?;
    let rtl = rtl(scope, focused, &policy);
    let next = match key {
        "Home" => 0,
        "End" => items.len() - 1,
        // An arrow: focus_group.js navigates only the four arrows, Home and End.
        _ => {
            // (inline?, forward?) for each arrow in this writing mode.
            let (inline, forward) = match (key, vertical) {
                ("ArrowRight", false) => (true, !rtl),
                ("ArrowLeft", false) => (true, rtl),
                ("ArrowDown", false) => (false, true),
                ("ArrowUp", false) => (false, false),
                ("ArrowDown", true) => (true, !rtl),
                ("ArrowUp", true) => (true, rtl),
                ("ArrowLeft", true) => (false, block_reversed),
                // ArrowRight in a vertical writing mode.
                _ => (false, !block_reversed),
            };
            if (inline && !group.inline) || (!inline && !group.block) {
                return None;
            }
            match (forward, index) {
                (true, index) if index + 1 < items.len() => index + 1,
                (true, _) if group.wrap => 0,
                (false, 0) if group.wrap => items.len() - 1,
                (false, index) if index > 0 => index - 1,
                _ => return None,
            }
        }
    };
    (items[next] != focused).then_some(items[next])
}

/// The default action of an unprevented trusted keydown (see `el_dispatch_event`).
pub(super) fn keydown(scope: &mut v8::PinScope, event: v8::Local<v8::Object>, target: Handle) {
    let node = wrap(scope, target);
    let Some(context) = node.get_creation_context(scope) else {
        return;
    };
    let Some(hook) = context.get_slot::<FocusGroupHook>() else {
        return;
    };
    let function = dom_ownership::local(scope, &hook.0);
    let receiver = v8::undefined(scope);
    let event = v8::Local::new(scope, event);
    v8::tc_scope!(let scope, scope);
    function.call(scope, receiver.into(), &[event.into()]);
    if !scope.has_terminated() {
        if let Some(error) = scope.exception() {
            scope.reset();
            custom_elements::report_value(scope, error);
        }
    }
}

// ---------------------------------------------------------------------------
// Sequential keyboard focus navigation (Tab / Shift+Tab) — host-only (turbo-dom#605).
// ---------------------------------------------------------------------------

/// Where a sequential-focus step begins within the addressed document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SequentialFocusOrigin {
    /// Ordinary Tab / Shift+Tab inside one browsing context: begin from the document's current
    /// focus. When nothing in the document's order is focused, a forward step begins at the top of
    /// the order and a backward step at its end.
    ActiveElement,
    /// The embedder routed focus into this document from its parent frame (Tab crossed a frame
    /// boundary) or wrapped at the top of the browsing-context chain: a forward step begins before
    /// the first, a backward step after the last, sequentially focusable area.
    FrameEntry,
}

/// The result of one admitted, uncanceled sequential-focus step. Tab and Shift+Tab are the
/// *default action* of a trusted `keydown` the embedder already dispatched and found uncanceled;
/// this applies that default. Trusted event dispatch is never exposed to guest code — the
/// embedder owns key identity, dispatch and `preventDefault`, and only calls this afterwards.
///
/// The binding resolves and commits within one physical document's focus scope (shadow-including).
/// Frame descent/ascent, top-level wrap and any Page-level routing are the embedder's: it supplies
/// the frame ⇄ child-document linkage (the binding reads it) and acts on [`EnterFrame`] /
/// [`LeaveDocument`].
///
/// [`EnterFrame`]: SequentialFocusStep::EnterFrame
/// [`LeaveDocument`]: SequentialFocusStep::LeaveDocument
#[derive(Clone)]
pub enum SequentialFocusStep<'s> {
    /// Focus was committed to this element of the addressed document (its wrapper, shadow-including
    /// — a focused shadow element retargets to its host for `activeElement`). The focusing steps
    /// ran: the previously focused element was blurred and the target focused, exactly like a
    /// trusted `HTMLElement.focus()`.
    Focused(v8::Local<'s, v8::Object>),
    /// The next area in the order is this frame owner (`<iframe>`/`<frame>`). Nothing was
    /// committed; the embedder routes focus into the frame's child browsing context and calls again
    /// with [`SequentialFocusOrigin::FrameEntry`] (forward → its first area; backward → its last).
    EnterFrame(v8::Local<'s, v8::Object>),
    /// The order ran past the end (forward) / start (backward) of this document with no area to
    /// land on. The embedder routes to the parent frame (continuing after/before that frame owner),
    /// or, for the top-level document, wraps to the other end (call again with `FrameEntry`).
    LeaveDocument,
    /// Nothing changed: no live document is installed, `document` is foreign/stale/not a document,
    /// a guest callback (blur/focusout listener) moved focus or terminated, or the resolved target
    /// was removed/detached before the focusing steps could land. Stale targets are never committed.
    Rejected,
}

/// A valid HTML integer `tabindex`, or `None` when the attribute is absent or not an integer.
fn tabindex_value(tree: &Tree, node: Handle) -> Option<i32> {
    let raw = tree.get_attribute(node, "tabindex")?;
    let trimmed = raw.trim_matches(|c: char| c.is_ascii_whitespace());
    let (sign, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse::<i32>().ok().map(|value| sign * value)
}

/// An `<iframe>`/`<frame>` owner whose child browsing context the embedder routes into.
fn is_frame_owner(tree: &Tree, node: Handle) -> bool {
    tree.namespace_id(node) == 0 && matches!(tree.local_name(node), Some("iframe" | "frame"))
}

/// Node-tree pre-order elements directly owned by `root`'s tree scope. A shadow host is a leaf of
/// this scope (its shadow tree is a nested scope, walked by [`scope_sequence`]); every other
/// element is descended into so its own focusable descendants become independent members.
fn scope_members(tree: &Tree, root: Handle, out: &mut Vec<Handle>) {
    for child in tree.children(root) {
        if tree.node_type_id(child) != 1 {
            continue;
        }
        out.push(child);
        if tree.shadow_root(child).is_none() {
            scope_members(tree, child, out);
        }
    }
}

/// Append `root`'s scope to the sequential focus order: its directly-owned areas with a positive
/// `tabindex` first (ascending by value, ties in tree order), then the rest in tree order, each
/// scope owner's shadow tree spliced in right after it (CSS/HTML scoped tab order). Only rendered,
/// enabled, non-inert areas with a non-negative tabindex are focusable; a negative-tabindex scope
/// owner is skipped from the order but its shadow tree still participates.
fn scope_sequence(
    root_scope: Handle,
    dialog: Handle,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
    out: &mut Vec<Handle>,
) {
    let Some(members) = with_tree(|tree| {
        let mut members = Vec::new();
        scope_members(tree, root_scope, &mut members);
        members
    }) else {
        return;
    };
    let mut positive: Vec<(i32, usize, Handle)> = Vec::new();
    for (index, &node) in members.iter().enumerate() {
        if let Some(value) = with_tree(|tree| tabindex_value(tree, node)).flatten() {
            if value > 0 {
                positive.push((value, index, node));
            }
        }
    }
    positive.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let ordered = positive.iter().map(|entry| entry.2).chain(
        members.iter().copied().filter(|&node| {
            with_tree(|tree| tabindex_value(tree, node))
                .flatten()
                .is_none_or(|value| value <= 0)
        }),
    );
    for node in ordered.collect::<Vec<_>>() {
        let focusable = with_tree(|tree| {
            html_dialog::focusable(tree, node, dialog, policy)
                && tabindex_value(tree, node).is_none_or(|value| value >= 0)
        })
        .unwrap_or(false);
        if focusable {
            out.push(node);
        }
        if let Some(shadow) = with_tree(|tree| tree.shadow_root(node)).flatten() {
            scope_sequence(shadow, dialog, policy, out);
        }
    }
}

/// Commit the sequential-focus default action to `node` (a live element of the CURRENT document),
/// running the focusing steps exactly like a trusted `HTMLElement.focus()`: blur the previously
/// focused element (blur + bubbling focusout, relatedTarget = the new target), re-resolve the
/// target against any guest blur-listener mutation, make it `activeElement` and fire focus +
/// bubbling focusin (relatedTarget = the previously focused element). Returns the committed
/// wrapper, or `None` when a guest callback moved focus, terminated, or left the target
/// disconnected/foreign before the steps could land — so a stale target is never committed. This
/// mirrors `browser_env::el_focus` for an already-resolved same-document target.
fn commit_focus<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
    handle: Handle,
) -> Option<v8::Local<'s, v8::Object>> {
    if !node_has_window_owner(scope, node)
        || !with_tree(|tree| is_connected(tree, handle)).unwrap_or(false)
        || html_dialog::blocks_focus(handle)
    {
        return None;
    }
    let prev = ACTIVE.with(|active| *active.borrow());
    if prev == Some(handle) {
        return Some(node);
    }
    let previous = prev
        .filter(|&p| with_tree(|tree| is_connected(tree, p)).unwrap_or(false))
        .map(|handle| wrap(scope, handle));
    let previous_frame = previous
        .is_some_and(|previous| document_stream::focus_child_document(scope, previous).is_some());
    if !previous_frame {
        ACTIVE.with(|active| *active.borrow_mut() = None);
    }
    let sequence = focus_changed();
    let previous = previous.filter(|&previous| !focus_child_blur(scope, previous));
    if previous_frame && FOCUS_SEQUENCE.with(std::cell::Cell::get) == sequence {
        ACTIVE.with(|active| *active.borrow_mut() = None);
    }
    if let Some(p) = previous {
        focus_event(scope, p, "blur", Some(node));
        let related = (FOCUS_SEQUENCE.with(std::cell::Cell::get) == sequence).then_some(node);
        focus_event(scope, p, "focusout", related);
    }
    if FOCUS_SEQUENCE.with(std::cell::Cell::get) != sequence {
        return None;
    }
    let _current_owner = DomScope::for_object(scope, node);
    let expected_owner = dom_id_of(scope, node);
    if handle_of(scope, node)
        .is_none_or(|handle| !with_tree(|tree| is_connected(tree, handle)).unwrap_or(false))
    {
        return None;
    }
    if !focus_frame_chain(scope) || FOCUS_SEQUENCE.with(std::cell::Cell::get) != sequence {
        return None;
    }
    let _latest_owner = DomScope::for_object(scope, node);
    if dom_id_of(scope, node) != expected_owner || !node_has_window_owner(scope, node) {
        return None;
    }
    let handle = handle_of(scope, node)
        .filter(|&handle| with_tree(|tree| is_connected(tree, handle)).unwrap_or(false))?;
    ACTIVE.with(|active| *active.borrow_mut() = Some(handle));
    focus_event(scope, node, "focus", previous);
    if FOCUS_SEQUENCE.with(std::cell::Cell::get) == sequence {
        focus_event(scope, node, "focusin", previous);
    }
    selection::focused(scope, node);
    Some(node)
}

/// Apply the sequential keyboard focus-navigation default action (Tab when `backward` is false,
/// Shift+Tab when true) to `document`'s physical document (turbo-dom#605).
///
/// The embedder calls this only *after* it has dispatched the trusted `keydown` and found it
/// uncanceled: the cancelable keydown is honored because a canceled key never reaches here. The
/// binding computes the document's sequential focus order — rendered, enabled, non-inert areas,
/// ordered by positive/zero tabindex, crossing shadow roots (scoped tab order) — resolves the next
/// area from `origin`, and commits the focusing steps to it, re-validating the live target against
/// guest blur-listener mutations so a stale/removed/foreign target is never committed. A frame
/// owner or running off the end returns a routing directive for the embedder (which owns frame
/// descent, top-level wrap and Page routing); see [`SequentialFocusStep`].
///
/// Ownership is validated first: a `document` of another physical document/realm, a retired tree,
/// or anything that is not the current document is [`SequentialFocusStep::Rejected`] with nothing
/// changed.
pub fn sequential_focus_navigation<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<v8::Object>,
    backward: bool,
    origin: SequentialFocusOrigin,
) -> SequentialFocusStep<'s> {
    let target_doc = dom_id_of(scope, document);
    let _owner = DomScope::for_object(scope, document);
    // The entered document must be exactly the one `document` names and own a live root; and
    // `document` must be that document's own document node (not a node of it or a forged wrapper).
    if DOM_ID.with(std::cell::Cell::get) != target_doc {
        return SequentialFocusStep::Rejected;
    }
    let root = match with_tree(Tree::root) {
        Some(root) => root,
        None => return SequentialFocusStep::Rejected,
    };
    if handle_of(scope, document) != Some(root)
        || with_tree(|tree| tree.node_type_id(root) == 9) != Some(true)
    {
        return SequentialFocusStep::Rejected;
    }
    let policy = css_policy::cascade_policy(scope);
    let mut sequence = Vec::new();
    scope_sequence(root, root, &policy, &mut sequence);
    if sequence.is_empty() {
        return SequentialFocusStep::LeaveDocument;
    }
    let next = match origin {
        SequentialFocusOrigin::FrameEntry => {
            Some(if backward { sequence.len() - 1 } else { 0 })
        }
        SequentialFocusOrigin::ActiveElement => {
            let active = ACTIVE
                .with(|active| *active.borrow())
                .filter(|&handle| with_tree(|tree| is_connected(tree, handle)).unwrap_or(false));
            match active.and_then(|handle| sequence.iter().position(|&node| node == handle)) {
                Some(index) if backward => index.checked_sub(1),
                Some(index) => (index + 1 < sequence.len()).then_some(index + 1),
                None => Some(if backward { sequence.len() - 1 } else { 0 }),
            }
        }
    };
    let Some(index) = next else {
        return SequentialFocusStep::LeaveDocument;
    };
    let target = sequence[index];
    if with_tree(|tree| is_frame_owner(tree, target)).unwrap_or(false) {
        return SequentialFocusStep::EnterFrame(wrap(scope, target));
    }
    let wrapper = wrap(scope, target);
    match commit_focus(scope, wrapper, target) {
        Some(node) => SequentialFocusStep::Focused(node),
        None => SequentialFocusStep::Rejected,
    }
}

fn native<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    match args.get(0).to_rust_string_lossy(scope).as_str() {
        // The focused element, when it is an item candidate of some focusgroup.
        "grouped" => {
            let grouped = focused().filter(|&node| owner(scope, node).is_some());
            let value = wrap_opt(scope, grouped);
            rv.set(value);
        }
        // "navigate", focus_group.js's only other operation.
        _ => {
            let key = args.get(1).to_rust_string_lossy(scope);
            let mode = args.get(2).to_rust_string_lossy(scope);
            let target = navigate(scope, &key, &mode);
            let value = wrap_opt(scope, target);
            rv.set(value);
        }
    }
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__focusGroupNative", native);
    run_js(scope, include_str!("focus_group.js"));
    let key = v8::String::new(scope, "__captureFocusGroupHook").unwrap();
    if let Some(function) = global
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        context_rehydrate::capture::<FocusGroupHook>(scope, function);
    }
    global.delete(scope, key.into());
}

#[cfg(test)]
#[path = "focus_group_tests.rs"]
mod tests;

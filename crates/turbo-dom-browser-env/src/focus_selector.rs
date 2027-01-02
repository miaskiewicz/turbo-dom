//! `:focus`, `:focus-visible` and `:focus-within`, matched live against the focused element.
//!
//! The core selector engine treats user-action pseudos as never matching (the static resting
//! state). The host owns focus, so each pseudo is rewritten before the query into an `:is()`
//! of structural paths to the nodes that match now, or `:not(*)` when none does.
//!
//! - `:focus` matches the focused element, retargeted to the queried tree: a shadow host
//!   matches it when focus is inside its shadow tree, a frame element when focus is inside
//!   its frame.
//! - `:focus-within` matches the focused element and its flat-tree ancestors in the queried
//!   tree (a slot matches it when a slotted node is focused).
//! - `:focus-visible` is `:focus` filtered by input modality like Chrome: a text control or
//!   editing host always matches; any other element matches unless its focus came from a
//!   pointer press and no key has been pressed since. Script focus keeps the current modality.
use super::*;

#[derive(Clone, Copy)]
enum FocusPseudo {
    Focus,
    FocusVisible,
    FocusWithin,
}

/// How focus last moved in one document, as `:focus-visible` needs it. Chromium keeps the same
/// two facts on the `Document` (`LastFocusType`, `HadKeyboardEvent`; `Element::SetFocused`,
/// `Node::UpdateHadKeyboardEvent` and `SelectorChecker::MatchesFocusVisiblePseudoClass`), so a
/// press in one frame never changes another frame's modality.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Modality {
    /// A trusted, uncancelled `mousedown` is waiting for the host's focus default action.
    press_pending: bool,
    /// The last user-driven focus came from a pointer press (`LastFocusType == kMouse`).
    from_pointer: bool,
    /// A key was pressed since the last pointer-driven focus (`HadKeyboardEvent`).
    keyboard: bool,
}

fn modality() -> Modality {
    DOM.with(|dom| dom.borrow().as_ref().map(|dom| dom.focus_modality))
        .unwrap_or_default()
}

fn update_modality(change: impl FnOnce(&mut Modality)) {
    let changed = DOM.with(|dom| {
        let Ok(mut dom) = dom.try_borrow_mut() else {
            return false;
        };
        let Some(dom) = dom.as_mut() else {
            return false;
        };
        let before = dom.focus_modality;
        change(&mut dom.focus_modality);
        (before.from_pointer, before.keyboard)
            != (dom.focus_modality.from_pointer, dom.focus_modality.keyboard)
    });
    if changed {
        bump_style_state();
    }
}

/// Before a trusted event is dispatched. A key press shows focus rings unless Ctrl, Alt or Meta
/// is held (the modifier keys carry their own flag, so they never count; Shift does):
/// `KeyboardEventManager::KeyEvent` in third_party/blink/renderer/core/input. The flags come
/// from the event's internal record, never the page-visible getters. A button release ends the
/// press that was waiting to move focus.
pub(super) fn before_dispatch(scope: &mut v8::PinScope, record: v8::Local<v8::Object>, ty: &str) {
    match ty {
        "keydown" => {
            let held = get_prop(scope, record, "keyboardState")
                .and_then(|state| v8::Local::<v8::Object>::try_from(state).ok())
                .is_some_and(|state| {
                    ["ctrlKey", "altKey", "metaKey"]
                        .iter()
                        .any(|name| get_bool_prop(scope, state, name))
                });
            if !held {
                update_modality(|modality| modality.keyboard = true);
            }
        }
        "mouseup" => update_modality(|modality| modality.press_pending = false),
        _ => (),
    }
}

/// After a trusted `mousedown` ran its listeners uncancelled: the host's default action moves
/// focus next, and that focus comes from the pointer.
pub(super) fn pointer_pressed() {
    update_modality(|modality| modality.press_pending = true);
}

/// Focus moved to an element (called from `set_active`). A pointer-driven focus records itself
/// and clears the key state (`Element::SetFocused`); script focus changes nothing, as
/// `Document::SetFocusedElement` ignores `kScript` for `LastFocusType`.
pub(super) fn focus_gained() {
    update_modality(|modality| {
        if modality.press_pending {
            *modality = Modality {
                press_pending: false,
                from_pointer: true,
                keyboard: false,
            };
        }
    });
}

fn focus_kind(name: &str) -> Option<FocusPseudo> {
    if name.eq_ignore_ascii_case("focus") {
        Some(FocusPseudo::Focus)
    } else if name.eq_ignore_ascii_case("focus-visible") {
        Some(FocusPseudo::FocusVisible)
    } else if name.eq_ignore_ascii_case("focus-within") {
        Some(FocusPseudo::FocusWithin)
    } else {
        None
    }
}

fn ranges<'i, 't>(
    input: &mut cssparser::Parser<'i, 't>,
    out: &mut Vec<(usize, usize, FocusPseudo)>,
) -> Result<(), cssparser::ParseError<'i, ()>> {
    use cssparser::Token;
    let mut colon = None;
    let mut double = false;
    while !input.is_exhausted() {
        let at = input.position().byte_index();
        match input.next_including_whitespace_and_comments()?.clone() {
            Token::Colon => {
                double = colon.is_some();
                colon = if double { None } else { Some(at) };
            }
            Token::Ident(name) => {
                if let (false, Some(start), Some(kind)) = (double, colon, focus_kind(&name)) {
                    out.push((start, input.position().byte_index(), kind));
                }
                colon = None;
                double = false;
            }
            Token::Function(_) | Token::ParenthesisBlock => {
                input.parse_nested_block(|nested| ranges(nested, out))?;
                colon = None;
                double = false;
            }
            Token::Comment(_) => (),
            _ => {
                colon = None;
                double = false;
            }
        }
    }
    Ok(())
}

fn pseudo_ranges(source: &str) -> Vec<(usize, usize, FocusPseudo)> {
    let mut input = cssparser::ParserInput::new(source);
    let mut parser = cssparser::Parser::new(&mut input);
    let mut out = Vec::new();
    let _ = ranges(&mut parser, &mut out);
    out
}

pub(super) fn applies(source: &str) -> bool {
    !pseudo_ranges(source).is_empty()
}

fn replacement(tree: &Tree, nodes: &[Handle]) -> String {
    if nodes.is_empty() {
        return ":not(*)".to_owned();
    }
    let paths: Vec<String> = nodes
        .iter()
        .map(|&node| html_popover::selector_path(tree, node))
        .collect();
    format!(":is({})", paths.join(","))
}

/// `Element::MayTriggerVirtualKeyboard`: what `:focus-visible` always shows for. In Chromium
/// (third_party/blink/renderer/core/dom/element.cc, html/forms/text_field_input_type.cc,
/// html_text_area_element.cc) an `<input>` does when its type is a text field (text, search,
/// url, tel, email, password, number; a missing or unknown type is text), a `<textarea>` always
/// does, and any other element does when it is editable (a `contenteditable` host or inside one).
fn text_entry(tree: &Tree, node: Handle) -> bool {
    match tree
        .tag_name(node)
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "textarea" => true,
        "input" => {
            let kind = tree
                .get_attribute(node, "type")
                .map(|value| value.to_ascii_lowercase())
                .unwrap_or_default();
            matches!(
                kind.as_str(),
                "" | "text" | "search" | "url" | "tel" | "email" | "password" | "number"
            ) || !INPUT_TYPES.contains(&kind.as_str())
        }
        _ => selection::editing_host(tree, node).is_some(),
    }
}

/// Every `type` keyword of `<input>`; any other value falls back to the text type.
const INPUT_TYPES: [&str; 22] = [
    "hidden",
    "text",
    "search",
    "tel",
    "url",
    "email",
    "password",
    "date",
    "month",
    "week",
    "time",
    "datetime-local",
    "number",
    "range",
    "color",
    "checkbox",
    "radio",
    "file",
    "submit",
    "image",
    "reset",
    "button",
];

/// The elements each pseudo matches in the tree `anchor` belongs to, given the focused
/// element `active` and its flat-tree ancestors `chain` (the element first).
struct Matches {
    focus: Vec<Handle>,
    visible: Vec<Handle>,
    within: Vec<Handle>,
}

fn matching(
    tree: &Tree,
    anchor: Handle,
    active: Option<Handle>,
    chain: &[Handle],
    modality: Modality,
) -> Matches {
    let none = Matches {
        focus: Vec::new(),
        visible: Vec::new(),
        within: Vec::new(),
    };
    let root = html_popover::selector_root(tree, anchor);
    let in_scope = |node: Handle| {
        tree.node_type_id(node) == 1 && html_popover::selector_root(tree, node) == root
    };
    let Some(active) =
        active.filter(|&node| is_connected(tree, node) && tree.node_type_id(node) == 1)
    else {
        return none;
    };
    let focus: Vec<Handle> = Some(shadow_html::retarget(tree, active, anchor))
        .filter(|&node| in_scope(node))
        .into_iter()
        .collect();
    // `SelectorChecker::MatchesFocusVisiblePseudoClass`: a shadow host with an author shadow
    // root (the retargeted match, not the focused element itself) never matches.
    let own = focus.first() == Some(&active);
    let visible =
        if own && (text_entry(tree, active) || !modality.from_pointer || modality.keyboard) {
            focus.clone()
        } else {
            Vec::new()
        };
    let within = chain
        .iter()
        .copied()
        .filter(|&node| in_scope(node))
        .collect();
    Matches {
        focus,
        visible,
        within,
    }
}

fn project(
    tree: &Tree,
    anchor: Handle,
    active: Option<Handle>,
    chain: &[Handle],
    modality: Modality,
    source: &str,
) -> String {
    let spans = pseudo_ranges(source);
    if spans.is_empty() {
        return source.to_owned();
    }
    let matches = matching(tree, anchor, active, chain, modality);
    let (focus, visible, within) = (
        replacement(tree, &matches.focus),
        replacement(tree, &matches.visible),
        replacement(tree, &matches.within),
    );
    let mut result = String::new();
    let mut start = 0;
    for (from, to, kind) in spans {
        result.push_str(&source[start..from]);
        result.push_str(match kind {
            FocusPseudo::Focus => &focus,
            FocusPseudo::FocusVisible => &visible,
            FocusPseudo::FocusWithin => &within,
        });
        start = to;
    }
    result.push_str(&source[start..]);
    result
}

/// `active` and its flat-tree ancestors: through slots, out of shadow roots to their hosts.
fn flat_chain(scope: &mut v8::PinScope, active: Option<Handle>) -> Vec<Handle> {
    let mut chain: Vec<Handle> = active.into_iter().collect();
    while let Some(&node) = chain.last() {
        let object = wrap(scope, node);
        let shadow_slots::ComposedParent::Parent(parent) =
            shadow_slots::composed_parent_status(scope, object)
        else {
            break;
        };
        match handle_of(scope, parent) {
            Some(handle) if !chain.contains(&handle) => chain.push(handle),
            _ => break,
        }
    }
    chain
}

pub(super) fn selector(scope: &mut v8::PinScope, anchor: Handle, source: &str) -> Option<String> {
    #[cfg(test)]
    SELECTOR_WORK.with(|work| work.transforms.set(work.transforms.get() + 1));
    let active = ACTIVE.with(|active| *active.borrow());
    let chain = flat_chain(scope, active);
    let modality = modality();
    with_tree(|tree| project(tree, anchor, active, &chain, modality, source))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser_env::{dispatch_host_event, mark_event_trusted, reset};

    fn project(tree: &Tree, anchor: Handle, active: Option<Handle>, source: &str) -> String {
        let mut chain = Vec::new();
        let mut node = active;
        while let Some(current) = node {
            chain.push(current);
            node = tree.parent(current);
        }
        super::project(tree, anchor, active, &chain, Modality::default(), source)
    }

    #[test]
    fn applies_reads_focus_pseudo_classes_only() {
        assert!(applies("button:focus"));
        assert!(applies("button:FOCUS-VISIBLE"));
        assert!(applies(".dialog:focus-within"));
        assert!(applies(":is(a, button:focus)"));
        assert!(applies("input:not(:focus-within)"));
        assert!(applies("div:/*comment*/focus"));
        assert!(!applies("div"));
        assert!(!applies(r#"div[data-label=":focus"]"#));
        assert!(!applies("div::focus"));
        assert!(!applies("div::before"));
        assert!(!applies("div:focus-other"));
        assert!(!applies("div:hover"));
        assert!(!applies("div[unclosed=\":focus"));
    }

    #[test]
    fn projection_follows_the_focused_element_and_its_ancestors() {
        let mut tree = Tree::parse(
            "<div id=wrap><button id=btn>Hi</button><input id=inp></div><p id=other></p>",
        );
        let root = tree.root();
        let wrap = tree.get_element_by_id("wrap").unwrap();
        let btn = tree.get_element_by_id("btn").unwrap();
        let inp = tree.get_element_by_id("inp").unwrap();
        let other = tree.get_element_by_id("other").unwrap();
        let none = project(&tree, root, None, "button:focus");
        assert_eq!(none, "button:not(*)");
        assert_eq!(tree.query_selector(&none), None);
        let focus = project(&tree, root, Some(btn), "button:focus");
        assert_eq!(tree.query_selector(&focus), Some(btn));
        let visible = project(&tree, root, Some(btn), ":focus-visible");
        assert_eq!(tree.query_selector(&visible), Some(btn));
        let within = project(&tree, root, Some(btn), "div:focus-within");
        assert_eq!(tree.query_selector(&within), Some(wrap));
        assert!(!tree.matches(other, &project(&tree, root, Some(btn), ":focus-within")));
        let moved = project(&tree, root, Some(inp), "button:focus, input:focus");
        assert_eq!(&*tree.query_selector_all(&moved), &[inp]);
        let nested = project(&tree, root, Some(btn), "div:not(:focus-within)");
        assert_eq!(tree.query_selector(&nested), None);
        let quoted = r#"div[data-label=":focus"]"#;
        assert_eq!(project(&tree, root, Some(btn), quoted), quoted);
    }

    #[test]
    fn projection_ignores_focus_outside_the_anchors_tree_and_disconnected_nodes() {
        let mut tree = Tree::parse("<button id=btn></button>");
        let root = tree.root();
        let btn = tree.get_element_by_id("btn").unwrap();
        let detached = tree.create_element("button");
        assert_eq!(project(&tree, root, Some(detached), ":focus"), ":not(*)");
        assert_eq!(project(&tree, detached, Some(btn), ":focus"), ":not(*)");
        assert_eq!(project(&tree, root, Some(root), ":focus"), ":not(*)");
    }

    const PAGE: &str = "<!doctype html><body><div id='wrap'><button id='btn'>Hi</button>\
        <input id='inp'><input id='go' type='submit'></div><p id='other'></p></body>";

    fn with_page(test: impl FnOnce(&mut v8::PinScope)) {
        with_html(PAGE, test)
    }

    fn with_html(html: &str, test: impl FnOnce(&mut v8::PinScope)) {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        {
            v8::scope!(let scope, isolate);
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::browser_env::install_with_html_checked(scope, html);
            test(scope);
            reset();
        }
        crate::browser_env::clear_interface_records(isolate);
    }

    fn eval(scope: &mut v8::PinScope, code: &str) -> String {
        v8::tc_scope!(let scope, scope);
        let source = v8::String::new(scope, code).unwrap();
        v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .expect("eval")
            .to_rust_string_lossy(scope)
    }

    #[test]
    fn focus_selectors_follow_focus_blur_and_transfer() {
        with_page(|scope| {
            let out = eval(
                scope,
                r#"(() => {
                  const $ = (id) => document.getElementById(id);
                  const log = [];
                  const state = () => [
                    document.querySelector(':focus') === null ? 'none' : document.querySelector(':focus').id,
                    $('btn').matches(':focus'), $('btn').matches(':focus-visible'),
                    document.body.matches(':focus-within'), $('wrap').matches(':focus-within'),
                    $('other').matches(':focus-within'),
                  ].join();
                  log.push(state());
                  $('btn').focus();
                  log.push(state());
                  log.push(String($('wrap').matches(':is(div:focus-within)')));
                  log.push(String($('btn').closest(':focus') === $('btn')));
                  log.push(String(document.querySelectorAll('input:not(:focus)').length));
                  $('inp').focus();
                  log.push(state());
                  $('inp').blur();
                  log.push(state());
                  return log.join('|');
                })()"#,
            );
            let parts: Vec<&str> = out.split('|').collect();
            assert_eq!(parts[0], "none,false,false,false,false,false");
            assert_eq!(parts[1], "btn,true,true,true,true,false");
            assert_eq!(&parts[2..5], ["true", "true", "2"]);
            assert_eq!(parts[5], "inp,false,false,true,true,false");
            assert_eq!(parts[6], "none,false,false,false,false,false");
        });
    }

    #[test]
    fn focus_changes_bump_the_style_state_epoch() {
        with_page(|scope| {
            let start = super::super::host_style_revisions().1;
            eval(scope, "document.getElementById('btn').focus()");
            let focused = super::super::host_style_revisions().1;
            assert_ne!(start, focused, "focus() must bump STYLE_STATE_EPOCH");
            eval(scope, "document.getElementById('inp').focus()");
            let moved = super::super::host_style_revisions().1;
            assert_ne!(focused, moved, "moving focus must bump STYLE_STATE_EPOCH");
            eval(scope, "document.getElementById('inp').blur()");
            let blurred = super::super::host_style_revisions().1;
            assert_ne!(moved, blurred, "blur() must bump STYLE_STATE_EPOCH");
            eval(scope, "document.getElementById('inp').blur()");
            assert_eq!(
                blurred,
                super::super::host_style_revisions().1,
                "a blur that changes nothing leaves the epoch alone"
            );
        });
    }

    /// Dispatch a trusted (host) event built by `init` onto `#id`, as an embedder does for input.
    fn host_event(scope: &mut v8::PinScope, init: &str, id: &str) {
        let source = v8::String::new(scope, init).unwrap();
        let event = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
            .expect("event");
        let source = v8::String::new(scope, &format!("document.getElementById('{id}')")).unwrap();
        let target = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
            .expect("target");
        mark_event_trusted(scope, event, None);
        dispatch_host_event(scope, event, target);
    }

    fn press(scope: &mut v8::PinScope, id: &str) {
        host_event(
            scope,
            "new MouseEvent('mousedown', { bubbles: true, cancelable: true })",
            id,
        );
        eval(scope, &format!("document.getElementById('{id}').focus()"));
    }

    fn key(scope: &mut v8::PinScope, key: &str, id: &str) {
        host_event(
            scope,
            &format!(
                "new KeyboardEvent('keydown', {{ key: '{key}', bubbles: true, cancelable: true }})"
            ),
            id,
        );
    }

    fn visible(scope: &mut v8::PinScope, id: &str) -> String {
        eval(
            scope,
            &format!("String(document.getElementById('{id}').matches(':focus-visible'))"),
        )
    }

    fn focused(scope: &mut v8::PinScope, id: &str) -> String {
        eval(
            scope,
            &format!("String(document.getElementById('{id}').matches(':focus'))"),
        )
    }

    #[test]
    fn focus_visible_follows_input_modality() {
        with_page(|scope| {
            // Script focus with no interaction shows the ring.
            eval(scope, "document.getElementById('btn').focus()");
            assert_eq!(visible(scope, "btn"), "true");
            // Focus from a pointer press does not, on a button; it is still :focus.
            press(scope, "go");
            assert_eq!(
                (focused(scope, "go"), visible(scope, "go")),
                ("true".into(), "false".into())
            );
            // Script focus keeps the modality of the focus it replaces.
            eval(scope, "document.getElementById('btn').focus()");
            assert_eq!(visible(scope, "btn"), "false");
            // A text control always shows the ring, even from a pointer press.
            press(scope, "inp");
            assert_eq!(visible(scope, "inp"), "true");
            // A key press brings the ring back on the element that has focus ...
            press(scope, "btn");
            assert_eq!(visible(scope, "btn"), "false");
            key(scope, "a", "btn");
            assert_eq!(visible(scope, "btn"), "true");
            // ... and the next press clears it again.
            press(scope, "go");
            assert_eq!(visible(scope, "go"), "false");
            key(scope, "b", "go");
            assert_eq!(visible(scope, "go"), "true");
            press(scope, "btn");
            assert_eq!(visible(scope, "btn"), "false");
        });
    }

    #[test]
    fn a_canceled_press_and_a_script_dispatched_press_do_not_set_the_modality() {
        with_page(|scope| {
            eval(
                scope,
                "document.getElementById('btn').addEventListener('mousedown', (e) => e.preventDefault())",
            );
            press(scope, "btn");
            assert_eq!(visible(scope, "btn"), "true");
            eval(
                scope,
                "document.getElementById('go').dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));\
                 document.getElementById('go').focus()",
            );
            assert_eq!(visible(scope, "go"), "true");
        });
    }

    #[test]
    fn modality_changes_bump_the_style_state_epoch() {
        with_page(|scope| {
            eval(scope, "document.getElementById('go').focus()");
            let before = super::super::host_style_revisions().1;
            key(scope, "a", "go");
            assert_ne!(before, super::super::host_style_revisions().1);
            let before = super::super::host_style_revisions().1;
            key(scope, "a", "go");
            assert_eq!(before, super::super::host_style_revisions().1);
        });
    }

    const SHADOW: &str = "<!doctype html><body><main id='main'><div id='host'>\
        <button id='slotted'>light</button></div></main></body>";
    const SHADOW_SETUP: &str = "var host = document.getElementById('host'); \
        var shadow = host.attachShadow({ mode: 'open' }); \
        shadow.innerHTML = '<section id=sec><slot id=slot></slot><button id=inner>shadow</button></section>'; \
        var slotted = document.getElementById('slotted'); var inner = shadow.getElementById('inner'); ";

    #[test]
    fn focus_inside_a_shadow_tree_reaches_the_host_and_the_flat_tree() {
        with_html(SHADOW, |scope| {
            let read = |scope: &mut v8::PinScope, code: &str| eval(scope, code);
            eval(scope, &format!("{SHADOW_SETUP} inner.focus()"));
            let state = "[document.querySelector(':focus') === host, host.matches(':focus'), host.matches(':focus-within'), \
                document.getElementById('main').matches(':focus'), document.getElementById('main').matches(':focus-within'), \
                document.body.matches(':focus-within'), shadow.querySelector(':focus') === inner, \
                shadow.querySelector('#sec:focus-within') !== null, shadow.querySelector('#slot:focus-within') !== null, \
                inner.matches(':focus-visible'), host.matches(':focus-visible')].join()";
            assert_eq!(
                read(scope, state),
                "true,true,true,false,true,true,true,true,false,true,false"
            );
            eval(scope, "document.getElementById('slotted').focus()");
            let state = "[host.matches(':focus'), host.matches(':focus-within'), slotted.matches(':focus'), \
                shadow.querySelector('#slot').matches(':focus-within'), shadow.querySelector('#slot').matches(':focus'), \
                shadow.querySelector('#sec').matches(':focus-within'), inner.matches(':focus-within')].join()";
            assert_eq!(read(scope, state), "false,true,true,true,false,true,false");
        });
    }

    #[test]
    fn a_focused_frame_owner_matches_in_the_parent() {
        with_html(
            "<!doctype html><body><div id='box'><iframe id='f'></iframe></div></body>",
            |scope| {
                eval(scope, "document.getElementById('f').focus()");
                let state = "[f.matches(':focus'), f.matches(':focus-within'), box.matches(':focus-within'), \
                    document.body.matches(':focus-within')].join()";
                let code = format!("(() => {{ const f = document.getElementById('f'), box = document.getElementById('box'); return {state}; }})()");
                assert_eq!(eval(scope, &code), "true,true,true,true");
            },
        );
    }

    #[test]
    fn textareas_and_editing_hosts_show_the_ring_after_a_press() {
        with_html(
            "<!doctype html><body><button id='b'></button><textarea id='t'></textarea>\
             <div id='e' contenteditable='true' tabindex='0'></div><div id='p' tabindex='0'></div></body>",
            |scope| {
                press(scope, "b");
                assert_eq!(visible(scope, "b"), "false");
                for id in ["t", "e"] {
                    press(scope, id);
                    assert_eq!(visible(scope, id), "true", "{id}");
                }
                press(scope, "p");
                assert_eq!(visible(scope, "p"), "false");
            },
        );
    }

    fn key_with(scope: &mut v8::PinScope, init: &str, id: &str) {
        host_event(
            scope,
            &format!("new KeyboardEvent('keydown', {{ {init}, bubbles: true, cancelable: true }})"),
            id,
        );
    }

    #[test]
    fn held_ctrl_alt_or_meta_keeps_pointer_modality_but_shift_does_not() {
        with_page(|scope| {
            press(scope, "btn");
            for init in [
                "key: 'Control', ctrlKey: true",
                "key: 'c', ctrlKey: true",
                "key: 'Alt', altKey: true",
                "key: 'a', altKey: true",
                "key: 'Meta', metaKey: true",
                "key: 'a', metaKey: true",
            ] {
                key_with(scope, init, "btn");
                assert_eq!(visible(scope, "btn"), "false", "{init}");
            }
            // Chromium only excludes Ctrl, Alt and Meta: a Shift press shows the ring.
            key_with(scope, "key: 'Shift', shiftKey: true", "btn");
            assert_eq!(visible(scope, "btn"), "true");
        });
    }

    #[test]
    fn modality_ignores_page_patched_event_getters() {
        with_page(|scope| {
            eval(
                scope,
                "for (const name of ['key', 'ctrlKey', 'altKey', 'metaKey', 'shiftKey']) \
                   Object.defineProperty(KeyboardEvent.prototype, name, { get() { throw new Error(name); }, configurable: true });",
            );
            press(scope, "btn");
            assert_eq!(visible(scope, "btn"), "false");
            key_with(scope, "key: 'Control', ctrlKey: true", "btn");
            assert_eq!(visible(scope, "btn"), "false");
            key_with(scope, "key: 'a'", "btn");
            assert_eq!(visible(scope, "btn"), "true");
        });
    }

    #[test]
    fn always_visible_input_types_follow_chromium() {
        let types = [
            ("text", true),
            ("search", true),
            ("url", true),
            ("tel", true),
            ("email", true),
            ("password", true),
            ("number", true),
            ("unknown", true),
            ("checkbox", false),
            ("radio", false),
            ("submit", false),
            ("reset", false),
            ("button", false),
            ("image", false),
            ("range", false),
            ("color", false),
            ("file", false),
            ("date", false),
            ("time", false),
            ("week", false),
            ("month", false),
            ("datetime-local", false),
        ];
        let inputs: String = types
            .iter()
            .map(|(kind, _)| format!("<input id='i-{kind}' type='{kind}'>"))
            .collect();
        with_html(
            &format!("<!doctype html><body><button id='b'></button>{inputs}</body>"),
            |scope| {
                for (kind, expected) in types {
                    press(scope, "b");
                    press(scope, &format!("i-{kind}"));
                    assert_eq!(
                        visible(scope, &format!("i-{kind}")),
                        expected.to_string(),
                        "{kind}"
                    );
                }
            },
        );
    }

    #[test]
    fn a_shadow_host_never_matches_focus_visible_but_its_inner_element_does() {
        with_html(SHADOW, |scope| {
            eval(
                scope,
                "var host = document.getElementById('host'); \
                 var shadow = host.attachShadow({ mode: 'closed', delegatesFocus: true }); \
                 shadow.innerHTML = '<button id=inner>x</button>'; \
                 shadow.getElementById('inner').focus();",
            );
            assert_eq!(
                eval(
                    scope,
                    "[host.matches(':focus'), host.matches(':focus-visible'), host.matches(':focus-within'), \
                     shadow.querySelector('#inner:focus-visible') !== null].join()"
                ),
                "true,false,true,true"
            );
        });
    }

    #[test]
    fn a_realm_switch_or_install_never_leaves_a_stale_focus_state() {
        with_page(|scope| {
            eval(scope, "document.getElementById('btn').focus()");
            let focused = super::super::host_style_revisions().1;
            let saved = super::super::take_dom();
            let parked = super::super::host_style_revisions().1;
            assert_ne!(
                focused, parked,
                "parking the realm drops its active element"
            );
            super::super::put_dom(saved);
            let restored = super::super::host_style_revisions().1;
            assert_ne!(parked, restored, "restoring the realm brings it back");
            assert_eq!(focused_of(scope), "true");
        });
    }

    fn focused_of(scope: &mut v8::PinScope) -> String {
        focused(scope, "btn")
    }

    #[test]
    fn modality_travels_with_its_document() {
        with_page(|scope| {
            press(scope, "btn");
            assert_eq!(visible(scope, "btn"), "false");
            let saved = super::super::take_dom();
            super::super::put_dom(saved);
            assert_eq!(visible(scope, "btn"), "false");
        });
    }
}

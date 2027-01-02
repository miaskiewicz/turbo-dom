//! Selection API natives. Trusted `selectionchange`/`select` dispatch and task scheduling,
//! browsing-context and focus facts, live tracking of the frame selection's anchor/focus
//! (Blink `SelectionEditor` rules, see range_live.rs) and a layout-free visible-text model.
//!
//! The model stands in for LayoutNG's inline text content: per inline formatting context it
//! applies CSS white-space collapsing, block/inline flow, `<br>`/preserved newlines, atomic
//! replaced elements and display/visibility, then exposes each caret slot's canonical DOM
//! position (Blink's most-backward visually equivalent candidate). It drives caret movement,
//! visible-selection canonicalization and Selection.toString's TextIterator plain text.
//! Geometric line wrapping is not modelled: a line is a whole inline formatting context.
use super::*;
use std::collections::HashSet;

struct Hooks {
    focus: v8::Weak<v8::Function>,
    textarea: v8::Weak<v8::Function>,
    input_type: v8::Weak<v8::Function>,
    removed: v8::Weak<v8::Function>,
    keyboard: v8::Weak<v8::Function>,
}
const HOOKS_NAME: &str = concat!(module_path!(), "::Hooks");
pub(super) const SLOTS: &[context_rehydrate::Entry] = &[context_rehydrate::Entry {
    name: HOOKS_NAME,
    set: |scope, context, value| {
        let Some(mut hooks) = context_rehydrate::functions_of(scope, value) else {
            return false;
        };
        let (Some(keyboard), Some(removed), Some(input_type), Some(textarea), Some(focus)) = (
            hooks.pop(),
            hooks.pop(),
            hooks.pop(),
            hooks.pop(),
            hooks.pop(),
        ) else {
            return false;
        };
        context.set_slot(std::rc::Rc::new(Hooks {
            focus,
            textarea,
            input_type,
            removed,
            keyboard,
        }));
        true
    },
    get: |scope, context| {
        let Some(hooks) = context.get_slot::<Hooks>() else {
            return Vec::new();
        };
        context_rehydrate::locals(
            scope,
            &[
                &hooks.focus,
                &hooks.textarea,
                &hooks.input_type,
                &hooks.removed,
                &hooks.keyboard,
            ],
        )
    },
}];

thread_local! {
    /// (DOM id, control) pairs with live value ranges (OpaqueRange) awaiting removal.
    static WATCHED: RefCell<HashSet<(u64, Handle)>> = RefCell::new(HashSet::new());
}

pub(super) fn clear() {
    // Teardown can run while thread-locals are being destroyed.
    let _ = WATCHED.try_with(|set| set.borrow_mut().clear());
}

/// `node` is about to leave its parent: disconnect value ranges of watched controls inside.
pub(super) fn removing(scope: &mut v8::PinScope, node: Handle) {
    let Ok(dom) = DOM_ID.try_with(|id| id.get()) else {
        return;
    };
    let watched: Vec<Handle> = WATCHED
        .try_with(|set| {
            set.borrow()
                .iter()
                .filter(|(id, _)| *id == dom)
                .map(|(_, handle)| *handle)
                .collect()
        })
        .unwrap_or_default();
    if watched.is_empty() {
        return;
    }
    let inside: Vec<Handle> = with_tree(|tree| {
        watched
            .into_iter()
            .filter(|&control| {
                let mut current = Some(control);
                while let Some(handle) = current {
                    if handle == node {
                        return true;
                    }
                    current = tree.parent(handle).or_else(|| tree.shadow_host(handle));
                }
                false
            })
            .collect()
    })
    .unwrap_or_default();
    if inside.is_empty() {
        return;
    }
    let Some(hooks) = scope.get_current_context().get_slot::<Hooks>() else {
        return;
    };
    for control in inside {
        let _ = WATCHED.try_with(|set| set.borrow_mut().remove(&(dom, control)));
        let Some(hook) = hooks.removed.to_local(scope) else {
            return;
        };
        let element = wrap(scope, control);
        let receiver = v8::undefined(scope);
        hook.call(scope, receiver.into(), &[element.into()]);
    }
}

/// An input's `type` attribute changed: its inner editor and cached selection are rebuilt.
pub(super) fn type_changed(scope: &mut v8::PinScope, element: v8::Local<v8::Object>) {
    let Some(hooks) = scope.get_current_context().get_slot::<Hooks>() else {
        return;
    };
    let Some(hook) = hooks.input_type.to_local(scope) else {
        return;
    };
    let receiver = v8::undefined(scope);
    hook.call(scope, receiver.into(), &[element.into()]);
}

/// A non-dirty textarea's children are about to change: its selection clamps to the new
/// default value (`reset`: every child is replaced, so it first clamps to zero).
pub(super) fn textarea_children(scope: &mut v8::PinScope, parent: Handle, reset: bool) {
    let textarea = with_tree(|tree| {
        tree.node_type_id(parent) == 1
            && tree.namespace_id(parent) == 0
            && tree.local_name(parent) == Some("textarea")
    })
    .unwrap_or(false);
    if !textarea {
        return;
    }
    let Some(hooks) = scope.get_current_context().get_slot::<Hooks>() else {
        return;
    };
    let Some(hook) = hooks.textarea.to_local(scope) else {
        return;
    };
    let element = wrap(scope, parent);
    let reset = v8::Boolean::new(scope, reset);
    let receiver = v8::undefined(scope);
    hook.call(scope, receiver.into(), &[element.into(), reset.into()]);
}

/// Blink focusability for script focus of a form control: connected, enabled, rendered.
fn focusable(scope: &mut v8::PinScope, node: Handle) -> bool {
    let policy = css_policy::cascade_policy(scope);
    with_tree(|tree| {
        if !is_connected(tree, node) {
            return false;
        }
        let disabled = |element: Handle| {
            tree.namespace_id(element) == 0
                && matches!(
                    html_text::tag(tree, element),
                    "input" | "textarea" | "select" | "button" | "fieldset"
                )
                && tree.has_attribute(element, "disabled")
        };
        if disabled(node) {
            return false;
        }
        let mut current = tree.parent(node);
        let mut child = node;
        while let Some(ancestor) = current {
            if tree.node_type_id(ancestor) == 1
                && html_text::tag(tree, ancestor) == "fieldset"
                && disabled(ancestor)
            {
                let first_legend = tree.children(ancestor).into_iter().find(|&candidate| {
                    tree.node_type_id(candidate) == 1 && html_text::tag(tree, candidate) == "legend"
                });
                if first_legend != Some(child) {
                    return false;
                }
            }
            child = ancestor;
            current = tree.parent(ancestor).or_else(|| tree.shadow_host(ancestor));
        }
        let mut element = Some(node);
        while let Some(handle) = element {
            if tree.node_type_id(handle) == 1 {
                let style = turbo_dom_parser::rtdom::cascade::computed_style_with_policy(
                    tree, handle, &policy,
                );
                if display_of(tree, handle, &style) == "none" {
                    return false;
                }
            }
            element = tree.parent(handle).or_else(|| tree.shadow_host(handle));
        }
        true
    })
    .unwrap_or(false)
}

/// Run the selection focus steps (text-control selection restore) after `element` gained focus.
pub(super) fn focused(scope: &mut v8::PinScope, element: v8::Local<v8::Object>) {
    let current = scope.get_current_context();
    let hooks = current.get_slot::<Hooks>().or_else(|| {
        element
            .get_creation_context(scope)
            .and_then(|context| context.get_slot::<Hooks>())
    });
    let Some(hooks) = hooks else {
        return;
    };
    let Some(hook) = hooks.focus.to_local(scope) else {
        return;
    };
    let receiver = v8::undefined(scope);
    hook.call(scope, receiver.into(), &[element.into()]);
}

/// A caret-movement key whose uncanceled default action an embedder's key driver applies to the
/// focused text control through [`keyboard_control_selection`] (Surf owns key identity and
/// dispatch; this is only the default action of an already-admitted key event).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretKey {
    /// Move the caret one grapheme left, or collapse a range to its start (extend: shrink/grow left).
    ArrowLeft,
    /// Move the caret one grapheme right, or collapse a range to its end (extend: grow/shrink right).
    ArrowRight,
    /// Move to the start of the line (the value start for an `<input>`, the current rendered line
    /// for a `<textarea>` via the live caret-line geometry seam, else the nearest newline).
    Home,
    /// Move to the end of the line (the value end for an `<input>`, the current rendered line for a
    /// `<textarea>` via the live caret-line geometry seam, else the nearest newline).
    End,
    /// Move (or extend) one rendered line up, keeping the caret's preferred horizontal position
    /// across repeated vertical presses (Blink's sticky x). Needs the live caret-line geometry seam.
    ArrowUp,
    /// Move (or extend) one rendered line down, keeping the caret's preferred horizontal position
    /// across repeated vertical presses (Blink's sticky x). Needs the live caret-line geometry seam.
    ArrowDown,
}

impl CaretKey {
    fn name(self) -> &'static str {
        match self {
            CaretKey::ArrowLeft => "ArrowLeft",
            CaretKey::ArrowRight => "ArrowRight",
            CaretKey::Home => "Home",
            CaretKey::End => "End",
            CaretKey::ArrowUp => "ArrowUp",
            CaretKey::ArrowDown => "ArrowDown",
        }
    }
}

/// What a trusted [`keyboard_control_selection`] call did to the addressed control's selection,
/// with no guest-controlled payload exposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardSelectionOutcome {
    /// The addressed control was not the connected, focused, selection-supporting text control of
    /// its document's active browsing context (stale, foreign, unfocused, or an unsupported
    /// `<input>` type), or the frame selection was not inside it. Nothing was changed.
    Rejected,
    /// The control was addressable but the key resolved to an in-bounds no-op (e.g. `ArrowLeft`
    /// at offset 0, or `Home` already at a line start). The selection was left unchanged and no
    /// event was queued.
    Unchanged,
    /// The caret or selection moved. A `selectionchange` (and a `select`) event was queued at the
    /// control, direction was tracked like Blink's `SelectionModifier`, and value ranges (which
    /// follow value edits, not caret moves) were left intact.
    Moved,
    /// A vertical caret move (`ArrowUp` / `ArrowDown`) on an addressable control had no resolvable
    /// rendered-line geometry — no live caret-line geometry seam is installed, or the seam does not
    /// own this control. Nothing was changed; the selection is left intact and no caret is invented.
    /// (Horizontal moves and Home/End never report this: Home/End degrade to the newline model.)
    UnsupportedGeometry,
}

/// Apply the uncanceled keyboard default action of `key` (with `extend` for a Shift-held key) to
/// the addressed focused text control `control`, in its own physical document. The embedder's key
/// driver (turbo-surf) owns key identity and dispatch and calls this only after an admitted,
/// uncanceled key event; this performs only the canonical caret/selection default over the
/// control's cached selection, reusing the shared `SelectionModifier` so direction, grapheme
/// stepping and line boundaries follow Blink and the measured `selectionchange`/`select` events
/// are queued.
///
/// A stale, foreign, unfocused or unsupported control leaves all selection state unchanged
/// ([`KeyboardSelectionOutcome::Rejected`]); see [`KeyboardSelectionOutcome`] for the three-way
/// result. This never consults guest-callable trusted input and never duplicates the canonical
/// control-selection store in selection.js.
pub fn keyboard_control_selection(
    scope: &mut v8::PinScope,
    control: v8::Local<v8::Object>,
    key: CaretKey,
    extend: bool,
) -> KeyboardSelectionOutcome {
    let _dom = DomScope::for_object(scope, control);
    let id = DOM_ID.with(std::cell::Cell::get);
    let Some(context) = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|context| context.to_local(scope))
    }) else {
        return KeyboardSelectionOutcome::Rejected;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let Some(function) = context
        .get_slot::<Hooks>()
        .and_then(|hooks| hooks.keyboard.to_local(scope))
    else {
        return KeyboardSelectionOutcome::Rejected;
    };
    // invariant: engine-built key name, far below V8's string length limit
    let name = v8::String::new(scope, key.name()).unwrap();
    let extend = v8::Boolean::new(scope, extend);
    let receiver = v8::undefined(scope).into();
    // keyboardControl returns 0 rejected / 1 moved / 2 unchanged / 3 unsupported geometry; a thrown
    // or missing value is treated as a rejection that changed nothing.
    match function
        .call(
            scope,
            receiver,
            &[control.into(), name.into(), extend.into()],
        )
        .and_then(|value| value.integer_value(scope))
    {
        Some(1) => KeyboardSelectionOutcome::Moved,
        Some(2) => KeyboardSelectionOutcome::Unchanged,
        Some(3) => KeyboardSelectionOutcome::UnsupportedGeometry,
        _ => KeyboardSelectionOutcome::Rejected,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Block-level box: separate inline formatting context, newline in TextIterator.
    Block { body: bool, extra: bool },
    /// Table rows emit newlines and separate cells' contexts.
    Row,
    /// Tables: positions next to them stay outside (they are caret candidates).
    Table,
    /// Table cells are tab-delimited.
    Cell,
    /// Atomic inline-level boxes (inline-block, table sections) separate contexts silently.
    Silent,
}

#[derive(Clone, Copy)]
enum Piece {
    /// A rendered UTF-16 unit of a text node (collapsed white space is a single space).
    Text {
        node: Handle,
        offset: usize,
        unit: u16,
        collapsible: bool,
        /// Further units of a case mapping that lengthens the text (0 = none): `ß` uppercases
        /// to `SS`. Only the plain text (toString) carries them; caret slots stay per unit.
        more: [u16; 2],
    },
    /// A replaced element (U+FFFC in text content).
    Atomic { node: Handle },
    /// A `<br>` (newline in text content).
    Break { node: Handle, visible: bool },
}

#[derive(Clone, Copy)]
enum Event {
    Start(Handle, Kind),
    End(Kind),
    Piece(Piece),
    Marker(usize),
    /// The caret position just before (false) or after (true) a table: its own segment.
    Edge(Handle, bool),
}

struct Flow<'t> {
    tree: &'t Tree,
    policy: &'t turbo_dom_parser::rtdom::cascade::StylePolicy,
    events: Vec<Event>,
    queries: Vec<(Handle, usize)>,
    /// Text-content state of the current inline formatting context.
    line_start: bool,
    space: bool,
    /// The last rendered source unit (capitalize's word boundaries).
    previous: u16,
    /// Hosts whose slot assignments were collected, and the light nodes assigned to slots.
    assigned: HashSet<Handle>,
    slots: HashSet<Handle>,
}

fn style(flow: &Flow, node: Handle) -> HashMap<String, String> {
    // rtdom's computed_style_with_policy returns a shared Rc<HashMap> (turbo-dom R1); this
    // cold selection helper wants an owned map, so clone the inner map.
    (*turbo_dom_parser::rtdom::cascade::computed_style_with_policy(flow.tree, node, flow.policy))
        .clone()
}

fn display_of(tree: &Tree, node: Handle, style: &HashMap<String, String>) -> String {
    if let Some(value) = style.get("display") {
        return value.clone();
    }
    match html_text::tag(tree, node) {
        "html" | "body" | "address" | "center" | "dir" | "menu" | "hgroup" | "search"
        | "listing" | "plaintext" | "xmp" => "block".into(),
        "thead" | "tbody" | "tfoot" => "table-row-group".into(),
        _ => html_text::display(tree, node, style),
    }
}

/// A text-transform applied to one UTF-16 unit: the first unit of the mapping and up to two
/// more (a mapping can change the length: `ß` -> `SS`, `ŉ` -> `ʼN`). `word_start` says
/// whether `capitalize` uppercases this unit.
fn transformed(unit: u16, transform: Option<&str>, word_start: bool) -> (u16, [u16; 2]) {
    let Some(character) = char::from_u32(u32::from(unit)) else {
        return (unit, [0; 2]);
    };
    let mapped: Vec<char> = match transform {
        Some("uppercase") => character.to_uppercase().collect(),
        Some("lowercase") => character.to_lowercase().collect(),
        Some("capitalize") if word_start => character.to_uppercase().collect(),
        _ => return (unit, [0; 2]),
    };
    let mut units = mapped.iter().flat_map(|c| {
        let mut buffer = [0u16; 2];
        c.encode_utf16(&mut buffer).to_vec()
    });
    let first = units.next().unwrap_or(unit);
    (
        first,
        [units.next().unwrap_or(0), units.next().unwrap_or(0)],
    )
}

/// Units inside a word for `capitalize` (letters, digits and apostrophes).
fn word_unit(unit: u16) -> bool {
    char::from_u32(u32::from(unit))
        .is_some_and(|c| c.is_alphanumeric() || c == '\'' || c == '\u{2019}')
}

fn atomic(tree: &Tree, node: Handle) -> bool {
    tree.namespace_id(node) == 0
        && matches!(
            html_text::tag(tree, node),
            "img"
                | "input"
                | "textarea"
                | "select"
                | "button"
                | "video"
                | "audio"
                | "canvas"
                | "iframe"
                | "object"
                | "embed"
                | "meter"
                | "progress"
        )
        || html_text::tag(tree, node) == "svg"
}

impl Flow<'_> {
    fn markers(&mut self, container: Handle, offset: usize) {
        for index in 0..self.queries.len() {
            if self.queries[index] == (container, offset) {
                self.events.push(Event::Marker(index));
            }
        }
    }
    /// Trailing collapsible spaces at the end of a line are not rendered.
    fn end_line(&mut self) {
        let mut index = self.events.len();
        while index > 0 {
            match self.events[index - 1] {
                Event::Marker(_) => index -= 1,
                Event::Piece(Piece::Text {
                    collapsible: true,
                    unit: 32,
                    ..
                }) => {
                    self.events.remove(index - 1);
                    index -= 1;
                }
                _ => break,
            }
        }
        self.line_start = true;
        self.space = false;
    }
    fn piece(&mut self, piece: Piece) {
        self.events.push(Event::Piece(piece));
    }
    /// DOM-tree iteration within one tree scope (Blink's PositionIterator never enters shadow
    /// roots): a shadow host renders only its slotted light children; a slot renders its
    /// fallback children only when nothing is assigned to it.
    fn children(&mut self, node: Handle, visible: bool) {
        let tree = self.tree;
        let kids = tree.children(node);
        let host = tree.shadow_root(node).is_some();
        let fallback_hidden = tree.local_name(node) == Some("slot")
            && tree.shadow_root_of(node).is_some()
            && !tree.assigned_nodes(node).is_empty();
        for (index, child) in kids.iter().enumerate() {
            self.markers(node, index);
            let rendered = visible && !fallback_hidden && (!host || self.slotted(node, *child));
            self.walk(*child, rendered);
        }
        self.markers(node, kids.len());
    }
    fn slotted(&mut self, host: Handle, child: Handle) -> bool {
        let tree = self.tree;
        if !self.assigned.contains(&host) {
            self.assigned.insert(host);
            if let Some(root) = tree.shadow_root(host) {
                for slot in tree.descendants(root) {
                    if tree.local_name(slot) == Some("slot") {
                        self.slots.extend(tree.assigned_nodes(slot));
                        // A default slot also takes the host's text children (turbo-dom#144).
                        if tree.get_attribute(slot, "name").unwrap_or("").is_empty() {
                            self.slots.extend(
                                tree.children(host)
                                    .into_iter()
                                    .filter(|&node| tree.node_type_id(node) == 3),
                            );
                        }
                    }
                }
            }
        }
        self.slots.contains(&child)
    }
    fn walk(&mut self, node: Handle, visible: bool) {
        let tree = self.tree;
        match tree.node_type_id(node) {
            3 | 4 => self.text(node, visible),
            1 => self.element(node, visible),
            9 | 11 => self.children(node, visible),
            _ => {}
        }
    }
    fn text(&mut self, node: Handle, visible: bool) {
        let tree = self.tree;
        let units = tree.node_value_utf16(node).unwrap_or_default();
        let owner = tree.parent(node);
        let (shown, mode) = match owner.filter(|_| visible) {
            Some(owner) if tree.node_type_id(owner) == 1 => {
                let style = style(self, owner);
                let hidden = matches!(
                    style.get("visibility").map(String::as_str),
                    Some("hidden" | "collapse")
                );
                (!hidden, html_text::whitespace(tree, owner, &style))
            }
            Some(_) => (true, "normal".to_string()),
            None => (false, String::new()),
        };
        let transform = owner
            .filter(|&owner| visible && tree.node_type_id(owner) == 1)
            .and_then(|owner| style(self, owner).get("text-transform").cloned());
        let preserve_spaces = matches!(mode.as_str(), "pre" | "pre-wrap" | "break-spaces");
        let preserve_lines = preserve_spaces || mode == "pre-line";
        for (offset, &unit) in units.iter().enumerate() {
            self.markers(node, offset);
            if !shown {
                continue;
            }
            self.emit_text_unit(
                node,
                offset,
                unit,
                transform.as_deref(),
                preserve_spaces,
                preserve_lines,
            );
        }
        self.markers(node, units.len());
    }

    /// Emit one text unit for `text()` with its whitespace- and transform-driven variations.
    fn emit_text_unit(
        &mut self,
        node: Handle,
        offset: usize,
        unit: u16,
        transform: Option<&str>,
        preserve_spaces: bool,
        preserve_lines: bool,
    ) {
        if unit == 10 && preserve_lines {
            if !preserve_spaces {
                self.end_line();
            }
            self.piece(Piece::Text {
                node,
                offset,
                unit,
                collapsible: false,
                more: [0; 2],
            });
            self.line_start = true;
            self.space = false;
        } else if !preserve_spaces && matches!(unit, 9 | 10 | 12 | 13 | 32) {
            if !self.line_start && !self.space {
                self.piece(Piece::Text {
                    node,
                    offset,
                    unit: 32,
                    collapsible: true,
                    more: [0; 2],
                });
                self.space = true;
            }
        } else {
            let word_start = self.line_start || self.space || !word_unit(self.previous);
            let (shown_unit, more) = transformed(unit, transform, word_start);
            self.piece(Piece::Text {
                node,
                offset,
                unit: shown_unit,
                collapsible: false,
                more,
            });
            self.previous = unit;
            self.line_start = false;
            self.space = false;
        }
    }
    fn element(&mut self, node: Handle, visible: bool) {
        let tree = self.tree;
        if !visible {
            return self.children(node, false);
        }
        let style = style(self, node);
        let display = display_of(tree, node, &style);
        if display == "none" || html_text::closed_details_child(tree, node) {
            return self.children(node, false);
        }
        let name = html_text::tag(tree, node);
        if tree.namespace_id(node) == 0 && name == "br" {
            // A `visibility: hidden` <br> still breaks the line (Chrome 156, turbo-dom#145).
            self.end_line();
            self.piece(Piece::Break {
                node,
                visible: style
                    .get("visibility")
                    .is_none_or(|value| value == "visible"),
            });
            self.line_start = true;
            return self.children(node, false);
        }
        if atomic(tree, node) {
            self.piece(Piece::Atomic { node });
            self.line_start = false;
            self.space = false;
            return self.children(node, false);
        }
        let kind = element_kind(tree, node, &name, &display, &style);
        if let Some(kind) = kind {
            self.emit_block(node, kind);
        } else {
            self.children(node, true);
        }
    }

    /// Emit the block-boundary / table-edge events for an element whose box boundary matters.
    fn emit_block(&mut self, node: Handle, kind: Kind) {
        self.end_line();
        if kind == Kind::Table {
            self.events.push(Event::Edge(node, false));
        }
        self.events.push(Event::Start(node, kind));
        self.children(node, true);
        self.end_line();
        self.events.push(Event::End(kind));
        if kind == Kind::Table {
            self.events.push(Event::Edge(node, true));
        }
    }
}

/// Classify an element's `display` into a `Kind` (or `None` for an inline / contents / ruby
/// box). A floated / absolutely positioned block collapses to `Silent` so its text is reached
/// but produces no boundary events.
fn element_kind(
    tree: &Tree,
    node: Handle,
    name: &str,
    display: &str,
    style: &std::collections::HashMap<String, String>,
) -> Option<Kind> {
    let kind = match display {
        "inline" | "contents" | "ruby" | "ruby-text" => None,
        "table-cell" => Some(Kind::Cell),
        "table-row" => Some(Kind::Row),
        "table" => Some(Kind::Table),
        "inline-block" | "inline-flex" | "inline-grid" | "inline-table" | "table-row-group"
        | "table-header-group" | "table-footer-group" | "table-column" | "table-column-group" => {
            Some(Kind::Silent)
        }
        _ => Some(Kind::Block {
            body: name == "body",
            extra: tree.namespace_id(node) == 0 && name == "p",
        }),
    };
    let floating = style.get("float").is_some_and(|value| value != "none")
        || style
            .get("position")
            .is_some_and(|value| value == "absolute" || value == "fixed");
    kind.map(|kind| match kind {
        Kind::Block { .. } if floating => Kind::Silent,
        kind => kind,
    })
}

fn flow(
    tree: &Tree,
    policy: &turbo_dom_parser::rtdom::cascade::StylePolicy,
    root: Handle,
    queries: Vec<(Handle, usize)>,
) -> Vec<Event> {
    let mut flow = Flow {
        tree,
        policy,
        events: Vec::new(),
        queries,
        line_start: true,
        space: false,
        previous: 0,
        assigned: HashSet::new(),
        slots: HashSet::new(),
    };
    flow.walk(root, true);
    flow.end_line();
    flow.events
}

/// Segments: maximal piece runs between block boundaries (inline formatting contexts), plus
/// one empty segment per table edge.
struct Segments {
    pieces: Vec<Vec<Piece>>,
    edges: Vec<Option<(Handle, bool)>>,
    /// Per query: (segment, slot) or None when it lies outside every non-empty segment.
    queries: Vec<Option<(usize, usize)>>,
    /// Per query: the next non-empty segment index at or after its position.
    after: Vec<usize>,
}

// A final line break has no caret after it. Its before-caret stays available
// unless the BR is hidden; earlier breaks still emit their genuine newlines.
fn caret_piece_len(pieces: &[Piece]) -> usize {
    pieces.len() - usize::from(pieces.last().is_some_and(|piece| unit_of(piece) == 10))
}

fn has_caret(pieces: &[Piece]) -> bool {
    !pieces.is_empty()
        && (caret_piece_len(pieces) > 0
            || !matches!(pieces.last(), Some(Piece::Break { visible: false, .. })))
}

fn segments(events: &[Event], count: usize) -> Segments {
    let mut pieces: Vec<Vec<Piece>> = vec![Vec::new()];
    let mut edges: Vec<Option<(Handle, bool)>> = vec![None];
    let mut raw = vec![(0usize, 0usize); count];
    for event in events {
        match event {
            Event::Start(..) | Event::End(..) => {
                // invariant: value produced by engine code, never page input
                if !pieces.last().unwrap().is_empty() || edges.last().unwrap().is_some() {
                    pieces.push(Vec::new());
                    edges.push(None);
                }
            }
            Event::Edge(node, after) => {
                // invariant: value produced by engine code, never page input
                if !pieces.last().unwrap().is_empty() || edges.last().unwrap().is_some() {
                    pieces.push(Vec::new());
                    edges.push(None);
                }
                // invariant: value produced by engine code, never page input
                *edges.last_mut().unwrap() = Some((*node, *after));
                pieces.push(Vec::new());
                edges.push(None);
            }
            // invariant: value produced by engine code, never page input
            Event::Piece(piece) => pieces.last_mut().unwrap().push(*piece),
            Event::Marker(index) => {
                // invariant: value produced by engine code, never page input
                raw[*index] = (pieces.len() - 1, pieces.last().unwrap().len());
            }
        }
    }
    while pieces.last().is_some_and(Vec::is_empty) && edges.last().is_some_and(Option::is_none) {
        pieces.pop();
        edges.pop();
    }
    let queries: Vec<Option<(usize, usize)>> = raw
        .iter()
        .map(|&(segment, slot)| {
            (segment < pieces.len()
                && slot <= caret_piece_len(&pieces[segment])
                && (has_caret(&pieces[segment]) || edges[segment].is_some_and(|(_, after)| !after)))
            .then_some((segment, slot))
        })
        .collect();
    let after: Vec<usize> = raw
        .iter()
        .map(|&(segment, slot)| {
            segment
                + usize::from(segment < pieces.len() && slot > caret_piece_len(&pieces[segment]))
        })
        .collect();
    // Empty non-edge segments carry no caret position.
    let mut kept_pieces = Vec::new();
    let mut kept_edges = Vec::new();
    let mut renumber = Vec::with_capacity(pieces.len() + 1);
    for (piece, edge) in pieces.into_iter().zip(edges) {
        renumber.push(kept_pieces.len());
        if has_caret(&piece) || edge.is_some() {
            kept_pieces.push(piece);
            kept_edges.push(edge);
        }
    }
    renumber.push(kept_pieces.len());
    let queries = queries
        .into_iter()
        .map(|query| query.map(|(segment, slot)| (renumber[segment], slot)))
        .collect();
    let after = after
        .into_iter()
        .map(|segment| renumber[segment.min(renumber.len() - 1)])
        .collect();
    Segments {
        pieces: kept_pieces,
        edges: kept_edges,
        queries,
        after,
    }
}

fn index_in_parent(tree: &Tree, node: Handle) -> (Handle, usize) {
    let parent = tree.parent(node).unwrap_or(node);
    let index = tree
        .children(parent)
        .iter()
        .position(|&child| child == node)
        .unwrap_or(0);
    (parent, index)
}

/// Canonical DOM position of `slot` in a segment (Blink's most-backward candidate).
fn slot_position(tree: &Tree, pieces: &[Piece], slot: usize) -> (Handle, usize) {
    let before = slot.checked_sub(1).map(|index| pieces[index]);
    let after = pieces.get(slot).copied();
    match (before, after) {
        (Some(Piece::Text { node, offset, .. }), _) => (node, offset + 1),
        (Some(Piece::Break { .. }), Some(Piece::Text { node, offset, .. })) => (node, offset),
        (Some(Piece::Atomic { node } | Piece::Break { node, .. }), _) => {
            let (parent, index) = index_in_parent(tree, node);
            (parent, index + 1)
        }
        (None, Some(Piece::Text { node, offset, .. })) => (node, offset),
        (None, Some(Piece::Atomic { node } | Piece::Break { node, .. })) => {
            index_in_parent(tree, node)
        }
        (None, None) => (tree.root(), 0),
    }
}

/// The most-forward visually equivalent position of `slot` (before the next piece).
fn slot_forward(tree: &Tree, pieces: &[Piece], slot: usize) -> (Handle, usize) {
    match pieces.get(slot) {
        Some(Piece::Text { node, offset, .. }) if slot > 0 => (*node, *offset),
        Some(Piece::Atomic { node } | Piece::Break { node, .. }) if slot > 0 => {
            index_in_parent(tree, *node)
        }
        _ => slot_position(tree, pieces, slot),
    }
}

fn unit_of(piece: &Piece) -> u16 {
    match piece {
        Piece::Text { unit, .. } => *unit,
        Piece::Atomic { .. } => 0xFFFC,
        Piece::Break { .. } => 10,
    }
}

/// TextIterator plain text between two markers (Selection.toString).
fn plain_text(
    tree: &Tree,
    events: &[Event],
    start: (Handle, usize),
    canonical_start: Option<(usize, usize)>,
) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    // The last emitted character; a replaced element resets it (TextIteratorTextState).
    let mut last: u16 = 0;
    let mut emitted = false;
    let mut text_node = false;
    let mut another = false;
    let mut edge = false;
    let begin = events
        .iter()
        .position(|event| matches!(event, Event::Marker(0)))
        .unwrap_or(events.len());
    let end = events
        .iter()
        .position(|event| matches!(event, Event::Marker(1)))
        .unwrap_or(events.len());
    let descendant = |node: Handle| {
        let mut current = Some(node);
        while let Some(handle) = current {
            if handle == start.0 {
                return true;
            }
            current = tree.parent(handle).or_else(|| tree.shadow_host(handle));
        }
        false
    };
    let cells: HashSet<Handle> = events
        .iter()
        .filter_map(|event| match event {
            Event::Start(node, Kind::Cell) => Some(*node),
            _ => None,
        })
        .collect();
    // A row / table end's newline, held until more content follows.
    let mut row_end = false;
    for event in events.iter().take(end).skip(begin) {
        plain_text_event(
            tree,
            event,
            start,
            canonical_start,
            &cells,
            &descendant,
            &mut out,
            &mut last,
            &mut emitted,
            &mut text_node,
            &mut another,
            &mut edge,
            &mut row_end,
        );
    }
    if another {
        out.push(10);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn plain_text_event(
    tree: &Tree,
    event: &Event,
    start: (Handle, usize),
    canonical_start: Option<(usize, usize)>,
    cells: &HashSet<Handle>,
    descendant: &dyn Fn(Handle) -> bool,
    out: &mut Vec<u16>,
    last: &mut u16,
    emitted: &mut bool,
    text_node: &mut bool,
    another: &mut bool,
    edge: &mut bool,
    row_end: &mut bool,
) {
    if *row_end && matches!(event, Event::Piece(_) | Event::Start(..)) {
        out.push(10);
        *last = 10;
        *row_end = false;
    }
    if *another {
        out.push(10);
        *last = 10;
        *another = false;
    }
    match *event {
        Event::Piece(piece) => {
            plain_text_piece(piece, out, last, text_node);
            *emitted = true;
        }
        Event::Start(node, kind) => plain_text_start(
            tree,
            node,
            kind,
            start,
            canonical_start,
            cells,
            descendant,
            *edge,
            *emitted,
            out,
            last,
        ),
        Event::End(kind) => {
            plain_text_end(kind, *emitted, *text_node, last, out, another, row_end);
        }
        Event::Edge(..) => *edge = true,
        Event::Marker(_) => {}
    }
}

fn plain_text_piece(piece: Piece, out: &mut Vec<u16>, last: &mut u16, text_node: &mut bool) {
    match piece {
        Piece::Atomic { .. } => *last = 0,
        piece => {
            *last = unit_of(&piece);
            out.push(*last);
            if let Piece::Text { more, .. } = piece {
                for unit in more.into_iter().filter(|unit| *unit != 0) {
                    out.push(unit);
                    *last = unit;
                }
            }
            *text_node = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn block_represent(
    kind: Kind,
    node: Handle,
    start: (Handle, usize),
    canonical_start: Option<(usize, usize)>,
    descendant: &dyn Fn(Handle) -> bool,
    edge: bool,
    emitted: bool,
    last: u16,
) -> bool {
    if emitted {
        last != 10
    } else if node == start.0 || !descendant(node) {
        node != start.0
    } else if start.1 == 0 {
        false
    } else if kind == Kind::Row || kind == Kind::Table {
        true
    } else {
        canonical_start.is_some() || edge
    }
}

#[allow(clippy::too_many_arguments)]
fn plain_text_start(
    tree: &Tree,
    node: Handle,
    kind: Kind,
    start: (Handle, usize),
    canonical_start: Option<(usize, usize)>,
    cells: &HashSet<Handle>,
    descendant: &dyn Fn(Handle) -> bool,
    edge: bool,
    emitted: bool,
    out: &mut Vec<u16>,
    last: &mut u16,
) {
    match kind {
        Kind::Block { body: false, .. } | Kind::Row | Kind::Table => {
            let represent = block_represent(
                kind,
                node,
                start,
                canonical_start,
                descendant,
                edge,
                emitted,
                *last,
            );
            if represent && (emitted || *last != 10) {
                out.push(10);
                *last = 10;
            }
        }
        Kind::Cell => {
            let mut sibling = tree.previous_sibling(node);
            let mut previous_cell = false;
            while let Some(current) = sibling {
                if cells.contains(&current) {
                    previous_cell = true;
                    break;
                }
                sibling = tree.previous_sibling(current);
            }
            if emitted && previous_cell {
                out.push(9);
                *last = 9;
            }
        }
        _ => {}
    }
}

fn plain_text_end(
    kind: Kind,
    emitted: bool,
    text_node: bool,
    last: &mut u16,
    out: &mut Vec<u16>,
    another: &mut bool,
    row_end: &mut bool,
) {
    if let Kind::Block { body: false, extra } = kind {
        *row_end = false;
        if emitted && text_node {
            if *last != 10 {
                out.push(10);
                *another = extra;
            } else if extra {
                out.push(10);
            }
            *last = 10;
        }
    } else if (kind == Kind::Row || kind == Kind::Table) && emitted && text_node && *last != 10 {
        *row_end = true;
    }
}

fn scope_root(tree: &Tree, node: Handle) -> Handle {
    let mut current = node;
    while let Some(parent) = tree.parent(current) {
        current = parent;
    }
    current
}

fn node_arg(scope: &mut v8::PinScope, value: v8::Local<v8::Value>) -> Option<Handle> {
    let object = v8::Local::<v8::Object>::try_from(value).ok()?;
    handle_of(scope, object)
}

/// `model(root, n0, o0, n1, o1, ...)`: the visible-text segments of `root`'s flat tree and
/// each query position's canonical (segment, slot), as
/// `{texts: [string], slots: [[node, offset, ...]], queries: [[segment, slot] | [-1, next]]}`.
fn model<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
) -> Option<v8::Local<'s, v8::Value>> {
    let root = node_arg(scope, args.get(1))?;
    let mut queries = Vec::new();
    let mut index = 2;
    while index + 1 < args.length() {
        let node = node_arg(scope, args.get(index))?;
        let offset = args.get(index + 1).uint32_value(scope)? as usize;
        queries.push((node, offset));
        index += 2;
    }
    let policy = css_policy::cascade_policy(scope);
    let count = queries.len();
    let (texts, slots, forward, resolved, edges) = with_tree(|tree| {
        let events = flow(tree, &policy, root, queries);
        let segments = segments(&events, count);
        let texts: Vec<Vec<u16>> = segments
            .pieces
            .iter()
            .map(|pieces| {
                pieces
                    .iter()
                    .take(caret_piece_len(pieces))
                    .map(unit_of)
                    .collect()
            })
            .collect();
        let slots: Vec<Vec<(Handle, usize)>> = segments
            .pieces
            .iter()
            .zip(&segments.edges)
            .map(|(pieces, edge)| match edge {
                Some((table, after)) => {
                    let (parent, index) = index_in_parent(tree, *table);
                    vec![(parent, index + usize::from(*after))]
                }
                None => (0..=caret_piece_len(pieces))
                    .map(|slot| slot_position(tree, pieces, slot))
                    .collect(),
            })
            .collect();
        let forward: Vec<Vec<(Handle, usize)>> = segments
            .pieces
            .iter()
            .zip(&segments.edges)
            .map(|(pieces, edge)| match edge {
                Some(_) => Vec::new(),
                None => (0..=caret_piece_len(pieces))
                    .map(|slot| slot_forward(tree, pieces, slot))
                    .collect(),
            })
            .collect();
        let resolved: Vec<(i64, usize)> = (0..count)
            .map(|index| match segments.queries[index] {
                Some((segment, slot)) => (segment as i64, slot),
                None => (-1, segments.after[index]),
            })
            .collect();
        let edges: Vec<u8> = segments
            .edges
            .iter()
            .map(|edge| match edge {
                None => 0,
                Some((_, false)) => 1,
                Some((_, true)) => 2,
            })
            .collect();
        (texts, slots, forward, resolved, edges)
    })?;
    let texts: Vec<v8::Local<v8::Value>> = texts
        .iter()
        .map(|text| unit_string(scope, text).into())
        .collect();
    let mut forward_arrays = Vec::new();
    for (index, segment) in forward.iter().enumerate() {
        let segment = if segment.is_empty() {
            &slots[index]
        } else {
            segment
        };
        let mut flat = Vec::with_capacity(segment.len() * 2);
        for &(node, offset) in segment {
            flat.push(wrap(scope, node).into());
            flat.push(v8::Number::new(scope, offset as f64).into());
        }
        forward_arrays.push(v8::Array::new_with_elements(scope, &flat).into());
    }
    let mut slot_arrays = Vec::new();
    for segment in &slots {
        let mut flat = Vec::with_capacity(segment.len() * 2);
        for &(node, offset) in segment {
            flat.push(wrap(scope, node).into());
            flat.push(v8::Number::new(scope, offset as f64).into());
        }
        slot_arrays.push(v8::Array::new_with_elements(scope, &flat).into());
    }
    let mut query_arrays = Vec::new();
    for &(segment, slot) in &resolved {
        let segment = v8::Number::new(scope, segment as f64);
        let slot = v8::Number::new(scope, slot as f64);
        query_arrays
            .push(v8::Array::new_with_elements(scope, &[segment.into(), slot.into()]).into());
    }
    let result = v8::Object::new(scope);
    let texts = v8::Array::new_with_elements(scope, &texts);
    let slot_arrays = v8::Array::new_with_elements(scope, &slot_arrays);
    let query_arrays = v8::Array::new_with_elements(scope, &query_arrays);
    set_prop(scope, result, "texts", texts.into());
    set_prop(scope, result, "slots", slot_arrays.into());
    let edges: Vec<v8::Local<v8::Value>> = edges
        .iter()
        .map(|&kind| v8::Integer::new(scope, i32::from(kind)).into())
        .collect();
    let edges = v8::Array::new_with_elements(scope, &edges);
    set_prop(scope, result, "edges", edges.into());
    let forward_arrays = v8::Array::new_with_elements(scope, &forward_arrays);
    set_prop(scope, result, "forward", forward_arrays.into());
    set_prop(scope, result, "queries", query_arrays.into());
    Some(result.into())
}

/// `text(document, startNode, startOffset, endNode, endOffset)`: TextIterator plain text of a range.
fn text<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
) -> Option<v8::Local<'s, v8::Value>> {
    let start = (
        node_arg(scope, args.get(2))?,
        args.get(3).uint32_value(scope)? as usize,
    );
    let end = (
        node_arg(scope, args.get(4))?,
        args.get(5).uint32_value(scope)? as usize,
    );
    let policy = css_policy::cascade_policy(scope);
    let units = with_tree(|tree| {
        let root = scope_root(tree, start.0);
        let events = flow(tree, &policy, root, vec![start, end]);
        let segments = segments(&events, 2);
        plain_text(tree, &events, start, segments.queries[0])
    })?;
    Some(unit_string(scope, &units).into())
}

/// The editing host of `node` (nearest contenteditable ancestor chain root) or null.
pub(super) fn editing_host(tree: &Tree, node: Handle) -> Option<Handle> {
    let mut current = Some(if tree.node_type_id(node) == 1 {
        node
    } else {
        tree.parent(node)?
    });
    let mut host = None;
    while let Some(element) = current {
        if tree.node_type_id(element) != 1 {
            break;
        }
        match tree
            .get_attribute(element, "contenteditable")
            .map(|value| value.to_ascii_lowercase())
        {
            Some(value) if value.is_empty() || value == "true" || value == "plaintext-only" => {
                host = Some(element)
            }
            Some(value) if value == "false" => break,
            _ => {}
        }
        current = tree.parent(element);
    }
    host
}

fn dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    if operation == "schedule" {
        if let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(1)) {
            html_popover::schedule(scope, callback);
        }
        return;
    }
    // selection.js (the only caller; it receives the native as an argument, never exposed to
    // guest code) passes a document, a control or a model root for every other operation.
    let target =
        v8::Local::<v8::Object>::try_from(args.get(1)).expect("the selection hook passes a node");
    let _dom = DomScope::for_object(scope, target);
    match operation.as_str() {
        "track" => {
            if let (Ok(record), Ok(notify)) = (
                v8::Local::<v8::Object>::try_from(args.get(2)),
                v8::Local::<v8::Function>::try_from(args.get(3)),
            ) {
                range_live::register_editor(scope, record, notify);
            }
        }
        "dispatch" => {
            if let Ok(event) = v8::Local::<v8::Object>::try_from(args.get(2)) {
                dispatch_host_event(scope, event, target);
            }
        }
        "active" => rv.set_bool(DOM.with(|dom| {
            dom.borrow()
                .as_ref()
                .is_some_and(|dom| dom.browsing_context)
        })),
        "focused" => {
            let active = ACTIVE
                .with(|active| *active.borrow())
                .filter(|&node| with_tree(|tree| is_connected(tree, node)).unwrap_or(false));
            match active {
                Some(active) => rv.set(wrap(scope, active).into()),
                None => rv.set(v8::null(scope).into()),
            }
        }
        "watch" => {
            if let Some(node) = handle_of(scope, target) {
                let dom = DOM_ID.with(|id| id.get());
                WATCHED.with(|set| set.borrow_mut().insert((dom, node)));
            }
        }
        "focusable" => {
            let focusable = handle_of(scope, target).is_some_and(|node| focusable(scope, node));
            rv.set_bool(focusable);
        }
        "host" => {
            let host = handle_of(scope, target)
                .and_then(|node| with_tree(|tree| editing_host(tree, node)).flatten());
            match host {
                Some(host) => rv.set(wrap(scope, host).into()),
                None => rv.set(v8::null(scope).into()),
            }
        }
        "model" => {
            if let Some(value) = model(scope, &args) {
                rv.set(value);
            }
        }
        // The last operation the hook sends: "text".
        operation => {
            debug_assert_eq!(operation, "text");
            if let Some(value) = text(scope, &args) {
                rv.set(value);
            }
        }
    }
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let _ = install_impl(scope, false);
}

/// Check that the initializer returned and retained all live hooks.
/// Only use on a fresh, unpublished context; discard it after failure.
#[allow(dead_code)]
pub(super) fn install_checked(scope: &mut v8::PinScope) -> bool {
    install_impl(scope, true)
}

fn install_impl(scope: &mut v8::PinScope, checked: bool) -> bool {
    if checked {
        scope.get_current_context().remove_slot::<Hooks>();
    }
    let Some((record, static_record)) = range_contents::accessors(scope) else {
        return false;
    };
    let Some(native) = v8::Function::new(scope, ext!(FunctionCallback, dispatch)) else {
        return false;
    };
    let Some(initializer) = super::engine_expression(scope, include_str!("selection.js"))
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return false;
    };
    let receiver = v8::undefined(scope);
    let Some(hooks) = initializer
        .call(
            scope,
            receiver.into(),
            &[native.into(), record.into(), static_record.into()],
        )
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
    else {
        return false;
    };
    install_hooks(scope, hooks, checked)
}

fn install_hooks<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    hooks: v8::Local<'s, v8::Array>,
    checked: bool,
) -> bool {
    let focus = hooks
        .get_index(scope, 0)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
    let textarea = hooks
        .get_index(scope, 2)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
    let input_type = hooks
        .get_index(scope, 3)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
    let removed = hooks
        .get_index(scope, 4)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
    let keyboard = hooks
        .get_index(scope, 5)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
    let sync = hooks
        .get_index(scope, 1)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok());
    let sync_ok = if checked {
        sync.is_some()
    } else {
        sync.is_some_and(|sync| range_contents::set_selection_sync(scope, sync))
    };
    if !sync_ok && checked {
        return false;
    }
    let stored: Vec<v8::Local<v8::Value>> = [focus, textarea, input_type, removed, keyboard]
        .into_iter()
        .flatten()
        .map(Into::into)
        .collect();
    let focus = focus.and_then(|focus| dom_ownership::helper_function(scope, focus));
    let textarea = textarea.and_then(|textarea| dom_ownership::helper_function(scope, textarea));
    let input_type = input_type.and_then(|hook| dom_ownership::helper_function(scope, hook));
    let removed = removed.and_then(|hook| dom_ownership::helper_function(scope, hook));
    let keyboard = keyboard.and_then(|hook| dom_ownership::helper_function(scope, hook));
    if let (Some(focus), Some(textarea), Some(input_type), Some(removed), Some(keyboard)) =
        (focus, textarea, input_type, removed, keyboard)
    {
        let stored = v8::Array::new_with_elements(scope, &stored);
        if checked {
            if context_rehydrate::try_store(scope, HOOKS_NAME, stored.into()).is_none() {
                return false;
            }
            if !sync.is_some_and(|sync| range_contents::set_selection_sync(scope, sync)) {
                return false;
            }
        }
        scope
            .get_current_context()
            .set_slot(std::rc::Rc::new(Hooks {
                focus,
                textarea,
                input_type,
                removed,
                keyboard,
            }));
        if !checked {
            context_rehydrate::store(scope, HOOKS_NAME, stored.into());
        }
        return sync_ok;
    }
    false
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    // Chrome 158.0.8127.88, executable SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
    #[test]
    fn opaque_ranges_disconnect_on_effective_input_type_change() {
        let actual = run_probe(
            r#"(() => {
              const out = [];
              for (const [from, to, method] of [
                ['text', 'search', 'property'], ['text', 'text', 'property'],
                ['text', 'TEXT', 'attribute'], ['text', 'bogus', 'attribute'],
                ['bogus', 'bad', 'attribute'], ['search', '', 'remove'],
                ['text', 'color', 'property'], ['text', 'tel', 'property'],
              ]) {
                const input = document.createElement('input');
                input.type = from; input.value = 'Hello'; document.body.append(input);
                const first = input.createValueRange(1, 4), second = input.createValueRange(2, 3);
                if (method === 'remove') input.removeAttribute('type');
                else if (method === 'attribute') input.setAttribute('type', to);
                else input.type = to;
                out.push([input.type, first.startOffset, first.endOffset, second.startOffset, second.endOffset]);
                input.remove();
              }
              return out;
            })()"#,
            "<!doctype html><body></body>",
        );
        assert_eq!(
            actual,
            serde_json::json!([
                ["search", 0, 0, 0, 0],
                ["text", 1, 4, 2, 3],
                ["text", 1, 4, 2, 3],
                ["text", 1, 4, 2, 3],
                ["text", 1, 4, 2, 3],
                ["text", 0, 0, 0, 0],
                ["color", 0, 0, 0, 0],
                ["tel", 0, 0, 0, 0]
            ])
        );
    }

    #[test]
    fn detached_opaque_range_type_changes_ignore_guest_getter() {
        let actual = run_probe(
            r#"(() => {
              let calls = 0;
              const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'type').set;
              const input = document.createElement('input'); input.value = 'Hello';
              const old = input.createValueRange(1, 4);
              Object.defineProperty(input, 'type', { get() { calls++; throw Error('getter'); }, configurable: true });
              setter.call(input, 'search'); const first = [old.startOffset, old.endOffset];
              setter.call(input, 'text'); const fresh = input.createValueRange(2, 3);
              setter.call(input, 'tel');
              return [first, [old.startOffset, old.endOffset], [fresh.startOffset, fresh.endOffset], calls];
            })()"#,
            "<!doctype html><body></body>",
        );
        assert_eq!(actual, serde_json::json!([[0, 0], [0, 0], [0, 0], 0]));
    }

    #[test]
    fn checked_install_rejects_missing_hook() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>test</body>");
        let source = v8::String::new(scope, "[()=>{},()=>{},()=>{},()=>{},()=>{},null]").unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let hooks = v8::Local::<v8::Array>::try_from(value).unwrap();
        assert!(!install_hooks(scope, hooks, true));
        super::super::reset();
    }

    #[test]
    fn checked_install_rejects_a_frozen_private_store() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>test</body>");
        let store = context_rehydrate::store_object(scope, context).unwrap();
        assert_eq!(
            store.set_integrity_level(scope, v8::IntegrityLevel::Frozen),
            Some(true)
        );
        {
            v8::tc_scope!(let caught, scope);
            assert!(!install_checked(caught));
        }
        assert!(context.get_slot::<Hooks>().is_none());
        super::super::reset();
    }

    /// Run an async probe against the binding with one FIFO timer queue shared by the
    /// private selection/popover scheduler and the probe's own setTimeout; returns its JSON.
    pub(in super::super) fn run_probe(probe: &str, html: &str) -> serde_json::Value {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, html);
        crate::browser_env::run_js_checked(
            scope,
            "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(0));",
        );
        capture_popover_scheduler(scope);
        let source = format!(
            "return Promise.resolve({}).then(JSON.stringify)",
            probe.trim().trim_end_matches(';')
        );
        v8::tc_scope!(let scope, scope);
        let promise = crate::browser_env::run_engine_script(scope, &source)
            .and_then(|value| v8::Local::<v8::Promise>::try_from(value).ok())
            .unwrap_or_else(|| {
                panic!(
                    "probe threw: {:?}",
                    scope
                        .exception()
                        .map(|error| error.to_rust_string_lossy(scope))
                )
            });
        let step = v8::String::new(scope, "__tasks.length&&__tasks.shift()()").unwrap();
        let step = v8::Script::compile(scope, step, None).unwrap();
        for _ in 0..1_000_000 {
            scope.perform_microtask_checkpoint();
            if promise.state() != v8::PromiseState::Pending {
                break;
            }
            if step.run(scope).is_none() {
                panic!(
                    "task threw: {:?}",
                    scope
                        .exception()
                        .map(|error| error.to_rust_string_lossy(scope))
                );
            }
        }
        let value = promise.result(scope).to_rust_string_lossy(scope);
        assert_eq!(promise.state(), v8::PromiseState::Fulfilled, "{value}");
        reset();
        serde_json::from_str(&value).unwrap()
    }

    /// Caret moves that keep a horizontal position read real line-box geometry in Blink. This
    /// binding has no layout, so every caret's x is 0 and vertical moves land at line starts
    /// (KNOWN_GAP; turbo-surf's live layout closes it). Pinned to the deterministic values.
    fn known_gaps() -> Vec<(&'static str, &'static str, serde_json::Value)> {
        let lead = |offset: u64| serde_json::json!(["#  lead ", offset]);
        let dont = |offset: u64| serde_json::json!(["#don't stop-me now 3.14 e.g. foo", offset]);
        let accent = |offset: u64| serde_json::json!(["#a\u{301}b \u{1f44d}\u{1f3fd}c", offset]);
        let hello =
            |offset: u64| serde_json::json!(["#Hello,  big   world. It's  fine! Ok? x", offset]);
        let forward = serde_json::json!([lead(2), dont(0), accent(0), accent(9)]);
        vec![
            (
                "modify",
                "lineMidline",
                serde_json::json!([forward, [lead(2), hello(0), hello(0), hello(0)]]),
            ),
            ("modify", "paragraphMidline", forward),
            (
                "controls",
                "taLineMidline",
                serde_json::json!([
                    ["sc:ta", "select:ta:true:false:true"],
                    [
                        [9, 9, "none"],
                        ["Caret", "BODY", 2, "BODY", 2, 1, true, "none", "\"\""]
                    ]
                ]),
            ),
        ]
    }

    /// The control was captured by running the same probe in a fresh headless Chrome 156
    /// profile through scripts/invokers-chrome-control.mjs; every other case must match.
    #[test]
    fn selection_matches_chrome156_control() {
        use sha2::{Digest, Sha256};
        let probe = include_str!("selection_probe.js");
        let control: serde_json::Value =
            serde_json::from_str(include_str!("selection_chrome156.json")).unwrap();
        assert_eq!(control["browser"], "Chrome/156.0.8078.47");
        assert_eq!(control["v8"], "15.6.75.19");
        assert_eq!(
            control["probeSha256"],
            format!("{:x}", Sha256::digest(probe.as_bytes()))
        );
        let actual = run_probe(
            probe,
            "<!doctype html><html><head></head><body></body></html>",
        );
        let gaps = known_gaps();
        let mut differences = Vec::new();
        for (section, cases) in control["result"].as_object().unwrap() {
            let cases = cases.as_object().unwrap();
            assert_eq!(
                actual[section].as_object().map(|object| object.len()),
                Some(cases.len()),
                "{section} case count"
            );
            for (case, expected) in cases {
                if let Some((_, _, pinned)) =
                    gaps.iter().find(|(s, c, _)| s == section && c == case)
                {
                    assert_ne!(expected, pinned, "{section}.{case} is no longer a gap");
                    assert_eq!(&actual[section][case], pinned, "{section}.{case} gap value");
                    continue;
                }
                if &actual[section][case] != expected {
                    differences.push(format!(
                        "{section}.{case}\n  binding: {}\n  chrome:  {expected}",
                        actual[section][case]
                    ));
                }
            }
        }
        assert!(
            differences.is_empty(),
            "{} differences:\n{}",
            differences.len(),
            differences.join("\n")
        );
    }

    /// Selection and caret movement run on captured natives: guest replacements of DOM,
    /// Range, Event, iterator, regex and Intl primordials are never consulted, and trusted
    /// events still reach listeners registered before tampering. (Text controls read the
    /// binding's form value accessor, which itself consults Element.getAttribute.)
    #[test]
    fn selection_ignores_guest_primordial_replacements() {
        let probe = r#"(async () => {
          document.body.innerHTML = '<p id=p>Hello big world. Next one.</p><p id=q>tail</p>';
          const p = document.getElementById('p'), q = document.getElementById('q'), t = p.firstChild, u = q.firstChild;
          const events = [];
          document.addEventListener('selectionchange', () => events.push('doc'));
          let hooks = 0;
          const poison = () => { hooks++; throw new Error('guest hook'); };
          for (const name of ['setStart', 'setEnd', 'collapse', 'cloneRange', 'deleteContents', 'getClientRects'])
            Range.prototype[name] = poison;
          for (const [proto, names] of [[Node.prototype, ['parentNode', 'firstChild', 'nextSibling', 'nodeType', 'ownerDocument', 'isConnected', 'nodeName']], [CharacterData.prototype, ['data']], [Element.prototype, ['localName', 'namespaceURI']]])
            for (const name of names) Object.defineProperty(proto, name, {get: poison, configurable: true});
          Node.prototype.getRootNode = poison; Element.prototype.getAttribute = poison; HTMLElement.prototype.focus = poison;
         
          Array.prototype[Symbol.iterator] = poison; RegExp.prototype.exec = poison;
          Intl.Segmenter.prototype.segment = poison; EventTarget.prototype.dispatchEvent = poison;
          Object.defineProperty(Object.prototype, 'granularity', {get: poison, configurable: true});
          Object.defineProperty(Object.prototype, 'bubbles', {get: poison, configurable: true});
          globalThis.Event = poison; globalThis.Range = poison; globalThis.StaticRange = poison;
          const s = getSelection();
          s.setBaseAndExtent(t, 2, u, 2);
          const text = s.toString(), range = s.getRangeAt(0) === s.getRangeAt(0);
          s.collapse(t, 0); s.modify('extend', 'forward', 'word'); s.modify('extend', 'forward', 'sentence');
          const moved = [s.anchorOffset, s.focusOffset, s.direction, s.toString()];
          s.extend(u, 1); s.collapseToEnd();
          const contained = [s.containsNode(u), s.containsNode(p, true), s.getComposedRanges().length];
          await new Promise(resolve => setTimeout(resolve, 0));
          await new Promise(resolve => setTimeout(resolve, 0));
          delete Object.prototype.granularity; delete Object.prototype.bubbles;
          return {hooks, text, range, moved, contained, events};
        })()"#;
        let actual = run_probe(
            probe,
            "<!doctype html><html><head></head><body></body></html>",
        );
        assert_eq!(
            actual,
            serde_json::json!({
                "hooks": 0,
                "text": "llo big world. Next one.\n\nta",
                "range": true,
                "moved": [0, 17, "forward", "Hello big world. "],
                "contained": [true, false, 1],
                "events": ["doc"]
            })
        );
    }

    /// The embedder typing path edits like Blink's InsertText command: the caret follows the
    /// insertion, value ranges follow the edit and only selectionchange is queued.
    #[test]
    fn trusted_typing_replaces_the_selection_without_select_events() {
        let probe = r#"(async () => {
          document.body.innerHTML = '<input id=i value="hello world">';
          const i = document.getElementById('i'), log = [];
          for (const type of ['select', 'selectionchange']) i.addEventListener(type, () => log.push(type));
          i.focus(); i.setSelectionRange(2, 5);
          const range = i.createValueRange(6, 11);
          await new Promise(resolve => setTimeout(resolve, 0));
          log.length = 0;
          const replace = __tsNs.replaceControlSelection;
          const done = [replace(i, 'XY'), replace(document.body, 'z')];
          const state = [i.value, i.selectionStart, i.selectionEnd, range.startOffset, range.endOffset, getSelection().type];
          await new Promise(resolve => setTimeout(resolve, 0));
          return {done, state, log};
        })()"#;
        let actual = run_probe(
            probe,
            "<!doctype html><html><head></head><body></body></html>",
        );
        assert_eq!(
            actual,
            serde_json::json!({
                "done": [true, false],
                "state": ["heXY world", 4, 4, 5, 10, "Caret"],
                "log": ["selectionchange"]
            })
        );
    }

    // ---- turbo-dom#604: keyboard caret / selection default action --------------------------------

    /// Map a control key name to its [`CaretKey`].
    fn caret_key(name: &str) -> CaretKey {
        match name {
            "ArrowLeft" => CaretKey::ArrowLeft,
            "ArrowRight" => CaretKey::ArrowRight,
            "Home" => CaretKey::Home,
            "End" => CaretKey::End,
            "ArrowUp" => CaretKey::ArrowUp,
            "ArrowDown" => CaretKey::ArrowDown,
            other => panic!("unknown key step {other}"),
        }
    }

    /// Replay keyboard-selection steps: `eval` steps run as global scripts (like CDP
    /// Runtime.evaluate) and record their JSON value; a key step applies the uncanceled default
    /// action through [`keyboard_control_selection`] to the live `window.c` control, unless the
    /// step is `canceled` (the embedder's keydown was canceled, so no default runs). Every step is
    /// followed by draining the queued selectionchange / select tasks, matching the collector's
    /// post-step flush so each `take()` sees its own events.
    fn run_key_steps(steps: &serde_json::Value) -> serde_json::Value {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        assert!(set_computed_font_defaults(context, "Times", 16.0));
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><html><head></head><body></body></html>",
        );
        crate::browser_env::run_js_checked(
            scope,
            "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(0));",
        );
        capture_popover_scheduler(scope);
        let mut results = Vec::new();
        for step in steps.as_array().unwrap() {
            if let Some(code) = step.get("eval").and_then(|code| code.as_str()) {
                v8::tc_scope!(let tc, scope);
                let source = v8::String::new(tc, code).unwrap();
                let value = v8::Script::compile(tc, source, None)
                    .and_then(|script| script.run(tc))
                    .unwrap_or_else(|| {
                        panic!(
                            "step threw: {:?}",
                            tc.exception().map(|error| error.to_rust_string_lossy(tc))
                        )
                    });
                let json = v8::json::stringify(tc, value)
                    .unwrap()
                    .to_rust_string_lossy(tc);
                results.push(serde_json::from_str::<serde_json::Value>(&json).unwrap());
            } else {
                let key = caret_key(step.get("key").and_then(|key| key.as_str()).unwrap());
                let extend = step.get("shift").and_then(serde_json::Value::as_bool) == Some(true);
                let canceled =
                    step.get("canceled").and_then(serde_json::Value::as_bool) == Some(true);
                if !canceled {
                    let source = v8::String::new(scope, "window.c").unwrap();
                    let control = v8::Script::compile(scope, source, None)
                        .and_then(|script| script.run(scope))
                        .and_then(|value| value.to_object(scope))
                        .unwrap();
                    keyboard_control_selection(scope, control, key, extend);
                }
            }
            // Flush queued selectionchange / select tasks before the next take() reads them.
            v8::tc_scope!(let tc, scope);
            let drain = v8::String::new(
                tc,
                "(()=>{let n=100000;while(__tasks.length&&n-->0)__tasks.shift()();})();",
            )
            .unwrap();
            v8::Script::compile(tc, drain, None)
                .and_then(|script| script.run(tc))
                .unwrap_or_else(|| {
                    panic!(
                        "drain threw: {:?}",
                        tc.exception().map(|error| error.to_rust_string_lossy(tc))
                    )
                });
        }
        reset();
        serde_json::Value::Array(results)
    }

    /// Keyboard caret movement / selection extension defaults (ArrowLeft/ArrowRight/Home/End with
    /// and without Shift, grapheme stepping over surrogate pairs and combining sequences, boundary
    /// no-ops, direction reversal and the canceled-keydown contract) in a focused `<input>` and
    /// `<textarea>`, replayed against a FROZEN headless Chrome 158 control captured with the real
    /// CDP key driver (scripts/editing-selection-chrome-control.mjs). Each step records the
    /// control's value / selectionStart / selectionEnd / selectionDirection, the active element and
    /// its (sorted, de-duplicated) select + selectionchange events.
    #[test]
    fn keyboard_control_selection_matches_chrome_158() {
        use sha2::{Digest, Sha256};
        let steps_src = include_str!("editing_selection_steps.json");
        let control: serde_json::Value =
            serde_json::from_str(include_str!("editing_selection_chrome158.json")).unwrap();
        assert!(["Chrome/158.0.8127.107", "HeadlessChrome/158.0.8127.107"]
            .contains(&control["browser"].as_str().unwrap()));
        assert_eq!(
            control["stepsSha256"],
            format!("{:x}", Sha256::digest(steps_src.as_bytes()))
        );
        let actual = run_key_steps(&serde_json::from_str(steps_src).unwrap());
        let expected = control["result"].as_array().unwrap();
        let actual = actual.as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "step count");
        let mut diffs = Vec::new();
        for (index, (chrome, ours)) in expected.iter().zip(actual).enumerate() {
            if chrome != ours {
                diffs.push(format!(
                    "step {index}\n  chrome:  {chrome}\n  binding: {ours}"
                ));
            }
        }
        assert!(diffs.is_empty(), "{}", diffs.join("\n"));
    }

    /// Install a page and run `body` with the installed scope and `document` object, with the UA
    /// font pinned and the private scheduler captured (so queued select/selectionchange tasks can
    /// be drained). For the turbo-dom#604 real-V8 host tests of [`keyboard_control_selection`].
    fn with_keyboard_doc(html: &str, body: impl FnOnce(&mut v8::PinScope, v8::Local<v8::Object>)) {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        assert!(set_computed_font_defaults(context, "Times", 16.0));
        crate::browser_env::install_with_html_checked(scope, html);
        crate::browser_env::run_js_checked(
            scope,
            "globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};globalThis.requestAnimationFrame=callback=>setTimeout(()=>callback(0));",
        );
        capture_popover_scheduler(scope);
        let document = {
            let global = scope.get_current_context().global(scope);
            let key = v8::String::new(scope, "document").unwrap();
            global
                .get(scope, key.into())
                .and_then(|value| value.to_object(scope))
                .unwrap()
        };
        body(scope, document);
        reset();
    }

    /// Run a page script (ignoring its value); positions selection and installs listeners.
    fn key_step(scope: &mut v8::PinScope, source: &str) {
        let code = v8::String::new(scope, source).unwrap();
        v8::Script::compile(scope, code, None)
            .and_then(|script| script.run(scope))
            .unwrap_or_else(|| panic!("page script failed: {source}"));
    }

    /// `JSON.stringify(source)` of a page expression.
    fn key_read(scope: &mut v8::PinScope, source: &str) -> String {
        let code = v8::String::new(scope, &format!("JSON.stringify({source})")).unwrap();
        v8::Script::compile(scope, code, None)
            .and_then(|script| script.run(scope))
            .unwrap()
            .to_rust_string_lossy(scope)
    }

    /// Resolve a page expression to its object (e.g. the addressed control).
    fn key_object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
        let code = v8::String::new(scope, source).unwrap();
        v8::Script::compile(scope, code, None)
            .and_then(|script| script.run(scope))
            .and_then(|value| value.to_object(scope))
            .unwrap()
    }

    /// turbo-dom#604 real-V8 host coverage: [`keyboard_control_selection`] against already-selected
    /// ranges, direction reversals, UTF-16 grapheme boundaries, readonly / disabled / unsupported /
    /// unfocused / stale controls and guest primordial replacements. Every branch of the outcome
    /// mapping (Rejected / Unchanged / Moved) is exercised.
    #[test]
    fn keyboard_control_selection_host_outcomes() {
        use KeyboardSelectionOutcome::{Moved, Rejected, Unchanged};
        // Caret moves, range collapse, boundary no-op and shift extension in a focused <input>.
        with_keyboard_doc("<input id=i value=hello>", |scope, _document| {
            key_step(
                scope,
                "window.i=document.getElementById('i');i.focus();i.setSelectionRange(2,2);",
            );
            let i = key_object(scope, "window.i");
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowRight, false),
                Moved
            );
            assert_eq!(
                key_read(
                    scope,
                    "[i.selectionStart,i.selectionEnd,i.selectionDirection]"
                ),
                r#"[3,3,"none"]"#
            );
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::End, false),
                Moved
            );
            assert_eq!(
                key_read(scope, "[i.selectionStart,i.selectionEnd]"),
                "[5,5]"
            );
            // ArrowRight at the end is an in-bounds no-op.
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowRight, false),
                Unchanged
            );
            assert_eq!(
                key_read(scope, "[i.selectionStart,i.selectionEnd]"),
                "[5,5]"
            );
            // A shift extension builds a range, a plain arrow collapses it to the edge.
            key_step(scope, "i.setSelectionRange(1,4);");
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowLeft, false),
                Moved
            );
            assert_eq!(
                key_read(
                    scope,
                    "[i.selectionStart,i.selectionEnd,i.selectionDirection]"
                ),
                r#"[1,1,"none"]"#
            );
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowRight, true),
                Moved
            );
            assert_eq!(
                key_read(
                    scope,
                    "[i.selectionStart,i.selectionEnd,i.selectionDirection]"
                ),
                r#"[1,2,"forward"]"#
            );
        });
        // Direction reversal: shift-left past the anchor, then shift-right back across it.
        with_keyboard_doc("<input id=i value=hello>", |scope, _document| {
            key_step(
                scope,
                "window.i=document.getElementById('i');i.focus();i.setSelectionRange(2,2);",
            );
            let i = key_object(scope, "window.i");
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowLeft, true),
                Moved
            );
            assert_eq!(
                key_read(
                    scope,
                    "[i.selectionStart,i.selectionEnd,i.selectionDirection]"
                ),
                r#"[1,2,"backward"]"#
            );
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowRight, true),
                Moved
            );
            assert_eq!(
                key_read(
                    scope,
                    "[i.selectionStart,i.selectionEnd,i.selectionDirection]"
                ),
                r#"[2,2,"forward"]"#
            );
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowRight, true),
                Moved
            );
            assert_eq!(
                key_read(
                    scope,
                    "[i.selectionStart,i.selectionEnd,i.selectionDirection]"
                ),
                r#"[2,3,"forward"]"#
            );
        });
        // UTF-16 grapheme boundaries: a surrogate pair moves as one unit.
        with_keyboard_doc("<input id=i>", |scope, _document| {
            key_step(scope, "window.i=document.getElementById('i');i.value='x\u{1f44d}y';i.focus();i.setSelectionRange(3,3);");
            let i = key_object(scope, "window.i");
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowLeft, false),
                Moved
            );
            assert_eq!(
                key_read(scope, "[i.selectionStart,i.selectionEnd]"),
                "[1,1]"
            );
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowLeft, false),
                Moved
            );
            assert_eq!(
                key_read(scope, "[i.selectionStart,i.selectionEnd]"),
                "[0,0]"
            );
            // ArrowLeft at offset 0 is an in-bounds no-op.
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowLeft, false),
                Unchanged
            );
        });
        // readonly still allows caret movement (selection, not editing); disabled cannot be focused.
        with_keyboard_doc(
            "<input id=i value=hello readonly><input id=d value=q disabled>",
            |scope, _document| {
                key_step(scope, "window.i=document.getElementById('i');window.d=document.getElementById('d');i.focus();i.setSelectionRange(1,1);");
                let i = key_object(scope, "window.i");
                assert_eq!(
                    keyboard_control_selection(scope, i, CaretKey::ArrowRight, false),
                    Moved
                );
                assert_eq!(
                    key_read(scope, "[i.selectionStart,i.selectionEnd]"),
                    "[2,2]"
                );
                // A disabled control never becomes the focused control, so it is rejected unchanged.
                key_step(
                    scope,
                    "d.focus();d.setSelectionRange?d.setSelectionRange(1,1):0;",
                );
                let d = key_object(scope, "window.d");
                assert_eq!(
                    keyboard_control_selection(scope, d, CaretKey::ArrowRight, false),
                    Rejected
                );
            },
        );
        // An unsupported <input> type, an unfocused control and a removed (stale) control are rejected.
        with_keyboard_doc(
            "<input id=i value=hello><input id=n type=number value=5><input id=j value=zz>",
            |scope, _document| {
                key_step(scope, "window.i=document.getElementById('i');window.n=document.getElementById('n');window.j=document.getElementById('j');i.focus();i.setSelectionRange(1,1);");
                // Unsupported type: number has no selection, so it is rejected even if addressed.
                let n = key_object(scope, "window.n");
                assert_eq!(
                    keyboard_control_selection(scope, n, CaretKey::ArrowRight, false),
                    Rejected
                );
                // Not the focused control: j is connected and selectable but not focused.
                let j = key_object(scope, "window.j");
                assert_eq!(
                    keyboard_control_selection(scope, j, CaretKey::ArrowRight, false),
                    Rejected
                );
                // The focused control remains addressable and moves.
                let i = key_object(scope, "window.i");
                assert_eq!(
                    keyboard_control_selection(scope, i, CaretKey::ArrowRight, false),
                    Moved
                );
                // A removed control is stale: rejected, leaving nothing to change.
                key_step(scope, "i.remove();");
                assert_eq!(
                    keyboard_control_selection(scope, i, CaretKey::ArrowRight, false),
                    Rejected
                );
            },
        );
        // Guest primordial replacements cannot reshape or suppress the default action.
        with_keyboard_doc("<input id=i value=hello>", |scope, _document| {
            key_step(
                scope,
                r#"window.i=document.getElementById('i');i.focus();i.setSelectionRange(2,2);
                   const poison=()=>{throw new Error('guest');};
                   for(const name of ['setStart','setEnd','collapse','cloneRange']) Range.prototype[name]=poison;
                   for(const [proto,names] of [[Node.prototype,['parentNode','firstChild','nextSibling','nodeType','ownerDocument','isConnected']],[Element.prototype,['localName','namespaceURI']]])
                     for(const name of names) Object.defineProperty(proto,name,{get:poison,configurable:true});
                   Element.prototype.getAttribute=poison; HTMLElement.prototype.focus=poison;
                   Array.prototype[Symbol.iterator]=poison; Intl.Segmenter.prototype.segment=poison;
                   EventTarget.prototype.dispatchEvent=poison; globalThis.Event=poison; globalThis.Range=poison;"#,
            );
            let i = key_object(scope, "window.i");
            assert_eq!(
                keyboard_control_selection(scope, i, CaretKey::ArrowRight, true),
                Moved
            );
            // The control's own selection accessors run on captured primordials, so they still read
            // the moved range even though the guest replaced getAttribute, the Range and the getters.
            assert_eq!(
                key_read(
                    scope,
                    "[i.selectionStart,i.selectionEnd,i.selectionDirection]"
                ),
                r#"[2,3,"forward"]"#
            );
        });
    }

    /// Developer loop: `SELECTION_PROBE=path cargo test --lib selection::tests::dev -- --ignored`.
    #[test]
    #[ignore]
    fn dev() {
        let Ok(path) = std::env::var("SELECTION_PROBE") else {
            return;
        };
        let probe = std::fs::read_to_string(path).unwrap();
        let result = run_probe(
            &probe,
            "<!doctype html><html><head></head><body></body></html>",
        );
        println!("RESULT {result}");
    }

    #[test]
    fn public_selection_paragraph_br_boundaries_match_pinned_chrome() {
        use sha2::{Digest, Sha256};
        let probe = include_str!("selection_boundaries_0812_probe.js");
        let oracle: serde_json::Value = serde_json::from_str(include_str!(
            "../../../harness/dom-wpt/oracles/selection-range-boundaries-0812-chrome158.json"
        ))
        .unwrap();
        assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
        assert_eq!(
            oracle["results"][0]["sha256"],
            format!("{:x}", Sha256::digest(probe))
        );
        let actual = run_probe(probe, "<!doctype html><body>");
        let actual: serde_json::Value = serde_json::from_str(actual.as_str().unwrap()).unwrap();
        let expected = &oracle["results"][0]["result"];
        assert_eq!(
            actual.as_array().unwrap().len(),
            expected.as_array().unwrap().len()
        );
        for (index, row) in actual.as_array().unwrap().iter().enumerate() {
            assert_eq!(row, &expected[index], "case {index}");
        }
    }

    #[test]
    fn public_selection_text_handles_empty_inline_gaps_and_table_comments() {
        // Independent local Chrome 158 control; rendered text, not markup textContent.
        let actual = run_probe(
            r#"(() => {
 const out=[];
 for(const html of ['<p>hello</p>', '<p>hello</p><span></span>', '<p>hello</p><div></div>', '<div><p>hello</p></div>', '<table><tbody><tr><!--gap--><td>a</td><!--gap--><td>b</td></tr></tbody></table>', '<div style="display:none">hidden</div>']) {
  document.body.innerHTML=html;
  const s=getSelection();s.removeAllRanges();const r=document.createRange();r.selectNodeContents(document.body);s.addRange(r);
  out.push(s.toString());
 }
 document.body.innerHTML='<div id="empty"></div>';const e=document.getElementById('empty'),s=getSelection();s.collapse(e,0);s.modify('move','forward','character');out.push([s.anchorNode===e,s.anchorOffset,s.toString()]);
 return out;
})()"#,
            "<!doctype html><body>",
        );
        assert_eq!(
            actual,
            serde_json::json!([
                "hello",
                "hello",
                "hello",
                "hello",
                "a\tb",
                "",
                [true, 0, ""]
            ])
        );
    }

    #[test]
    fn public_keyboard_selection_rejects_retained_control_after_host_reset() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><body><input id=control value=abc>",
        );
        let source = v8::String::new(
            scope,
            "control.focus();control.setSelectionRange(1,1);control",
        )
        .unwrap();
        let control = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let control = v8::Local::<v8::Object>::try_from(control).unwrap();
        crate::browser_env::reset();
        assert_eq!(
            crate::browser_env::keyboard_control_selection(
                scope,
                control,
                CaretKey::ArrowRight,
                false
            ),
            KeyboardSelectionOutcome::Rejected
        );
    }
}

//! Editing: `document.execCommand`/`queryCommand*` over contenteditable and designMode,
//! `EditContext` and `ariaNotify`. The engine lives in editing.js and edit_context.js; this module
//! supplies trusted event dispatch and the embedder-only user input entry point.
use super::*;

/// The page's trusted typing entry point, captured privately at install.
struct EditingInput(v8::Weak<v8::Function>);
/// The page's trusted keyboard-deletion entry point (turbo-surf#542), captured privately at
/// install alongside [`EditingInput`].
struct EditingDelete(v8::Weak<v8::Function>);
fn_slots!([EditingInput, EditingDelete]);

fn dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    match args.get(0).to_rust_string_lossy(scope).as_str() {
        "rectSnapshot" => {
            let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
                return;
            };
            // Host geometry is an opaque platform object with an engine-only interface record.
            // The standalone fallback keeps its rectangle under the color metadata private key.
            let kind = v8::String::new(scope, "kind").unwrap();
            let values = if let Some(record) = get_interface_record(scope, object)
                .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
                .filter(|record| {
                    record.has_own_property(scope, kind.into()) == Some(true)
                        && get_str_prop(scope, *record, "kind").as_deref() == Some("DOMRect")
                }) {
                ["x", "y", "width", "height"].map(|name| get_prop(scope, record, name))
            } else {
                let name = v8::String::new(scope, "turbo-dom.VideoColorSpace.metadata").unwrap();
                let key = v8::Private::for_api(scope, Some(name));
                let Some(record) = object
                    .get_private(scope, key)
                    .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
                else {
                    return;
                };
                if !get_bool_prop(scope, record, "mutable") {
                    return;
                }
                let Some(rect) = get_prop(scope, record, "rect")
                    .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
                else {
                    return;
                };
                std::array::from_fn(|index| rect.get_index(scope, index as u32))
            };
            let Some(values) = values.into_iter().collect::<Option<Vec<_>>>() else {
                return;
            };
            rv.set(v8::Array::new_with_elements(scope, &values).into());
        }
        "rectCreate" => {
            // turbo-surf's existing geometry installer retains its trusted factory under this
            // private key. No page global, prototype or constructor participates in allocation.
            let global = scope.get_current_context().global(scope);
            let name = v8::String::new(scope, "turbo-surf.geometry.factory").unwrap();
            let key = v8::Private::for_api(scope, Some(name));
            let Some(factory) = global
                .get_private(scope, key)
                .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
            else {
                return;
            };
            let Ok(bounds) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
                return;
            };
            let Some(values) = (0..4)
                .map(|index| bounds.get_index(scope, index))
                .collect::<Option<Vec<_>>>()
            else {
                return;
            };
            let receiver = v8::undefined(scope).into();
            if let Some(value) = factory.call(scope, receiver, &values) {
                rv.set(value);
            }
        }
        "dispatch" => {
            // editing.js / edit_context.js dispatch their own events at an element or an
            // EditContext.
            let target = v8::Local::<v8::Object>::try_from(args.get(1)).expect("edit target");
            let event = v8::Local::<v8::Object>::try_from(args.get(2)).expect("edit event");
            let _dom = DomScope::for_object(scope, target);
            dispatch_host_event(scope, event, target);
            let continued = event_record(scope, event)
                .is_some_and(|record| !get_bool_prop(scope, record, "defaultPrevented"));
            rv.set_bool(continued);
        }
        // editing.js's keyboard-deletion entry point (turbo-surf#542).
        "captureDelete" => {
            let function =
                v8::Local::<v8::Function>::try_from(args.get(1)).expect("keyboard delete");
            if scope
                .get_current_context()
                .get_slot::<EditingDelete>()
                .is_some()
            {
                return;
            }
            context_rehydrate::capture::<EditingDelete>(scope, function);
        }
        // "capture", editing.js's remaining call, with its user input function.
        _ => {
            let function = v8::Local::<v8::Function>::try_from(args.get(1)).expect("user input");
            if scope
                .get_current_context()
                .get_slot::<EditingInput>()
                .is_some()
            {
                return;
            }
            context_rehydrate::capture::<EditingInput>(scope, function);
        }
    }
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__editContextNative", dispatch);
    run_js(scope, include_str!("edit_context.js"));
    bind_method(scope, global, "__editingNative", dispatch);
    run_js(scope, include_str!("editing.js"));
}

/// What a trusted [`editing_user_input`] call did, with no guest-controlled payload exposed.
///
/// The three cases let an embedder's input driver tell a guest `preventDefault()` on the
/// cancelable `beforeinput` apart from a target that was never editable (or went stale, lost
/// focus, was removed, became `readonly`/`disabled` or stopped being an editable text control
/// during `beforeinput`) apart from an edit that actually reached editable content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditingInputOutcome {
    /// The input reached no editable target: no selection, a non-editable or `readonly`/`disabled`
    /// control, an unsupported input type, or a target that went stale, lost focus, was removed or
    /// stopped being an editable text control before the edit could commit. Nothing was edited.
    Unreachable,
    /// A cancelable `beforeinput` was dispatched and the guest canceled it; nothing was edited.
    Canceled,
    /// Editable content — the document selection, a focused `<input>`/`<textarea>`, or the focused
    /// element's `EditContext` — was edited and a trusted `input` event fired.
    Mutated,
}

/// Trusted user text input for embedder input drivers (Chrome's typing path, which unlike
/// `execCommand` fires a cancelable `beforeinput` with target ranges first): `input_type` is one of
/// `insertText`, `deleteContentBackward`, `deleteContentForward`, `insertParagraph` or
/// `insertLineBreak`.
///
/// The edit is bound to `target`'s document and applied to the live editable content focused when
/// the command commits: a focused `<input>`/`<textarea>` (plain-text value edits, firing
/// `beforeinput`/`input` at the control), otherwise the focused element's `EditContext`, otherwise
/// the document selection inside a contenteditable host. Focus, ownership, removal and
/// type/editability changes made by a `beforeinput` listener are re-resolved against the live
/// focused control before anything is edited, so a stale or wrong control is never edited.
///
/// Returns whether the input reached editable content (i.e. was not [`EditingInputOutcome::Unreachable`]);
/// [`editing_user_input_outcome`] returns the full three-way result.
pub fn editing_user_input(
    scope: &mut v8::PinScope,
    target: v8::Local<v8::Object>,
    input_type: &str,
    data: Option<&str>,
) -> bool {
    editing_user_input_outcome(scope, target, input_type, data) != EditingInputOutcome::Unreachable
}

/// The full three-way result of a trusted [`editing_user_input`] call. See [`EditingInputOutcome`].
pub fn editing_user_input_outcome(
    scope: &mut v8::PinScope,
    target: v8::Local<v8::Object>,
    input_type: &str,
    data: Option<&str>,
) -> EditingInputOutcome {
    let _dom = DomScope::for_object(scope, target);
    let id = DOM_ID.with(std::cell::Cell::get);
    let Some(context) = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|context| context.to_local(scope))
    }) else {
        return EditingInputOutcome::Unreachable;
    };
    let Some(function) = context
        .get_slot::<EditingInput>()
        .and_then(|entry| entry.0.to_local(scope))
    else {
        return EditingInputOutcome::Unreachable;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    // invariant: engine-built name, far below V8's string length limit
    let kind = v8::String::new(scope, input_type).unwrap();
    let data: v8::Local<v8::Value> = match data {
        // turbo-dom#183: fails only past V8's string length limit
        Some(text) => super::utf8_string(scope, text).into(),
        None => v8::null(scope).into(),
    };
    let receiver = v8::undefined(scope).into();
    // editing.js's userInput returns an engine-built numeric code (0 unreachable / 1 mutated /
    // 2 canceled); a thrown or missing value is treated as unreachable.
    match function
        .call(scope, receiver, &[target.into(), kind.into(), data])
        .and_then(|value| value.integer_value(scope))
    {
        Some(1) => EditingInputOutcome::Mutated,
        Some(2) => EditingInputOutcome::Canceled,
        _ => EditingInputOutcome::Unreachable,
    }
}

/// What a trusted [`keyboard_delete_content`] call did, with no guest-controlled payload exposed.
///
/// The three cases mirror [`EditingInputOutcome`]: a target that was never a focused editable text
/// control (or went stale/lost focus/was removed/became `readonly`/`disabled`/retyped during
/// `beforeinput`, or an in-bounds no-op), a guest `preventDefault()` on the cancelable
/// `beforeinput`, and a deletion that actually edited the control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardDeleteOutcome {
    /// The deletion reached no editable target: no focused `<input>`/`<textarea>`, a
    /// `readonly`/`disabled` control, a collapsed-caret no-op (Backspace at offset 0 / Delete at
    /// the value end), or a target that went stale, lost focus, was removed or stopped being an
    /// editable text control before the edit could commit. Nothing was edited and — for the no-op
    /// and not-editable cases — nothing was dispatched (no `beforeinput`), matching Chrome.
    Unreachable,
    /// A cancelable `beforeinput` was dispatched and the guest canceled it; nothing was edited.
    Canceled,
    /// The focused `<input>`/`<textarea>` was edited (one grapheme at a collapsed caret, or the
    /// whole selection) and a trusted `input` event fired. Only `beforeinput`, `input` and
    /// `selectionchange` were dispatched — never a `select` event.
    Mutated,
}

/// The canonical keyboard-deletion default for an embedder's native key driver (turbo-surf#542):
/// Backspace (`forward: false`) and Delete (`forward: true`) on the focused `<input>`/`<textarea>`
/// of `target`'s document. Unlike the public caret/range seam (`setSelectionRange`), this never
/// schedules a `select` event — Chrome's Backspace/Delete fire only a cancelable `beforeinput`,
/// then `input` and `selectionchange`.
///
/// A non-collapsed selection is deleted whole (the existing select-free `replaceControlSelection`
/// path); a collapsed caret removes exactly one grapheme cluster in the given direction, correct
/// for astral/combining sequences at UTF-16 boundaries (the same boundary logic the typing path
/// uses). The caret is left collapsed at the deletion point. A collapsed-caret no-op (Backspace at
/// offset 0, or Delete at the value end) deletes nothing and fires nothing. A `beforeinput`
/// listener that moves focus, detaches, `readonly`/`disable`s or retypes the control is
/// re-resolved against the live focused control before anything is edited, like
/// [`editing_user_input`].
///
/// See [`KeyboardDeleteOutcome`] for the three-way result.
pub fn keyboard_delete_content(
    scope: &mut v8::PinScope,
    target: v8::Local<v8::Object>,
    forward: bool,
) -> KeyboardDeleteOutcome {
    let _dom = DomScope::for_object(scope, target);
    let id = DOM_ID.with(std::cell::Cell::get);
    let Some(context) = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|context| context.to_local(scope))
    }) else {
        return KeyboardDeleteOutcome::Unreachable;
    };
    let Some(function) = context
        .get_slot::<EditingDelete>()
        .and_then(|entry| entry.0.to_local(scope))
    else {
        return KeyboardDeleteOutcome::Unreachable;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let forward = v8::Boolean::new(scope, forward);
    let receiver = v8::undefined(scope).into();
    // editing.js's keyboardDelete returns an engine-built numeric code (0 unreachable / 1 mutated /
    // 2 canceled); a thrown or missing value is treated as unreachable.
    match function
        .call(scope, receiver, &[target.into(), forward.into()])
        .and_then(|value| value.integer_value(scope))
    {
        Some(1) => KeyboardDeleteOutcome::Mutated,
        Some(2) => KeyboardDeleteOutcome::Canceled,
        _ => KeyboardDeleteOutcome::Unreachable,
    }
}

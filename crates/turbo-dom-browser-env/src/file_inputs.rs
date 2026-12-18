//! File-state `<input>` members, FileList and DataTransfer (file_inputs.js). The native
//! side keeps the realm's private hooks: the embedder File capture and the `type`
//! attribute hook. Selection state lives in V8-private records that follow the objects.
use super::*;

struct FileHost(v8::Weak<v8::Function>);
struct TypeHook(v8::Weak<v8::Function>);
/// The realm's captured factory that builds a genuine branded host-backed `DataTransfer`
/// (file_inputs.js `__dragHostFactory`). Host-only: the global is deleted after capture, so
/// no guest script can reach it to forge an operation-backed wrapper.
struct DragFactory(v8::Weak<v8::Function>);
fn_slots!([FileHost, TypeHook, DragFactory]);

fn dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    match operation.as_str() {
        "record" => {
            if let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(1)) {
                if let Some(value) = collection_records::get(scope, object) {
                    rv.set(value);
                }
            }
        }
        "set-record" => {
            if let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(1)) {
                collection_records::set(scope, object, args.get(2));
            }
        }
        // KURL-style absolute URL parsing for text/uri-list lines.
        "url" => {
            let line = args.get(1).to_rust_string_lossy(scope);
            if let Some(url) = url::Url::parse(&line)
                .ok()
                .and_then(|url| v8::String::new(scope, url.as_str()))
            {
                rv.set(url.into());
            }
        }
        "schedule" => {
            if let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(1)) {
                html_popover::schedule(scope, callback);
            }
        }
        // Every host-backed DataTransfer / item-list / item access path (#597 A). The
        // wrapper carries only `(op, epoch)`; the store, quota, effects and File identity
        // live host-side, so mode and accounting cannot be forged from guest JS.
        "hostDrag" => host_drag(scope, args, rv),
        // "type-hook", the last operation file_inputs.js calls.
        _ => {
            if let Ok(hook) = v8::Local::<v8::Function>::try_from(args.get(1)) {
                context_rehydrate::capture::<TypeHook>(scope, hook);
            }
        }
    }
}

// ---- host-backed DataTransfer dispatch (#597 A) -------------------------------------------

use super::drag_operation as dop;

fn set_string(scope: &mut v8::PinScope, rv: &mut v8::ReturnValue, value: &str) {
    if let Some(js) = v8::String::new(scope, value) {
        rv.set(js.into());
    }
}

/// A `Some` string result; a `None` leaves the return value `undefined` (no payload / no
/// access), which the JS access path maps to `''` or `null` per member.
fn set_opt_string(scope: &mut v8::PinScope, rv: &mut v8::ReturnValue, value: Option<String>) {
    if let Some(value) = value {
        set_string(scope, rv, &value);
    }
}

fn set_string_array<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    rv: &mut v8::ReturnValue,
    values: Vec<String>,
) {
    let mut elements = Vec::with_capacity(values.len());
    for value in &values {
        let js = v8::String::new(scope, value).unwrap_or_else(|| v8::String::empty(scope));
        elements.push(v8::Local::<v8::Value>::from(js));
    }
    rv.set(v8::Array::new_with_elements(scope, &elements).into());
}

fn set_value_array<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    rv: &mut v8::ReturnValue,
    values: Vec<v8::Global<v8::Value>>,
) {
    let elements: Vec<v8::Local<v8::Value>> =
        values.iter().map(|g| v8::Local::new(scope, g)).collect();
    rv.set(v8::Array::new_with_elements(scope, &elements).into());
}

/// An out-of-range / negative JS index maps to a usize that every store access treats as
/// absent, so the mode check still runs but no in-range item is touched.
fn arg_index(scope: &mut v8::PinScope, args: &v8::FunctionCallbackArguments, i: i32) -> usize {
    let raw = args.get(i).int32_value(scope).unwrap_or(-1);
    if raw < 0 {
        usize::MAX
    } else {
        raw as usize
    }
}

/// Route one host-backed DataTransfer access through the operation registry. `args`:
/// `(0)="hostDrag"`, `(1)=verb`, `(2)=op`, `(3)=epoch`, then the verb's parameters. The
/// store, quota, stage mode, effects and genuine Files all live in [`dop`]; this only
/// marshals values across the V8 boundary.
fn host_drag<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let verb = args.get(1).to_rust_string_lossy(scope);
    let op = args.get(2).number_value(scope).unwrap_or(0.0) as u64;
    let epoch = args.get(3).number_value(scope).unwrap_or(0.0) as u64;
    match verb.as_str() {
        "write-string" => {
            let replace = args.get(4).boolean_value(scope);
            let ty = args.get(5).to_rust_string_lossy(scope);
            let data = args.get(6).to_rust_string_lossy(scope);
            rv.set_int32(dop::native_write_string(op, epoch, replace, &ty, &data));
        }
        "add-file" => {
            let ty = args.get(4).to_rust_string_lossy(scope);
            let name = args.get(5).to_rust_string_lossy(scope);
            let size = args.get(6).number_value(scope).unwrap_or(0.0) as usize;
            let file = v8::Global::new(scope, args.get(7));
            rv.set_int32(dop::native_add_file(op, epoch, &ty, &name, size, file));
        }
        "get-data" => {
            let ty = args.get(4).to_rust_string_lossy(scope);
            set_opt_string(scope, &mut rv, dop::native_get_data(op, epoch, &ty));
        }
        "clear-data" => {
            let arg = args.get(4);
            let ty = (!arg.is_undefined()).then(|| arg.to_rust_string_lossy(scope));
            dop::native_clear_data(op, epoch, ty.as_deref());
        }
        "clear-all" => dop::native_clear_all(op, epoch),
        "remove" => rv.set_int32(dop::native_remove(op, epoch, arg_index(scope, &args, 4))),
        "length" => rv.set_int32(dop::native_length(op, epoch) as i32),
        "types" => set_string_array(scope, &mut rv, dop::native_types(op, epoch)),
        "files" => set_value_array(scope, &mut rv, dop::native_files(op, epoch)),
        "effect-get" => {
            let which = args.get(4).to_rust_string_lossy(scope);
            set_string(scope, &mut rv, &dop::native_effect_get(op, epoch, &which));
        }
        "effect-set" => {
            let which = args.get(4).to_rust_string_lossy(scope);
            let value = args.get(5).to_rust_string_lossy(scope);
            dop::native_effect_set(op, epoch, &which, &value);
        }
        "item-kind" => {
            let index = arg_index(scope, &args, 4);
            set_string(scope, &mut rv, &dop::native_item_kind(op, epoch, index));
        }
        "item-type" => {
            let index = arg_index(scope, &args, 4);
            set_string(scope, &mut rv, &dop::native_item_type(op, epoch, index));
        }
        "item-string" => {
            let index = arg_index(scope, &args, 4);
            set_opt_string(scope, &mut rv, dop::native_item_string(op, epoch, index));
        }
        "item-file" => {
            let index = arg_index(scope, &args, 4);
            if let Some(file) = dop::native_item_file(op, epoch, index) {
                rv.set(v8::Local::new(scope, &file));
            }
        }
        _ => {}
    }
}

/// Build a genuine branded host-backed `DataTransfer` for operation `op` at association
/// `epoch`, via the realm's captured factory. `None` if no factory is captured in this
/// context (no document / wrong realm).
pub(super) fn create_host_data_transfer<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    op: u64,
    epoch: u64,
) -> Option<v8::Local<'s, v8::Object>> {
    let factory = scope
        .get_current_context()
        .get_slot::<DragFactory>()
        .and_then(|factory| factory.0.to_local(scope))?;
    let receiver = v8::undefined(scope).into();
    let op = v8::Number::new(scope, op as f64).into();
    let epoch = v8::Number::new(scope, epoch as f64).into();
    let result = factory.call(scope, receiver, &[op, epoch])?;
    v8::Local::<v8::Object>::try_from(result).ok()
}

/// A changed `type` attribute moves the input in or out of the file state.
pub(super) fn attribute_changed<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    element: v8::Local<'s, v8::Object>,
    name: &str,
) {
    if name != "type" {
        return;
    }
    let Some(hook) = scope
        .get_current_context()
        .get_slot::<TypeHook>()
        .and_then(|hook| hook.0.to_local(scope))
    else {
        return;
    };
    let receiver = v8::undefined(scope).into();
    hook.call(scope, receiver, &[element.into()]);
}

/// Hand the realm's `File` interface to the binding. The embedder calls this after
/// installing File and before any page script; a host without File keeps file
/// entry construction unavailable rather than fabricating File objects.
pub(super) fn prepare_host<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    file: v8::Local<'s, v8::Function>,
) -> Option<(v8::Local<'s, v8::Function>, v8::Local<'s, v8::Function>)> {
    let context = scope.get_current_context();
    let capture = context.get_slot::<FileHost>()?.0.to_local(scope)?;
    let receiver = v8::undefined(scope);
    let prepare = v8::Boolean::new(scope, true);
    let pair = capture.call(scope, receiver.into(), &[file.into(), prepare.into()])?;
    let pair = v8::Local::<v8::Object>::try_from(pair).ok()?;
    let commit_key = v8::String::new(scope, "commit")?;
    let rollback_key = v8::String::new(scope, "rollback")?;
    let commit = v8::Local::<v8::Function>::try_from(pair.get(scope, commit_key.into())?).ok()?;
    let rollback =
        v8::Local::<v8::Function>::try_from(pair.get(scope, rollback_key.into())?).ok()?;
    Some((commit, rollback))
}

pub(super) fn capture_host(scope: &mut v8::PinScope) {
    let context = scope.get_current_context();
    let Some(capture) = context
        .get_slot::<FileHost>()
        .and_then(|host| host.0.to_local(scope))
    else {
        return;
    };
    let global = context.global(scope);
    let key = v8::String::new(scope, "File").unwrap();
    let Some(file) = global
        .get(scope, key.into())
        .filter(|value| value.is_function())
    else {
        return;
    };
    let receiver = v8::undefined(scope).into();
    capture.call(scope, receiver, &[file]);
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__fileInputNative", dispatch);
    run_js(scope, include_str!("file_inputs.js"));
    let key = v8::String::new(scope, "__fileInputHost").unwrap();
    if let Some(capture) = global
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        context_rehydrate::capture::<FileHost>(scope, capture);
    }
    global.delete(scope, key.into());
    // Capture the host-backed DataTransfer factory before any page script, then delete the
    // global so no guest code can forge an operation-backed wrapper (#597 A).
    let factory_key = v8::String::new(scope, "__dragHostFactory").unwrap();
    if let Some(factory) = global
        .get(scope, factory_key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        context_rehydrate::capture::<DragFactory>(scope, factory);
    }
    global.delete(scope, factory_key.into());
    // Runners that define File before the binding (turbo-test's runtime) capture it now.
    capture_host(scope);
}

#[cfg(test)]
pub(super) fn remove_host_for_test(context: v8::Local<v8::Context>) {
    context.remove_slot::<FileHost>();
}

//! Opt-in FormData host backed by the native form-entry transaction.
//!
//! The embedder supplies genuine Blob/File authority; this module does not
//! manufacture file objects or pretend a missing File service exists.
use super::*;

pub(super) fn bridge<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    match args.get(0).to_rust_string_lossy(scope).as_str() {
        "get" => {
            if let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(1)) {
                if let Some(record) = collection_records::get(scope, object) {
                    rv.set(record);
                }
            }
        }
        "set" => {
            let ok = v8::Local::<v8::Object>::try_from(args.get(1))
                .is_ok_and(|object| collection_records::set(scope, object, args.get(2)));
            rv.set_bool(ok);
        }
        "begin" => {
            if let Some(rows) = begin_form_data_constructor_entries(scope, args.get(1), args.get(2))
            {
                rv.set(rows.into());
            }
        }
        "finish" => finish_form_data_constructor(scope, args.get(1)),
        "event" => {
            let ok = v8::Local::<v8::Object>::try_from(args.get(1))
                .is_ok_and(|form| dispatch_formdata_event(scope, form, args.get(2)));
            rv.set_bool(ok);
        }
        _ => {}
    }
}

/// Install a genuine FormData service before page script, without replacing an
/// existing host implementation. Callbacks belong to a trusted Blob/File host:
/// `is_blob(value)` checks its native brand, `to_file(blob, filename, provided)`
/// returns the corresponding genuine File, and `snapshot_file(value)` returns
/// that host's private `{kind: "file", value, name}` snapshot or null.
///
/// The embedder must provide all three callbacks in the current realm and call
/// [`capture_file_host`] after installing its File constructor. This service owns
/// FormData entries and constructor transactions; it does not install Blob/File.
/// Returns false on an existing FormData, invalid callback realm, or setup failure.
pub fn install_form_data_host<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    is_blob: v8::Local<'s, v8::Function>,
    to_file: v8::Local<'s, v8::Function>,
    snapshot_file: v8::Local<'s, v8::Function>,
) -> bool {
    let context = scope.get_current_context();
    if [is_blob, to_file, snapshot_file]
        .iter()
        .any(|callback| callback.get_creation_context(scope) != Some(context))
    {
        return false;
    }
    let global = context.global(scope);
    let Some(key) = v8::String::new(scope, "FormData") else {
        return false;
    };
    // Never invoke a guest getter or replace any existing own descriptor,
    // including an own property whose value is undefined.
    if global.has_own_property(scope, key.into()) != Some(false) {
        return false;
    }
    let Some(source) = v8::String::new(scope, include_str!("form_data_host.js")) else {
        return false;
    };
    let Some(factory) = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return false;
    };
    let Some(native) = v8::Function::new(scope, bridge) else {
        return false;
    };
    let receiver = v8::undefined(scope);
    let Some(result) = factory
        .call(
            scope,
            receiver.into(),
            &[
                native.into(),
                is_blob.into(),
                to_file.into(),
                snapshot_file.into(),
            ],
        )
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
    else {
        return false;
    };
    let Some(constructor_key) = v8::String::new(scope, "FormData") else {
        return false;
    };
    let Some(snapshot_key) = v8::String::new(scope, "snapshot") else {
        return false;
    };
    let Some(constructor) = result
        .get(scope, constructor_key.into())
        .filter(|value| value.is_function())
    else {
        return false;
    };
    let Some(snapshot) = result
        .get(scope, snapshot_key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return false;
    };
    // Publish the own data property first. If retaining the private reader fails,
    // remove it even under termination; no prior reader is replaced on failure.
    if global.define_own_property(
        scope,
        key.into(),
        constructor,
        v8::PropertyAttribute::DONT_ENUM,
    ) != Some(true)
    {
        return false;
    }
    #[cfg(test)]
    let force_failure = FORCE_READER_FAILURE.with(|force| force.replace(false));
    #[cfg(not(test))]
    let force_failure = false;
    if !force_failure && install_form_value_reader(scope, snapshot) {
        return true;
    }
    let terminating = scope.is_execution_terminating();
    if terminating {
        scope.cancel_terminate_execution();
    }
    let removed = global.delete(scope, key.into()) == Some(true);
    if terminating {
        scope.terminate_execution();
    }
    debug_assert!(removed, "host rollback could not remove FormData");
    false
}

#[cfg(test)]
thread_local! {
    static FORCE_READER_FAILURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
#[path = "form_data_host_tests.rs"]
mod tests;

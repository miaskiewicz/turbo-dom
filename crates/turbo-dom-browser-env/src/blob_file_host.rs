//! Opt-in standalone, byte-backed Blob/File and native FormData host.
use super::*;

// Only successfully installed standalone hosts propagate to child contexts.
pub(super) struct StandaloneFileHost;

fn host_function<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    host: v8::Local<'s, v8::Object>,
    name: &str,
) -> Option<v8::Local<'s, v8::Function>> {
    let key = v8::String::new(scope, name)?;
    host.get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
}

/// Installs the standalone host before page code, without replacing globals.
/// The provider has not yet been certified as a complete browser File API.
pub fn install_blob_file_form_data_host(scope: &mut v8::PinScope) -> bool {
    let global = scope.get_current_context().global(scope);
    let Some(blob_key) = v8::String::new(scope, "Blob") else {
        return false;
    };
    let Some(file_key) = v8::String::new(scope, "File") else {
        return false;
    };
    let Some(form_key) = v8::String::new(scope, "FormData") else {
        return false;
    };
    if [blob_key, file_key, form_key]
        .iter()
        .any(|key| global.has_own_property(scope, (*key).into()) != Some(false))
    {
        return false;
    }
    let Some(source) = v8::String::new(scope, include_str!("blob_file_host.js")) else {
        return false;
    };
    let Some(factory) = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return false;
    };
    let Some(native) = v8::Function::new(scope, form_data_host::bridge) else {
        return false;
    };
    let receiver = v8::undefined(scope);
    let Some(newline) = v8::String::new(scope, if cfg!(windows) { "\r\n" } else { "\n" }) else {
        return false;
    };
    let Some(host) = factory
        .call(scope, receiver.into(), &[native.into(), newline.into()])
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
    else {
        return false;
    };
    let Some(blob) = host_function(scope, host, "Blob") else {
        return false;
    };
    let Some(file) = host_function(scope, host, "File") else {
        return false;
    };
    let Some(is_blob) = host_function(scope, host, "isBlob") else {
        return false;
    };
    let Some(to_file) = host_function(scope, host, "toFile") else {
        return false;
    };
    let Some(snapshot) = host_function(scope, host, "snapshot") else {
        return false;
    };
    // Prepare the native File-input authority without changing it. The rollback
    // closure is obtained before the commit, even if execution is terminated.
    let Some((commit, rollback)) = file_inputs::prepare_host(scope, file) else {
        return false;
    };
    let blob_published = global.define_own_property(
        scope,
        blob_key.into(),
        blob.into(),
        v8::PropertyAttribute::DONT_ENUM,
    ) == Some(true);
    let file_published = blob_published
        && global.define_own_property(
            scope,
            file_key.into(),
            file.into(),
            v8::PropertyAttribute::DONT_ENUM,
        ) == Some(true);
    let receiver = v8::undefined(scope);
    let committed = file_published && commit.call(scope, receiver.into(), &[]).is_some();
    #[cfg(test)]
    if committed && TERMINATE_AFTER_FILE_COMMIT.with(|flag| flag.replace(false)) {
        scope.terminate_execution();
    }
    if committed && install_form_data_host(scope, is_blob, to_file, snapshot) {
        scope
            .get_current_context()
            .set_slot(std::rc::Rc::new(StandaloneFileHost));
        return true;
    }
    let terminating = scope.is_execution_terminating();
    if terminating {
        scope.cancel_terminate_execution();
    }
    let receiver = v8::undefined(scope);
    let _ = rollback.call(scope, receiver.into(), &[]);
    let _ = global.delete(scope, file_key.into());
    let _ = global.delete(scope, blob_key.into());
    if terminating {
        scope.terminate_execution();
    }
    false
}

#[cfg(test)]
thread_local! {
    pub(super) static TERMINATE_AFTER_FILE_COMMIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

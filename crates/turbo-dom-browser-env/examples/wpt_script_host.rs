//! Explicit inline-script loader for the pinned insertion fixtures.
use turbo_dom_browser_env::browser_env;

fn consumer(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _rv: v8::ReturnValue) {
    let Some(event) = args.get(0).to_object(scope) else {
        return;
    };
    let key = v8::String::new(scope, "scriptCandidates").unwrap();
    let Some(nodes) = event
        .get(scope, key.into())
        .and_then(|v| v.to_object(scope))
    else {
        return;
    };
    let key = v8::String::new(scope, "length").unwrap();
    let count = nodes
        .get(scope, key.into())
        .and_then(|v| v.uint32_value(scope))
        .unwrap_or(0);
    for index in 0..count {
        let Some(node) = nodes
            .get_index(scope, index)
            .and_then(|v| v.to_object(scope))
        else {
            continue;
        };
        let Some(script) = browser_env::prepare_script(scope, node) else {
            continue;
        };
        if script.src.is_some()
            || !matches!(
                script.kind.as_str(),
                "" | "text/javascript"
                    | "application/javascript"
                    | "text/ecmascript"
                    | "application/ecmascript"
            )
        {
            continue;
        }
        let Some(source) =
            v8::String::new_from_two_byte(scope, &script.source_units, v8::NewStringType::Normal)
        else {
            continue;
        };
        let _ = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    }
}

pub fn install(scope: &mut v8::PinScope) -> Result<(), &'static str> {
    let key = v8::String::new(scope, "document").unwrap();
    let global = scope.get_current_context().global(scope);
    let document = global
        .get(scope, key.into())
        .and_then(|v| v.to_object(scope))
        .ok_or("script host lacks document")?;
    let callback = v8::Function::new(scope, consumer).ok_or("script host callback failed")?;
    if !browser_env::install_mutation_consumer(scope, document, callback) {
        return Err("script consumer rejected");
    }
    for node in browser_env::parser_scripts(scope, document) {
        browser_env::prepare_script(scope, node);
    }
    Ok(())
}

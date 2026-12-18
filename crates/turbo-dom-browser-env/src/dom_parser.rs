//! DOMParser uses the same inert native documents as the embedder parser APIs.
use super::*;

fn denial_error<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut result: v8::ReturnValue<'s>,
) {
    if let Ok(message) = v8::Local::<v8::String>::try_from(args.get(0)) {
        result.set(v8::Exception::type_error(scope, message));
    }
}

fn parse<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut result: v8::ReturnValue<'s>,
) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    let receiver = args.get(1);
    if receiver.is_proxy() {
        return;
    }
    let Ok(parser) = v8::Local::<v8::Object>::try_from(receiver) else {
        return;
    };
    let Some(name) = v8::String::new(scope, "turbo.dom-parser.brand") else {
        return;
    };
    let brand = v8::Private::for_api(scope, Some(name));
    if operation == "brand" {
        let yes = v8::Boolean::new(scope, true);
        let ok = parser.set_private(scope, brand, yes.into()) == Some(true);
        result.set(v8::Boolean::new(scope, ok).into());
        return;
    }
    let branded = parser
        .get_private(scope, brand)
        .is_some_and(|value| value.is_true());
    if operation == "check" {
        result.set(v8::Boolean::new(scope, branded).into());
        return;
    }
    if operation != "parse" || !branded {
        return;
    }
    let Some(context) = parser.get_creation_context(scope) else {
        return;
    };
    let owner = context.get_slot::<DomContextId>().map_or(0, |id| id.0);
    let registered = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&owner)
            .and_then(|entry| entry.to_local(scope))
            == Some(context)
    });
    if !registered {
        if let Some(message) = v8::String::new(scope, "Illegal invocation") {
            let error = v8::Exception::type_error(scope, message);
            scope.throw_exception(error);
        }
        return;
    }
    let error_factory = if context == scope.get_current_context() {
        None
    } else {
        let Some(factory) = v8::Function::new(scope, ext!(FunctionCallback, denial_error)) else {
            return;
        };
        Some(factory.into())
    };
    let _owner = DomScope::enter(owner);
    let scope = &mut v8::ContextScope::new(scope, context);
    let Some(document) = sanitizer::realm_document(scope) else {
        return;
    };
    let Some(source) = trusted_types::units_with_error_factory(
        scope,
        document,
        args.get(2),
        "TrustedHTML",
        "DOMParser parseFromString",
        "Failed to execute 'parseFromString' on 'DOMParser': ",
        false,
        error_factory,
    ) else {
        return;
    };
    let content_type = args.get(3).to_rust_string_lossy(scope);
    let Some((_, url)) = dom_implementation::clone_metadata(scope, document) else {
        return;
    };
    let parsed = if content_type == "text/html" {
        parse_html_document_units(scope, &source, false)
    } else {
        parse_xml_document_units(scope, &source, &content_type).document
    };
    if dom_implementation::initialize(scope, parsed, &content_type).is_none() {
        return;
    }
    let Some(url_value) = v8::String::new(scope, &url) else {
        return;
    };
    if dom_implementation::seed_url(scope, parsed, url_value.into()).is_none() {
        return;
    }
    {
        let _owner = DomScope::for_object(scope, parsed);
        event_handlers::set_document_url(&url);
    }
    result.set(parsed.into());
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__domParserNative", parse);
    run_js(scope, include_str!("dom_parser.js"));
}

#[cfg(test)]
mod coverage_tests {
    use super::*;

    #[test]
    fn parser_bridge_rejects_unbranded_or_non_object_receivers_without_parsing() {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><body>unchanged</body>",
        );
        let callback = v8::Function::new(scope, parse).unwrap();
        let global = context.global(scope);
        let name = v8::String::new(scope, "parserBridge").unwrap();
        assert_eq!(global.set(scope, name.into(), callback.into()), Some(true));
        let source = v8::String::new(scope, r#"(()=>{
          const forged=Object.create(DOMParser.prototype),real=new DOMParser();
          for(const receiver of [null,undefined,1,'text',forged,{}]) {
            if(parserBridge('parse',receiver,'<i>bad</i>','text/html')!==undefined)throw Error('unbranded parse accepted');
          }
          if(parserBridge('unknown',real)!==undefined)throw Error('unknown operation');
          if(parserBridge('check',forged)!==false||parserBridge('check',real)!==true)throw Error('brand check');
          const parsed=parserBridge('parse',real,'<b>kept</b>','text/html');
          return parsed.body.innerHTML==='<b>kept</b>'&&document.body.textContent==='unchanged';
        })()"#).unwrap();
        assert!(v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .is_true());
        reset();
    }
}

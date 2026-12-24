//! Public DOM operations preserve identity and atomicity across rejected inputs.
use super::*;

fn with_page(body: impl FnOnce(&mut v8::PinScope)) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    body(scope);
    reset();
}

fn json(scope: &mut v8::PinScope, source: &str) -> String {
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, source).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "{}",
                crate_surface::harness_tests::thrown(scope.exception(), scope)
            )
        });
    result.to_rust_string_lossy(scope)
}

#[test]
fn public_sibling_mutators_reject_wrong_node_kinds_without_conversion() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const attr=document.createAttribute('a'),calls=[];
          const text={toString(){calls.push('converted');return 'text'}};
          const outcomes=[];
          for(const method of ['before','after','replaceWith','remove']) {
            try { Element.prototype[method].call(attr,text);outcomes.push('accepted'); }
            catch(error){outcomes.push(error.name)}
          }
          try { Element.prototype.insertAdjacentElement.call(attr,'afterbegin',document.createElement('i'));outcomes.push('accepted') }
          catch(error){outcomes.push(error.name)}
          return JSON.stringify([outcomes,calls,attr.ownerElement,document.body.childNodes.length]);
        })()"#
            ),
            r#"[["TypeError","TypeError","TypeError","TypeError","TypeError"],[],null,0]"#
        );
    });
}

#[test]
fn public_character_data_errors_preserve_utf16_and_live_ranges() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const text=document.createTextNode('a\ud800b');document.body.appendChild(text);
          const range=document.createRange();range.setStart(text,1);range.setEnd(text,3);
          const outcomes=[];
          for(const method of ['deleteData','replaceData']) {
            try{text[method](4,1,'x');outcomes.push('accepted')}catch(error){outcomes.push(error.name)}
          }
          try{Text.prototype.splitText.call(document.body,0);outcomes.push('accepted')}catch(error){outcomes.push(error.name)}
          return JSON.stringify([outcomes,text.length,text.data.charCodeAt(1),range.startOffset,range.endOffset,text.nextSibling]);
        })()"#
            ),
            r#"[["IndexSizeError","IndexSizeError","TypeError"],3,55296,1,3,null]"#
        );
    });
}

#[test]
fn public_style_attr_value_updates_cascade_and_removal() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const element=document.createElement('div');document.body.appendChild(element);
          const style=document.createAttribute('style');style.value='color: red';element.setAttributeNode(style);
          const before=getComputedStyle(element).color;
          style.value='color: blue';const after=getComputedStyle(element).color;
          const removed=element.removeAttributeNode(style);
          return JSON.stringify([before,after,element.hasAttribute('style'),removed===style,style.ownerElement,style.value]);
        })()"#
            ),
            r#"["rgb(255, 0, 0)","rgb(0, 0, 255)",false,true,null,"color: blue"]"#
        );
    });
}

#[test]
fn public_remove_child_revalidates_after_blur_moves_child() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const parent=document.createElement('div'),destination=document.createElement('div'),input=document.createElement('input');
          document.body.append(parent,destination);parent.appendChild(input);input.focus();
          const seen=[];input.addEventListener('blur',()=>{seen.push(input.isConnected);destination.appendChild(input)},{once:true});
          let error;try{parent.removeChild(input)}catch(value){error=value.name}
          return JSON.stringify([error,seen,input.parentNode===destination,parent.childNodes.length,destination.firstChild===input]);
        })()"#
            ),
            r#"["NotFoundError",[true],true,0,true]"#
        );
    });
}

#[test]
fn public_host_import_preserves_cdata_units_and_source_identity() {
    with_page(|scope| {
        let source: Vec<u16> = "<root><![CDATA[a & b]]></root>".encode_utf16().collect();
        let source = parse_xml_document_units(scope, &source, "application/xml");
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "sourceDocument").unwrap();
        global.set(scope, key.into(), source.document.into());
        let key = v8::String::new(scope, "firstChild").unwrap();
        let root_key = v8::String::new(scope, "documentElement").unwrap();
        let root = source
            .document
            .get(scope, root_key.into())
            .unwrap()
            .to_object(scope)
            .unwrap();
        let cdata = root
            .get(scope, key.into())
            .unwrap()
            .to_object(scope)
            .unwrap();
        let document_key = v8::String::new(scope, "document").unwrap();
        let destination = global
            .get(scope, document_key.into())
            .unwrap()
            .to_object(scope)
            .unwrap();
        let clone = import_document_node(scope, destination, cdata, true).unwrap();
        assert!(!clone.strict_equals(cdata.into()));
        let key = v8::String::new(scope, "copiedCDATA").unwrap();
        global.set(scope, key.into(), clone.into());
        assert_eq!(json(scope, "JSON.stringify([copiedCDATA.nodeType,copiedCDATA.data,copiedCDATA.ownerDocument===document,copiedCDATA.parentNode,sourceDocument.documentElement.firstChild.data])"),
            r#"[4,"a & b",true,null,"a & b"]"#);
    });
}

#[test]
fn public_worker_window_refusal_keeps_page_and_explains_host_contract() {
    with_page(|scope| {
        let context = scope.get_current_context();
        let error = install_worker_global_scope(scope, context).unwrap_err();
        assert_eq!(error, WorkerGlobalScopeInstallError::WindowAlreadyInstalled);
        assert_eq!(error.to_string(), "the context already holds a window: mark a worker context before any install, on a non-snapshot isolate or a snapshot_blob_with isolate's default context");
        assert_eq!(json(scope, "JSON.stringify([window===globalThis,document.nodeType,typeof document.createElement,typeof importScripts])"),
            r#"[true,9,"function","undefined"]"#);
    });
}

#[test]
fn public_host_form_hooks_refuse_uninstalled_realm_then_work_after_install() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let form = v8::Object::new(scope);
    let undefined = v8::undefined(scope);
    assert!(!dispatch_formdata_event(scope, form, undefined.into()));
    assert!(!set_animation_presentation(
        scope,
        AnimationPresentation::Disabled
    ));
    assert!(form_data_constructor_entries(scope, form.into(), undefined.into()).is_none());
    assert!(form_submission_base_href(scope, form).is_none());
    assert!(form_submission_base_target(scope, form).is_none());
    install_independent_html_checked(
        scope,
        "<!doctype html><form id=f><input name=a value=b></form>",
    );
    assert!(set_animation_presentation(
        scope,
        AnimationPresentation::Disabled
    ));
    assert_eq!(json(scope, "JSON.stringify([document.getElementById('f').elements.length,document.getElementById('f').elements[0].value])"), r#"[1,"b"]"#);
    reset();
}

#[test]
fn public_worker_conflicting_host_global_is_atomic_and_diagnostic() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert_eq!(json(scope, "Object.defineProperty(globalThis,'URL',{value:17,configurable:false});JSON.stringify([URL,typeof self])"), r#"[17,"undefined"]"#);
    let error = install_worker_global_scope(scope, context).unwrap_err();
    assert_eq!(
        error,
        WorkerGlobalScopeInstallError::PlatformGlobals(
            PlatformGlobalsInstallError::ConflictingGlobal("URL")
        )
    );
    assert_eq!(
        error.to_string(),
        "non-configurable host global URL prevents canonical platform installation"
    );
    assert_eq!(json(scope, "JSON.stringify([URL,typeof URLSearchParams,typeof TextEncoder,typeof self,typeof document])"), r#"[17,"undefined","undefined","undefined","undefined"]"#);
    reset();
}

#[test]
fn public_platform_install_reports_existing_termination_without_commit() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    {
        v8::tc_scope!(let scope, scope);
        let source = v8::String::new(scope, "1").unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        scope.terminate_execution();
        assert!(script.run(scope).is_none());
        assert!(scope.has_terminated());
        let error = install_platform_globals(scope).unwrap_err();
        assert_eq!(error, PlatformGlobalsInstallError::ExecutionTerminated);
        assert_eq!(
            error.to_string(),
            "canonical platform global installation was terminated"
        );
        scope.cancel_terminate_execution();
        scope.reset();
    }
    assert_eq!(
        json(
            scope,
            "JSON.stringify([typeof URL,typeof TextEncoder,typeof document])"
        ),
        r#"["undefined","undefined","undefined"]"#
    );
    install_platform_globals(scope).unwrap();
    assert_eq!(json(scope, "JSON.stringify([new URL('https://example.test/').hostname,new TextEncoder().encode('ok').length])"), r#"["example.test",2]"#);
    reset();
}

#[test]
fn public_worker_bootstrap_refusal_names_worker_and_keeps_host_slot() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    json(
        scope,
        "Object.defineProperty(globalThis,'self',{value:23,configurable:false});'ready'",
    );
    let error = install_worker_global_scope(scope, context).unwrap_err();
    assert_eq!(error, WorkerGlobalScopeInstallError::BootstrapFailed);
    assert_eq!(error.to_string(), "dedicated worker bootstrap failed");
    assert_eq!(
        json(scope, "JSON.stringify([self,typeof document])"),
        r#"[23,"undefined"]"#
    );
    reset();
}

#[test]
fn public_platform_transient_commit_error_is_diagnostic_and_retryable() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    json(scope, "globalThis.savedDefine=Object.defineProperty;Object.defineProperty=function(target,name,descriptor){if(target===globalThis&&name==='URL')throw Error('host rejects commit');return savedDefine(target,name,descriptor)};'ready'");
    let error = install_platform_globals(scope).unwrap_err();
    assert_eq!(error, PlatformGlobalsInstallError::BootstrapFailed);
    assert_eq!(
        error.to_string(),
        "canonical platform global installation failed; no success marker was set"
    );
    assert_eq!(json(scope, "JSON.stringify(['URL','URLSearchParams','TextEncoder','TextDecoder'].map(name=>typeof globalThis[name]))"), r#"["undefined","undefined","undefined","undefined"]"#);
    json(scope, "Object.defineProperty=savedDefine;'restored'");
    install_platform_globals(scope).unwrap();
    assert_eq!(
        json(scope, "JSON.stringify(new URLSearchParams('a=b').get('a'))"),
        r#""b""#
    );
    reset();
}

#[test]
fn public_init_script_watchdog_failure_converts_to_xml_host_error() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let callback = v8::Function::new(
        scope,
        |scope: &mut v8::PinScope, _args: v8::FunctionCallbackArguments, _rv: v8::ReturnValue| {
            scope.terminate_execution();
        },
    )
    .unwrap();
    let key = v8::String::new(scope, "stopHostSetup").unwrap();
    context
        .global(scope)
        .set(scope, key.into(), callback.into());
    add_init_script("stopHostSetup();while(true){}");
    {
        v8::tc_scope!(let scope, scope);
        let error = try_install_with_html(scope, "<!doctype html><body>interrupted</body>")
            .map_err(XmlWindowError::from)
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "V8 execution was terminated while installing the document"
        );
        assert!(matches!(error, XmlWindowError::Setup(_)));
        scope.cancel_terminate_execution();
        scope.reset();
    }
    clear_init_scripts();
    reset();
}

#[test]
fn public_form_action_keeps_invalid_non_special_url_text() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const form=document.createElement('form'),button=document.createElement('button');form.appendChild(button);document.body.appendChild(form);
          const raw='custom://[broken';form.setAttribute('action',raw);button.setAttribute('formaction',raw);
          let error;try{new URL(raw)}catch(value){error=value.name}
          return JSON.stringify([error,form.action,button.formAction,form.getAttribute('action'),button.getAttribute('formaction')]);
        })()"#
            ),
            r#"["TypeError","custom://[broken","custom://[broken","custom://[broken","custom://[broken"]"#
        );
    });
}

#[test]
fn public_host_dispatch_and_task_scope_refuse_pending_watchdog() {
    with_page(|scope| {
        json(scope, "globalThis.calls=0;globalThis.target=document.createElement('button');document.body.appendChild(target);target.addEventListener('host-work',()=>calls++);globalThis.event=new Event('host-work');'ready'");
        let global = scope.get_current_context().global(scope);
        let target_key = v8::String::new(scope, "target").unwrap();
        let target = global
            .get(scope, target_key.into())
            .unwrap()
            .to_object(scope)
            .unwrap();
        let event_key = v8::String::new(scope, "event").unwrap();
        let event = global
            .get(scope, event_key.into())
            .unwrap()
            .to_object(scope)
            .unwrap();
        let callback_source = v8::String::new(scope, "(()=>{calls++;return 17})").unwrap();
        let callback = v8::Script::compile(scope, callback_source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let callback = v8::Local::<v8::Function>::try_from(callback).unwrap();
        {
            v8::tc_scope!(let scope, scope);
            let code = v8::String::new(scope, "1").unwrap();
            let script = v8::Script::compile(scope, code, None).unwrap();
            scope.terminate_execution();
            assert!(script.run(scope).is_none());
            assert!(scope.has_terminated());
            assert_eq!(dispatch_host_event_checked(scope, event, target), None);
            assert!(engine_task_scope(scope, callback).is_none());
            scope.cancel_terminate_execution();
            scope.reset();
        }
        assert_eq!(
            json(scope, "JSON.stringify([calls,event.isTrusted])"),
            "[0,false]"
        );
        assert_eq!(
            dispatch_host_event_checked(scope, event, target),
            Some(false)
        );
        let value = engine_task_scope(scope, callback).unwrap();
        assert_eq!(value.int32_value(scope), Some(17));
        assert_eq!(
            json(scope, "JSON.stringify([calls,event.isTrusted])"),
            "[2,true]"
        );
    });
}

#[test]
fn public_nested_frame_focus_blurs_leaf_and_clears_ancestor_chain() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const outside=document.createElement('input'),outer=document.createElement('iframe');document.body.append(outside,outer);
          const child=outer.contentDocument,inner=child.createElement('iframe');child.body.appendChild(inner);
          const grandchild=inner.contentDocument,leaf=grandchild.createElement('input');grandchild.body.appendChild(leaf);
          const seen=[];for(const type of ['blur','focusout'])leaf.addEventListener(type,event=>seen.push([type,event.relatedTarget===null]));
          leaf.focus();const before=[document.activeElement===outer,child.activeElement===inner,grandchild.activeElement===leaf];
          outside.focus();return JSON.stringify([before,seen,document.activeElement===outside,child.activeElement===child.body,grandchild.activeElement===grandchild.body]);
        })()"#
            ),
            r#"[[true,true,true],[["blur",true],["focusout",true]],true,true,true]"#
        );
    });
}

#[test]
fn public_child_focus_yields_to_reentrant_parent_blur_focus() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const first=document.createElement('input'),redirect=document.createElement('input'),frame=document.createElement('iframe');document.body.append(first,redirect,frame);
          const child=frame.contentDocument,leaf=child.createElement('input');child.body.appendChild(leaf);
          const seen=[];first.focus();first.addEventListener('blur',()=>{seen.push('parent-blur');redirect.focus()},{once:true});
          leaf.addEventListener('focus',()=>seen.push('leaf-focus'));redirect.addEventListener('focus',()=>seen.push('redirect-focus'));
          leaf.focus();return JSON.stringify([seen,document.activeElement===redirect,child.activeElement===child.body]);
        })()"#
            ),
            r#"[["parent-blur","redirect-focus"],true,true]"#
        );
    });
}

#[test]
fn public_child_focus_revalidates_leaf_after_parent_blur_changes_owner_or_connection() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const result=[];
          for(const change of ['remove','adopt']) {
            const first=document.createElement('input'),frame=document.createElement('iframe');document.body.append(first,frame);
            const child=frame.contentDocument,leaf=child.createElement('input'),destination=document.implementation.createHTMLDocument('');child.body.appendChild(leaf);
            let focused=0;leaf.addEventListener('focus',()=>focused++);first.focus();
            first.addEventListener('blur',()=>{if(change==='remove')leaf.remove();else destination.body.appendChild(destination.adoptNode(leaf))},{once:true});
            leaf.focus();result.push([focused,leaf.ownerDocument===(change==='remove'?child:destination),leaf.isConnected,child.activeElement===child.body]);
            first.remove();frame.remove();
          }
          return JSON.stringify(result);
        })()"#
            ),
            "[[0,true,false,true],[0,true,true,true]]"
        );
    });
}

#[test]
fn public_composition_event_rejects_non_object_input_capabilities() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const result=[];
          for(const value of [17,'capability',false,Symbol('capability')]) {
            try{new CompositionEvent('input',{sourceCapabilities:value});result.push('accepted')}
            catch(error){result.push(error.name)}
          }
          return JSON.stringify(result);
        })()"#
            ),
            r#"["TypeError","TypeError","TypeError","TypeError"]"#
        );
    });
}

#[test]
fn public_retired_host_capabilities_do_not_emit_focus_callbacks_or_accept_foreign_brands() {
    with_page(|scope| {
        json(scope, "globalThis.input=document.createElement('input');document.body.appendChild(input);globalThis.focusCalls=0;input.addEventListener('focus',()=>focusCalls++);'ready'");
        clear_context_capabilities(scope);
        assert_eq!(
            json(
                scope,
                r#"(() => {
          input.focus();let error;try{new CompositionEvent('input',{sourceCapabilities:{firesTouchEvents:true}})}catch(value){error=value.name}
          return JSON.stringify([focusCalls,error,document.activeElement===input]);
        })()"#
            ),
            r#"[0,"TypeError",true]"#
        );
    });
}

#[test]
fn public_stateful_selector_queries_remain_live_after_large_distinct_workload() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const input=document.createElement('input');input.type='checkbox';document.body.appendChild(input);input.checked=true;
          const selectors=[];for(let index=0;index<5000;index++)selectors.push('input:checked:not([data-case="'+index+'"])');
          for(const selector of selectors)if(!input.matches(selector)||document.querySelector(selector)!==input)throw Error('checked selector');
          input.checked=false;
          for(const selector of selectors)if(input.matches(selector)||document.querySelector(selector)!==null)throw Error('stale selector');
          input.checked=true;
          return JSON.stringify([input.matches(selectors[0]),input.matches(selectors[selectors.length-1]),document.querySelector(selectors[0])===input]);
        })()"#
            ),
            "[true,true,true]"
        );
    });
}

#[test]
fn public_selector_argument_object_coercion_preserves_primitive_fast_path() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const element=document.createElement('div');element.className='target';document.body.appendChild(element);
          const calls=[],argument={[Symbol.toPrimitive](hint){calls.push(hint);return '.target'},toString(){throw Error('wrong coercion')}};
          const primitive=[document.querySelector('.target')===element,element.matches('.target'),element.closest('.target')===element];
          const converted=[document.querySelector(argument)===element,element.matches(argument),element.closest(argument)===element];
          const failure={};let preserved;try{element.matches({[Symbol.toPrimitive](){throw failure}})}catch(error){preserved=error===failure}
          return JSON.stringify([primitive,converted,calls,preserved]);
        })()"#
            ),
            r#"[[true,true,true],[true,true,true],["string","string","string"],true]"#
        );
    });
}

#[test]
fn public_split_text_recaptures_document_after_offset_coercion_adopts_receiver() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const text=document.createTextNode('a\ud800b');document.body.appendChild(text);
          const destination=document.implementation.createHTMLDocument('');let calls=0;
          const tail=text.splitText({valueOf(){calls++;destination.body.appendChild(destination.adoptNode(text));return 1}});
          return JSON.stringify([calls,text.data,tail.length,tail.data.charCodeAt(0),text.ownerDocument===destination,tail.ownerDocument===destination,text.nextSibling===tail,tail.parentNode===destination.body]);
        })()"#
            ),
            r#"[1,"a",2,55296,true,true,true,true]"#
        );
    });
}

#[test]
fn public_contenteditable_reflection_uses_normalized_attribute_names() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const element=document.createElement('div'),result=[];
          for(const value of ['TrUe','false','plaintext-only']){element.setAttribute('CONTENTEDITABLE',value);result.push(element.contentEditable)}
          element.removeAttribute('contenteditable');result.push(element.contentEditable);
          return JSON.stringify(result);
        })()"#
            ),
            r#"["true","false","plaintext-only","inherit"]"#
        );
    });
}

#[test]
fn public_character_data_rechecks_length_after_offset_coercion() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
          const text=document.createTextNode('abc');let calls=0,error;
          try{text.deleteData({valueOf(){calls++;text.data='';return 1}},0)}catch(value){error=value.name}
          return JSON.stringify([calls,error,text.data]);
        })()"#
            ),
            r#"[1,"IndexSizeError",""]"#
        );
    });
}

#[test]
fn public_contenteditable_attribute_changes_invalidate_inherited_state() {
    with_page(|scope| {
        assert_eq!(
            json(
                scope,
                r#"(() => {
                const parent=document.createElement('div'),child=document.createElement('span');
                parent.append(child);document.body.append(parent);
                const results=[];
                parent.setAttribute('CONTENTEDITABLE','TrUe');results.push(child.isContentEditable);
                child.setAttribute('contenteditable','false');results.push(child.isContentEditable);
                child.removeAttribute('contenteditable');
                parent.setAttribute('contenteditable','plaintext-only');results.push(child.isContentEditable);
                parent.removeAttribute('contenteditable');results.push(child.isContentEditable);
                return JSON.stringify(results);
            })()"#
            ),
            "[true,false,true,false]"
        );
    });
}

#[test]
fn public_focus_reentry_keeps_redirect_or_resumes_after_clear() {
    with_page(|scope| {
        let actual = json(
            scope,
            r#"(() => {
          const out=[];
          for (const handler of ['blur','focusout']) for (const clear of [false,true]) {
            document.body.innerHTML='<input id=a><input id=b><input id=c>';
            const [a,b,c]=document.querySelectorAll('input');
            b.focus(); const rows=[];
            const record=e=>rows.push([e.type,e.target.id,e.relatedTarget?.id??null,e.isTrusted]);
            for(const type of ['blur','focus','focusin','focusout']) document.addEventListener(type,record,true);
            b.addEventListener(handler,()=>{c.focus();if(clear)c.blur();},{once:true});
            a.focus();
            for(const type of ['blur','focus','focusin','focusout']) document.removeEventListener(type,record,true);
            out.push({active:document.activeElement.id,rows});
          }
          return JSON.stringify(out);
        })()"#,
        );
        let expected = serde_json::json!([
            {"active":"c","rows":[["blur","b","a",true],["focus","c",null,true],["focusin","c",null,true],["focusout","b",null,true]]},
            {"active":"a","rows":[["blur","b","a",true],["focus","c",null,true],["focusin","c",null,true],["blur","c",null,true],["focusout","c",null,true],["focusout","b","a",true],["focus","a","b",true],["focusin","a","b",true]]},
            {"active":"c","rows":[["blur","b","a",true],["focusout","b","a",true],["focus","c",null,true],["focusin","c",null,true]]},
            {"active":"a","rows":[["blur","b","a",true],["focusout","b","a",true],["focus","c",null,true],["focusin","c",null,true],["blur","c",null,true],["focusout","c",null,true],["focus","a","b",true],["focusin","a","b",true]]}
        ]);
        let control: serde_json::Value = serde_json::from_str(include_str!(
            "../../../harness/dom-wpt/oracles/focus-reentry-chrome158.json"
        ))
        .unwrap();
        assert_eq!(control["chromeVersion"], "158.0.8127.88");
        assert_eq!(
            control["chromeExecutableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        assert_eq!(control["results"], expected);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&actual).unwrap(),
            expected
        );
    });
}

#[test]
fn public_contenteditable_boundaries_keep_designmode_profiles_separate() {
    for mode in [DomConformance::default(), DomConformance::Spec] {
        with_page(|scope| {
            set_dom_conformance(scope, mode);
            let actual = json(
                scope,
                r#"(() => {
              const parent=document.createElement('div'),child=document.createElement('span'),other=document.createElement('div');
              parent.append(child);document.body.append(parent,other);const rows=[];
              const read=()=>rows.push(child.isContentEditable);
              read();parent.contentEditable='true';read();other.append(child);read();other.contentEditable='plaintext-only';read();
              const inert=document.implementation.createHTMLDocument('other');inert.body.append(inert.adoptNode(child));read();
              inert.designMode='on';read();child.contentEditable='false';read();child.contentEditable='inherit';read();inert.designMode='off';read();
              document.body.append(document.adoptNode(child));child.style.setProperty('-webkit-user-modify','read-write');read();child.style.removeProperty('-webkit-user-modify');read();
              const style=document.createElement('style');style.textContent='.editable{-webkit-user-modify:read-write}';document.head.append(style);
              child.className='editable';read();child.className='';read();
              return JSON.stringify(rows);
            })()"#,
            );
            let expected = if mode == DomConformance::Spec {
                "[false,true,false,true,false,true,false,true,false,false,false,false,false]"
            } else {
                "[false,true,false,true,false,true,true,true,false,false,false,false,false]"
            };
            assert_eq!(actual, expected);
        });
    }
}

#[test]
fn public_designmode_root_host_and_shadow_boundaries_are_live() {
    for mode in [DomConformance::default(), DomConformance::Spec] {
        with_page(|scope| {
            set_dom_conformance(scope, mode);
            let actual = json(
                scope,
                r#"(() => {
              const doc=document.implementation.createHTMLDocument('root');
              doc.designMode='on';doc.documentElement.contentEditable='false';
              const child=doc.createElement('span');doc.body.append(child);
              const rows=[doc.documentElement.isContentEditable,child.isContentEditable];
              child.contentEditable='false';rows.push(child.isContentEditable);
              child.remove();rows.push(child.isContentEditable);
              const host=doc.createElement('div');doc.body.append(host);const root=host.attachShadow({mode:'open'});
              const inner=doc.createElement('span');root.append(inner);rows.push(inner.isContentEditable);
              doc.designMode='off';rows.push(doc.documentElement.isContentEditable);
              return JSON.stringify(rows);
            })()"#,
            );
            assert_eq!(
                actual,
                if mode == DomConformance::Spec {
                    "[true,true,false,false,false,false]"
                } else {
                    "[true,true,true,false,false,false]"
                }
            );
        });
    }
}

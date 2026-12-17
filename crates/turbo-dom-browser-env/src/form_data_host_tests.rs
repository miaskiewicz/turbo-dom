use super::*;

// Unit-test dependency only. Production installation requires genuine host
// Blob/File authority; this adapter handles no blobs.
fn string_only_test_adapter<'s>(
    scope: &mut v8::PinScope<'s, '_>,
) -> [v8::Local<'s, v8::Function>; 3] {
    let source = v8::String::new(
        scope,
        "[()=>false,()=>{throw new TypeError('no Blob host')},()=>null]",
    )
    .unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let values = v8::Local::<v8::Array>::try_from(result).unwrap();
    [0, 1, 2].map(|index| {
        v8::Local::<v8::Function>::try_from(values.get_index(scope, index).unwrap()).unwrap()
    })
}

#[test]
fn host_formdata_transactions_and_live_entries_match_chrome158() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(
        scope,
        "<!doctype html><body><form><input name=a value=one><input name=a value=two></form></body>",
    );
    let [is_blob, to_file, snapshot] = string_only_test_adapter(scope);
    assert!(install_form_data_host(scope, is_blob, to_file, snapshot));
    assert!(!install_form_data_host(scope, is_blob, to_file, snapshot));
    let shape = v8::String::new(scope, "(()=>{const d=Object.getOwnPropertyDescriptor(globalThis,'FormData');return JSON.stringify([d.writable,d.enumerable,d.configurable,FormData.length,Object.getOwnPropertyNames(FormData.prototype)])})()").unwrap();
    let actual = v8::Script::compile(scope, shape, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(
        actual.to_rust_string_lossy(scope),
        r#"[true,false,true,0,["append","delete","get","getAll","has","set","entries","forEach","keys","values","constructor"]]"#
    );
    let source = v8::String::new(scope, r#"(() => {
      const f=document.querySelector('form');let eventData,seen=[];
      f.addEventListener('formdata',e=>{eventData=e.formData;seen.push([e.bubbles,e.cancelable,e.isTrusted]);e.formData.append('z','three')});
      const data=new FormData(f),before=[...data],shared=eventData!==data&&eventData.get('a')==='one';
      data.set('a','new');data.append('a','last');const iterator=data.entries(),first=iterator.next().value;
      data.append('q','end');let tail=[...iterator];let fail;try{FormData.prototype.has.call({},'a')}catch(e){fail=e.name}
      return JSON.stringify([seen,before,shared,[...data],first,tail,fail,Object.prototype.toString.call(data)]);
    })()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"[[[true,false,true]],[["a","one"],["a","two"],["z","three"]],true,[["a","new"],["z","three"],["a","last"],["q","end"]],["a","new"],[["z","three"],["a","last"],["q","end"]],"TypeError","[object FormData]"]"#
    );
    reset();
}

#[test]
fn host_formdata_usv_and_private_entries_ignore_array_setters() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let [is_blob, to_file, snapshot] = string_only_test_adapter(scope);
    assert!(install_form_data_host(scope, is_blob, to_file, snapshot));
    let source = v8::String::new(scope, r#"(() => {
      let hits=0; Object.defineProperty(Array.prototype,'0',{set(){hits++},configurable:true});
      try {
        const data=new FormData();data.append('\ud800','\ud800');
        const got=data.get('\ufffd'); let error; try {data.append('x','text','name')} catch(e) {error=e.name}
        return JSON.stringify([got,hits,error]);
      } finally {delete Array.prototype[0]}
    })()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(result.to_rust_string_lossy(scope), r#"["�",0,"TypeError"]"#);
    reset();
}

#[test]
fn host_install_refuses_existing_descriptor_and_rolls_back_late_failure() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    fn prior_reader(
        _: &mut v8::PinScope,
        _: v8::FunctionCallbackArguments,
        mut rv: v8::ReturnValue,
    ) {
        rv.set_null();
    }
    let previous = v8::Function::new(scope, prior_reader).unwrap();
    assert!(install_form_value_reader(scope, previous));
    let [is_blob, to_file, snapshot] = string_only_test_adapter(scope);
    let setup = v8::String::new(scope, "globalThis.hits=0;Object.defineProperty(globalThis,'FormData',{get(){hits++;return undefined},configurable:true})").unwrap();
    v8::Script::compile(scope, setup, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert!(!install_form_data_host(scope, is_blob, to_file, snapshot));
    let check = v8::String::new(scope, "hits===0 && delete globalThis.FormData").unwrap();
    assert!(v8::Script::compile(scope, check, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    FORCE_READER_FAILURE.with(|force| force.set(true));
    assert!(!install_form_data_host(scope, is_blob, to_file, snapshot));
    let key = v8::String::new(scope, "FormData").unwrap();
    assert_eq!(
        context.global(scope).has_own_property(scope, key.into()),
        Some(false)
    );
    let current = context
        .get_slot::<FormValueReader>()
        .unwrap()
        .0
        .to_local(scope)
        .unwrap();
    assert_eq!(current, previous);
    let locked = v8::String::new(scope, "Object.defineProperty(globalThis,'FormData',{value:undefined,writable:false,configurable:false})").unwrap();
    v8::Script::compile(scope, locked, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert!(!install_form_data_host(scope, is_blob, to_file, snapshot));
    let current = context
        .get_slot::<FormValueReader>()
        .unwrap()
        .0
        .to_local(scope)
        .unwrap();
    assert_eq!(current, previous);
    reset();
}

#[test]
fn host_install_ignores_inherited_setters() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let [is_blob, to_file, snapshot] = string_only_test_adapter(scope);
    let setup = v8::String::new(scope, "globalThis.hits=0;Object.defineProperty(Object.prototype,'FormData',{set(){hits++},configurable:true})").unwrap();
    v8::Script::compile(scope, setup, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert!(install_form_data_host(scope, is_blob, to_file, snapshot));
    let check = v8::String::new(
        scope,
        "hits===0 && Object.hasOwn(globalThis,'FormData') && typeof FormData==='function'",
    )
    .unwrap();
    assert!(v8::Script::compile(scope, check, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    reset();
}

#[test]
fn host_install_rolls_back_after_termination() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let [is_blob, to_file, snapshot] = string_only_test_adapter(scope);
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, "1").unwrap();
    let probe = v8::Script::compile(scope, source, None).unwrap();
    dom_ownership::TERMINATE_AT_HELPER.with(|at| at.set(Some(0)));
    assert!(!install_form_data_host(scope, is_blob, to_file, snapshot));
    assert!(
        probe.run(scope).is_none(),
        "termination must remain pending"
    );
    scope.cancel_terminate_execution();
    dom_ownership::TERMINATE_AT_HELPER.with(|at| at.set(None));
    let key = v8::String::new(scope, "FormData").unwrap();
    assert_eq!(
        context.global(scope).has_own_property(scope, key.into()),
        Some(false)
    );
    reset();
}

#[test]
fn host_formdata_borrowed_methods_read_foreign_realm_private_entries() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let [a, b, c] = string_only_test_adapter(scope);
    assert!(install_form_data_host(scope, a, b, c));
    let source = v8::String::new(
        scope,
        "globalThis.foreignData=new FormData();foreignData.append('key','parent');foreignData",
    )
    .unwrap();
    let object = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
        let [a, b, c] = string_only_test_adapter(scope);
        assert!(install_form_data_host(scope, a, b, c));
        let key = v8::String::new(scope, "foreignData").unwrap();
        child.global(scope).set(scope, key.into(), object);
        let source=v8::String::new(scope,"(()=>{const get=FormData.prototype.get,append=FormData.prototype.append;append.call(foreignData,'second','child');return JSON.stringify([get.call(foreignData,'key'),get.call(foreignData,'second')])})()").unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(result.to_rust_string_lossy(scope), r#"["parent","child"]"#);
    }
    reset();
}

#[test]
fn host_string_form_entries_keep_namespaced_id_owner() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let [is_blob, to_file, snapshot] = string_only_test_adapter(scope);
    assert!(install_form_data_host(scope, is_blob, to_file, snapshot));
    // Exercises string-only form data. This does not test a real File host.
    let source = v8::String::new(scope, r#"(() => {
      const ns = 'https://example.com/attributes', results = [];
      for (const op of ['append', 'change', 'remove', 'replace']) {
        const form = document.createElement('form'); form.id = 'owner';
        if (op !== 'append') form.setAttributeNS(ns, 'id', 'owner');
        const input = document.createElement('input'); input.name = 'field';
        input.required = true; input.setAttribute('form', 'owner');
        document.body.append(form, input);
        if (op === 'append' || op === 'change') form.setAttributeNS(ns, 'id', 'unrelated');
        else if (op === 'remove') form.removeAttributeNS(ns, 'id');
        else { const attr = document.createAttributeNS(ns, 'id'); attr.value = 'unrelated'; form.setAttributeNodeNS(attr); }
        results.push(document.getElementById('owner') === form &&
          document.getElementById('unrelated') === null && input.form === form &&
          form.elements.length === 1 && form.elements[0] === input &&
          !form.checkValidity() && new FormData(form).has('field'));
        form.remove(); input.remove();
      }
      return JSON.stringify(results);
    })()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(result.to_rust_string_lossy(scope), "[true,true,true,true]");
    reset();
}

#[test]
fn standalone_file_host_preserves_binary_data_and_form_entries() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let source = v8::String::new(scope, r#"(() => {
      const input = new Uint8Array([0,255,42]);
      const original = new File([input,'é'], 'a.txt', {type:'TEXT/PLAIN',lastModified:123});
      input[0] = 77;
      const data = new FormData(); data.append('file',original); data.append('renamed',original,'b.txt');
      const kept = data.get('file'), renamed = data.get('renamed');
      Promise.all([kept.bytes(),renamed.arrayBuffer(),kept.slice(1,3).bytes(),kept.text()]).then(values => {
        globalThis.fileHostResult=JSON.stringify([kept===original,renamed!==original,
          kept instanceof File,kept instanceof Blob,kept.name,renamed.name,kept.type,
          kept.lastModified,kept.size,Array.from(values[0]),Array.from(new Uint8Array(values[1])),
          Array.from(values[2]),values[3]]);
      });
    })()"#).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    scope.perform_microtask_checkpoint();
    let key = v8::String::new(scope, "fileHostResult").unwrap();
    let result = context.global(scope).get(scope, key.into()).unwrap();
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"[true,true,true,true,"a.txt","b.txt","text/plain",123,5,[0,255,42,195,169],[0,255,42,195,169],[255,42],"\u0000�*é"]"#
    );
    reset();
}

#[test]
fn standalone_file_host_accepts_foreign_realm_file_and_input_selection() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let source = v8::String::new(scope, "new File([new Uint8Array([0,255,42])], 'foreign.bin', {type:'application/octet-stream',lastModified:12})").unwrap();
    let foreign = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        install_independent_html_checked(
            scope,
            "<!doctype html><body><form><input type=file name=upload></form></body>",
        );
        assert!(install_blob_file_form_data_host(scope));
        let key = v8::String::new(scope, "foreignFile").unwrap();
        assert_eq!(
            child.global(scope).set(scope, key.into(), foreign),
            Some(true)
        );
        let source = v8::String::new(scope, r#"(() => {
          const direct=new FormData(); direct.append('file',foreignFile);
          const transfer=new DataTransfer(); transfer.items.add(foreignFile);
          const input=document.querySelector('input'); input.files=transfer.files;
          const selected=new FormData(document.querySelector('form')).get('upload');
          Promise.all([direct.get('file').bytes(),selected.bytes()]).then(values=>{
            globalThis.foreignHostResult=JSON.stringify([direct.get('file')===foreignFile,
              selected.name,selected.type,selected.lastModified,Array.from(values[0]),Array.from(values[1])]);
          });
        })()"#).unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        scope.perform_microtask_checkpoint();
        let key = v8::String::new(scope, "foreignHostResult").unwrap();
        let result = child.global(scope).get(scope, key.into()).unwrap();
        assert_eq!(
            result.to_rust_string_lossy(scope),
            r#"[true,"foreign.bin","application/octet-stream",12,[0,255,42],[0,255,42]]"#
        );
    }
    reset();
}

#[test]
fn standalone_file_host_input_conversion_matches_chrome158() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let source = v8::String::new(
        scope,
        r#"(()=>{
      const test=f=>{try{return f()}catch(e){return e.name}};
      return JSON.stringify([test(()=>new Blob([],{endings:'bogus'}).size),
        test(()=>new Blob([],{type:Symbol()}).type),test(()=>new Blob(null).size),
        test(()=>new File([],'x',{lastModified:1n}).lastModified),
        test(()=>Blob.prototype.slice.call(new Blob(['x']),1n).size),
        test(()=>new Blob([],{type:null}).type)]);
    })()"#,
    )
    .unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"["TypeError","TypeError","TypeError","TypeError","TypeError","null"]"#
    );
    reset();
}

#[test]
fn standalone_file_host_constructor_conversion_order_matches_chrome158() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let source = v8::String::new(scope, r#"(()=>{
      let log=[];
      let parts={[Symbol.iterator](){log.push('iterator');return [{toString(){log.push('part');return 'x'}}][Symbol.iterator]()}};
      let name={toString(){log.push('name');return 'n'}};
      let options={get endings(){log.push('endings');return 'transparent'},get type(){log.push('type');return 'text/plain'},get lastModified(){log.push('lastModified');return 1}};
      new File(parts,name,options);return JSON.stringify(log);
    })()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"["iterator","part","name","endings","type","lastModified"]"#
    );
    reset();
}

#[test]
fn standalone_file_host_byte_reads_ignore_guest_species_hooks() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let source = v8::String::new(scope, r#"(()=>{
      const blob=new Blob([new Uint8Array([0,255,42])]); let hits=0;
      Object.defineProperty(Uint8Array,Symbol.species,{configurable:true,get(){hits++;throw Error('species')}});
      Promise.all([blob.bytes(),blob.arrayBuffer(),blob.slice(1).bytes()]).then(values=>{
        globalThis.speciesResult=JSON.stringify([hits,Array.from(values[0]),Array.from(new Uint8Array(values[1])),Array.from(values[2])]);
      });
    })()"#).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    scope.perform_microtask_checkpoint();
    let key = v8::String::new(scope, "speciesResult").unwrap();
    let result = context.global(scope).get(scope, key.into()).unwrap();
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"[0,[0,255,42],[0,255,42],[255,42]]"#
    );
    reset();
}

#[test]
fn standalone_file_host_native_endings_normalize_line_breaks() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let source = v8::String::new(scope, r#"(()=>{
      Promise.all([new Blob(['a\r\nb\rc\nd'],{endings:'native'}).text(),new Blob(['a\r\nb\rc\nd']).text()]).then(values=>globalThis.endingsResult=JSON.stringify(values));
    })()"#).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    scope.perform_microtask_checkpoint();
    let key = v8::String::new(scope, "endingsResult").unwrap();
    let result = context.global(scope).get(scope, key.into()).unwrap();
    let expected = if cfg!(windows) {
        r#"["a\r\nb\r\nc\r\nd","a\r\nb\rc\nd"]"#
    } else {
        r#"["a\nb\nc\nd","a\r\nb\rc\nd"]"#
    };
    assert_eq!(result.to_rust_string_lossy(scope), expected);
    reset();
}

#[test]
fn standalone_file_host_copies_foreign_multibyte_view_offsets() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, parent);
    let source = v8::String::new(
        scope,
        "new Uint16Array(new Uint8Array([9,8,1,2,3,4,7,6]).buffer,2,2)",
    )
    .unwrap();
    let foreign = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
        assert!(install_blob_file_form_data_host(scope));
        let key = v8::String::new(scope, "foreignView").unwrap();
        assert_eq!(
            child.global(scope).set(scope, key.into(), foreign),
            Some(true)
        );
        let source=v8::String::new(scope,r#"(()=>{
          new Blob([foreignView]).bytes().then(bytes=>globalThis.foreignBytes=JSON.stringify(Array.from(bytes)));
        })()"#).unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        scope.perform_microtask_checkpoint();
        let key = v8::String::new(scope, "foreignBytes").unwrap();
        let result = child.global(scope).get(scope, key.into()).unwrap();
        assert_eq!(result.to_rust_string_lossy(scope), "[1,2,3,4]");
    }
    reset();
}

#[test]
fn standalone_file_host_missing_hook_and_late_failure_preserve_previous_host() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    fn prior_reader(
        _: &mut v8::PinScope,
        _: v8::FunctionCallbackArguments,
        mut rv: v8::ReturnValue,
    ) {
        rv.set_null();
    }
    let previous = v8::Function::new(scope, prior_reader).unwrap();
    assert!(install_form_value_reader(scope, previous));
    let setup = v8::String::new(
        scope,
        r#"(()=>{
      class OldBlob {get size(){return 0} get type(){return ''}}
      class OldFile extends OldBlob {get name(){return 'old'} get lastModified(){return 0}}
      globalThis.File=OldFile; globalThis.oldFile=new OldFile();
    })()"#,
    )
    .unwrap();
    v8::Script::compile(scope, setup, None)
        .unwrap()
        .run(scope)
        .unwrap();
    capture_file_host(scope);
    let file = v8::String::new(scope, "File").unwrap();
    assert_eq!(context.global(scope).delete(scope, file.into()), Some(true));
    FORCE_READER_FAILURE.with(|force| force.set(true));
    assert!(!install_blob_file_form_data_host(scope));
    let check=v8::String::new(scope,r#"(()=>{
      const transfer=new DataTransfer(); transfer.items.add(oldFile);
      return transfer.files.length===1 && transfer.files[0]===oldFile &&
        !Object.hasOwn(globalThis,'Blob') && !Object.hasOwn(globalThis,'File') && !Object.hasOwn(globalThis,'FormData');
    })()"#).unwrap();
    assert!(v8::Script::compile(scope, check, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    let current = context
        .get_slot::<FormValueReader>()
        .unwrap()
        .0
        .to_local(scope)
        .unwrap();
    assert_eq!(current, previous);
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, "1").unwrap();
    let probe = v8::Script::compile(scope, source, None).unwrap();
    blob_file_host::TERMINATE_AFTER_FILE_COMMIT.with(|flag| flag.set(true));
    assert!(!install_blob_file_form_data_host(scope));
    assert!(probe.run(scope).is_none(), "termination must stay pending");
    scope.cancel_terminate_execution();
    assert!(v8::Script::compile(scope, check, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    let current = context
        .get_slot::<FormValueReader>()
        .unwrap()
        .0
        .to_local(scope)
        .unwrap();
    assert_eq!(current, previous);
    file_inputs::remove_host_for_test(context);
    assert!(!install_blob_file_form_data_host(scope));
    let current = context
        .get_slot::<FormValueReader>()
        .unwrap()
        .0
        .to_local(scope)
        .unwrap();
    assert_eq!(current, previous);
    reset();
}

#[test]
fn standalone_file_host_is_inherited_by_native_frames() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let source = v8::String::new(scope, include_str!("file_host_frame_probe.js")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let promise = v8::Local::<v8::Promise>::try_from(result).unwrap();
    for _ in 0..100 {
        if promise.state() != v8::PromiseState::Pending {
            break;
        }
        scope.perform_microtask_checkpoint();
    }
    assert_eq!(promise.state(), v8::PromiseState::Fulfilled);
    let actual = promise.result(scope).to_rust_string_lossy(scope);
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("file_host_frame_chrome158.json")).unwrap();
    use sha2::{Digest, Sha256};
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!("file_host_frame_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap()
    );
    assert_eq!(
        expected["chromeSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let actual: serde_json::Value = serde_json::from_str(&actual).unwrap();
    assert_eq!(actual, expected["result"]);
    reset();
}

#[test]
fn standalone_file_host_is_not_inherited_without_opt_in() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let source = v8::String::new(scope, r#"(()=>{globalThis.File=function Fake(){};const f=document.createElement('iframe');document.body.appendChild(f);return typeof f.contentWindow.File+'|'+typeof f.contentWindow.FormData})()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(result.to_rust_string_lossy(scope), "undefined|undefined");
    reset();
}

#[test]
fn standalone_file_host_precedes_child_init_scripts() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    add_init_script("globalThis.__fileInitTypes = [typeof File, typeof FormData]");
    let source = v8::String::new(scope, r#"(()=>{const f=document.createElement('iframe');document.body.appendChild(f);return JSON.stringify(f.contentWindow.__fileInitTypes)})()"#).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(
        result.to_rust_string_lossy(scope),
        r#"["function","function"]"#
    );
    clear_init_scripts();
    reset();
}

#[test]
fn standalone_file_host_child_termination_is_swept_after_gc() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let before = OTHER_DOMS.with(|rows| rows.borrow().len());
    let contexts_before = DOM_CONTEXTS.with(|rows| rows.borrow().len());
    {
        v8::scope!(let inner, scope);
        v8::tc_scope!(let inner, inner);
        blob_file_host::TERMINATE_AFTER_FILE_COMMIT.with(|flag| flag.set(true));
        let source = v8::String::new(inner, "(()=>{const f=document.createElement('iframe');document.body.appendChild(f);return f.contentWindow})()").unwrap();
        assert!(v8::Script::compile(inner, source, None)
            .unwrap()
            .run(inner)
            .is_none());
        inner.cancel_terminate_execution();
    }
    for _ in 0..3 {
        scope.low_memory_notification();
    }
    dom_ownership::sweep_collected();
    assert_eq!(OTHER_DOMS.with(|rows| rows.borrow().len()), before);
    assert_eq!(
        DOM_CONTEXTS.with(|rows| rows.borrow().len()),
        contexts_before
    );
    let retry = v8::String::new(scope, "(()=>{const f=document.createElement('iframe');document.body.appendChild(f);return typeof f.contentWindow.File})()").unwrap();
    let result = v8::Script::compile(scope, retry, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert_eq!(result.to_rust_string_lossy(scope), "function");
    reset();
}

#[test]
fn standalone_file_host_child_failure_preserves_retained_document_until_gc() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let before = OTHER_DOMS.with(|rows| rows.borrow().len());
    let contexts_before = DOM_CONTEXTS.with(|rows| rows.borrow().len());
    {
        v8::scope!(let inner, scope);
        v8::tc_scope!(let inner, inner);
        FORCE_READER_FAILURE.with(|force| force.set(true));
        document_stream::CAPTURE_FAILED_FILE_FRAME.with(|flag| flag.set(true));
        let source = v8::String::new(inner, "(()=>{const f=document.createElement('iframe');document.body.appendChild(f);return f.contentWindow})()").unwrap();
        assert!(v8::Script::compile(inner, source, None)
            .unwrap()
            .run(inner)
            .is_none());
    }
    for _ in 0..3 {
        scope.low_memory_notification();
    }
    dom_ownership::sweep_collected();
    assert_eq!(OTHER_DOMS.with(|rows| rows.borrow().len()), before + 1);
    assert_eq!(
        DOM_CONTEXTS.with(|rows| rows.borrow().len()),
        contexts_before + 1
    );
    {
        v8::scope!(let inner, scope);
        let retained = document_stream::FAILED_FILE_FRAME
            .with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|global| v8::Local::new(inner, global))
            })
            .unwrap();
        let key = v8::String::new(inner, "retainedDocument").unwrap();
        assert_eq!(
            context
                .global(inner)
                .set(inner, key.into(), retained.into()),
            Some(true)
        );
        let source = v8::String::new(inner, "retainedDocument.body.nodeName").unwrap();
        let result = v8::Script::compile(inner, source, None)
            .unwrap()
            .run(inner)
            .unwrap();
        assert_eq!(result.to_rust_string_lossy(inner), "BODY");
        assert_eq!(context.global(inner).delete(inner, key.into()), Some(true));
    }
    document_stream::FAILED_FILE_FRAME.with(|slot| {
        slot.borrow_mut().take();
    });
    for _ in 0..3 {
        scope.low_memory_notification();
    }
    dom_ownership::sweep_collected();
    assert_eq!(OTHER_DOMS.with(|rows| rows.borrow().len()), before);
    assert_eq!(
        DOM_CONTEXTS.with(|rows| rows.borrow().len()),
        contexts_before
    );
    reset();
}

#[test]
fn standalone_file_host_frame_works_after_snapshot_restore() {
    crate::browser_env::tests::init_v8();
    let mut window = install_from_snapshot("<!doctype html><body></body>").expect("snapshot");
    let (isolate, context) = window.parts();
    {
        v8::scope!(let scope, isolate);
        let context = v8::Local::new(scope, context);
        let scope = &mut v8::ContextScope::new(scope, context);
        assert!(install_blob_file_form_data_host(scope));
        let source = v8::String::new(scope, r#"(()=>{const f=document.createElement('iframe');document.body.appendChild(f);const w=f.contentWindow, file=new w.File(['x'],'x');const d=new FormData();d.append('x',file);return d.get('x')===file && w.File!==File})()"#).unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert!(result.is_true());
    }
    reset();
}

#[test]
fn standalone_file_host_frame_adoption_respects_new_owner_opt_in() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let first = v8::Context::new(scope, Default::default());
    let second = v8::Context::new(scope, Default::default());
    second.set_security_token(first.get_security_token(scope));
    let frame = {
        let scope = &mut v8::ContextScope::new(scope, first);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
        assert!(install_blob_file_form_data_host(scope));
        let source = v8::String::new(scope, "(()=>{const f=document.createElement('iframe');document.body.appendChild(f);if(typeof f.contentWindow.File!=='function')throw Error('missing');return f})()").unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        v8::Global::new(scope, result)
    };
    {
        let scope = &mut v8::ContextScope::new(scope, second);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
        let key = v8::String::new(scope, "foreignFrame").unwrap();
        let frame = v8::Local::new(scope, &frame);
        assert_eq!(
            second.global(scope).set(scope, key.into(), frame),
            Some(true)
        );
        let source = v8::String::new(scope, "(()=>{document.adoptNode(foreignFrame);document.body.appendChild(foreignFrame);return typeof foreignFrame.contentWindow.File+'|'+typeof foreignFrame.contentWindow.FormData})()").unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(result.to_rust_string_lossy(scope), "undefined|undefined");
    }
    reset();
}

#[test]
fn standalone_file_host_interrupted_init_retains_escaped_document_until_gc() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    assert!(install_blob_file_form_data_host(scope));
    let before = OTHER_DOMS.with(|rows| rows.borrow().len());
    let contexts_before = DOM_CONTEXTS.with(|rows| rows.borrow().len());
    add_init_script("__testCaptureFileFrame(document)");
    {
        v8::scope!(let inner, scope);
        v8::tc_scope!(let inner, inner);
        document_stream::CAPTURE_FILE_FRAME_INIT.with(|flag| flag.set(true));
        let source = v8::String::new(inner, "(()=>{const f=document.createElement('iframe');document.body.appendChild(f);return f.contentWindow})()").unwrap();
        assert!(v8::Script::compile(inner, source, None)
            .unwrap()
            .run(inner)
            .is_none());
        inner.cancel_terminate_execution();
    }
    clear_init_scripts();
    for _ in 0..3 {
        scope.low_memory_notification();
    }
    dom_ownership::sweep_collected();
    assert_eq!(OTHER_DOMS.with(|rows| rows.borrow().len()), before + 1);
    assert_eq!(
        DOM_CONTEXTS.with(|rows| rows.borrow().len()),
        contexts_before + 1
    );
    {
        v8::scope!(let inner, scope);
        let retained = document_stream::FAILED_FILE_FRAME
            .with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|global| v8::Local::new(inner, global))
            })
            .unwrap();
        let key = v8::String::new(inner, "retainedDocument").unwrap();
        assert_eq!(
            context
                .global(inner)
                .set(inner, key.into(), retained.into()),
            Some(true)
        );
        let source = v8::String::new(inner, "retainedDocument.body.nodeName").unwrap();
        let result = v8::Script::compile(inner, source, None)
            .unwrap()
            .run(inner)
            .unwrap();
        assert_eq!(result.to_rust_string_lossy(inner), "BODY");
        assert_eq!(context.global(inner).delete(inner, key.into()), Some(true));
    }
    document_stream::FAILED_FILE_FRAME.with(|slot| {
        slot.borrow_mut().take();
    });
    for _ in 0..3 {
        scope.low_memory_notification();
    }
    dom_ownership::sweep_collected();
    assert_eq!(OTHER_DOMS.with(|rows| rows.borrow().len()), before);
    assert_eq!(
        DOM_CONTEXTS.with(|rows| rows.borrow().len()),
        contexts_before
    );
    reset();
}

#[test]
fn host_install_refuses_foreign_callbacks_before_publishing() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let first = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, first);
    let [a, b, c] = string_only_test_adapter(scope);
    let second = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, second);
    assert!(!install_form_data_host(scope, a, b, c));
    let key = v8::String::new(scope, "FormData").unwrap();
    assert_eq!(
        second.global(scope).has_own_property(scope, key.into()),
        Some(false)
    );
}

#[test]
fn host_install_factory_exception_does_not_publish_formdata() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let [a, b, c] = string_only_test_adapter(scope);
    let source = v8::String::new(
        scope,
        "Object.create=()=>{throw new Error('host setup unavailable')}",
    )
    .unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    {
        v8::tc_scope!(let scope, scope);
        assert!(!install_form_data_host(scope, a, b, c));
        assert!(scope.has_caught());
        scope.reset();
    }
    let key = v8::String::new(scope, "FormData").unwrap();
    assert_eq!(
        context.global(scope).has_own_property(scope, key.into()),
        Some(false)
    );
    assert!(context.get_slot::<FormValueReader>().is_none());
    reset();
}

#[test]
fn standalone_file_host_reports_missing_platform_encoder_without_partial_globals() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let key = v8::String::new(scope, "TextEncoder").unwrap();
    assert_eq!(context.global(scope).delete(scope, key.into()), Some(true));
    {
        v8::tc_scope!(let scope, scope);
        assert!(!install_blob_file_form_data_host(scope));
        assert!(scope.has_caught());
        scope.reset();
    }
    for name in ["Blob", "File", "FormData"] {
        let key = v8::String::new(scope, name).unwrap();
        assert_eq!(
            context.global(scope).has_own_property(scope, key.into()),
            Some(false)
        );
    }
    assert!(context
        .get_slot::<blob_file_host::StandaloneFileHost>()
        .is_none());
    reset();
}

#[test]
fn terminated_host_installers_keep_termination_pending_and_publish_nothing() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let [a, b, c] = string_only_test_adapter(scope);
    {
        v8::tc_scope!(let scope, scope);
        scope.terminate_execution();
        assert!(!install_form_data_host(scope, a, b, c));
        assert!(scope.is_execution_terminating());
        scope.cancel_terminate_execution();
        scope.reset();
        scope.terminate_execution();
        assert!(!install_blob_file_form_data_host(scope));
        assert!(scope.is_execution_terminating());
        scope.cancel_terminate_execution();
        scope.reset();
    }
    for name in ["Blob", "File", "FormData"] {
        let key = v8::String::new(scope, name).unwrap();
        assert_eq!(
            context.global(scope).has_own_property(scope, key.into()),
            Some(false)
        );
    }
    reset();
}

#[test]
fn host_bridge_ignores_unknown_operations_and_invalid_receivers() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let callback = v8::Function::new(scope, bridge).unwrap();
    let receiver = v8::undefined(scope);
    let unknown = v8::String::new(scope, "unknown").unwrap();
    assert!(callback
        .call(scope, receiver.into(), &[unknown.into()])
        .unwrap()
        .is_undefined());
    let get = v8::String::new(scope, "get").unwrap();
    assert!(callback
        .call(scope, receiver.into(), &[get.into()])
        .unwrap()
        .is_undefined());
    let set = v8::String::new(scope, "set").unwrap();
    assert!(callback
        .call(scope, receiver.into(), &[set.into()])
        .unwrap()
        .is_false());
}

#[test]
fn host_install_refuses_a_descriptor_locked_during_factory_without_replacing_it() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body></body>");
    let [a, b, c] = string_only_test_adapter(scope);
    let source = v8::String::new(scope, r#"
      globalThis.originalCreate=Object.create;
      globalThis.lockCount=0;
      Object.create=function(...args){
        if(lockCount++===0)Object.defineProperty(globalThis,'FormData',{value:'host locked',configurable:false,writable:false});
        return Reflect.apply(originalCreate,Object,args);
      };
    "#).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert!(!install_form_data_host(scope, a, b, c));
    let source = v8::String::new(scope, "Object.create=originalCreate;FormData==='host locked'&&Object.getOwnPropertyDescriptor(globalThis,'FormData').configurable===false").unwrap();
    assert!(v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .is_true());
    reset();
}
